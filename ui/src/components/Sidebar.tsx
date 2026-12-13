// The sidebar: Search (Ctrl K, the search window), Timeline, Albums, Folders, Duplicates, From phone, the recent
// albums, how far the library is (its files indexed, its thumbnails made, duplicates looked for) and Settings. Ctrl B
// collapses it to a rail of icons, each named beside it under the pointer.

import {
  BookImage,
  CircleCheck,
  Copy,
  FolderTree,
  Images,
  LoaderCircle,
  PanelLeftClose,
  PanelLeftOpen,
  Pause,
  Play,
  Plus,
  Search,
  Settings as SettingsIcon,
  Smartphone,
} from "lucide-react";
import { useCallback, useEffect, useEffectEvent, useMemo, useState, type ReactNode } from "react";
import { useI18n } from "../i18n/i18n";
import {
  errorText,
  useBackend,
  useIndexStatus,
  useLibrary,
  useNavigation,
  useSettings,
  useToast,
} from "../state/app";
import { useReceive } from "../state/receive";
import { AlbumCover } from "../timeline/AlbumPicker";
import { NameDialog } from "./Dialog";
import { Logo } from "./Logo";

/** The sidebar's way into the search window, which Ctrl K opens from any page too. */
function SearchButton({ onSearch }: { onSearch(): void }) {
  const { t } = useI18n();
  return (
    <button type="button" className="sidebar-search" onClick={onSearch}>
      <Search size={16} strokeWidth={2} aria-hidden />
      <span className="sidebar-search-label">{t.search}</span>
      <kbd className="sidebar-search-key">{t.searchShortcut}</kbd>
      <Tip label={t.search} note={t.searchShortcut} />
    </button>
  );
}

function NavRow({
  icon,
  label,
  count,
  dot,
  active,
  dropOpen,
  onClick,
}: {
  icon: ReactNode;
  label: string;
  count?: string;
  /** A green dot that says the page's thing is on, with its words for a screen reader. */
  dot?: string;
  active: boolean;
  /** A drag resting on it opens the page (`data-drop-open`). */
  dropOpen?: boolean;
  onClick(): void;
}) {
  return (
    <button
      type="button"
      className="nav-row"
      aria-current={active ? "page" : undefined}
      data-drop-open={dropOpen || undefined}
      onClick={onClick}
    >
      <span className="nav-icon">{icon}</span>
      <span className="nav-label">{label}</span>
      {count && <span className="nav-count">{count}</span>}
      {dot && <span className="nav-dot" role="img" aria-label={dot} title={dot} />}
      <Tip label={label} note={dot ?? count} />
    </button>
  );
}

/** What a row of the collapsed sidebar is, beside it while the pointer is on it. */
function Tip({ label, note }: { label: string; note?: string | undefined }) {
  return (
    <span className="sidebar-tip" aria-hidden>
      {label}
      {note && <span className="sidebar-tip-note">{note}</span>}
    </span>
  );
}

/** How far the library is: its files indexed, its thumbnails made, or that it is up to date. */
function useProgress() {
  const { t } = useI18n();
  const { status } = useIndexStatus();
  const { folders } = useLibrary();
  const { settings } = useSettings();
  const done = status.state === "idle";
  const paused = status.state === "paused";
  const files = status.itemsTotal + status.filesTotal;
  // The other files are read as the folders are listed: what the folder tells of them is all there is.
  const read = Math.min(files, status.itemsRead + status.filesTotal);
  const libraryFiles = folders.reduce((sum, folder) => sum + folder.itemCount + folder.fileCount, 0);
  const folderCount = folders.reduce((sum, folder) => sum + folder.folderCount, 0);
  const title = done
    ? t.upToDate
    : paused
      ? t.paused
      : status.state === "thumbnails"
        ? t.makingThumbnails
        : status.state === "duplicates"
          ? t.comparingDuplicates
          : t.indexing;
  let note: string | null = null;
  if (paused) {
    note = status.pausedReason === "battery" ? t.pausedOnBattery : t.pausedByUser;
  } else if (status.state === "scanning" && status.currentFolder) {
    note = t.lookingIn(status.currentFolder);
  } else if (status.state === "reading" && status.currentFolder) {
    note = t.readingFolder(status.currentFolder);
  }
  const share =
    files + status.thumbnailsTotal > 0 ? (read + status.thumbnailsDone) / (files + status.thumbnailsTotal) : 0;
  return {
    status,
    done,
    paused,
    title,
    note,
    lines: done
      ? []
      : [
          { label: t.indexed, count: t.filesOf(read, files), fraction: files > 0 ? read / files : 0 },
          {
            label: t.thumbnailsLine,
            count: t.countOf(status.thumbnailsDone, status.thumbnailsTotal),
            fraction: status.thumbnailsTotal > 0 ? status.thumbnailsDone / status.thumbnailsTotal : 0,
          },
        ],
    /** The two lines the collapsed sidebar's ring tells beside it. */
    summary: done
      ? [t.libraryFiles(libraryFiles, folderCount), settings.watchFolders ? t.watching : null]
      : [t.filesIndexed(read, files), t.thumbnailsMade(status.thumbnailsDone, status.thumbnailsTotal)],
    share: Math.min(1, share),
    libraryLine: t.libraryFiles(libraryFiles, folderCount),
    watching: settings.watchFolders,
  };
}

function PauseButton({ paused }: { paused: boolean }) {
  const backend = useBackend();
  const { t } = useI18n();
  const { set } = useIndexStatus();
  const toast = useToast();
  const label = paused ? t.resumeIndexing : t.pauseIndexing;
  return (
    <button
      type="button"
      className="icon-btn icon-btn-sm index-pause"
      aria-label={label}
      title={label}
      onClick={() =>
        backend
          .pauseIndexing(!paused)
          .then(set, (error: unknown) => toast.show({ message: errorText(t, error), tone: "error" }))
      }
    >
      {paused ? (
        <Play size={14} strokeWidth={2.25} fill="currentColor" aria-hidden />
      ) : (
        <Pause size={14} strokeWidth={2.25} fill="currentColor" aria-hidden />
      )}
    </button>
  );
}

function ProgressCard() {
  const { t } = useI18n();
  const progress = useProgress();
  const { status, done, paused, title, note, lines } = progress;
  return (
    <section className="index-card" data-state={status.state} aria-label={title}>
      <div className="index-head">
        {done ? (
          <CircleCheck size={16} strokeWidth={2} aria-hidden />
        ) : paused ? (
          <Pause size={16} strokeWidth={2} aria-hidden />
        ) : (
          <LoaderCircle size={16} strokeWidth={2} className="spin" aria-hidden />
        )}
        <span className="index-title">{title}</span>
        {!done && status.pausedReason !== "battery" && <PauseButton paused={paused} />}
      </div>
      {lines.map((line) => (
        <div key={line.label} className="index-bar">
          <div className="index-bar-words">
            <span>{line.label}</span>
            <span className="index-quiet">{line.count}</span>
          </div>
          <div
            className="index-progress"
            role="progressbar"
            aria-label={line.label}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={Math.round(line.fraction * 100)}
          >
            <span style={{ width: `${Math.min(1, line.fraction) * 100}%` }} />
          </div>
        </div>
      ))}
      {done && <p className="index-line">{progress.libraryLine}</p>}
      {done && progress.watching && <p className="index-line index-quiet">{t.watching}</p>}
      {note && (
        <p className="index-line index-quiet index-path" title={note}>
          {note}
        </p>
      )}
    </section>
  );
}

/** The progress card of the collapsed sidebar: a ring of how far it is, its lines beside it; a click opens the sidebar. */
function ProgressRing({ onExpand }: { onExpand(): void }) {
  const { t } = useI18n();
  const { done, paused, title, summary, share } = useProgress();
  const circle = 2 * Math.PI * 14;
  const lines = summary.filter((line): line is string => line !== null);
  return (
    <button
      type="button"
      className="nav-row index-ring"
      aria-label={`${title}: ${lines.join(", ")}. ${t.expandSidebar}`}
      onClick={onExpand}
    >
      <span className="nav-icon">
        <svg width="32" height="32" viewBox="0 0 32 32" aria-hidden>
          <circle cx="16" cy="16" r="14" className="index-ring-track" />
          {!done && (
            <circle
              cx="16"
              cy="16"
              r="14"
              className="index-ring-done"
              strokeDasharray={`${(share * circle).toFixed(1)} ${circle.toFixed(1)}`}
            />
          )}
        </svg>
        <span className="index-ring-icon">
          {done ? (
            <CircleCheck size={16} strokeWidth={2} aria-hidden />
          ) : paused ? (
            <Pause size={13} strokeWidth={2.25} aria-hidden />
          ) : (
            <LoaderCircle size={14} strokeWidth={2.25} className="spin" aria-hidden />
          )}
        </span>
      </span>
      <span className="sidebar-tip sidebar-tip-wide" aria-hidden>
        {title}
        {lines.map((line) => (
          <span key={line} className="sidebar-tip-line">
            {line}
          </span>
        ))}
      </span>
    </button>
  );
}

const RAIL_KEY = "shoebox.sidebar.rail";

/** Whether the sidebar was left collapsed, which this PC remembers. */
function useRail(): [boolean, (rail: boolean) => void] {
  const [rail, setRail] = useState(() => {
    try {
      return localStorage.getItem(RAIL_KEY) === "1";
    } catch {
      return false;
    }
  });
  const change = useCallback((next: boolean) => {
    setRail(next);
    try {
      localStorage.setItem(RAIL_KEY, next ? "1" : "0");
    } catch {
      // Not remembered: the sidebar opens wide next time.
    }
  }, []);
  return [rail, change];
}

export function Sidebar({ onSearch }: { onSearch(): void }) {
  const backend = useBackend();
  const { t, f } = useI18n();
  const { albums, folders, reloadAlbums } = useLibrary();
  const { settings } = useSettings();
  const { route, navigate } = useNavigation();
  const { status: receiving } = useReceive();
  const toast = useToast();
  const [naming, setNaming] = useState(false);
  const [rail, setRail] = useRail();

  // Ctrl B collapses the sidebar and opens it again.
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    const target = event.target as HTMLElement | null;
    const typing = target?.isContentEditable || target?.tagName === "INPUT" || target?.tagName === "TEXTAREA";
    if ((event.ctrlKey || event.metaKey) && !event.altKey && (event.key === "b" || event.key === "B") && !typing) {
      event.preventDefault();
      setRail(!rail);
    }
  });
  useEffect(() => {
    const key = (event: KeyboardEvent) => onKey(event);
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  const items = folders.reduce((sum, folder) => sum + folder.itemCount, 0);
  const albumCount = albums.own.length + (settings.folderAlbums ? albums.folders.filter((album) => !album.hidden).length : 0);
  const recent = useMemo(
    () => [...albums.own].sort((a, b) => (b.changedAt ?? "").localeCompare(a.changedAt ?? "")).slice(0, 4),
    [albums.own],
  );
  const toggleLabel = rail ? t.expandSidebar : t.collapseSidebar;

  return (
    <aside className="sidebar" data-rail={rail || undefined}>
      <div className="sidebar-brand">
        <span className="brand-mark">
          <Logo size={30} />
        </span>
        <span className="brand-name">Shoebox</span>
      </div>
      <SearchButton onSearch={onSearch} />
      <nav className="sidebar-nav">
        <NavRow
          icon={<Images size={18} strokeWidth={2} />}
          label={t.timeline}
          count={items > 0 ? f.number(items) : undefined}
          active={route.page === "timeline"}
          onClick={() => navigate({ page: "timeline" })}
        />
        <NavRow
          icon={<BookImage size={18} strokeWidth={2} />}
          label={t.albums}
          count={albumCount > 0 ? f.number(albumCount) : undefined}
          active={route.page === "albums" || route.page === "album"}
          onClick={() => navigate({ page: "albums", tab: "all" })}
        />
        <NavRow
          icon={<FolderTree size={18} strokeWidth={2} />}
          label={t.foldersPage}
          active={route.page === "folders"}
          dropOpen
          onClick={() => navigate({ page: "folders" })}
        />
        <NavRow
          icon={<Copy size={18} strokeWidth={2} />}
          label={t.duplicatesPage}
          active={route.page === "duplicates"}
          onClick={() => navigate({ page: "duplicates" })}
        />
        <NavRow
          icon={<Smartphone size={18} strokeWidth={2} />}
          label={t.fromPhone}
          dot={receiving?.state === "on" ? t.receivingState.on : undefined}
          active={route.page === "receive"}
          onClick={() => navigate({ page: "receive" })}
        />
      </nav>
      <div className="sidebar-recent">
        <div className="sidebar-heading">
          <span>{t.recentAlbums}</span>
          <button
            type="button"
            className="icon-btn icon-btn-sm"
            aria-label={t.newAlbum}
            title={t.newAlbum}
            onClick={() => setNaming(true)}
          >
            <Plus size={16} strokeWidth={2} aria-hidden />
          </button>
        </div>
        {recent.map((album) => (
          <button
            key={album.id}
            type="button"
            className="sidebar-album"
            aria-current={route.page === "album" && route.album.kind === "own" && route.album.id === album.id ? "page" : undefined}
            onClick={() => navigate({ page: "album", album: { kind: "own", id: album.id } })}
          >
            <AlbumCover album={album} size="chip" />
            <span className="sidebar-album-name">{album.name}</span>
            <Tip label={album.name} />
          </button>
        ))}
      </div>
      <div className="sidebar-spacer" />
      {rail ? <ProgressRing onExpand={() => setRail(false)} /> : <ProgressCard />}
      <NavRow
        icon={<SettingsIcon size={18} strokeWidth={2} />}
        label={t.settings}
        active={route.page === "settings"}
        onClick={() => navigate({ page: "settings" })}
      />
      <button
        type="button"
        className="nav-row sidebar-toggle"
        aria-label={toggleLabel}
        aria-expanded={!rail}
        onClick={() => setRail(!rail)}
      >
        <span className="nav-icon">
          {rail ? (
            <PanelLeftOpen size={18} strokeWidth={2} aria-hidden />
          ) : (
            <PanelLeftClose size={18} strokeWidth={2} aria-hidden />
          )}
        </span>
        <span className="nav-label">{t.collapse}</span>
        <kbd className="sidebar-search-key">{t.collapseShortcut}</kbd>
        <Tip label={t.expand} note={t.collapseShortcut} />
      </button>
      {naming && (
        <NameDialog
          title={t.newAlbum}
          initial=""
          confirmLabel={t.create}
          onCancel={() => setNaming(false)}
          onSubmit={(name) => {
            setNaming(false);
            backend.createAlbum(name, []).then(
              (album) => {
                reloadAlbums();
                navigate({ page: "album", album: { kind: "own", id: album.id } });
              },
              (error: unknown) => toast.show({ message: errorText(t, error), tone: "error" }),
            );
          }}
        />
      )}
    </aside>
  );
}
