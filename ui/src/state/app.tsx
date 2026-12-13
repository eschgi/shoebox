// What the screens share: the backend, the system's facts, the settings, the library (albums and folders), the
// indexing's state, where the user is and the toast that confirms an action.

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import type { Backend } from "../api/backend";
import type { SearchState } from "../search/query";
import type {
  AlbumList,
  AlbumRef,
  CommandError,
  ErrorCode,
  FolderNode,
  IndexStatus,
  LibraryFolderInfo,
  Settings,
  SettingsPatch,
  SystemInfo,
} from "../api/types";
import type { Dictionary } from "../i18n/en";

const BackendContext = createContext<Backend | null>(null);
const SystemContext = createContext<SystemInfo | null>(null);

function required<T>(value: T | null, name: string): T {
  if (value === null) {
    throw new Error(`${name} is used outside its provider`);
  }
  return value;
}

export function BackendProvider({ backend, children }: { backend: Backend; children: ReactNode }) {
  return <BackendContext.Provider value={backend}>{children}</BackendContext.Provider>;
}

export function useBackend(): Backend {
  return required(useContext(BackendContext), "useBackend");
}

export function SystemProvider({ system, children }: { system: SystemInfo; children: ReactNode }) {
  return <SystemContext.Provider value={system}>{children}</SystemContext.Provider>;
}

export function useSystem(): SystemInfo {
  return required(useContext(SystemContext), "useSystem");
}

/** The words for what a command rejected with. */
export function errorText(t: Dictionary, error: unknown): string {
  const code = (error as Partial<CommandError> | null)?.code;
  const known: readonly ErrorCode[] = ["notFound", "invalid", "exists", "database", "io", "decode", "other"];
  return code && known.includes(code) ? t.errors[code] : t.errors.other;
}

/* Settings */

interface SettingsValue {
  settings: Settings;
  update(patch: SettingsPatch): void;
  /** What the last save failed with, for a toast to say. */
  failure: unknown;
}

const SettingsContext = createContext<SettingsValue | null>(null);

export function SettingsProvider({ initial, children }: { initial: Settings; children: ReactNode }) {
  const backend = useBackend();
  const [settings, setSettings] = useState(initial);
  const [failure, setFailure] = useState<unknown>(null);
  const latest = useRef(0);
  const update = useCallback(
    (patch: SettingsPatch) => {
      const request = ++latest.current;
      setSettings((current) => ({ ...current, ...patch }));
      backend.setSettings(patch).then(
        (saved) => {
          // A later change is already on the screen; its own answer will follow.
          if (request === latest.current) {
            setSettings(saved);
          }
        },
        (error: unknown) => setFailure(error),
      );
    },
    [backend],
  );
  const value = useMemo(() => ({ settings, update, failure }), [settings, update, failure]);
  return <SettingsContext.Provider value={value}>{children}</SettingsContext.Provider>;
}

export function useSettings(): SettingsValue {
  return required(useContext(SettingsContext), "useSettings");
}

/* The library: albums, library folders and every folder in them, and a counter that moves when items change */

interface LibraryValue {
  albums: AlbumList;
  albumsLoaded: boolean;
  folders: LibraryFolderInfo[];
  /** Every folder of the library folders, each library folder before those below it: the page Folders' tree. */
  tree: FolderNode[];
  /** Moves on whenever items were added, changed or removed: timelines fetch again. */
  itemsVersion: number;
  reloadAlbums(): void;
  reloadFolders(): void;
  itemsChanged(): void;
}

const LibraryContext = createContext<LibraryValue | null>(null);

/** Runs `run` at most once per `wait` ms, the last call kept for the end of the wait. */
export function useThrottled(run: () => void, wait: number): () => void {
  const runRef = useRef(run);
  useLayoutEffect(() => {
    runRef.current = run;
  });
  const last = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(
    () => () => {
      if (timer.current !== null) {
        clearTimeout(timer.current);
      }
    },
    [],
  );
  return useCallback(() => {
    const now = Date.now();
    const elapsed = now - last.current;
    if (elapsed >= wait && timer.current === null) {
      last.current = now;
      runRef.current();
      return;
    }
    if (timer.current === null) {
      timer.current = setTimeout(
        () => {
          timer.current = null;
          last.current = Date.now();
          runRef.current();
        },
        Math.max(0, wait - elapsed),
      );
    }
  }, [wait]);
}

const NO_ALBUMS: AlbumList = { own: [], folders: [] };

export function LibraryProvider({ children }: { children: ReactNode }) {
  const backend = useBackend();
  const [albums, setAlbums] = useState<AlbumList>(NO_ALBUMS);
  const [albumsLoaded, setAlbumsLoaded] = useState(false);
  const [folders, setFolders] = useState<LibraryFolderInfo[]>([]);
  const [tree, setTree] = useState<FolderNode[]>([]);
  const [itemsVersion, setItemsVersion] = useState(0);
  const albumsRequest = useRef(0);
  const foldersRequest = useRef(0);

  const loadAlbums = useCallback(() => {
    const request = ++albumsRequest.current;
    backend.albums().then(
      (list) => {
        if (request === albumsRequest.current) {
          setAlbums(list);
          setAlbumsLoaded(true);
        }
      },
      () => undefined,
    );
  }, [backend]);
  const loadFolders = useCallback(() => {
    const request = ++foldersRequest.current;
    Promise.all([backend.libraryFolders(), backend.folders()]).then(
      ([list, nodes]) => {
        if (request === foldersRequest.current) {
          setFolders(list);
          setTree(nodes);
        }
      },
      () => undefined,
    );
  }, [backend]);
  const reloadAlbums = useThrottled(loadAlbums, 700);
  const reloadFolders = useThrottled(loadFolders, 700);
  const itemsChanged = useThrottled(
    useCallback(() => setItemsVersion((version) => version + 1), []),
    1200,
  );

  useEffect(() => {
    loadAlbums();
    loadFolders();
    return backend.onLibraryChanged((change) => {
      if (change.items) {
        itemsChanged();
        // Each library folder's count of items changes with them.
        reloadFolders();
      }
      if (change.albums) {
        reloadAlbums();
      }
      if (change.folders) {
        reloadFolders();
      }
    });
  }, [backend, loadAlbums, loadFolders, itemsChanged, reloadAlbums, reloadFolders]);

  const value = useMemo(
    () => ({ albums, albumsLoaded, folders, tree, itemsVersion, reloadAlbums, reloadFolders, itemsChanged }),
    [albums, albumsLoaded, folders, tree, itemsVersion, reloadAlbums, reloadFolders, itemsChanged],
  );
  return <LibraryContext.Provider value={value}>{children}</LibraryContext.Provider>;
}

export function useLibrary(): LibraryValue {
  return required(useContext(LibraryContext), "useLibrary");
}

/* Indexing */

const IDLE: IndexStatus = {
  state: "idle",
  itemsTotal: 0,
  itemsRead: 0,
  filesTotal: 0,
  thumbnailsTotal: 0,
  thumbnailsDone: 0,
  currentFolder: null,
  pausedReason: null,
};

const IndexStatusContext = createContext<{ status: IndexStatus; set(status: IndexStatus): void } | null>(null);

export function IndexStatusProvider({ children }: { children: ReactNode }) {
  const backend = useBackend();
  const [status, setStatus] = useState<IndexStatus>(IDLE);
  useEffect(() => {
    let current = true;
    backend.indexStatus().then(
      (value) => {
        if (current) {
          setStatus(value);
        }
      },
      () => undefined,
    );
    const stop = backend.onIndexStatus(setStatus);
    return () => {
      current = false;
      stop();
    };
  }, [backend]);
  const value = useMemo(() => ({ status, set: setStatus }), [status]);
  return <IndexStatusContext.Provider value={value}>{children}</IndexStatusContext.Provider>;
}

export function useIndexStatus(): { status: IndexStatus; set(status: IndexStatus): void } {
  return required(useContext(IndexStatusContext), "useIndexStatus");
}

/* Where the user is */

export type AlbumsTab = "all" | "own" | "folders";

export type Route =
  /** The timeline; with these selected and in sight. */
  | { page: "timeline"; select?: FolderSelect }
  | { page: "albums"; tab: AlbumsTab }
  | { page: "album"; album: AlbumRef }
  /** A folder of the library, the first library folder's without one; with these selected and in sight. */
  | { page: "folders"; folder?: number | null; select?: FolderSelect }
  | { page: "receive" }
  /** The groups of duplicates, to keep or move to the Recycle Bin. */
  | { page: "duplicates" }
  /** A search's results; the viewer open on an item, when one was chosen in the search window. */
  | { page: "search"; search: SearchState; open?: number | null }
  | { page: "settings" };

/** What the page Folders shows selected, and scrolled to: items and files by their ids, or files by their names. */
export interface FolderSelect {
  items?: readonly number[];
  files?: readonly number[];
  names?: readonly string[];
}

/** The tabs of Settings, in their order. */
export const SETTINGS_TABS = ["general", "library", "clicks", "phone", "appearance", "storage"] as const;
export type SettingsTab = (typeof SETTINGS_TABS)[number];

interface NavigationValue {
  route: Route;
  navigate(route: Route): void;
  /** Where each timeline was scrolled to, kept while the user is elsewhere. */
  scrollMemory: Map<string, { key: number; offset: number }>;
  /** The tab Settings shows: the one it was left on, while Shoebox runs. */
  settingsTab: SettingsTab;
  setSettingsTab(tab: SettingsTab): void;
}

const NavigationContext = createContext<NavigationValue | null>(null);

export function NavigationProvider({ initial, children }: { initial?: Route; children: ReactNode }) {
  const [route, setRoute] = useState<Route>(initial ?? { page: "timeline" });
  const [scrollMemory] = useState(() => new Map<string, { key: number; offset: number }>());
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("general");
  const value = useMemo(
    () => ({ route, navigate: setRoute, scrollMemory, settingsTab, setSettingsTab }),
    [route, scrollMemory, settingsTab],
  );
  return <NavigationContext.Provider value={value}>{children}</NavigationContext.Provider>;
}

export function useNavigation(): NavigationValue {
  return required(useContext(NavigationContext), "useNavigation");
}

export function sameAlbum(a: AlbumRef | null, b: AlbumRef | null): boolean {
  return a === b || (a !== null && b !== null && a.kind === b.kind && a.id === b.id);
}

/* The toast */

export interface Toast {
  message: string;
  tone?: "info" | "error";
  action?: { label: string; run(): void };
}

const ToastContext = createContext<{ toast: Toast | null; show(toast: Toast): void; dismiss(): void } | null>(null);

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toast, setToast] = useState<Toast | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const dismiss = useCallback(() => {
    if (timer.current !== null) {
      clearTimeout(timer.current);
      timer.current = null;
    }
    setToast(null);
  }, []);
  const show = useCallback((next: Toast) => {
    if (timer.current !== null) {
      clearTimeout(timer.current);
    }
    setToast(next);
    timer.current = setTimeout(() => {
      timer.current = null;
      setToast(null);
    }, 6500);
  }, []);
  useEffect(
    () => () => {
      if (timer.current !== null) {
        clearTimeout(timer.current);
      }
    },
    [],
  );
  const value = useMemo(() => ({ toast, show, dismiss }), [toast, show, dismiss]);
  return <ToastContext.Provider value={value}>{children}</ToastContext.Provider>;
}

export function useToast(): { toast: Toast | null; show(toast: Toast): void; dismiss(): void } {
  return required(useContext(ToastContext), "useToast");
}
