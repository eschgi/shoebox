// Tiles of one size in the timeline's grid: a file that is no photo or video (its first page where Windows draws one,
// else its kind's icon, its name and its facts), an item where items and files share one grid (sorted by name or
// size), and a subfolder at the head of the page Folders. Every tile, and a photo's in the rows of a day too, tells the
// view what was done to it (`tileEvents`): a click, a double-click, Enter or Space, a press, a right-click or the menu
// key; the view decides what that does, as Settings › Clicks and selection says (`clicks/clicks.ts`).

import { Check, Folder, Play } from "lucide-react";
import { memo, useState, type KeyboardEvent, type MouseEvent, type PointerEvent } from "react";
import type { FolderNode, TimelineEntry, TimelineFile } from "../api/types";
import type { MenuWay } from "../clicks/clicks";
import { menuPointOf, type MenuPoint } from "../components/ContextMenu";
import { countsHere, pressedByTouch } from "../components/doubleClick";
import { FileKindIcon, typeLabel } from "../files/kinds";
import { useI18n } from "../i18n/i18n";
import { useBackend } from "../state/app";
import { fileKey, kindOf } from "./model";

/** How a click selects: the tile alone; with Ctrl one more or one less; with Shift everything up to it. */
export type SelectMode = "only" | "toggle" | "range";

/** Keeps a Shift-click and a double-click from selecting the page's text. */
export function noTextSelection(event: MouseEvent) {
  if (event.shiftKey || event.detail > 1) {
    event.preventDefault();
  }
}

/** What a tile is: an item or a file by its key (fileKey), or a subfolder. */
export type Pressed = { key: number } | { folder: number };

/** A click on a tile: from the keyboard (Space) or not, the keys held, and whether a finger or a pen made it. */
export interface Clicked {
  keyboard: boolean;
  ctrl: boolean;
  shift: boolean;
  touch: boolean;
}

/** What a tile of the grid does: the grid's handlers, which a tile calls with what it is. */
export interface CellHandlers {
  /** A pointer pressed on a tile: it may be held, and dragged on the page Folders. */
  onPress(event: PointerEvent, pressed: Pressed): void;
  /** One click on a tile, or Space; not a double-click's second. */
  onClickTile(pressed: Pressed, click: Clicked): void;
  /** A double-click, or Enter: it opens. */
  onOpenTile(pressed: Pressed): void;
  /** Its circle: one more or one less, with Shift all up to it. */
  onCircle(pressed: Pressed, shift: boolean): void;
  /** A right-click, a finger held, Shift F10 or the menu key: Shoebox's menu at a point, or it selected, as set. */
  onTileMenu(pressed: Pressed, at: MenuPoint, way: MenuWay): void;
  /** The page Folders at the folder a file is in, the file selected. */
  onShowFile(fileId: number, folderId: number): void;
}

/** When the menu key last opened a menu: the `contextmenu` it may send after is the same request. */
let menuKeyAt = 0;

/** The handlers of a tile's main button: what is done to it, told to the view. */
export function tileEvents(handlers: CellHandlers, pressed: Pressed) {
  return {
    onClick: (event: MouseEvent) => {
      // A double-click's second click does nothing more than its first did.
      if (event.detail > 1) {
        return;
      }
      handlers.onClickTile(pressed, {
        keyboard: event.detail === 0,
        ctrl: event.ctrlKey || event.metaKey,
        shift: event.shiftKey,
        touch: event.detail > 0 && pressedByTouch(),
      });
    },
    onDoubleClick: (event: MouseEvent) => {
      if (countsHere(event)) {
        handlers.onOpenTile(pressed);
      }
    },
    onKeyDown: (event: KeyboardEvent) => {
      if (event.key === "Enter") {
        event.preventDefault();
        handlers.onOpenTile(pressed);
      } else if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
        event.preventDefault();
        menuKeyAt = event.timeStamp;
        handlers.onTileMenu(pressed, menuPointOf(event.currentTarget), "key");
      }
    },
    onContextMenu: (event: MouseEvent) => {
      event.preventDefault();
      if (event.timeStamp - menuKeyAt < 600) {
        return;
      }
      // The menu key or Shift F10 where the key itself did not reach the tile: at the tile, not at the corner.
      const keyboard = event.button !== 2 && event.clientX === 0 && event.clientY === 0;
      const way: MenuWay = keyboard ? "key" : pressedByTouch() ? "touch" : "right";
      handlers.onTileMenu(pressed, keyboard ? menuPointOf(event.currentTarget) : { x: event.clientX, y: event.clientY }, way);
    },
    onMouseDown: noTextSelection,
    onPointerDown: (event: PointerEvent) => handlers.onPress(event, pressed),
  };
}

interface Box {
  top: number;
  left: number;
  width: number;
  height: number;
  previewHeight: number;
  selected: boolean;
  selecting: boolean;
  handlers: CellHandlers;
}

function Pick({ selected, label, onPick }: { selected: boolean; label: string; onPick(event: MouseEvent): void }) {
  return (
    <button
      type="button"
      className="cell-check"
      aria-pressed={selected}
      aria-label={label}
      title={label}
      onClick={onPick}
      onMouseDown={noTextSelection}
    >
      <Check size={13} strokeWidth={3} aria-hidden />
    </button>
  );
}

/** A file that is no photo or video: a double-click, or Enter, opens it in its own program. */
export const FileTile = memo(function FileTile({
  file,
  timed,
  where,
  top,
  left,
  width,
  height,
  previewHeight,
  selected,
  selecting,
  handlers,
}: Box & {
  file: TimelineFile;
  /** Its time beside its facts: in a day, not in one grid by name or size. */
  timed: boolean;
  /** The folder it is in, `From phone` or `Photos › 2026`, which a click shows in Folders; null on the page Folders. */
  where: string | null;
}) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const [id, kind, name, sizeBytes, minuteOfDay, stamp, folderId] = file;
  const url = backend.fileThumbnailUrl(id, stamp, "grid");
  const [failed, setFailed] = useState(false);
  const type = typeLabel(t, name, kind);
  const pressed = { key: fileKey(id) };
  return (
    <div
      className="cell"
      data-selected={selected || undefined}
      data-selecting={selecting || undefined}
      data-where={where !== null || undefined}
      style={{ top, left, width, height }}
    >
      <button
        type="button"
        className="cell-open"
        title={name}
        aria-pressed={selected}
        {...tileEvents(handlers, pressed)}
      >
        <span className="cell-preview" style={{ height: previewHeight }}>
          {url && !failed ? (
            <img src={url} alt="" loading="lazy" draggable={false} onError={() => setFailed(true)} />
          ) : (
            <FileKindIcon name={name} kind={kind} size={34} />
          )}
        </span>
        <span className="cell-name">{name}</span>
        <span className="cell-meta">
          {timed ? t.fileMeta(type, f.bytes(sizeBytes), f.minuteOfDay(minuteOfDay)) : t.fileFacts(type, f.bytes(sizeBytes))}
        </span>
      </button>
      {where !== null && (
        <button
          type="button"
          className="cell-where"
          aria-label={t.showWhereInFolders(where)}
          title={t.showWhereInFolders(where)}
          onClick={() => handlers.onShowFile(id, folderId)}
        >
          <Folder size={12} strokeWidth={2} aria-hidden />
          <span>{where}</span>
        </button>
      )}
      <Pick
        selected={selected}
        label={selected ? t.deselectFile(name) : t.selectFile(name)}
        onPick={(event) => handlers.onCircle(pressed, event.shiftKey)}
      />
    </div>
  );
});

/** An item among files in one grid, named as a file is: a double-click, or Enter, opens it in the viewer. */
export const ItemCell = memo(function ItemCell({
  entry,
  name,
  sizeBytes,
  top,
  left,
  width,
  height,
  previewHeight,
  selected,
  selecting,
  handlers,
}: Box & { entry: TimelineEntry; name: string; sizeBytes: number }) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const [failed, setFailed] = useState(false);
  const [id, , kindCode, durationMs, minuteOfDay, stamp] = entry;
  const kind = kindOf(entry);
  const time = f.minuteOfDay(minuteOfDay);
  return (
    <div
      className="cell"
      data-selected={selected || undefined}
      data-selecting={selecting || undefined}
      style={{ top, left, width, height }}
    >
      <button
        type="button"
        className="cell-open"
        title={name}
        aria-pressed={selected}
        {...tileEvents(handlers, { key: id })}
      >
        <span className="cell-preview" data-picture="" style={{ height: previewHeight }}>
          {!failed && (
            <img
              src={backend.thumbnailUrl(id, stamp, "grid")}
              alt=""
              decoding="async"
              draggable={false}
              onError={() => setFailed(true)}
            />
          )}
          {kindCode === 1 && (
            <span className="tile-video">
              <Play size={11} strokeWidth={2.5} fill="currentColor" aria-hidden />
              {f.duration(durationMs)}
            </span>
          )}
        </span>
        <span className="cell-name">{name}</span>
        <span className="cell-meta">{t.fileFacts(t.fileKinds[kind], f.bytes(sizeBytes))}</span>
      </button>
      <Pick
        selected={selected}
        label={selected ? t.deselectItem(kind, time) : t.selectItem(kind, time)}
        onPick={(event) => handlers.onCircle({ key: id }, event.shiftKey)}
      />
    </div>
  );
});

/**
 * A subfolder on the page Folders, as an album's card: its newest item (or the newest of the folders below) with a
 * folder's mark, else the folder's icon; its name; what it holds and the span of its dates taken. A double-click, or
 * Enter, opens it; what is dragged onto it goes into it.
 */
export const FolderTile = memo(function FolderTile({
  folder,
  drop,
  onItsWay,
  folderCount,
  top,
  left,
  width,
  height,
  previewHeight,
  selected,
  selecting,
  handlers,
}: Box & {
  folder: FolderNode;
  /** Whether what is dragged over it would go into it. */
  drop: "ok" | "no" | undefined;
  /** How far it is on its way to another drive, while it is. */
  onItsWay: number | undefined;
  /** The folders in it, which it tells where it holds nothing else of its own. */
  folderCount: number;
}) {
  const backend = useBackend();
  const { t, f } = useI18n();
  // A cover that could not be shown gives way to the folder's icon, until the folder has another.
  const [failed, setFailed] = useState<number | null>(null);
  const cover = folder.coverItemId !== null && folder.coverItemId !== failed ? folder.coverItemId : null;
  return (
    <div
      className="cell"
      data-selected={selected || undefined}
      data-selecting={selecting || undefined}
      data-drop-folder={folder.id}
      data-drop-place="tile"
      data-drop={drop}
      data-on-the-way={onItsWay !== undefined || undefined}
      style={{ top, left, width, height }}
    >
      <button
        type="button"
        className="cell-open"
        title={folder.name}
        aria-pressed={selected}
        {...tileEvents(handlers, { folder: folder.id })}
      >
        {cover !== null ? (
          <span className="cell-preview" data-folder="" data-picture="" style={{ height: previewHeight }}>
            <img
              src={backend.thumbnailUrl(cover, folder.coverStamp ?? 0, "grid")}
              alt=""
              decoding="async"
              draggable={false}
              onError={() => setFailed(cover)}
            />
            <span className="cell-folder-mark">
              <Folder size={12} strokeWidth={2.25} aria-hidden />
            </span>
          </span>
        ) : (
          <span className="cell-preview" data-folder="" style={{ height: previewHeight }}>
            <Folder size={46} strokeWidth={1.3} aria-hidden />
          </span>
        )}
        <span className="cell-name" data-one-line="">
          {folder.name}
        </span>
        <span className="cell-meta">
          {onItsWay !== undefined
            ? t.transferOnTheWay(f.percent(onItsWay))
            : t.folderTileMeta(folder.items, folder.files, folderCount, f.span(folder.firstDay, folder.lastDay))}
        </span>
      </button>
      <Pick
        selected={selected}
        label={selected ? t.deselectFolder(folder.name) : t.selectFolder(folder.name)}
        onPick={(event) => handlers.onCircle({ folder: folder.id }, event.shiftKey)}
      />
    </div>
  );
});
