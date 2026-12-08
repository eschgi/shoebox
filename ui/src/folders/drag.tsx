// Drag and drop, on every page. What is selected, or the tile pressed, or a folder's row in the tree, dragged onto a
// folder (a row of the tree, a subfolder's tile, or the folder shown) moves there, is copied there, or a menu asks
// which, as Settings › Clicks and selection says, and the key set there changes it while held (as in Explorer Ctrl
// copies and Shift moves). Beside the pointer: what goes, how many, and what a drop does there. A folder never goes
// into itself or below it, a library folder stays where it is (it cannot be dragged), and moved where it already is,
// nothing happens. Held over a closed folder of the tree for a moment, it opens, as Folders in the sidebar does from
// any other page; near the edge of the tree or of the grid they scroll; Esc cancels.
//
// Out of the window, on Windows, the drag goes on as Windows' own, into Explorer: copied or moved as set and as the key
// held when it left the window says, which Explorer cannot change then. Files and folders dragged from Explorer onto a
// folder are copied or moved into it, as set and as the key held says, or a menu asks; dropped on a page without
// folders, they go into its folder (a folder's album) or a menu asks which library folder they go into.
//
// Dragging is the pointer's, not the browser's: the WebView's own drag and drop is the window's on Windows, which
// gives Shoebox the files dragged from Explorer. Its state is a small store, so that only the ghost follows the pointer
// and the page draws again only when the folder under it changes.

import { Ban, Copy, Folder, FolderInput, Plus } from "lucide-react";
import {
  createContext,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useState,
  useSyncExternalStore,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { canDragOut, type DragKeys, type ExplorerDrag } from "../api/backend";
import type { ClickSettings, DragMode, FileKind, FolderNode, Selection } from "../api/types";
import { dragAct, dropAct, EXPLORER_CLICKS, keyChanging, NO_KEYS, outAct } from "../clicks/clicks";
import { ContextMenu, type MenuEntry, type MenuPoint } from "../components/ContextMenu";
import { FileKindIcon } from "../files/kinds";
import { useI18n } from "../i18n/i18n";
import { swallowClick } from "../clicks/press";
import { errorText, useBackend, useLibrary, useNavigation, useSettings, useSystem, useToast } from "../state/app";
import { useOperations } from "./Operations";
import { EMPTY_TREE, folderTree, isWithin, type FolderTree } from "./tree";
import "./folders.css";

/** How far the pointer goes, pressed, before it drags rather than clicks. */
const DRAG_AFTER_PX = 6;
/** How long the pointer rests on a closed folder of the tree before it opens. */
const OPEN_AFTER_MS = 700;
/** How near the edge of the tree or of the grid the pointer makes it scroll, and how fast at the edge. */
const SCROLL_EDGE_PX = 40;
const SCROLL_SPEED_PX = 18;

export type DragPreview =
  | { kind: "image"; url: string }
  | { kind: "file"; name: string; fileKind: FileKind }
  | { kind: "folder" };

/** What is dragged. */
export interface DragPayload {
  selection: Selection;
  /** How many items, files and folders. */
  count: number;
  /** The name of the one thing dragged; null for several. */
  name: string | null;
  /** Up to three, for the ghost. */
  previews: readonly DragPreview[];
  /** The folder each comes from: where a drop changes nothing. */
  from: readonly number[];
}

/** What a drop onto the folder under the pointer would do: move, copy, ask which, or nothing. */
export type Verdict = "move" | "copy" | "ask" | "itself" | "here";

/** Where a folder is dropped on: a row of the tree, a subfolder's tile, or the folder shown (`data-drop-place`). */
export type DropPlace = "tree" | "tile" | "shown";

interface DragState {
  /** What is dragged in Shoebox, where the pointer is, and the keys held. */
  inApp: { payload: DragPayload; x: number; y: number; keys: DragKeys } | null;
  /** Files and folders dragged from Explorer over the window, and the keys held. */
  explorer: { x: number; y: number; count: number; keys: DragKeys } | null;
  /** The folder under the pointer, where, and what a drop onto it does. */
  target: { folder: FolderNode; place: DropPlace; verdict: Verdict } | null;
  /** Over Folders in the sidebar (`data-drop-open`), which opens once the pointer rests there. */
  opening: boolean;
}

const IDLE: DragState = { inApp: null, explorer: null, target: null, opening: false };

/** What a drop onto a folder does, set to move, copy or ask: a folder never goes into itself, and dropped where it is
 * other than to copy, nothing happens. */
export function verdictOf(
  payload: DragPayload,
  target: FolderNode,
  tree: FolderTree,
  act: "move" | "copy" | "ask",
): Verdict {
  if ((payload.selection.folders ?? []).some((folder) => isWithin(tree, target.id, folder))) {
    return "itself";
  }
  if (act !== "copy" && payload.from.length > 0 && payload.from.every((parent) => parent === target.id)) {
    return "here";
  }
  return act;
}

class DragStore {
  state: DragState = IDLE;
  private listeners = new Set<() => void>();
  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };
  set(change: Partial<DragState>) {
    this.state = { ...this.state, ...change };
    for (const listener of this.listeners) {
      listener();
    }
  }
}

interface Drag {
  store: DragStore;
  /** A pointer pressed on what may be dragged: past a few pixels it drags what `payload` gives, none for nothing. */
  press(event: ReactPointerEvent, payload: () => DragPayload | null): void;
  /** The page shown, as `useDropPage` gives it. */
  setPage(page: DropPage): void;
}

const DragContext = createContext<Drag | null>(null);
const NO_STORE = new DragStore();

/** Dragging, on every page under `DragProvider`. */
export function useDrag(): Drag | null {
  return useContext(DragContext);
}

/** What a page gives the drag beyond the folders it shows (`data-drop-folder`). */
export interface DropPage {
  /** The pointer has rested on a closed folder of the tree (`data-drop-closed`): it opens, to go further down. */
  onRest?(folder: FolderNode): void;
  /** The folder the page stands for, where files from Explorer dropped on no folder go: a folder's album. */
  folder?: number;
}

const NO_PAGE: DropPage = {};

/** The page shown tells the drag what it gives, while it is shown. */
export function useDropPage(page: DropPage) {
  const drag = useContext(DragContext);
  useLayoutEffect(() => {
    drag?.setPage(page);
  });
  useEffect(() => () => drag?.setPage(NO_PAGE), [drag]);
}

/** The folder under the pointer while something is dragged, where it is, and whether a drop there does anything. */
export function useDropTarget(): { id: number; place: DropPlace; ok: boolean } | null {
  const store = useContext(DragContext)?.store ?? NO_STORE;
  const key = useSyncExternalStore(store.subscribe, () => {
    const { target } = store.state;
    const ok = target?.verdict === "move" || target?.verdict === "copy" || target?.verdict === "ask";
    return target ? `${target.folder.id}:${target.place}:${ok ? 1 : 0}` : "";
  });
  return useMemo(() => {
    if (key === "") {
      return null;
    }
    const [id, place, ok] = key.split(":");
    return { id: Number(id), place: place as DropPlace, ok: ok === "1" };
  }, [key]);
}

/** The folder a drop element names (`data-drop-folder`) under a point, and where that element is. */
function folderAt(x: number, y: number, tree: FolderTree): { folder: FolderNode; place: DropPlace } | null {
  // A page without layout (a test's) finds nothing.
  const element = typeof document.elementFromPoint === "function" ? document.elementFromPoint(x, y) : null;
  const holder = element?.closest<HTMLElement>("[data-drop-folder]");
  const folder = holder ? tree.byId.get(Number(holder.dataset.dropFolder)) : undefined;
  if (!holder || !folder) {
    return null;
  }
  const place = holder.dataset.dropPlace;
  return { folder, place: place === "tree" || place === "tile" ? place : "shown" };
}

/** The element that scrolls at a point: the tree's rows or the grid. */
function scrollerAt(x: number, y: number): HTMLElement | null {
  if (typeof document.elementFromPoint !== "function") {
    return null;
  }
  return document.elementFromPoint(x, y)?.closest<HTMLElement>(".folder-tree-rows, .timeline-scroll") ?? null;
}

/** What the drag reads of the app as the pointer moves: the folders, the settings, and what each drop does. */
interface Aim {
  tree: FolderTree;
  clicks: ClickSettings;
  /** Whether a drag can leave the window into Explorer. */
  canOut: boolean;
  /** Dropped onto a folder of Shoebox: moved there, copied there, or a menu asks. */
  drop(payload: DragPayload, target: FolderNode, act: "move" | "copy" | "ask", at: MenuPoint): void;
  /** Dropped from Explorer onto a folder, `count` of them. */
  dropFromExplorer(target: FolderNode, count: number, act: "move" | "copy" | "ask", at: MenuPoint): void;
  /** Dropped from Explorer where there is no folder: a menu asks which library folder they go into. */
  dropNowhere(count: number, act: "move" | "copy" | "ask", at: MenuPoint): void;
  /** Gone out of the window: Explorer copies or moves it where it is dropped. */
  dragOut(payload: DragPayload, act: "move" | "copy"): void;
  /** The pointer has rested on Folders in the sidebar. */
  openFolders(): void;
}

interface Controller extends Drag {
  /** Files and folders from Explorer over the window, as the backend tells. */
  explorerDrag(drag: ExplorerDrag): void;
  /** The app as it is now, which a drag reads as the pointer moves. */
  setAim(aim: Aim): void;
}

/** Whether the pointer is outside the window's page, as it is while a drag that left the window goes on. */
function outside(x: number, y: number): boolean {
  return x < 0 || y < 0 || x >= window.innerWidth || y >= window.innerHeight;
}

function keysOf(event: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean; altKey: boolean }): DragKeys {
  return { ctrl: event.ctrlKey || event.metaKey, shift: event.shiftKey, alt: event.altKey };
}

function sameKeys(a: DragKeys, b: DragKeys): boolean {
  return a.ctrl === b.ctrl && a.shift === b.shift && a.alt === b.alt;
}

function createController(): Controller {
  const store = new DragStore();
  const current: { aim: Aim; page: DropPage } = {
    aim: {
      tree: EMPTY_TREE,
      clicks: EXPLORER_CLICKS,
      canOut: false,
      drop: () => undefined,
      dropFromExplorer: () => undefined,
      dropNowhere: () => undefined,
      dragOut: () => undefined,
      openFolders: () => undefined,
    },
    page: NO_PAGE,
  };
  let dwellTimer: ReturnType<typeof setTimeout> | undefined;
  let scrollFrame = 0;
  let pointer = { x: 0, y: 0 };

  const aim = (x: number, y: number) => {
    pointer = { x, y };
    const { inApp, explorer } = store.state;
    const { tree, clicks } = current.aim;
    const under = typeof document.elementFromPoint === "function" ? document.elementFromPoint(x, y) : null;
    let at = folderAt(x, y, tree);
    const opening = !at && under?.closest("[data-drop-open]") != null;
    // From Explorer, a page that stands for a folder takes what is dropped anywhere else on it.
    const pageFolder = current.page.folder === undefined ? undefined : tree.byId.get(current.page.folder);
    if (!at && !opening && !inApp && pageFolder) {
      at = { folder: pageFolder, place: "shown" };
    }
    const folder = at?.folder ?? null;
    const verdict: Verdict | null = folder
      ? inApp
        ? verdictOf(inApp.payload, folder, tree, dragAct(clicks, inApp.keys))
        : dropAct(clicks, explorer?.keys ?? NO_KEYS)
      : null;
    const before = store.state;
    const moved =
      before.target?.folder.id !== folder?.id || before.target?.place !== at?.place || before.opening !== opening;
    if (moved || before.target?.verdict !== verdict) {
      store.set({ target: at && verdict ? { folder: at.folder, place: at.place, verdict } : null, opening });
    }
    if (moved) {
      clearTimeout(dwellTimer);
      // A closed folder of the tree with folders in it opens once the pointer rests on it, and so does Folders in the
      // sidebar.
      const row = at && under?.closest<HTMLElement>("[data-drop-closed]");
      if (folder && row) {
        dwellTimer = setTimeout(() => current.page.onRest?.(folder), OPEN_AFTER_MS);
      } else if (opening) {
        dwellTimer = setTimeout(() => current.aim.openFolders(), OPEN_AFTER_MS);
      }
    }
    const verdictNow = store.state.target?.verdict;
    document.body.dataset.dragging = !verdictNow
      ? "none"
      : verdictNow === "itself" || verdictNow === "here"
        ? "no"
        : verdictNow;
  };

  const scroll = () => {
    const scroller = scrollerAt(pointer.x, pointer.y);
    if (scroller) {
      const box = scroller.getBoundingClientRect();
      const above = pointer.y - box.top;
      const below = box.bottom - pointer.y;
      if (above < SCROLL_EDGE_PX) {
        scroller.scrollTop -= Math.ceil(SCROLL_SPEED_PX * (1 - above / SCROLL_EDGE_PX));
      } else if (below < SCROLL_EDGE_PX) {
        scroller.scrollTop += Math.ceil(SCROLL_SPEED_PX * (1 - below / SCROLL_EDGE_PX));
      }
    }
    scrollFrame = requestAnimationFrame(scroll);
  };

  const end = () => {
    clearTimeout(dwellTimer);
    cancelAnimationFrame(scrollFrame);
    document.body.removeAttribute("data-dragging");
    store.set(IDLE);
  };

  const press: Drag["press"] = (event, payload) => {
    if (event.button !== 0 || event.pointerType === "touch") {
      return;
    }
    const start = { x: event.clientX, y: event.clientY };
    let started = false;
    const listen = (on: boolean) => {
      const change = on ? window.addEventListener : window.removeEventListener;
      change("pointermove", move);
      change("pointerup", up);
      change("pointercancel", cancel);
      change("blur", cancel);
      change("keydown", key);
      change("keyup", key);
    };
    function move(moved: PointerEvent) {
      const keys = keysOf(moved);
      if (!started) {
        if (Math.hypot(moved.clientX - start.x, moved.clientY - start.y) < DRAG_AFTER_PX) {
          return;
        }
        const dragged = payload();
        if (!dragged) {
          listen(false);
          return;
        }
        started = true;
        store.set({ inApp: { payload: dragged, x: moved.clientX, y: moved.clientY, keys } });
        scrollFrame = requestAnimationFrame(scroll);
      }
      const { inApp } = store.state;
      if (!inApp) {
        return;
      }
      // Out of the window it goes on as Windows' own drag, the button still down, as set and as the key held says.
      if (current.aim.canOut && outside(moved.clientX, moved.clientY)) {
        listen(false);
        end();
        current.aim.dragOut(inApp.payload, outAct(current.aim.clicks, keys));
        return;
      }
      store.set({ inApp: { ...inApp, x: moved.clientX, y: moved.clientY, keys } });
      aim(moved.clientX, moved.clientY);
    }
    function key(pressed: KeyboardEvent) {
      const { inApp } = store.state;
      if (!started || !inApp) {
        return;
      }
      if (pressed.key === "Escape") {
        pressed.preventDefault();
        listen(false);
        end();
        return;
      }
      if (pressed.key === "Alt") {
        // Alt may be the key that changes a drag: it does not reach the window's menu meanwhile.
        pressed.preventDefault();
      }
      const keys = keysOf(pressed);
      if (!sameKeys(keys, inApp.keys)) {
        store.set({ inApp: { ...inApp, keys } });
        aim(inApp.x, inApp.y);
      }
    }
    function up() {
      listen(false);
      if (!started) {
        return;
      }
      swallowClick();
      const { inApp, target } = store.state;
      end();
      if (inApp && target && (target.verdict === "move" || target.verdict === "copy" || target.verdict === "ask")) {
        current.aim.drop(inApp.payload, target.folder, target.verdict, { x: inApp.x, y: inApp.y });
      }
    }
    function cancel() {
      listen(false);
      if (started) {
        end();
      }
    }
    listen(true);
  };

  const explorerDrag = ({ kind, x, y, count, keys }: ExplorerDrag) => {
    if (store.state.inApp) {
      return;
    }
    if (kind === "leave") {
      end();
      return;
    }
    const total = count || store.state.explorer?.count || 0;
    const before = store.state.target;
    if (!store.state.explorer) {
      scrollFrame = requestAnimationFrame(scroll);
    }
    store.set({ explorer: { x, y, count: total, keys } });
    aim(x, y);
    if (kind === "drop") {
      // Where the window last saw the pointer, should the drop's own point find no folder.
      const target = store.state.target ?? (store.state.opening ? null : before);
      end();
      const act = dropAct(current.aim.clicks, keys);
      if (target) {
        current.aim.dropFromExplorer(target.folder, total, act, { x, y });
      } else {
        current.aim.dropNowhere(total, act, { x, y });
      }
    }
  };

  return {
    store,
    press,
    explorerDrag,
    setAim: (next) => {
      current.aim = next;
    },
    setPage: (page) => {
      current.page = page;
    },
  };
}

/** A drop that asks: what goes where, and what each choice does. */
interface Asking {
  at: MenuPoint;
  title: string;
  run(copy: boolean): void;
}

/** A drop from Explorer where there is no folder: which library folder it goes into, and what then. */
interface Choosing {
  at: MenuPoint;
  count: number;
  act: "move" | "copy" | "ask";
}

/** Dragging on every page, and the drops from Explorer: around the pages, inside the transfers and the navigation. */
export function DragProvider({ children }: { children: ReactNode }) {
  const backend = useBackend();
  const { t } = useI18n();
  const toast = useToast();
  const { settings } = useSettings();
  const { platform } = useSystem();
  const library = useLibrary();
  const { route, navigate } = useNavigation();
  const operations = useOperations();
  const tree = useMemo(() => folderTree(library.tree), [library.tree]);
  const [controller] = useState(createController);
  const [asking, setAsking] = useState<Asking | null>(null);
  const [choosing, setChoosing] = useState<Choosing | null>(null);
  const dropped = (target: FolderNode, count: number, act: "move" | "copy" | "ask", at: MenuPoint) => {
    if (act === "ask") {
      setAsking({ at, title: t.dropAskTitle(target.name), run: (copy) => operations.dropped(target, count, !copy) });
    } else {
      operations.dropped(target, count, act === "move");
    }
  };
  useLayoutEffect(() => {
    controller.setAim({
      tree,
      clicks: settings.clicks,
      canOut: canDragOut(platform),
      drop: (payload, target, act, at) => {
        if (act === "ask") {
          const what =
            payload.name ??
            t.transferWhat(
              payload.selection.items?.length ?? 0,
              payload.selection.files?.length ?? 0,
              payload.selection.folders?.length ?? 0,
            );
          setAsking({
            at,
            title: t.dragAskTitle(what, target.name),
            run: (copy) => operations.transfer(copy ? "copy" : "move", payload.selection, target),
          });
        } else {
          operations.transfer(act, payload.selection, target);
        }
      },
      dropFromExplorer: dropped,
      dropNowhere: (count, act, at) => {
        if ((tree.children.get(null) ?? []).length > 0) {
          setChoosing({ at, count, act });
        }
      },
      dragOut: (payload, act) => {
        backend
          .dragOut(payload.selection, act === "move")
          .catch((error: unknown) => toast.show({ message: errorText(t, error), tone: "error" }));
      },
      openFolders: () => {
        if (route.page !== "folders") {
          navigate({ page: "folders" });
        }
      },
    });
  });
  useEffect(() => backend.onExplorerDrag(controller.explorerDrag), [backend, controller]);
  const libraryFolders = tree.children.get(null) ?? [];
  return (
    <DragContext.Provider value={controller}>
      {children}
      <DragGhost
        store={controller.store}
        clicks={settings.clicks}
        canOut={canDragOut(platform)}
        foldersShown={route.page === "folders"}
      />
      {choosing && (
        <ContextMenu
          at={choosing.at}
          label={t.dropWhichFolder}
          title={t.dropWhichFolder}
          entries={[
            ...libraryFolders.map(
              (folder): MenuEntry => ({
                label: folder.name,
                icon: <Folder size={16} strokeWidth={2} />,
                run: () => dropped(folder, choosing.count, choosing.act, choosing.at),
              }),
            ),
            "divider",
            { label: t.cancel, icon: null },
          ]}
          onClose={() => setChoosing(null)}
        />
      )}
      {asking && (
        <ContextMenu
          at={asking.at}
          label={asking.title}
          title={asking.title}
          entries={[
            {
              label: t.moveHere,
              icon: <FolderInput size={16} strokeWidth={2} />,
              strong: true,
              run: () => asking.run(false),
            },
            { label: t.copyHere, icon: <Copy size={16} strokeWidth={2} />, run: () => asking.run(true) },
            "divider",
            { label: t.cancel, icon: null },
          ]}
          onClose={() => setAsking(null)}
        />
      )}
      {operations.dialogs}
    </DragContext.Provider>
  );
}

/** Beside the pointer: what goes, how many, and what a drop does there, and what the key set does. */
function DragGhost({
  store,
  clicks,
  canOut,
  foldersShown,
}: {
  store: DragStore;
  clicks: ClickSettings;
  /** Whether a drag can leave the window into Explorer. */
  canOut: boolean;
  /** Whether the page Folders is shown, whose folders take a drop. */
  foldersShown: boolean;
}) {
  const { t, f } = useI18n();
  const state = useSyncExternalStore(store.subscribe, () => store.state);
  const { inApp, explorer, target, opening } = state;
  if (!inApp && !explorer) {
    return null;
  }
  const at = inApp ?? explorer!;
  const keys = at.keys;
  const name = target?.folder.name ?? "";
  // What the key set does as set to `mode`, or what letting go of it does.
  const keyHint = (mode: DragMode) => t.dragHint(mode, clicks.dragKey, keyChanging(mode, clicks.dragKey, keys));
  let label: string;
  let hint: string | null = null;
  let mark: "copy" | "no" | null = null;
  if (opening) {
    label = t.dragOpensFolders;
  } else if (!target) {
    if (inApp) {
      label = foldersShown || !canOut ? t.dragOntoFolder : t.dragOut(outAct(clicks, keys));
      hint = !canOut ? null : foldersShown ? t.dragOut(outAct(clicks, keys)) : keyHint(clicks.toExplorer);
    } else {
      label = foldersShown ? t.dropOntoFolder(dropAct(clicks, keys)) : t.dropChooseFolder(dropAct(clicks, keys));
      hint = keyHint(clicks.fromExplorer);
    }
  } else if (target.verdict === "itself") {
    label = t.dragIntoItself;
    mark = "no";
  } else if (target.verdict === "here") {
    label = t.dragAlreadyHere;
    mark = "no";
  } else {
    label =
      target.verdict === "copy" ? t.dragCopyTo(name) : target.verdict === "ask" ? t.dragAskTo(name) : t.dragMoveTo(name);
    mark = target.verdict === "copy" ? "copy" : null;
    hint = keyHint(inApp ? clicks.drag : clicks.fromExplorer);
  }
  const previews = inApp?.payload.previews ?? [];
  const count = inApp?.payload.count ?? explorer?.count ?? 0;
  return createPortal(
    <div className="drag-ghost" style={{ left: at.x + 14, top: at.y + 16 }} aria-hidden>
      {previews.length > 0 && (
        <div className="drag-ghost-cards">
          {previews.map((preview, index) => (
            <span key={index} className="drag-ghost-card" data-index={index}>
              {preview.kind === "image" ? (
                <img src={preview.url} alt="" draggable={false} />
              ) : preview.kind === "file" ? (
                <FileKindIcon name={preview.name} kind={preview.fileKind} size={22} />
              ) : (
                <Folder size={24} strokeWidth={1.5} />
              )}
            </span>
          ))}
          {count > 1 && <span className="drag-ghost-count">{f.number(count)}</span>}
        </div>
      )}
      <div className="drag-ghost-label" data-mark={mark ?? undefined}>
        {mark === "copy" && <Plus size={13} strokeWidth={3} />}
        {mark === "no" && <Ban size={13} strokeWidth={2.5} />}
        <span>
          <span className="drag-ghost-what">{label}</span>
          {hint && <span className="drag-ghost-hint">{hint}</span>}
        </span>
      </div>
    </div>,
    document.body,
  );
}
