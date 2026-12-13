// The page Folders: the library folders and every folder in them as a tree, and the folder chosen as the timeline
// shows a day (its subfolders first, then its photos and videos and its other files, by day or in one grid), with the
// same selection and operations. A folder's menu in the tree (a right-click, the menu key, or its ⋯) opens it, makes a
// folder in it, copies, moves, renames or recycles it; a library folder's leaves the library. What is selected, a tile
// or a folder of the tree, dragged onto a folder moves there, is copied, or a menu asks, as set; what is dragged from
// Explorer is copied or moved in (`folders/drag.tsx`).

import { ChevronRight, Ellipsis, Folder, FolderOpen, FolderPlus, FolderSearch, Plus } from "lucide-react";
import { Fragment, useMemo, useRef, useState, type CSSProperties } from "react";
import type { FolderNode } from "../api/types";
import { HOLD_MS } from "../clicks/clicks";
import { holdPress } from "../clicks/press";
import { ContextMenu, menuPointOf, type MenuPoint } from "../components/ContextMenu";
import { ConfirmDialog } from "../components/Dialog";
import { useDrag, useDropPage, useDropTarget } from "../folders/drag";
import { folderMenuEntries } from "../folders/folderMenu";
import { useOperations, type Operations } from "../folders/Operations";
import { copyPaths } from "../folders/paths";
import { useFoldersOnTheWay } from "../folders/transfers";
import { crumbsOf, folderTree, type FolderTree } from "../folders/tree";
import { TreeResizer, useTreeWidth } from "../folders/treeWidth";
import { useI18n } from "../i18n/i18n";
import { errorText, useBackend, useLibrary, useNavigation, useSettings, useToast, type FolderSelect } from "../state/app";
import { TimelineView } from "../timeline/TimelineView";
import "./folders.css";

export function FoldersPage({ folder, select }: { folder: number | null; select: FolderSelect | undefined }) {
  const { t } = useI18n();
  const library = useLibrary();
  const { navigate } = useNavigation();
  const tree = useMemo(() => folderTree(library.tree), [library.tree]);
  const roots = tree.children.get(null) ?? [];
  // A folder no longer there (recycled, or its library folder removed) gives way to the first library folder.
  const current = (folder !== null ? tree.byId.get(folder) : undefined) ?? roots[0] ?? null;
  const operations = useOperations();
  const open = (id: number) => navigate({ page: "folders", folder: id });
  // The tree's folders closed and opened by hand; a library folder and the way to the folder shown stand open.
  const [closed, setClosed] = useState<ReadonlySet<number>>(() => new Set());
  const [opened, setOpened] = useState<ReadonlySet<number>>(() => new Set());
  // The tree's closed folders open as a drag rests on them.
  useDropPage({ onRest: (target) => unfold(target.id, true) });
  const unfold = (id: number, unfolded: boolean) => {
    const change = (set: ReadonlySet<number>, add: boolean) => {
      const next = new Set(set);
      if (add) {
        next.add(id);
      } else {
        next.delete(id);
      }
      return next;
    };
    setClosed((before) => change(before, !unfolded));
    setOpened((before) => change(before, unfolded));
  };

  if (!current) {
    return (
      <div className="folders-page">
        <header className="page-header">
          <div className="page-title">
            <h1>{t.foldersTitle}</h1>
          </div>
        </header>
        <div className="empty">
          <span className="empty-icon">
            <Folder size={26} strokeWidth={1.75} aria-hidden />
          </span>
          <h2>{t.noFoldersTitle}</h2>
          <p>{t.noFoldersText}</p>
          <AddFolderButton primary />
        </div>
      </div>
    );
  }

  return (
    <div className="folders-page">
      <FolderTreeNav
        tree={tree}
        current={current}
        operations={operations}
        closed={closed}
        opened={opened}
        onUnfold={unfold}
        onOpen={open}
      />
      <div className="folders-main" data-drop-folder={current.id} data-drop-place="shown">
        <TimelineView
          key={`${current.id}|${JSON.stringify(select ?? null)}`}
          album={null}
          viewKey={`folder:${current.id}`}
          folder={current.id}
          show="everything"
          subfolders={tree.children.get(current.id) ?? []}
          onOpenFolder={open}
          initialSelection={select ?? null}
          backLabel={t.backToFolder(current.name)}
          title={(counted) => <FolderTitle tree={tree} folder={current} counted={counted} onOpen={open} />}
          actions={<FolderActions folder={current} operations={operations} />}
          empty={
            <div className="empty">
              <span className="empty-icon">
                <FolderOpen size={26} strokeWidth={1.75} aria-hidden />
              </span>
              <h2>{t.emptyFolder}</h2>
            </div>
          }
        />
      </div>
      {operations.dialogs}
    </div>
  );
}

/** Where the folder is, each step a way back up, and what it holds. */
function FolderTitle({
  tree,
  folder,
  counted,
  onOpen,
}: {
  tree: FolderTree;
  folder: FolderNode;
  counted: { items: number; files: number } | null;
  onOpen(id: number): void;
}) {
  const { t } = useI18n();
  const crumbs = crumbsOf(tree, folder.id);
  const subfolders = tree.children.get(folder.id)?.length ?? 0;
  return (
    <>
      <nav className="folder-crumbs" aria-label={t.whereLabel}>
        {crumbs.map((crumb, index) => (
          <Fragment key={crumb.id}>
            {index > 0 && <ChevronRight size={16} strokeWidth={2} className="folder-crumb-step" aria-hidden />}
            {index === crumbs.length - 1 ? (
              <h1 aria-current="location" title={crumb.path} data-fit="">
                {crumb.name}
              </h1>
            ) : (
              <button
                type="button"
                className="folder-crumb"
                title={crumb.path}
                data-fit=""
                onClick={() => onOpen(crumb.id)}
              >
                {crumb.name}
              </button>
            )}
          </Fragment>
        ))}
      </nav>
      {counted && (
        <span className="page-count folder-count" data-fit="">
          {t.folderSummary(subfolders, counted.items, counted.files)}
        </span>
      )}
    </>
  );
}

function FolderActions({ folder, operations }: { folder: FolderNode; operations: Operations }) {
  const backend = useBackend();
  const { t } = useI18n();
  const toast = useToast();
  return (
    <>
      <button
        type="button"
        className="btn btn-ghost btn-collapsible"
        title={t.newFolder}
        onClick={() => operations.ask({ kind: "newFolder", parent: folder })}
      >
        <FolderPlus size={18} strokeWidth={2} aria-hidden />
        <span className="btn-label">{t.newFolder}</span>
      </button>
      <button
        type="button"
        className="btn btn-ghost btn-collapsible"
        title={folder.path}
        onClick={() =>
          backend.revealFolder(folder.id).catch((error: unknown) => toast.show({ message: errorText(t, error), tone: "error" }))
        }
      >
        <FolderSearch size={18} strokeWidth={2} aria-hidden />
        <span className="btn-label">{t.showInExplorer}</span>
      </button>
    </>
  );
}

/** The library folders and the folders in them; those on the way to the folder shown open. */
function FolderTreeNav({
  tree,
  current,
  operations,
  closed,
  opened,
  onUnfold,
  onOpen,
}: {
  tree: FolderTree;
  current: FolderNode;
  operations: Operations;
  closed: ReadonlySet<number>;
  opened: ReadonlySet<number>;
  onUnfold(id: number, unfolded: boolean): void;
  onOpen(id: number): void;
}) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const toast = useToast();
  const { settings } = useSettings();
  const drag = useDrag();
  const dropTarget = useDropTarget();
  const onItsWay = useFoldersOnTheWay();
  // Its width, as the line beside it sets it: its default until it is set.
  const element = useRef<HTMLElement>(null);
  const [width, setWidth] = useTreeWidth();
  // A folder's menu, at a point: its row's right-click, the menu key on it, a press held, or its ⋯.
  const [menu, setMenu] = useState<{ node: FolderNode; at: MenuPoint } | null>(null);
  const [removing, setRemoving] = useState<FolderNode | null>(null);
  const onTheWay = useMemo(() => new Set(crumbsOf(tree, current.id).map((node) => node.id)), [tree, current.id]);
  // A library folder and the way to the folder shown stand open, unless closed; any other, once opened.
  const isOpen = (node: FolderNode) =>
    !closed.has(node.id) && (node.parentId === null || onTheWay.has(node.id) || opened.has(node.id));
  const flip = (node: FolderNode) => onUnfold(node.id, !isOpen(node));

  const rows: { node: FolderNode; depth: number }[] = [];
  const walk = (nodes: readonly FolderNode[], depth: number) => {
    for (const node of nodes) {
      rows.push({ node, depth });
      if (isOpen(node)) {
        walk(tree.children.get(node.id) ?? [], depth + 1);
      }
    }
  };
  walk(tree.children.get(null) ?? [], 0);

  return (
    <nav
      ref={element}
      className="folder-tree"
      aria-label={t.foldersTitle}
      data-sized={width !== null || undefined}
      style={width !== null ? ({ "--folder-tree-width": `${width}px` } as CSSProperties) : undefined}
    >
      <div className="folder-tree-head">
        <h1>{t.foldersTitle}</h1>
      </div>
      <div className="folder-tree-rows">
        {rows.map(({ node, depth }) => {
          const kids = tree.children.get(node.id) ?? [];
          const open = isOpen(node);
          const root = node.parentId === null;
          const count = node.items + node.files;
          const share = onItsWay.get(node.id);
          return (
            <div
              key={node.id}
              className="folder-tree-row"
              data-current={node.id === current.id || undefined}
              data-drop-folder={node.id}
              data-drop-place="tree"
              data-drop-closed={(kids.length > 0 && !open) || undefined}
              data-drop={dropTarget?.place === "tree" && dropTarget.id === node.id ? (dropTarget.ok ? "ok" : "no") : undefined}
              data-on-the-way={share !== undefined || undefined}
              style={{ paddingLeft: depth * 16 }}
            >
              {kids.length > 0 ? (
                <button
                  type="button"
                  className="folder-tree-chevron"
                  aria-expanded={open}
                  aria-label={open ? t.collapseFolder(node.name) : t.expandFolder(node.name)}
                  title={open ? t.collapseFolder(node.name) : t.expandFolder(node.name)}
                  onClick={() => flip(node)}
                >
                  <ChevronRight size={14} strokeWidth={2} aria-hidden data-open={open || undefined} />
                </button>
              ) : (
                <span className="folder-tree-chevron" aria-hidden />
              )}
              <button
                type="button"
                className="folder-tree-pick"
                aria-current={node.id === current.id ? "location" : undefined}
                title={node.path}
                onClick={() => onOpen(node.id)}
                onContextMenu={(event) => {
                  event.preventDefault();
                  const keyboard = event.button !== 2 && event.clientX === 0 && event.clientY === 0;
                  setMenu({ node, at: keyboard ? menuPointOf(event.currentTarget) : { x: event.clientX, y: event.clientY } });
                }}
                onKeyDown={(event) => {
                  if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
                    event.preventDefault();
                    setMenu({ node, at: menuPointOf(event.currentTarget) });
                  }
                }}
                onPointerDown={(event) => {
                  // Held, as set: a row is not selected, so a press held that would select opens nothing.
                  if (settings.clicks.pressAndHold === "menu") {
                    holdPress(event, HOLD_MS[settings.clicks.holdTime], (at) => setMenu({ node, at }));
                  }
                  // A library folder stays where it is: Settings removes it.
                  drag?.press(event, () =>
                    root || node.parentId === null
                      ? null
                      : {
                          selection: { folders: [node.id] },
                          count: 1,
                          name: node.name,
                          previews: [{ kind: "folder" }],
                          from: [node.parentId],
                        },
                  );
                }}
              >
                <Folder size={16} strokeWidth={2} aria-hidden />
                <span className="folder-tree-name">{node.name}</span>
                {share !== undefined ? (
                  <span className="folder-tree-count" title={t.transferOnTheWay(f.percent(share))}>
                    {f.percent(share)}
                  </span>
                ) : (
                  count > 0 && <span className="folder-tree-count">{f.number(count)}</span>
                )}
              </button>
              <button
                type="button"
                className="folder-tree-more"
                aria-label={t.moreFor(node.name)}
                title={t.moreFor(node.name)}
                aria-haspopup="menu"
                aria-expanded={menu?.node.id === node.id}
                onClick={(event) => {
                  const box = event.currentTarget.getBoundingClientRect();
                  setMenu(menu?.node.id === node.id ? null : { node, at: { x: box.left, y: box.bottom } });
                }}
              >
                <Ellipsis size={16} strokeWidth={2} aria-hidden />
              </button>
            </div>
          );
        })}
        <AddFolderButton />
      </div>
      {menu && (
        <ContextMenu
          at={menu.at}
          label={menu.node.name}
          entries={folderMenuEntries(t, menu.node, operations, {
            open: () => onOpen(menu.node.id),
            reveal: () =>
              void backend
                .revealFolder(menu.node.id)
                .catch((error: unknown) => toast.show({ message: errorText(t, error), tone: "error" })),
            copyPath: () => copyPaths([menu.node.path], t, (shown) => toast.show(shown)),
            removeFromLibrary: () => setRemoving(menu.node),
          })}
          onClose={() => setMenu(null)}
        />
      )}
      {removing && <RemoveLibraryFolder folder={removing} onDone={() => setRemoving(null)} />}
      <TreeResizer tree={element} width={width} onWidth={setWidth} />
    </nav>
  );
}

/** Asks for a folder with the system's picker and adds it to the library. */
function AddFolderButton({ primary = false }: { primary?: boolean }) {
  const backend = useBackend();
  const { t } = useI18n();
  const { reloadFolders, itemsChanged } = useLibrary();
  const toast = useToast();
  const add = () => {
    backend
      .pickFolder()
      .then((path) => (path ? backend.addLibraryFolders([path]) : null))
      .then(
        (added) => {
          if (added) {
            reloadFolders();
            itemsChanged();
          }
        },
        (error: unknown) => toast.show({ message: errorText(t, error), tone: "error" }),
      );
  };
  return primary ? (
    <button type="button" className="btn btn-primary" onClick={add}>
      {t.addFolder}
    </button>
  ) : (
    <button type="button" className="folder-tree-add" onClick={add}>
      <Plus size={16} strokeWidth={2} aria-hidden />
      <span>{t.addFolder}</span>
    </button>
  );
}

/** A library folder leaves the library after a question: its files stay where they are. */
function RemoveLibraryFolder({ folder, onDone }: { folder: FolderNode; onDone(): void }) {
  const backend = useBackend();
  const { t } = useI18n();
  const { reloadFolders, reloadAlbums, itemsChanged } = useLibrary();
  const toast = useToast();
  return (
    <ConfirmDialog
      title={t.removeFolderQuestion(folder.path)}
      detail={t.removeFolderDetail}
      confirmLabel={t.remove}
      danger
      onConfirm={() => {
        onDone();
        backend.removeLibraryFolder(folder.libraryFolderId).then(
          () => {
            reloadFolders();
            reloadAlbums();
            itemsChanged();
          },
          (error: unknown) => toast.show({ message: errorText(t, error), tone: "error" }),
        );
      }}
      onCancel={onDone}
    />
  );
}
