// An album's page: its items as a timeline, with its name, its count and span, and what can be done with it.

import { ArrowLeft, Ellipsis, Folder, Images } from "lucide-react";
import { useState } from "react";
import type { AlbumRef } from "../api/types";
import { ConfirmDialog, NameDialog } from "../components/Dialog";
import { Popover } from "../components/Popover";
import { useDropPage } from "../folders/drag";
import { useI18n } from "../i18n/i18n";
import { errorText, useBackend, useLibrary, useNavigation, useToast } from "../state/app";
import { TimelineView } from "../timeline/TimelineView";

export function AlbumPage({ album }: { album: AlbumRef }) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const { albums, albumsLoaded, reloadAlbums } = useLibrary();
  const { navigate } = useNavigation();
  const toast = useToast();
  const [menu, setMenu] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const list = album.kind === "own" ? albums.own : albums.folders;
  const summary = list.find((candidate) => candidate.id === album.id) ?? null;
  const fail = (error: unknown) => toast.show({ message: errorText(t, error), tone: "error" });
  const back = () => navigate({ page: "albums", tab: album.kind === "own" ? "own" : "folders" });
  // A folder's album stands for its folder: what is dropped on it from Explorer goes there.
  useDropPage(album.kind === "folder" ? { folder: album.id } : {});

  if (!summary) {
    return (
      <section className="timeline">
        <header className="page-header">
          <div className="page-title">
            <button type="button" className="icon-btn" aria-label={t.albums} title={t.albums} onClick={back}>
              <ArrowLeft size={20} strokeWidth={2} aria-hidden />
            </button>
          </div>
        </header>
        {albumsLoaded && (
          <div className="empty">
            <h2>{t.errors.notFound}</h2>
            <button type="button" className="btn btn-outline" onClick={back}>
              {t.openAlbums}
            </button>
          </div>
        )}
      </section>
    );
  }

  const span = f.span(summary.firstDay, summary.lastDay);
  return (
    <>
      <TimelineView
        key={`${album.kind}:${album.id}`}
        album={album}
        viewKey={`album:${album.kind}:${album.id}`}
        backLabel={t.backToAlbum(summary.name)}
        ownAlbum={album.kind === "own" ? summary : null}
        title={(counted) => (
          <>
            <button type="button" className="icon-btn page-back" aria-label={t.albums} title={t.albums} onClick={back}>
              <ArrowLeft size={20} strokeWidth={2} aria-hidden />
            </button>
            <h1 className="page-album-name">{summary.name}</h1>
            <span className="page-count">{t.albumMeta(counted?.items ?? summary.itemCount, span)}</span>
            {summary.kind === "folder" && summary.path && (
              <span className="page-path" title={summary.path}>
                <Folder size={13} strokeWidth={2} aria-hidden />
                {summary.path}
              </span>
            )}
            <Popover
              open={menu}
              onClose={() => setMenu(false)}
              align="start"
              label={t.moreFor(summary.name)}
              trigger={
                <button
                  type="button"
                  className="icon-btn"
                  aria-label={t.moreFor(summary.name)}
                  title={t.moreFor(summary.name)}
                  aria-expanded={menu}
                  onClick={() => setMenu((open) => !open)}
                >
                  <Ellipsis size={18} strokeWidth={2} aria-hidden />
                </button>
              }
            >
              <div role="menu" aria-label={t.moreFor(summary.name)}>
                {summary.kind === "own" ? (
                  <>
                    <button
                      type="button"
                      role="menuitem"
                      className="menu-item"
                      onClick={() => {
                        setMenu(false);
                        setRenaming(true);
                      }}
                    >
                      <span className="menu-label">{t.rename}</span>
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      className="menu-item danger"
                      onClick={() => {
                        setMenu(false);
                        setDeleting(true);
                      }}
                    >
                      <span className="menu-label">{t.deleteAlbum}</span>
                    </button>
                  </>
                ) : (
                  <button
                    type="button"
                    role="menuitem"
                    className="menu-item"
                    onClick={() => {
                      setMenu(false);
                      backend.hideFolderAlbum(summary.id, !summary.hidden).then(reloadAlbums, fail);
                    }}
                  >
                    <span className="menu-label">{summary.hidden ? t.showAlbumAgain : t.hideAlbum}</span>
                  </button>
                )}
              </div>
            </Popover>
          </>
        )}
        empty={
          <div className="empty">
            <span className="empty-icon">
              <Images size={26} strokeWidth={1.75} aria-hidden />
            </span>
            <h2>{t.emptyAlbumTitle}</h2>
            <p>{summary.kind === "own" ? t.emptyAlbumText : t.emptyFolderAlbumText}</p>
            {summary.kind === "own" && (
              <button type="button" className="btn btn-outline" onClick={() => navigate({ page: "timeline" })}>
                {t.timeline}
              </button>
            )}
          </div>
        }
      />
      {renaming && (
        <NameDialog
          title={t.renameAlbum}
          initial={summary.name}
          confirmLabel={t.save}
          onCancel={() => setRenaming(false)}
          onSubmit={(name) => {
            setRenaming(false);
            backend.renameAlbum(summary.id, name).then(reloadAlbums, fail);
          }}
        />
      )}
      {deleting && (
        <ConfirmDialog
          title={t.deleteAlbumQuestion(summary.name)}
          detail={t.deleteAlbumDetail}
          confirmLabel={t.deleteAlbum}
          danger
          onCancel={() => setDeleting(false)}
          onConfirm={() => {
            setDeleting(false);
            backend.deleteAlbum(summary.id).then(() => {
              toast.show({ message: t.albumDeleted(summary.name) });
              reloadAlbums();
              navigate({ page: "albums", tab: "own" });
            }, fail);
          }}
        />
      )}
    </>
  );
}
