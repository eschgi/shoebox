// The backend in a browser, for `npm run dev:mock` and the UI's tests: a made-up library over the stand-in photos and
// clips in dev/public, with indexing that moves on by itself, albums and settings kept in memory. It answers every
// command of backend.ts the way the app does.
//
// In the browser, the address can set it up: ?lang=de|it (Windows' language), ?firstRun=1, ?tick=0 (indexing and the
// phone stand still), ?theme=onyx, ?accent=teal, ?show=videos|photos, and for receiving from a phone ?receive=on,
// ?network=hotspot and ?password=1 (mockReceive.ts). The files that are no photo or video, the files folder's among
// them, are mockFiles.ts.

import type { Backend, DragKeys, ExplorerDrag, ThumbnailSize } from "./backend";
import { generateLibrary, type MockFolder, type MockItem, type MockLanguage, type MockLibrary } from "./mockLibrary";
import { createMockFiles, fileKindOf, namesFor, type MockFile } from "./mockFiles";
import { createMockReceiving } from "./mockReceive";
import { mockDuplicates, pairKey } from "./mockDuplicates";
import { drawTurned, turnedUrl } from "./mockTurned";
import { EXPLORER_CLICKS, NO_KEYS } from "../clicks/clicks";
import { validName } from "../folders/tree";
import { changed as changedLocal, plausible } from "../taken/dates";
import type {
  AlbumLink,
  AlbumList,
  AlbumSummary,
  CacheInfo,
  CommandError,
  CopyReport,
  ErrorCode,
  FileEntry,
  FileKind,
  FolderCount,
  FolderNode,
  IndexStatus,
  ItemDetails,
  KindCounts,
  LibraryChange,
  LibraryFolderInfo,
  MissingCodec,
  MoveReport,
  ReceiveStatus,
  RotateReport,
  SavedFrame,
  SearchFilter,
  SearchOverview,
  SearchResults,
  Selection,
  Settings,
  SettingsPatch,
  StartupState,
  SuggestedFolder,
  SystemInfo,
  TakenChangeInfo,
  TakenReport,
  KeptReason,
  Timeline,
  TimelineEntry,
  TimelineFile,
  TimelineGroup,
  TimelineQuery,
  TransferProgress,
  VideoInfo,
  VideoPreparation,
} from "./types";

export interface MockOptions {
  /** Windows' display language. */
  language?: MockLanguage;
  /** Starts with no library, at the first start. */
  firstRun?: boolean;
  /** Indexing moves on by itself. */
  tick?: boolean;
  /** How long each answer takes. */
  delayMs?: number;
  settings?: SettingsPatch;
  /** Receiving from a phone: on from the start, over the phone's hotspot rather than Wi-Fi, with a password. */
  receive?: { on?: boolean; network?: "wifi" | "hotspot"; password?: boolean };
  /** Whether Shoebox can start with Windows (an installed one can), and whether it does. */
  startup?: Partial<StartupState>;
  /** How long each tenth of converting a video takes. */
  videoStepMs?: number;
}

export interface MockBackend extends Backend {
  /** Stops the indexing's clock. */
  dispose(): void;
  /** The last theme the native title bar was given. */
  readonly windowTheme: "light" | "dark" | null;
  /** Whether the window was last told to fill the screen. */
  readonly fullscreen: boolean;
  /** Closes the window as its close button does while Shoebox stays in the notification area. */
  requestClose(): void;
  /** Whether the UI hid the window, and whether it quit Shoebox. */
  readonly windowHidden: boolean;
  readonly quitCalled: boolean;
  /** The pages opened for what Windows lacks to decode a video. */
  readonly codecPages: readonly MissingCodec[];
  /** The files opened in their programs and shown in Explorer: their names, folders' paths, or received ids. */
  readonly filesOpened: readonly string[];
  readonly filesRevealed: readonly string[];
  /** What was dragged out of the window into Explorer, and whether Explorer was to move it. */
  readonly draggedOut: readonly { selection: Selection; moving: boolean }[];
  /** Files dropped from Explorer onto the window at a point, as the window tells it, with these keys held. */
  explorerDrop(
    dropped: readonly { name: string; sizeBytes: number }[],
    at: { x: number; y: number },
    keys?: Partial<DragKeys>,
  ): void;
}

/** The kinds of the menu Show that take files, and the kinds of file each takes. */
const FILE_SHOWS: Record<"documents" | "audio" | "archives" | "other", readonly FileKind[]> = {
  documents: ["pdf", "document", "spreadsheet", "presentation"],
  audio: ["audio"],
  archives: ["archive"],
  other: ["program", "other"],
};

/** Whether what is shown takes a file of this kind, as `ShowFilter::shows_file` tells. */
function showsFile(show: TimelineQuery["show"], kind: FileKind): boolean {
  if (show === "everything") {
    return true;
  }
  return show in FILE_SHOWS && FILE_SHOWS[show as keyof typeof FILE_SHOWS].includes(kind);
}

/** The wall clock of an instant on this PC, `2026-11-28T16:42:07`, which sorts with the items' date taken. */
function localWallClock(iso: string): string {
  const date = new Date(iso);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

/** Text with its case and accents folded, as the core's search compares it. */
function fold(text: string): string {
  return text.toLowerCase().replaceAll("ß", "ss").normalize("NFD").replace(/\p{M}/gu, "");
}

function words(text: string): string[] {
  return text.split(/\s+/).map(fold).filter((word) => word !== "");
}

function extensionOf(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
}

/** The camera as the search names it: its model, else its make. */
function cameraOf(item: MockItem): string | null {
  return item.camera?.model ?? item.camera?.make ?? null;
}

/** Whether a filter looks for anything. */
function isEmptyFilter(filter: SearchFilter): boolean {
  return words(filter.text).length === 0 && !filter.fromDay && !filter.toDay && !filter.camera && !filter.extension;
}

export function mockOptionsFromSearch(search: string): MockOptions {
  const parameters = new URLSearchParams(search);
  const language = parameters.get("lang");
  const settings: SettingsPatch = {};
  const theme = parameters.get("theme");
  const accent = parameters.get("accent");
  if (theme) {
    settings.theme = theme;
    if (theme !== "light" && theme !== "system") {
      settings.nightTheme = theme;
    }
  }
  if (accent) {
    settings.accent = accent;
  }
  const show = parameters.get("show");
  if (show === "videos" || show === "photos") {
    settings.show = show;
  }
  return {
    language: language === "de" || language === "it" ? language : "en",
    firstRun: parameters.get("firstRun") === "1",
    tick: parameters.get("tick") !== "0",
    delayMs: 40,
    settings,
    receive: {
      on: parameters.get("receive") === "on",
      network: parameters.get("network") === "hotspot" ? "hotspot" : "wifi",
      password: parameters.get("password") === "1",
    },
  };
}

const WINDOWS_LANGUAGES: Record<MockLanguage, { ui: string[]; region: string }> = {
  en: { ui: ["en-GB"], region: "en-GB" },
  de: { ui: ["de-DE", "en-US"], region: "de-DE" },
  it: { ui: ["it-IT", "en-US"], region: "it-IT" },
};

const KNOWN_FOLDER_NAMES: Record<MockLanguage, { pictures: string; videos: string }> = {
  en: { pictures: "Pictures", videos: "Videos" },
  de: { pictures: "Bilder", videos: "Videos" },
  it: { pictures: "Immagini", videos: "Video" },
};

const DATA_DIR = "C:\\Users\\Anna\\AppData\\Local\\Shoebox";
const ONE_DRIVE_PICTURES = "C:\\Users\\Anna\\OneDrive\\Pictures";
const TICK_MS = 500;
const READ_PER_TICK = 6;
const THUMBNAILS_PER_TICK = 48;

function fail(code: ErrorCode, message: string): never {
  const error: CommandError = { code, message };
  throw error;
}

function hash(text: string): number {
  let value = 2166136261;
  for (let index = 0; index < text.length; index += 1) {
    value = Math.imul(value ^ text.charCodeAt(index), 16777619);
  }
  return value >>> 0;
}

const pad = (value: number) => String(value).padStart(2, "0");

function localDayAndMinute(iso: string): { day: string; minute: number } {
  const date = new Date(iso);
  return {
    day: `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`,
    minute: date.getHours() * 60 + date.getMinutes(),
  };
}

function dayRange(list: readonly MockItem[]): { firstDay: string | null; lastDay: string | null } {
  let firstDay: string | null = null;
  let lastDay: string | null = null;
  for (const item of list) {
    const day = item.takenLocal.slice(0, 10);
    if (firstDay === null || day < firstDay) {
      firstDay = day;
    }
    if (lastDay === null || day > lastDay) {
      lastDay = day;
    }
  }
  return { firstDay, lastDay };
}

function newest(list: readonly MockItem[]): MockItem | null {
  let best: MockItem | null = null;
  for (const item of list) {
    if (!best || item.takenLocal > best.takenLocal) {
      best = item;
    }
  }
  return best;
}

/**
 * A video as its camera would have made it. The stand-in clips are WebM, so a video the window plays as it is asks the
 * WebView about WebM; an old capture (not viewable) is Motion JPEG, which Windows converts; and every fifth video of a
 * phone is HEVC on a PC without Microsoft's extension.
 */
function videoInfoOf(item: MockItem): VideoInfo {
  const phone = item.format === "MOV" && item.fileName.startsWith("IMG_");
  const base = {
    durationMs: item.durationMs,
    width: item.width,
    height: item.height,
    bitRate: item.durationMs ? Math.round((item.sizeBytes * 8000) / item.durationMs) : null,
    audioChannels: 2,
    audioSampleRate: 48_000,
  };
  if (!item.viewable) {
    return {
      ...base,
      frameRate: 30,
      videoCodec: "Motion JPEG",
      hdr: false,
      audioCodec: "PCM",
      audioChannels: 1,
      audioSampleRate: 22_050,
      mimeType: null,
      convertible: true,
      audioConvertible: true,
      missing: null,
    };
  }
  if (phone && item.id % 5 === 0) {
    return {
      ...base,
      frameRate: 59.94,
      videoCodec: "HEVC",
      hdr: true,
      audioCodec: "AAC",
      mimeType: 'video/mp4; codecs="hvc1.2.4.L153.B0, mp4a.40.2"',
      convertible: false,
      audioConvertible: true,
      missing: "hevc",
    };
  }
  return {
    ...base,
    frameRate: phone ? 29.97 : 25,
    videoCodec: phone ? "HEVC" : "H.264",
    hdr: phone,
    audioCodec: "AAC",
    mimeType: 'video/webm; codecs="vp9"',
    convertible: true,
    audioConvertible: true,
    missing: null,
  };
}

/** The core never writes into a RAW file. */
const RAW_FORMATS = ["ARW", "NEF", "DNG", "CR2", "CR3", "RAF", "ORF", "RW2"];

function entry(item: MockItem, minute: number): TimelineEntry {
  return [item.id, Math.round(item.aspect * 1000), item.kind === "video" ? 1 : 0, item.durationMs, minute, item.stamp];
}

function takenMinute(item: MockItem): number {
  return Number(item.takenLocal.slice(11, 13)) * 60 + Number(item.takenLocal.slice(14, 16));
}

interface OwnAlbum {
  id: number;
  name: string;
  itemIds: number[];
  changedAt: string;
}

interface LibraryFolderState {
  id: number;
  path: string;
  rescanUntil: number;
}

/** Whether a path is a folder or below it, whatever the case, as Windows tells. */
/** The drive of a path, as `d:`; empty for a share. */
function drive(path: string): string {
  return path.slice(0, path.indexOf("\\")).toLowerCase();
}

/** Whether a browser's drag carries files from the desktop. */
/** The keys a browser's drag tells, as the window reads them from Windows. */
function keysOf(event: DragEvent): DragKeys {
  return { ctrl: event.ctrlKey || event.metaKey, shift: event.shiftKey, alt: event.altKey };
}

function carriesFiles(event: DragEvent): boolean {
  return event.dataTransfer?.types.includes("Files") ?? false;
}

function isWithin(path: string, folder: string): boolean {
  return path.toLowerCase() === folder.toLowerCase() || path.toLowerCase().startsWith(`${folder.toLowerCase()}\\`);
}

export function createMockBackend(options: MockOptions = {}): MockBackend {
  const language = options.language ?? "en";
  const delayMs = options.delayMs ?? 0;
  const firstRun = options.firstRun ?? false;
  const library: MockLibrary = generateLibrary(language);
  const files = createMockFiles(language);
  // The files folder is a library folder like any other: the timeline shows its files, Folders the folder.
  library.libraryFolders.push({ id: 4, path: files.folder });
  const items = new Map<number, MockItem>(library.items.map((item) => [item.id, item]));
  const folders = new Map(library.folders.map((folder) => [folder.id, folder]));
  const paths = new Map<string, MockItem>();
  for (const item of library.items) {
    paths.set(`${folders.get(item.folderId)!.path}\\${item.fileName}`, item);
  }
  const libraryPathOf = new Map(library.libraryFolders.map((folder) => [folder.id, folder.path]));
  const folderAt = (path: string) => library.folders.find((folder) => folder.path.toLowerCase() === path.toLowerCase());
  /** The folder at a path of a library folder, made with those it is in when they are missing; null outside them. */
  const ensureFolder = (path: string): MockFolder | null => {
    const known = folderAt(path);
    if (known) {
      return known;
    }
    const root = library.libraryFolders
      .filter((folder) => isWithin(path, folder.path))
      .sort((a, b) => b.path.length - a.path.length)[0];
    if (!root) {
      return null;
    }
    const isRoot = path.toLowerCase() === root.path.toLowerCase();
    const parentPath = isRoot ? "" : path.slice(0, path.lastIndexOf("\\"));
    if (!isRoot) {
      ensureFolder(parentPath);
    }
    const folder: MockFolder = {
      id: Math.max(0, ...library.folders.map((each) => each.id)) + 1,
      libraryFolderId: root.id,
      path,
      parentPath,
      name: path.slice(path.lastIndexOf("\\") + 1),
    };
    library.folders.push(folder);
    folders.set(folder.id, folder);
    return folder;
  };
  // Every folder of the library folders, those in between too, as the scan finds them.
  for (const root of library.libraryFolders) {
    ensureFolder(root.path);
  }
  // A copy: the folders made on the way join the list.
  const scanned = library.folders.slice();
  for (const folder of scanned) {
    ensureFolder(folder.parentPath);
  }
  for (const file of files.all()) {
    ensureFolder(file.folderPath);
  }
  /** The folder the mock's picker chooses for *Move to…*: Pictures\Sorted, a folder of the library, made at the first move. */
  const sortedFolder = (): MockFolder => {
    const pictures = library.libraryFolders.find((folder) => folder.path.endsWith("\\Pictures"))!;
    return ensureFolder(`${pictures.path}\\Sorted`)!;
  };

  let settings: Settings = {
    theme: "graphite",
    nightTheme: "graphite",
    accent: "blue",
    language: "system",
    folderAlbums: true,
    watchFolders: true,
    pauseOnBattery: true,
    thumbnailSize: 3,
    sort: "taken",
    order: "desc",
    show: "all",
    groupBy: "day",
    firstRunDone: !firstRun,
    slideshowSeconds: 5,
    slideshowShuffle: false,
    receiveFolder: "",
    receiveFilesFolder: "",
    receiveAtStart: false,
    stayInTray: true,
    closeHintShown: false,
    videoVolume: 100,
    videoMuted: false,
    recentSearches: [],
    clicks: EXPLORER_CLICKS,
    similarDuplicates: "normal",
    ...options.settings,
  };

  let libraryFolders: LibraryFolderState[] = firstRun
    ? []
    : library.libraryFolders.map((folder) => ({ id: folder.id, path: folder.path, rescanUntil: 0 }));
  let nextLibraryFolderId = 10;

  const read = new Set<number>();
  /** Item ids in the order indexing reads them: the newest folders first. */
  let queue: number[] = [];
  const recycled = new Set<number>();
  let paused = false;
  let thumbnailsDone = 0;

  const ownAlbums = new Map<number, OwnAlbum>(
    library.ownAlbums.map((album) => [album.id, { ...album, itemIds: [...album.itemIds] }]),
  );
  let nextAlbumId = ownAlbums.size + 1;
  const hiddenFolders = new Set<number>();

  const statusListeners = new Set<(status: IndexStatus) => void>();
  const changeListeners = new Set<(change: LibraryChange) => void>();
  const receiveListeners = new Set<(status: ReceiveStatus) => void>();
  const closeListeners = new Set<() => void>();
  const videoListeners = new Set<(preparation: VideoPreparation) => void>();
  const emitVideo = (preparation: VideoPreparation) => {
    for (const listener of videoListeners) {
      listener({ ...preparation });
    }
  };
  /** The videos converted, and the one on its way, one at a time as in the app. */
  const converted = new Set<number>();
  let converting: { itemId: number; timer: ReturnType<typeof setInterval> } | null = null;
  const stopConverting = () => {
    if (converting) {
      clearInterval(converting.timer);
      converting = null;
    }
  };
  const savedFrames = new Set<string>();
  const codecPages: MissingCodec[] = [];
  let windowHidden = false;
  let quitCalled = false;
  let startup: StartupState = { available: true, enabled: false, ...options.startup };
  const receiving = createMockReceiving(
    {
      on: options.receive?.on ?? false,
      network: options.receive?.network ?? "wifi",
      password: options.receive?.password ?? false,
      language,
    },
    [...library.items].sort((a, b) => b.takenLocal.localeCompare(a.takenLocal)).slice(0, 160),
    files,
    (id) => {
      const item = items.get(id);
      return item !== undefined && isShown(item);
    },
  );
  const filesOpened: string[] = [];
  const filesRevealed: string[] = [];
  const draggedOut: { selection: Selection; moving: boolean }[] = [];
  const emitReceive = (current: ReceiveStatus = receiving.status()) => {
    for (const listener of receiveListeners) {
      listener(structuredClone(current));
    }
  };
  let windowTheme: "light" | "dark" | null = null;
  // A browser's tab stays as it is: the mock only remembers, and the page looks as it would in full screen.
  let fullscreen = false;

  const libraryFolderOfItem = (item: MockItem) => folders.get(item.folderId)!.libraryFolderId;
  let present = new Set<string>();
  const refreshPresent = () => {
    present = new Set(libraryFolders.map((folder) => folder.path));
  };
  refreshPresent();
  const isPresent = (item: MockItem) => present.has(libraryPathOf.get(libraryFolderOfItem(item)) ?? "");
  const isShown = (item: MockItem) => read.has(item.id) && !recycled.has(item.id) && isPresent(item);
  const shownItems = () => library.items.filter(isShown);
  /** The files that are no photo or video in the library folders that are there. */
  const shownFiles = (): MockFile[] =>
    files.all().filter((file) => {
      const folder = folderAt(file.folderPath);
      return folder !== undefined && present.has(libraryPathOf.get(folder.libraryFolderId) ?? "");
    });
  const folderIdOf = (file: MockFile) => folderAt(file.folderPath)?.id ?? 0;
  /** A file as the timeline gives it, at the wall clock of the date it is sorted by. */
  const fileTuple = ({ file, at }: { file: MockFile; at: string }): TimelineFile => [
    file.id,
    file.kind,
    file.name,
    file.sizeBytes,
    Number(at.slice(11, 13)) * 60 + Number(at.slice(14, 16)),
    file.stamp,
    folderIdOf(file),
  ];

  function enqueue(libraryFolderPath: string) {
    const ids = library.items
      .filter((item) => libraryPathOf.get(libraryFolderOfItem(item)) === libraryFolderPath && !read.has(item.id))
      .map((item) => item.id);
    queue = [...queue, ...ids];
  }

  if (!firstRun) {
    // Everything is read but the older part of D:\Photos, which indexing is at.
    const photos = library.items.filter((item) => libraryFolderOfItem(item) === 1);
    const readCount = Math.round(photos.length * 0.68);
    for (const item of library.items) {
      if (libraryFolderOfItem(item) !== 1) {
        read.add(item.id);
      }
    }
    photos.forEach((item, index) => {
      if (index < readCount) {
        read.add(item.id);
      } else {
        queue.push(item.id);
      }
    });
    thumbnailsDone = Math.max(0, read.size - 140);
  }

  const answer = <T>(make: () => T): Promise<T> =>
    new Promise<T>((resolve, reject) => {
      const run = () => {
        try {
          resolve(make());
        } catch (error) {
          reject(error);
        }
      };
      if (delayMs > 0) {
        setTimeout(run, delayMs);
      } else {
        queueMicrotask(run);
      }
    });

  function status(): IndexStatus {
    const total = library.items.filter((item) => isPresent(item) && !recycled.has(item.id)).length;
    const readCount = shownItems().length;
    const thumbnails = Math.min(thumbnailsDone, readCount);
    const pending = queue.filter((id) => !recycled.has(id) && isPresent(items.get(id)!));
    const rescanning = libraryFolders.some((folder) => folder.rescanUntil > Date.now());
    let state: IndexStatus["state"] = "idle";
    if (paused && (pending.length > 0 || thumbnails < total)) {
      state = "paused";
    } else if (rescanning) {
      state = "scanning";
    } else if (pending.length > 0) {
      state = "reading";
    } else if (thumbnails < total) {
      state = "thumbnails";
    }
    const next = pending[0] === undefined ? null : items.get(pending[0]!)!;
    return {
      state,
      itemsTotal: total,
      itemsRead: readCount,
      filesTotal: shownFiles().length,
      thumbnailsTotal: total,
      thumbnailsDone: thumbnails,
      currentFolder:
        state === "reading" || state === "paused"
          ? next
            ? folders.get(next.folderId)!.path
            : null
          : state === "scanning"
            ? (libraryFolders.find((folder) => folder.rescanUntil > Date.now())?.path ?? null)
            : null,
      pausedReason: state === "paused" ? "user" : null,
    };
  }

  const emitStatus = () => {
    const snapshot = status();
    for (const listener of statusListeners) {
      listener({ ...snapshot });
    }
  };
  const emitChange = (change: LibraryChange) => {
    for (const listener of changeListeners) {
      listener({ ...change });
    }
  };

  let tickCount = 0;
  const timer =
    options.tick === false
      ? null
      : setInterval(() => {
          tickCount += 1;
          if (receiving.tick()) {
            emitReceive();
          }
          if (paused) {
            return;
          }
          const before = queue.length;
          let readNow = 0;
          while (queue.length > 0 && readNow < READ_PER_TICK) {
            const id = queue.shift()!;
            if (!recycled.has(id)) {
              read.add(id);
              readNow += 1;
            }
          }
          if (readNow > 0 || before > 0) {
            thumbnailsDone = Math.max(thumbnailsDone, read.size - 140);
            if (tickCount % 4 === 0 || queue.length === 0) {
              emitChange({ items: true, albums: true, folders: true, duplicates: true });
            }
            emitStatus();
            return;
          }
          const total = status().thumbnailsTotal;
          if (thumbnailsDone < total) {
            thumbnailsDone = Math.min(total, thumbnailsDone + THUMBNAILS_PER_TICK);
            emitStatus();
            return;
          }
          if (libraryFolders.some((folder) => folder.rescanUntil > 0 && folder.rescanUntil <= Date.now())) {
            for (const folder of libraryFolders) {
              folder.rescanUntil = 0;
            }
            emitChange({ items: false, albums: false, folders: true, duplicates: false });
            emitStatus();
          }
        }, TICK_MS);

  function folderInfo(folder: LibraryFolderState): LibraryFolderInfo {
    const inFolder = library.items.filter(
      (item) => libraryPathOf.get(libraryFolderOfItem(item)) === folder.path && !recycled.has(item.id),
    );
    const shown = inFolder.filter((item) => read.has(item.id));
    const subfolders = new Set<string>([folder.path]);
    for (const item of shown) {
      let path = folders.get(item.folderId)!.path;
      while (path.length > folder.path.length) {
        subfolders.add(path);
        path = path.slice(0, path.lastIndexOf("\\"));
      }
    }
    const indexing = shown.length < inFolder.length || folder.rescanUntil > Date.now();
    return {
      id: folder.id,
      path: folder.path,
      itemCount: shown.length,
      fileCount: shownFiles().filter((file) => isWithin(file.folderPath, folder.path)).length,
      folderCount: subfolders.size,
      state: indexing ? "indexing" : "upToDate",
      progress: indexing && inFolder.length > 0 ? shown.length / inFolder.length : null,
    };
  }

  function ownSummary(album: OwnAlbum): AlbumSummary {
    const members = album.itemIds.map((id) => items.get(id)!).filter((item) => item && isShown(item));
    const cover = newest(members);
    return {
      kind: "own",
      id: album.id,
      name: album.name,
      itemCount: members.length,
      ...dayRange(members),
      coverItemId: cover?.id ?? null,
      coverStamp: cover?.stamp ?? null,
      path: null,
      parentPath: null,
      changedAt: album.changedAt,
      hidden: false,
    };
  }

  function folderSummaries(): AlbumSummary[] {
    if (!settings.folderAlbums) {
      return [];
    }
    const byFolder = new Map<number, MockItem[]>();
    for (const item of shownItems()) {
      const list = byFolder.get(item.folderId) ?? [];
      list.push(item);
      byFolder.set(item.folderId, list);
    }
    const summaries: AlbumSummary[] = [];
    for (const folder of library.folders) {
      const members = byFolder.get(folder.id);
      if (!members) {
        continue;
      }
      const cover = newest(members);
      summaries.push({
        kind: "folder",
        id: folder.id,
        name: folder.name,
        itemCount: members.length,
        ...dayRange(members),
        coverItemId: cover?.id ?? null,
        coverStamp: cover?.stamp ?? null,
        path: folder.path,
        parentPath: folder.parentPath,
        changedAt: null,
        hidden: hiddenFolders.has(folder.id),
      });
    }
    return summaries;
  }

  function ownAlbum(albumId: number): OwnAlbum {
    return ownAlbums.get(albumId) ?? fail("notFound", `no album ${albumId}`);
  }

  function touch(album: OwnAlbum) {
    album.changedAt = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
  }

  const collator = new Intl.Collator("en", { numeric: true, sensitivity: "base" });

  /** Whether an item is one a search finds, as the core's timeline query tells. */
  function matches(filter: SearchFilter): (item: MockItem) => boolean {
    const wanted = words(filter.text);
    const albumNames = new Map<number, string>();
    if (wanted.length > 0) {
      for (const album of ownAlbums.values()) {
        for (const id of album.itemIds) {
          albumNames.set(id, `${albumNames.get(id) ?? ""}\n${fold(album.name)}`);
        }
      }
    }
    return (item) => {
      const day = item.takenLocal.slice(0, 10);
      if ((filter.fromDay && day < filter.fromDay) || (filter.toDay && day > filter.toDay)) {
        return false;
      }
      if (filter.camera && cameraOf(item) !== filter.camera) {
        return false;
      }
      if (filter.extension && extensionOf(item.fileName) !== filter.extension.toLowerCase()) {
        return false;
      }
      if (wanted.length === 0) {
        return true;
      }
      const folder = folders.get(item.folderId)!;
      const libraryPath = libraryPathOf.get(folder.libraryFolderId) ?? "";
      const below = folder.path.slice(libraryPath.length).replaceAll("\\", "/");
      const found = fold(
        `${below}/${item.fileName}\n${item.camera?.make ?? ""}\n${item.camera?.model ?? ""}${albumNames.get(item.id) ?? ""}`,
      );
      return wanted.every((word) => found.includes(word));
    };
  }

  function fileEntryOf(file: MockFile): FileEntry {
    return {
      id: file.id,
      name: file.name,
      sizeBytes: file.sizeBytes,
      kind: file.kind,
      folderId: folderIdOf(file),
      folder: file.folderPath,
      addedAt: file.addedAt,
      modifiedAt: file.modifiedAt,
      stamp: file.stamp,
    };
  }

  function searchFiles(filter: SearchFilter): FileEntry[] {
    if (filter.camera) {
      return [];
    }
    const wanted = words(filter.text);
    return shownFiles()
      .filter((file) => {
        const folder = folderAt(file.folderPath)!;
        const below = file.folderPath.slice((libraryPathOf.get(folder.libraryFolderId) ?? "").length).replaceAll("\\", "/");
        const found = fold(`${below}/${file.name}`);
        return wanted.every((word) => found.includes(word));
      })
      .filter((file) => !filter.extension || extensionOf(file.name) === filter.extension.toLowerCase())
      .filter((file) => {
        const day = localWallClock(file.modifiedAt).slice(0, 10);
        return (!filter.fromDay || day >= filter.fromDay) && (!filter.toDay || day <= filter.toDay);
      })
      .sort((a, b) => b.modifiedAt.localeCompare(a.modifiedAt) || b.id - a.id)
      .map(fileEntryOf);
  }

  function search(filter: SearchFilter, show: TimelineQuery["show"], limit: number, fileLimit: number): SearchResults {
    if (isEmptyFilter(filter)) {
      return { albums: [], photos: 0, videos: 0, items: [], fileCount: 0, files: [] };
    }
    const found = timeline({ sort: "taken", order: "desc", show: "all", album: null, search: filter });
    let photos = 0;
    let videos = 0;
    let listed = 0;
    const groups: TimelineGroup[] = [];
    for (const group of found.groups) {
      const kept = group.items.filter((each) => {
        if (each[2] === 1) {
          videos += 1;
        } else {
          photos += 1;
        }
        const shown = show === "photos" ? each[2] === 0 : show === "videos" ? each[2] === 1 : true;
        if (shown && listed < limit) {
          listed += 1;
          return true;
        }
        return false;
      });
      if (kept.length > 0) {
        groups.push({ day: group.day, items: kept });
      }
    }
    const wanted = words(filter.text);
    const onlyText = !filter.fromDay && !filter.toDay && !filter.camera && !filter.extension;
    const albums =
      wanted.length > 0 && onlyText
        ? [...[...ownAlbums.values()].map(ownSummary), ...folderSummaries().filter((album) => !album.hidden)].filter((album) =>
            wanted.every((word) => fold(album.name).includes(word)),
          )
        : [];
    const foundFiles = searchFiles(filter);
    return { albums, photos, videos, items: groups, fileCount: foundFiles.length, files: foundFiles.slice(0, fileLimit) };
  }

  function searchOverview(): SearchOverview {
    const shown = shownItems();
    const months = new Map<string, number>();
    const cameras = new Map<string, { make: string | null; count: number }>();
    const extensions = new Map<string, { items: number; files: number }>();
    for (const item of shown) {
      const month = item.takenLocal.slice(0, 7);
      months.set(month, (months.get(month) ?? 0) + 1);
      const camera = cameraOf(item);
      if (camera) {
        const known = cameras.get(camera) ?? { make: item.camera?.make ?? null, count: 0 };
        known.count += 1;
        cameras.set(camera, known);
      }
      const extension = extensionOf(item.fileName);
      const counted = extensions.get(extension) ?? { items: 0, files: 0 };
      counted.items += 1;
      extensions.set(extension, counted);
    }
    const listed = shownFiles();
    for (const file of listed) {
      const extension = extensionOf(file.name);
      const counted = extensions.get(extension) ?? { items: 0, files: 0 };
      counted.files += 1;
      extensions.set(extension, counted);
    }
    return {
      photos: shown.filter((item) => item.kind === "photo").length,
      videos: shown.filter((item) => item.kind === "video").length,
      albums: ownAlbums.size + folderSummaries().filter((album) => !album.hidden).length,
      files: listed.length,
      months: [...months.entries()].sort((a, b) => b[0].localeCompare(a[0])).map(([month, count]) => ({ month, count })),
      cameras: [...cameras.entries()]
        .sort((a, b) => b[1].count - a[1].count || a[0].localeCompare(b[0]))
        .map(([camera, { make, count }]) => ({ camera, make, count })),
      extensions: [...extensions.entries()]
        .filter(([extension]) => extension !== "")
        .sort((a, b) => b[1].items + b[1].files - (a[1].items + a[1].files) || a[0].localeCompare(b[0]))
        .map(([extension, counts]) => ({ extension, ...counts })),
    };
  }

  /** A file that is no photo or video, by its id; one not there fails. */
  function fileWithId(id: number): MockFile {
    const file = files.byId(id);
    if (!file || !shownFiles().includes(file)) {
      fail("notFound", `no file ${id}`);
    }
    return file;
  }

  function folderWithId(id: number): MockFolder {
    return folders.get(id) ?? fail("notFound", `no folder ${id}`);
  }

  /** How many of each kind the library holds, or a folder itself, for the menu Show. */
  function kindCounts(folderId: number | null): KindCounts {
    const counts: KindCounts = { photos: 0, videos: 0, documents: 0, audio: 0, archives: 0, other: 0 };
    for (const item of shownItems()) {
      if (folderId === null || item.folderId === folderId) {
        counts[item.kind === "video" ? "videos" : "photos"] += 1;
      }
    }
    for (const file of shownFiles()) {
      if (folderId !== null && folderIdOf(file) !== folderId) {
        continue;
      }
      for (const [show, kinds] of Object.entries(FILE_SHOWS) as [keyof typeof FILE_SHOWS, readonly FileKind[]][]) {
        if (kinds.includes(file.kind)) {
          counts[show] += 1;
        }
      }
    }
    return counts;
  }

  /** The files a timeline shows, in its order, each with the wall clock it is placed and grouped by. */
  function timelineFiles(query: TimelineQuery): { file: MockFile; at: string }[] {
    if (query.album || query.search || !(query.show === "everything" || query.show in FILE_SHOWS)) {
      return [];
    }
    return shownFiles()
      .filter((file) => showsFile(query.show, file.kind))
      .filter((file) => query.folder === undefined || query.folder === null || folderIdOf(file) === query.folder)
      .map((file) => ({ file, at: localWallClock(query.sort === "added" ? file.addedAt : file.modifiedAt) }));
  }

  function timeline(query: TimelineQuery): Timeline {
    let list = shownItems();
    const album = query.album;
    if (album?.kind === "own") {
      const members = new Set(ownAlbum(album.id).itemIds);
      list = list.filter((item) => members.has(item.id));
    } else if (album?.kind === "folder") {
      list = list.filter((item) => item.folderId === album.id);
    }
    if (query.folder !== undefined && query.folder !== null) {
      list = list.filter((item) => item.folderId === query.folder);
    }
    if (query.show === "photos" || query.show === "videos") {
      const kind = query.show === "videos" ? "video" : "photo";
      list = list.filter((item) => item.kind === kind);
    } else if (query.show !== "all" && query.show !== "everything") {
      list = [];
    }
    if (query.search) {
      list = list.filter(matches(query.search));
    }
    const direction = query.order === "asc" ? 1 : -1;
    const key = (item: MockItem): string | number => {
      switch (query.sort) {
        case "taken":
          return item.takenLocal;
        case "modified":
          return item.modifiedAt;
        case "added":
          return item.addedAt;
        case "size":
          return item.sizeBytes;
        case "name":
          return item.fileName;
      }
    };
    list.sort((a, b) => {
      const left = key(a);
      const right = key(b);
      const compared =
        typeof left === "number" && typeof right === "number"
          ? left - right
          : query.sort === "name"
            ? collator.compare(String(left), String(right))
            : String(left) < String(right)
              ? -1
              : String(left) > String(right)
                ? 1
                : 0;
      return compared * direction || (a.id - b.id) * direction;
    });

    // The files, sorted the same way and placed among the items.
    const otherFiles = timelineFiles(query);
    const fileKey = ({ file, at }: { file: MockFile; at: string }): string | number => {
      switch (query.sort) {
        case "size":
          return file.sizeBytes;
        case "name":
          return file.name;
        default:
          return at;
      }
    };
    const itemKey = (item: MockItem): string | number => {
      const value = key(item);
      // The dates of items and files compare as the wall clock where they happened.
      return query.sort === "modified" || query.sort === "added" ? localWallClock(String(value)) : value;
    };
    const compare = (left: string | number, right: string | number) =>
      typeof left === "number" && typeof right === "number"
        ? left - right
        : query.sort === "name"
          ? collator.compare(String(left), String(right))
          : String(left) < String(right)
            ? -1
            : String(left) > String(right)
              ? 1
              : 0;
    otherFiles.sort((a, b) => compare(fileKey(a), fileKey(b)) * direction || (a.file.id - b.file.id) * direction);
    // Both in one order: an item first where they are equal.
    const merged: ({ item: MockItem } | { file: { file: MockFile; at: string } })[] = [];
    let itemIndex = 0;
    let fileIndex = 0;
    while (itemIndex < list.length || fileIndex < otherFiles.length) {
      const item = list[itemIndex];
      const file = otherFiles[fileIndex];
      if (item && (!file || compare(itemKey(item), fileKey(file)) * direction <= 0)) {
        merged.push({ item });
        itemIndex += 1;
      } else if (file) {
        merged.push({ file });
        fileIndex += 1;
      }
    }
    const counts = query.album || query.search ? undefined : kindCounts(query.folder ?? null);

    const grouped = query.sort === "taken" || query.sort === "modified" || query.sort === "added";
    if (!grouped) {
      const group: TimelineGroup = {
        day: null,
        items: list.map((item) => entry(item, takenMinute(item))),
        files: otherFiles.map(fileTuple),
        sequence: list.length > 0 && otherFiles.length > 0 ? merged.map((each) => ("item" in each ? "i" : "f")).join("") : null,
        itemFacts: list.length > 0 && otherFiles.length > 0 ? list.map((item) => [item.fileName, item.sizeBytes]) : [],
      };
      return {
        total: list.length,
        files: otherFiles.length,
        counts,
        grouped: false,
        groups: merged.length > 0 ? [group] : [],
      };
    }
    const groups: TimelineGroup[] = [];
    let current: TimelineGroup | null = null;
    for (const each of merged) {
      let day: string;
      if ("item" in each) {
        const item = each.item;
        let minute: number;
        if (query.sort === "taken") {
          day = item.takenLocal.slice(0, 10);
          minute = takenMinute(item);
        } else {
          ({ day, minute } = localDayAndMinute(query.sort === "modified" ? item.modifiedAt : item.addedAt));
        }
        if (!current || current.day !== day) {
          current = { day, items: [], files: [] };
          groups.push(current);
        }
        current.items.push(entry(item, minute));
      } else {
        day = each.file.at.slice(0, 10);
        if (!current || current.day !== day) {
          current = { day, items: [], files: [] };
          groups.push(current);
        }
        current.files!.push(fileTuple(each.file));
      }
    }
    return { total: list.length, files: otherFiles.length, counts, grouped: true, groups };
  }

  /** A video of the library; a photo or an item that is gone is refused, as by the app. */
  function videoItem(id: number): MockItem {
    const item = items.get(id);
    if (!item || recycled.has(id)) {
      fail("notFound", `no item ${id}`);
    }
    if (item.kind !== "video") {
      fail("invalid", `item ${id} is no video`);
    }
    return item;
  }

  /** The last change of each item's date taken, as the core's `taken_change` keeps it, with what Put back restores:
   *  the item's date before, or the date Shoebox kept before. */
  const takenChanges = new Map<number, TakenChangeInfo & { restore: Pick<MockItem, "takenLocal" | "takenOffsetMinutes" | "takenSource"> }>();

  /** Why the core keeps an item's date in Shoebox, by its format alone. */
  function keptReason(item: MockItem): KeptReason | null {
    const kept = takenChanges.get(item.id)?.kept;
    if (kept) {
      return kept;
    }
    if (RAW_FORMATS.includes(item.format)) {
      return "raw";
    }
    return ["GIF", "BMP", "WebM", "MKV", "AVI", "WMV", "MPEG", "MTS"].includes(item.format) ? "format" : null;
  }

  /** The quarter turns clockwise each photo was turned by, and those whose files do not take it. */
  const rotations = new Map<number, number>();
  const keptRotations = new Set<number>();
  /** What a photo's older stamps were turned by, `id/stamp`: their addresses go on showing the picture as it was. */
  const olderRotations = new Map<string, number>();

  function urlOf(item: MockItem, stamp: number | undefined, original: boolean): string {
    return original && item.clip
      ? `/videos/${item.clip}.webm`
      : turnedUrl(item.photo, olderRotations.get(`${item.id}/${stamp}`) ?? rotations.get(item.id) ?? 0);
  }

  function liveItem(id: number): MockItem {
    const item = items.get(id);
    if (!item || recycled.has(id)) {
      fail("notFound", `no item ${id}`);
    }
    return item;
  }

  function details(id: number): ItemDetails {
    const item = items.get(id);
    if (!item || recycled.has(id)) {
      fail("notFound", `no item ${id}`);
    }
    const folder = folders.get(item.folderId)!;
    const albums: AlbumLink[] = [];
    if (settings.folderAlbums) {
      albums.push({ kind: "folder", id: folder.id, name: folder.name });
    }
    for (const album of ownAlbums.values()) {
      if (album.itemIds.includes(id)) {
        albums.push({ kind: "own", id: album.id, name: album.name });
      }
    }
    return {
      id: item.id,
      kind: item.kind,
      fileName: item.fileName,
      path: `${folder.path}\\${item.fileName}`,
      folderPath: folder.path,
      folderId: folder.id,
      sizeBytes: item.sizeBytes,
      width: item.width,
      height: item.height,
      durationMs: item.kind === "video" ? item.durationMs : null,
      format: item.format,
      takenLocal: item.takenLocal,
      takenOffsetMinutes: item.takenOffsetMinutes,
      takenSource: item.takenSource,
      takenChange: (() => {
        const change = takenChanges.get(item.id);
        return change
          ? {
              beforeLocal: change.beforeLocal,
              beforeOffsetMinutes: change.beforeOffsetMinutes,
              beforeSource: change.beforeSource,
              kept: change.kept,
            }
          : null;
      })(),
      modifiedAt: item.modifiedAt,
      addedAt: item.addedAt,
      camera: item.camera ? { ...item.camera } : null,
      location: item.location ? { ...item.location } : null,
      albums,
      viewable: item.viewable && !keptRotations.has(item.id),
      rotationKept: keptRotations.has(item.id),
      stamp: item.stamp,
    };
  }

  function countFolder(path: string): FolderCount {
    const known = library.libraryFolders.find((folder) => folder.path.toLowerCase() === path.toLowerCase());
    if (known) {
      const inFolder = library.items.filter((item) => libraryFolderOfItem(item) === known.id);
      const subfolders = new Set<string>([known.path]);
      for (const item of inFolder) {
        let folderPath = folders.get(item.folderId)!.path;
        while (folderPath.length > known.path.length) {
          subfolders.add(folderPath);
          folderPath = folderPath.slice(0, folderPath.lastIndexOf("\\"));
        }
      }
      return { files: inFolder.length, folders: subfolders.size };
    }
    if (path === ONE_DRIVE_PICTURES) {
      return { files: 1204, folders: 7 };
    }
    const seed = hash(path);
    return { files: 40 + (seed % 1800), folders: 1 + (seed % 9) };
  }

  /** Every folder of the library folders that are there, each library folder before those below it. */
  function folderNodes(): FolderNode[] {
    const shownByFolder = new Map<number, number>();
    for (const item of shownItems()) {
      shownByFolder.set(item.folderId, (shownByFolder.get(item.folderId) ?? 0) + 1);
    }
    const filesByFolder = new Map<number, number>();
    for (const file of shownFiles()) {
      const id = folderIdOf(file);
      filesByFolder.set(id, (filesByFolder.get(id) ?? 0) + 1);
    }
    // What a tile shows: its own items, or with none of its own, those of the folders below, as the core tells.
    const shown = shownItems();
    const covered = (folder: MockFolder) => {
      const own = shown.filter((item) => item.folderId === folder.id);
      const members =
        own.length > 0 ? own : shown.filter((item) => isWithin(folderWithId(item.folderId).path, folder.path));
      const cover = newest(members);
      return {
        ...dayRange(members),
        coverItemId: cover?.id ?? null,
        coverStamp: cover?.stamp ?? null,
      };
    };
    return library.folders
      .filter((folder) => present.has(libraryPathOf.get(folder.libraryFolderId) ?? ""))
      .map((folder) => ({
        id: folder.id,
        libraryFolderId: folder.libraryFolderId,
        parentId: folder.parentPath === "" ? null : (folderAt(folder.parentPath)?.id ?? null),
        name: folder.name,
        path: folder.path,
        items: shownByFolder.get(folder.id) ?? 0,
        files: filesByFolder.get(folder.id) ?? 0,
        ...covered(folder),
      }))
      .sort(
        (a, b) =>
          (libraryPathOf.get(a.libraryFolderId) ?? "").localeCompare(libraryPathOf.get(b.libraryFolderId) ?? "") ||
          a.path.localeCompare(b.path),
      );
  }

  /** The folders below a folder, itself included. */
  const folderTree = (folder: MockFolder) => library.folders.filter((each) => isWithin(each.path, folder.path));

  /** Moves a folder, with everything in it, to another path: its folders, items and files follow. */
  function relocate(folder: MockFolder, path: string, libraryFolderId: number) {
    const from = folder.path;
    for (const each of folderTree(folder)) {
      const rest = each.path.slice(from.length);
      for (const item of library.items.filter((candidate) => candidate.folderId === each.id)) {
        paths.delete(`${each.path}\\${item.fileName}`);
        paths.set(`${path}${rest}\\${item.fileName}`, item);
      }
      for (const file of files.all().filter((candidate) => candidate.folderPath === each.path)) {
        file.folderPath = `${path}${rest}`;
      }
      each.path = `${path}${rest}`;
      each.libraryFolderId = libraryFolderId;
      if (each !== folder) {
        each.parentPath = `${path}${each.parentPath.slice(from.length)}`;
      }
    }
    folder.parentPath = path.slice(0, path.lastIndexOf("\\"));
    folder.name = path.slice(path.lastIndexOf("\\") + 1);
  }

  /** Whether a name is taken in a folder, by a file, an item or a folder, whatever its case. */
  function nameTaken(folderPath: string, name: string): boolean {
    const lower = `${folderPath}\\${name}`.toLowerCase();
    return (
      files.taken(folderPath, name) ||
      [...paths.keys()].some((path) => path.toLowerCase() === lower && !recycled.has(paths.get(path)!.id)) ||
      library.folders.some((folder) => folder.path.toLowerCase() === lower)
    );
  }

  /** The first of a name's numbered names that is free in a folder. */
  function freeName(folderPath: string, name: string): string {
    for (const candidate of namesFor(name)) {
      if (!nameTaken(folderPath, candidate)) {
        return candidate;
      }
    }
    return name;
  }

  /** Takes a folder and everything in it out of the library, as the Recycle Bin or a move away does. */
  function forget(folder: MockFolder) {
    const below = folderTree(folder);
    for (const each of below) {
      for (const item of library.items.filter((candidate) => candidate.folderId === each.id)) {
        recycled.add(item.id);
      }
      for (const file of files.all().filter((candidate) => candidate.folderPath === each.path)) {
        files.remove(file.id);
      }
    }
    library.folders = library.folders.filter((each) => !below.includes(each));
    for (const each of below) {
      folders.delete(each.id);
    }
  }

  /** Moves items, files and folders to the Recycle Bin, as the core's `recycle`; returns how many went. */
  function recycle(selection: Selection): number {
    let moved = 0;
    for (const id of selection.items ?? []) {
      if (items.has(id) && !recycled.has(id)) {
        recycled.add(id);
        moved += 1;
      }
    }
    for (const id of selection.files ?? []) {
      if (files.remove(id)) {
        moved += 1;
      }
    }
    for (const id of selection.folders ?? []) {
      const folder = folders.get(id);
      if (folder && folder.parentPath !== "") {
        forget(folder);
        moved += 1;
      }
    }
    changedEverything();
    return moved;
  }

  /** Pairs of duplicates kept both of. */
  const dismissedDuplicates = new Set<string>();
  const dismissDuplicates = (keys: readonly number[]) => {
    keys.forEach((a, index) => keys.slice(index + 1).forEach((b) => dismissedDuplicates.add(pairKey(a, b))));
  };
  const duplicateGroups = () =>
    mockDuplicates({
      items: shownItems(),
      files: shownFiles(),
      similar: settings.similarDuplicates,
      dismissed: dismissedDuplicates,
      folderOfItem: (item) => folders.get(item.folderId)!,
      folderIdOfFile: folderIdOf,
      albumsOf: (id) => [...ownAlbums.values()].filter((album) => album.itemIds.includes(id)).length,
    });

  const changedEverything = () =>
    setTimeout(() => {
      emitChange({ items: true, albums: true, folders: true, duplicates: true });
      emitStatus();
      // Those a phone sent leave the page From phone too.
      emitReceive();
    }, 0);

  const suggestedFolders = (): SuggestedFolder[] => {
    const names = KNOWN_FOLDER_NAMES[language];
    return [
      { kind: "pictures", path: "C:\\Users\\Anna\\Pictures", displayName: names.pictures },
      { kind: "videos", path: "C:\\Users\\Anna\\Videos", displayName: names.videos },
      { kind: "oneDrivePictures", path: ONE_DRIVE_PICTURES, displayName: `OneDrive · ${names.pictures}` },
    ];
  };

  // Copies and moves as they go: one that takes more than a moment (a copy, or a move to another drive, of many bytes)
  // takes the time its bytes would at 150 MB/s, at most 8 seconds, telling how far it is; Stop leaves all as it was.
  const transferListeners = new Set<(transfer: number, progress: TransferProgress) => void>();
  const stoppedTransfers = new Set<number>();
  const explorerListeners = new Set<(drag: ExplorerDrag) => void>();
  /** What was last dropped from Explorer (a browser's own drag of files, or `explorerDrop`). */
  let lastDrop: { name: string; sizeBytes: number }[] = [];
  /** Puts what was last dropped into a folder, as a copy or a move from outside the library does. */
  const placeDropped = <T>(
    folderId: number,
    transfer: number | undefined,
    done: (count: number, destination: string) => T,
    stopped: (destination: string) => T,
  ): Promise<T> => {
    const target = folders.get(folderId);
    const dropped = lastDrop;
    lastDrop = [];
    if (!target || dropped.length === 0) {
      return answer(() => fail("notFound", "nothing was dropped"));
    }
    const measure = {
      files: dropped.length,
      bytes: dropped.reduce((sum, each) => sum + each.sizeBytes, 0),
    };
    return transferring<T>(
      transfer,
      measure,
      true,
      () => {
        const now = new Date().toISOString();
        for (const each of dropped) {
          files.place(
            {
              kind: fileKindOf(each.name),
              sizeBytes: each.sizeBytes,
              addedAt: now,
              modifiedAt: now,
              stamp: 1,
              device: null,
            },
            freeName(target.path, each.name),
            target.path,
          );
        }
        changedEverything();
        return done(dropped.length, target.path);
      },
      () => stopped(target.path),
    );
  };
  const transferring = <T>(
    transfer: number | undefined,
    measure: { files: number; bytes: number },
    takesTime: boolean,
    apply: () => T,
    stopped: () => T,
  ): Promise<T> => {
    const seconds = takesTime ? Math.min(8, measure.bytes / 150e6) : 0;
    if (transfer === undefined || seconds < 0.4) {
      return answer(apply);
    }
    return new Promise<T>((resolve, reject) => {
      const started = Date.now();
      const step = () => {
        if (stoppedTransfers.delete(transfer)) {
          resolve(stopped());
          return;
        }
        const share = Math.min(1, (Date.now() - started) / (seconds * 1000));
        const progress: TransferProgress = {
          filesDone: Math.floor(measure.files * share),
          filesTotal: measure.files,
          bytesDone: Math.round(measure.bytes * share),
          bytesTotal: measure.bytes,
        };
        for (const listener of transferListeners) {
          listener(transfer, progress);
        }
        if (share < 1) {
          setTimeout(step, 100);
          return;
        }
        try {
          resolve(apply());
        } catch (error) {
          reject(error instanceof Error ? error : new Error(String(error)));
        }
      };
      setTimeout(step, 100);
    });
  };
  /** The files and bytes of a selection, a folder's with everything in it. */
  const measureOf = (selection: Selection) => {
    const measure = { files: 0, bytes: 0 };
    const add = (bytes: number) => {
      measure.files += 1;
      measure.bytes += bytes;
    };
    for (const id of selection.items ?? []) {
      const item = items.get(id);
      if (item && !recycled.has(id)) {
        add(item.sizeBytes);
      }
    }
    for (const id of selection.files ?? []) {
      const file = files.byId(id);
      if (file) {
        add(file.sizeBytes);
      }
    }
    for (const id of selection.folders ?? []) {
      const folder = folders.get(id);
      if (!folder) {
        continue;
      }
      for (const item of library.items) {
        const at = folders.get(item.folderId);
        if (at && !recycled.has(item.id) && isWithin(at.path, folder.path)) {
          add(item.sizeBytes);
        }
      }
      for (const file of files.all()) {
        if (isWithin(file.folderPath, folder.path)) {
          add(file.sizeBytes);
        }
      }
    }
    return measure;
  };
  /** Whether anything of a selection is on another drive than a folder: then a move copies it first. */
  const anotherDrive = (selection: Selection, destination: string) => {
    const sources = [
      ...(selection.items ?? []).map((id) => folders.get(items.get(id)?.folderId ?? -1)?.path),
      ...(selection.files ?? []).map((id) => files.byId(id)?.folderPath),
      ...(selection.folders ?? []).map((id) => folders.get(id)?.path),
    ];
    return sources.some((path) => path !== undefined && drive(path) !== drive(destination));
  };
  const copyNow = (selection: Selection, destination?: string | null): CopyReport => {
    const target = destination ? (ensureFolder(destination) ?? null) : null;
    let copied = 0;
    let failed = 0;
    for (const id of selection.items ?? []) {
      if (items.has(id) && !recycled.has(id)) {
        copied += 1;
      } else {
        failed += 1;
      }
    }
    for (const id of selection.files ?? []) {
      const file = files.byId(id);
      if (!file) {
        failed += 1;
        continue;
      }
      if (target) {
        files.place({ ...file, addedAt: new Date().toISOString() }, freeName(target.path, file.name), target.path);
      }
      copied += 1;
    }
    for (const id of selection.folders ?? []) {
      if (folders.has(id)) {
        copied += 1;
      } else {
        failed += 1;
      }
    }
    if (target) {
      changedEverything();
    }
    return { copied, failed, destination: destination ?? "D:\\Export", stopped: false };

  };
  const moveNow = (selection: Selection, destination?: string | null): MoveReport => {
    const target = destination ? ensureFolder(destination) : sortedFolder();
    let moved = 0;
    let alreadyThere = 0;
    let failed = 0;
    for (const id of selection.items ?? []) {
      const item = items.get(id);
      if (!item || recycled.has(id)) {
        failed += 1;
      } else if (item.folderId === target?.id) {
        alreadyThere += 1;
      } else if (!target) {
        recycled.add(id);
        moved += 1;
      } else {
        paths.delete(`${folders.get(item.folderId)!.path}\\${item.fileName}`);
        item.fileName = freeName(target.path, item.fileName);
        item.folderId = target.id;
        paths.set(`${target.path}\\${item.fileName}`, item);
        moved += 1;
      }
    }
    for (const id of selection.files ?? []) {
      const file = files.byId(id);
      if (!file) {
        failed += 1;
      } else if (file.folderPath === target?.path) {
        alreadyThere += 1;
      } else if (!target) {
        files.remove(id);
        moved += 1;
      } else {
        file.name = freeName(target.path, file.name);
        file.folderPath = target.path;
        moved += 1;
      }
    }
    for (const id of selection.folders ?? []) {
      const folder = folders.get(id);
      if (!folder || folder.parentPath === "" || (target && isWithin(target.path, folder.path))) {
        failed += 1;
      } else if (folder.parentPath === target?.path) {
        alreadyThere += 1;
      } else if (!target) {
        forget(folder);
        moved += 1;
      } else {
        relocate(folder, `${target.path}\\${freeName(target.path, folder.name)}`, target.libraryFolderId);
        moved += 1;
      }
    }
    if (moved > 0) {
      changedEverything();
    }
    return {
      moved,
      failed,
      alreadyThere,
      inLibrary: target !== null,
      destination: target?.path ?? destination ?? "",
      stopped: false,
    };

  };
  const tellExplorerDrag = (drag: ExplorerDrag) => {
    for (const listener of explorerListeners) {
      listener(drag);
    }
  };
  const browserDragOver = (event: DragEvent) => {
    if (carriesFiles(event)) {
      event.preventDefault();
      tellExplorerDrag({ kind: "over", x: event.clientX, y: event.clientY, count: 0, keys: keysOf(event) });
    }
  };
  // In a browser, files dragged from the desktop stand in for Explorer's.
  const browserDrag = () => {
    let depth = 0;
    const enter = (event: DragEvent) => {
      if (!carriesFiles(event)) {
        return;
      }
      depth += 1;
      if (depth === 1) {
        tellExplorerDrag({
          kind: "enter",
          x: event.clientX,
          y: event.clientY,
          count: event.dataTransfer?.items.length ?? 0,
          keys: keysOf(event),
        });
      }
    };
    const leave = (event: DragEvent) => {
      if (carriesFiles(event)) {
        depth = Math.max(0, depth - 1);
        if (depth === 0) {
          tellExplorerDrag({ kind: "leave", x: 0, y: 0, count: 0, keys: NO_KEYS });
        }
      }
    };
    const drop = (event: DragEvent) => {
      if (!carriesFiles(event)) {
        return;
      }
      event.preventDefault();
      depth = 0;
      lastDrop = [...(event.dataTransfer?.files ?? [])].map((file) => ({ name: file.name, sizeBytes: file.size }));
      tellExplorerDrag({ kind: "drop", x: event.clientX, y: event.clientY, count: lastDrop.length, keys: keysOf(event) });
    };
    document.addEventListener("dragenter", enter);
    document.addEventListener("dragover", browserDragOver);
    document.addEventListener("dragleave", leave);
    document.addEventListener("drop", drop);
    return () => {
      document.removeEventListener("dragenter", enter);
      document.removeEventListener("dragover", browserDragOver);
      document.removeEventListener("dragleave", leave);
      document.removeEventListener("drop", drop);
    };
  };

  const backend: MockBackend = {
    get windowTheme() {
      return windowTheme;
    },
    get fullscreen() {
      return fullscreen;
    },
    get windowHidden() {
      return windowHidden;
    },
    get quitCalled() {
      return quitCalled;
    },
    get codecPages() {
      return codecPages;
    },
    get filesOpened() {
      return filesOpened;
    },
    get filesRevealed() {
      return filesRevealed;
    },
    get draggedOut() {
      return draggedOut;
    },
    requestClose() {
      windowHidden = false;
      for (const listener of closeListeners) {
        listener();
      }
    },
    dispose() {
      if (timer !== null) {
        clearInterval(timer);
      }
      stopConverting();
      statusListeners.clear();
      changeListeners.clear();
      receiveListeners.clear();
      closeListeners.clear();
      videoListeners.clear();
    },

    systemInfo: () =>
      answer<SystemInfo>(() => ({
        version: "0.1.2",
        platform: "windows",
        uiLanguages: [...WINDOWS_LANGUAGES[language].ui],
        regionLocale: WINDOWS_LANGUAGES[language].region,
        dataDir: DATA_DIR,
        suggestedFolders: suggestedFolders(),
      })),

    settings: () => answer(() => ({ ...settings })),
    setSettings: (patch) =>
      answer(() => {
        const folderAlbumsBefore = settings.folderAlbums;
        const similarBefore = settings.similarDuplicates;
        settings = { ...settings, ...patch };
        if (settings.folderAlbums !== folderAlbumsBefore) {
          setTimeout(() => emitChange({ items: false, albums: true, folders: false, duplicates: false }), 0);
        }
        if (settings.similarDuplicates !== similarBefore) {
          setTimeout(() => emitChange({ items: false, albums: false, folders: false, duplicates: true }), 0);
        }
        return { ...settings };
      }),

    libraryFolders: () => answer(() => libraryFolders.map(folderInfo)),
    pickFolder: () => answer(() => (settings.firstRunDone ? "D:\\Camera uploads" : "D:\\Photos")),
    addLibraryFolders: (newPaths) =>
      answer(() => {
        for (const path of newPaths) {
          if (libraryFolders.some((folder) => folder.path.toLowerCase() === path.toLowerCase())) {
            continue;
          }
          const known = library.libraryFolders.find((folder) => folder.path.toLowerCase() === path.toLowerCase());
          libraryFolders.push({ id: known?.id ?? nextLibraryFolderId++, path: known?.path ?? path, rescanUntil: 0 });
          refreshPresent();
          if (known) {
            enqueue(known.path);
          }
        }
        setTimeout(() => {
          emitChange({ items: true, albums: true, folders: true, duplicates: true });
          emitStatus();
        }, 0);
        return libraryFolders.map(folderInfo);
      }),
    removeLibraryFolder: (id) =>
      answer(() => {
        if (!libraryFolders.some((folder) => folder.id === id)) {
          fail("notFound", `no library folder ${id}`);
        }
        libraryFolders = libraryFolders.filter((folder) => folder.id !== id);
        refreshPresent();
        setTimeout(() => {
          emitChange({ items: true, albums: true, folders: true, duplicates: true });
          emitStatus();
        }, 0);
      }),
    rescanLibraryFolder: (id) =>
      answer(() => {
        for (const folder of libraryFolders) {
          if (id === null || folder.id === id) {
            folder.rescanUntil = Date.now() + 2_500;
          }
        }
        setTimeout(() => {
          emitChange({ items: false, albums: false, folders: true, duplicates: false });
          emitStatus();
        }, 0);
      }),
    countFolder: (path) =>
      new Promise((resolve) => setTimeout(() => resolve(countFolder(path)), delayMs > 0 ? 450 + (hash(path) % 500) : 0)),

    indexStatus: () => answer(status),
    pauseIndexing: (shouldPause) =>
      answer(() => {
        paused = shouldPause;
        setTimeout(emitStatus, 0);
        return status();
      }),

    timeline: (query) => answer(() => timeline(query)),
    itemDetails: (id) => answer(() => details(id)),
    takenPlan: (itemIds) =>
      answer(() =>
        itemIds.map((id) => {
          const item = liveItem(id);
          return { id, fileName: item.fileName, kind: item.kind, takenLocal: item.takenLocal, kept: keptReason(item) };
        }),
      ),
    changeTaken: (itemIds, change) =>
      answer(() => {
        const moves = itemIds.map((id) => {
          const item = liveItem(id);
          const local = changedLocal(change, item.takenLocal);
          if (!plausible(local)) {
            fail("invalid", `the date ${local}`);
          }
          return { item, local };
        });
        const report: TakenReport = { changed: 0, written: 0, kept: [] };
        for (const { item, local } of moves) {
          if (local === item.takenLocal) {
            continue;
          }
          const kept = keptReason(item);
          takenChanges.set(item.id, {
            beforeLocal: item.takenLocal,
            beforeOffsetMinutes: item.takenOffsetMinutes,
            beforeSource: item.takenSource,
            kept,
            restore: {
              takenLocal: item.takenLocal,
              takenOffsetMinutes: item.takenOffsetMinutes,
              takenSource: item.takenSource,
            },
          });
          item.takenLocal = local;
          if (kept) {
            item.takenSource = "shoebox";
            report.kept.push({ id: item.id, fileName: item.fileName, reason: kept });
          } else {
            if (item.takenSource === "fileName" || item.takenSource === "fileModified") {
              item.takenSource = item.kind === "video" ? "quickTimeMovieHeader" : "exifOriginal";
            }
            item.modifiedAt = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
            item.stamp += 1;
            report.written += 1;
          }
          report.changed += 1;
        }
        if (report.changed > 0) {
          setTimeout(() => emitChange({ items: true, albums: true, folders: false, duplicates: false }), 0);
        }
        return report;
      }),
    putBackTaken: (itemIds) =>
      answer(() => {
        const report: TakenReport = { changed: 0, written: 0, kept: [] };
        for (const id of itemIds) {
          const item = liveItem(id);
          const change = takenChanges.get(id);
          if (!change) {
            continue;
          }
          takenChanges.delete(id);
          Object.assign(item, change.restore);
          if (!change.kept) {
            item.modifiedAt = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
            item.stamp += 1;
            report.written += 1;
          }
          report.changed += 1;
        }
        if (report.changed > 0) {
          setTimeout(() => emitChange({ items: true, albums: true, folders: false, duplicates: false }), 0);
        }
        return report;
      }),
    rotate: async (itemIds, quarterTurns) => {
      const turns = ((quarterTurns % 4) + 4) % 4;
      const turnedNow = (id: number) => ((rotations.get(id) ?? 0) + turns) % 4;
      const photos = itemIds.flatMap((id) => {
        const item = items.get(id);
        return item?.kind === "photo" && !recycled.has(id) ? [item] : [];
      });
      await Promise.all(photos.map((item) => drawTurned(item.photo, turnedNow(item.id))));
      return answer(() => {
        const report: RotateReport = { rotated: 0, kept: 0, missing: itemIds.filter((id) => recycled.has(id)).length };
        for (const item of turns === 0 ? [] : photos) {
          const rotation = turnedNow(item.id);
          olderRotations.set(`${item.id}/${item.stamp}`, rotations.get(item.id) ?? 0);
          rotations.set(item.id, rotation);
          if (turns % 2 === 1) {
            [item.width, item.height] = [item.height, item.width];
            item.aspect = 1 / item.aspect;
          }
          item.stamp += 1;
          if (rotation !== 0 && (RAW_FORMATS.includes(item.format) || ["GIF", "BMP"].includes(item.format))) {
            keptRotations.add(item.id);
            report.kept += 1;
          } else {
            keptRotations.delete(item.id);
            item.modifiedAt = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
          }
          report.rotated += 1;
        }
        if (report.rotated > 0) {
          setTimeout(() => emitChange({ items: true, albums: true, folders: false, duplicates: false }), 0);
        }
        return report;
      });
    },

    albums: () =>
      answer<AlbumList>(() => ({
        own: [...ownAlbums.values()].map(ownSummary),
        folders: folderSummaries(),
      })),
    createAlbum: (name, itemIds) =>
      answer(() => {
        const album: OwnAlbum = { id: nextAlbumId++, name, itemIds: [...new Set(itemIds)], changedAt: "" };
        touch(album);
        ownAlbums.set(album.id, album);
        setTimeout(() => emitChange({ items: false, albums: true, folders: false, duplicates: false }), 0);
        return ownSummary(album);
      }),
    addToAlbum: (albumId, itemIds) =>
      answer(() => {
        const album = ownAlbum(albumId);
        const members = new Set(album.itemIds);
        for (const id of itemIds) {
          if (!members.has(id)) {
            album.itemIds.push(id);
            members.add(id);
          }
        }
        touch(album);
        setTimeout(() => emitChange({ items: false, albums: true, folders: false, duplicates: false }), 0);
        return ownSummary(album);
      }),
    removeFromAlbum: (albumId, itemIds) =>
      answer(() => {
        const album = ownAlbum(albumId);
        const removed = new Set(itemIds);
        album.itemIds = album.itemIds.filter((id) => !removed.has(id));
        touch(album);
        setTimeout(() => emitChange({ items: true, albums: true, folders: false, duplicates: true }), 0);
      }),
    renameAlbum: (albumId, name) =>
      answer(() => {
        const album = ownAlbum(albumId);
        album.name = name;
        touch(album);
        setTimeout(() => emitChange({ items: false, albums: true, folders: false, duplicates: false }), 0);
        return ownSummary(album);
      }),
    deleteAlbum: (albumId) =>
      answer(() => {
        ownAlbum(albumId);
        ownAlbums.delete(albumId);
        setTimeout(() => emitChange({ items: false, albums: true, folders: false, duplicates: false }), 0);
      }),
    hideFolderAlbum: (folderId, hidden) =>
      answer(() => {
        if (!folders.has(folderId)) {
          fail("notFound", `no folder album ${folderId}`);
        }
        if (hidden) {
          hiddenFolders.add(folderId);
        } else {
          hiddenFolders.delete(folderId);
        }
        setTimeout(() => emitChange({ items: false, albums: true, folders: false, duplicates: false }), 0);
      }),

    // Without a folder of the library, the system's picker would ask: the mock's picks D:\Export to copy into.
    copyTo: (selection: Selection, destination?: string | null, transfer?: number) =>
      transferring(transfer, measureOf(selection), true, () => copyNow(selection, destination), () => ({
        copied: 0,
        failed: 0,
        destination: destination ?? "D:\\Export",
        stopped: true,
      })),
    // Without a folder of the library, the mock's picker chooses Pictures\Sorted, made at the first move. A move to
    // another drive takes its time; on the same drive it is a rename, done at once.
    moveTo: (selection: Selection, destination?: string | null, transfer?: number) =>
      transferring(
        transfer,
        measureOf(selection),
        anotherDrive(selection, destination ?? sortedFolder().path),
        () => moveNow(selection, destination),
        () => ({
          moved: 0,
          failed: 0,
          alreadyThere: 0,
          inLibrary: true,
          destination: destination ?? "",
          stopped: true,
        }),
      ),
    // A browser has no Explorer to drag into: what would go is written down, as the tests read it.
    dragOut: (selection: Selection, moving: boolean) => {
      draggedOut.push({ selection, moving });
      return answer(() => undefined);
    },
    copyDropped: (folderId: number, transfer?: number) =>
      placeDropped<CopyReport>(
        folderId,
        transfer,
        (count, destination) => ({ copied: count, failed: 0, destination, stopped: false }),
        (destination) => ({ copied: 0, failed: 0, destination, stopped: true }),
      ),
    // What is dropped comes from outside the mock's library: moved in, it arrives as a copy would.
    moveDropped: (folderId: number, transfer?: number) =>
      placeDropped<MoveReport>(
        folderId,
        transfer,
        (count, destination) => ({
          moved: count,
          failed: 0,
          alreadyThere: 0,
          inLibrary: true,
          destination,
          stopped: false,
        }),
        (destination) => ({ moved: 0, failed: 0, alreadyThere: 0, inLibrary: true, destination, stopped: true }),
      ),
    stopTransfer: (transfer: number) =>
      answer(() => {
        stoppedTransfers.add(transfer);
      }),
    moveToRecycleBin: (selection: Selection) => answer(() => recycle(selection)),
    rename: (target, name) =>
      answer(() => {
        if (!validName(name)) {
          fail("invalid", `${name} is no name for a file`);
        }
        if (target.kind === "item") {
          const item = items.get(target.id);
          if (!item || recycled.has(target.id)) {
            fail("notFound", `no item ${target.id}`);
          }
          const folder = folders.get(item.folderId)!;
          if (item.fileName !== name) {
            if (item.fileName.toLowerCase() !== name.toLowerCase() && nameTaken(folder.path, name)) {
              fail("exists", name);
            }
            paths.delete(`${folder.path}\\${item.fileName}`);
            item.fileName = name;
            paths.set(`${folder.path}\\${name}`, item);
          }
        } else if (target.kind === "file") {
          const file = fileWithId(target.id);
          if (file.name !== name) {
            if (file.name.toLowerCase() !== name.toLowerCase() && nameTaken(file.folderPath, name)) {
              fail("exists", name);
            }
            file.name = name;
            file.kind = fileKindOf(name);
          }
        } else {
          const folder = folderWithId(target.id);
          if (folder.parentPath === "") {
            fail("invalid", "a library folder keeps its name");
          }
          if (folder.name !== name) {
            if (folder.name.toLowerCase() !== name.toLowerCase() && nameTaken(folder.parentPath, name)) {
              fail("exists", name);
            }
            relocate(folder, `${folder.parentPath}\\${name}`, folder.libraryFolderId);
          }
        }
        changedEverything();
        return name;
      }),
    createFolder: (parentId, name) =>
      answer<FolderNode>(() => {
        if (!validName(name) || name.startsWith(".")) {
          fail("invalid", `${name} is no name for a folder`);
        }
        const parent = folderWithId(parentId);
        if (nameTaken(parent.path, name)) {
          fail("exists", name);
        }
        const folder = ensureFolder(`${parent.path}\\${name}`)!;
        setTimeout(() => emitChange({ items: false, albums: false, folders: true, duplicates: false }), 0);
        return {
          id: folder.id,
          libraryFolderId: folder.libraryFolderId,
          parentId,
          name,
          path: folder.path,
          items: 0,
          files: 0,
          firstDay: null,
          lastDay: null,
          coverItemId: null,
          coverStamp: null,
        };
      }),
    folders: () => answer(() => folderNodes()),
    revealFolder: (folderId) =>
      answer(() => {
        filesRevealed.push(folderWithId(folderId).path);
      }),
    openFile: (fileId) =>
      answer(() => {
        filesOpened.push(fileWithId(fileId).name);
      }),
    revealFile: (fileId) =>
      answer(() => {
        filesRevealed.push(fileWithId(fileId).name);
      }),
    revealInExplorer: (itemId) =>
      answer(() => {
        if (!items.has(itemId)) {
          fail("notFound", `no item ${itemId}`);
        }
      }),
    openInDefaultApp: (itemId) =>
      answer(() => {
        if (!items.has(itemId)) {
          fail("notFound", `no item ${itemId}`);
        }
      }),

    videoInfo: (id) => answer(() => videoInfoOf(videoItem(id))),
    prepareVideo: (id) =>
      answer<VideoPreparation>(() => {
        const item = videoItem(id);
        const path = `${folders.get(item.folderId)!.path}\\${item.fileName}`;
        if (!videoInfoOf(item).convertible) {
          setTimeout(() => emitVideo({ itemId: id, state: "failed", progress: 0, path: null, error: "decode" }), 0);
          return { itemId: id, state: "preparing", progress: 0, path: null, error: null };
        }
        if (converted.has(id)) {
          return { itemId: id, state: "ready", progress: 1, path, error: null };
        }
        if (converting?.itemId !== id) {
          stopConverting();
          let progress = 0;
          const steps = setInterval(() => {
            progress = Math.min(1, Math.round((progress + 0.1) * 10) / 10);
            if (progress < 1) {
              emitVideo({ itemId: id, state: "preparing", progress, path: null, error: null });
            } else {
              stopConverting();
              converted.add(id);
              emitVideo({ itemId: id, state: "ready", progress: 1, path, error: null });
            }
          }, options.videoStepMs ?? 180);
          converting = { itemId: id, timer: steps };
        }
        return { itemId: id, state: "preparing", progress: 0, path: null, error: null };
      }),
    cancelVideoPreparation: (id) =>
      answer(() => {
        if (converting?.itemId === id) {
          stopConverting();
        }
      }),
    videoCache: () =>
      answer(() => ({ bytes: converted.size * 184_000_000, videos: converted.size, limitBytes: 10 * 1024 ** 3 })),
    clearVideoCache: () =>
      answer(() => {
        converted.clear();
      }),
    saveVideoFrame: (id, positionMs, jpeg) =>
      answer<SavedFrame>(() => {
        const item = videoItem(id);
        if (jpeg.length < 4 || jpeg[0] !== 0xff || jpeg[1] !== 0xd8) {
          fail("invalid", "the frame is no JPEG");
        }
        const stem = item.fileName.replace(/\.[^.]+$/, "");
        const seconds = Math.floor(positionMs / 1000);
        const hours = Math.floor(seconds / 3600);
        const moment = `${hours > 0 ? `${hours}h` : ""}${pad(Math.floor(seconds / 60) % 60)}m${pad(seconds % 60)}s`;
        const folder = folders.get(item.folderId)!.path;
        let fileName = `${stem}_${moment}.jpg`;
        for (let number = 2; savedFrames.has(`${folder}\\${fileName}`); number += 1) {
          fileName = `${stem}_${moment} (${number}).jpg`;
        }
        savedFrames.add(`${folder}\\${fileName}`);
        return { path: `${folder}\\${fileName}`, fileName };
      }),
    openCodecPage: (codec) =>
      answer(() => {
        codecPages.push(codec);
      }),

    thumbnailCache: () =>
      answer<CacheInfo>(() => {
        const done = status().thumbnailsDone;
        return { bytes: done * 118_000, thumbnails: done, path: `${DATA_DIR}\\thumbnails.sqlite` };
      }),
    clearThumbnails: () =>
      answer(() => {
        thumbnailsDone = 0;
        setTimeout(emitStatus, 0);
      }),
    openDataFolder: () => answer(() => undefined),
    openLicenses: () => answer(() => undefined),

    showWindow: () => answer(() => undefined),
    setWindowTheme: (theme) =>
      answer(() => {
        windowTheme = theme;
      }),
    setFullscreen: (value) =>
      answer(() => {
        fullscreen = value;
      }),

    thumbnailUrl: (id: number, stamp: number, _size: ThumbnailSize) => {
      const item = items.get(id);
      return item ? urlOf(item, stamp, false) : "";
    },
    // Windows draws a PDF's or a document's first page; the mock draws one of its own, and nothing for the rest.
    fileThumbnailUrl: (fileId: number, _stamp: number, _size: ThumbnailSize) => {
      const kind = files.byId(fileId)?.kind;
      if (kind !== "pdf" && kind !== "document" && kind !== "spreadsheet") {
        return "";
      }
      const lines = Array.from({ length: 9 }, (_, index) => {
        const width = 150 - ((index * 37) % 60);
        return `<rect x="24" y="${48 + index * 22}" width="${width}" height="8" rx="4" fill="#c9ccd3"/>`;
      }).join("");
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="210" height="297"><rect width="210" height="297" fill="#fbfbfc"/><rect x="24" y="22" width="96" height="12" rx="6" fill="#8a8f99"/>${lines}</svg>`;
      return `data:image/svg+xml,${encodeURIComponent(svg)}`;
    },
    originalUrl: (path: string, stamp?: number) => {
      const item = paths.get(path);
      return item ? urlOf(item, stamp, true) : "";
    },

    onIndexStatus: (listener) => {
      statusListeners.add(listener);
      return () => statusListeners.delete(listener);
    },
    onLibraryChanged: (listener) => {
      changeListeners.add(listener);
      return () => changeListeners.delete(listener);
    },

    receiveStatus: () => answer(() => receiving.status()),
    setReceiving: (on) =>
      answer(() => {
        const current = receiving.setReceiving(on);
        if (on && settings.receiveFolder === "") {
          settings = { ...settings, receiveFolder: current.folder };
        }
        setTimeout(() => emitReceive(), 0);
        return current;
      }),
    setReceivePassword: (password) =>
      answer(() => {
        if (password !== null && password.trim() === "") {
          fail("invalid", "a password is not empty");
        }
        return receiving.setPassword(password);
      }),
    pickReceiveFolder: () =>
      answer(() => {
        const current = receiving.pickFolder();
        settings = { ...settings, receiveFolder: current.folder };
        return current;
      }),
    openReceiveFolder: () => answer(() => undefined),
    pickReceiveFilesFolder: () =>
      answer(() => {
        const current = receiving.pickFilesFolder();
        settings = { ...settings, receiveFilesFolder: current.filesFolder };
        return current;
      }),
    openFilesFolder: () => answer(() => undefined),
    openReceived: (id) =>
      answer(() => {
        if (!receiving.find(id)) {
          fail("notFound", `received file ${id}`);
        }
        filesOpened.push(id);
      }),

    search: (query) => answer(() => search(query.filter, query.show, query.limit, query.fileLimit)),
    searchOverview: () => answer(() => searchOverview()),
    duplicates: () => answer(() => ({ groups: duplicateGroups(), pending: queue.length })),
    resolveDuplicates: (resolutions) =>
      answer(() => {
        for (const resolution of resolutions) {
          if (resolution.keep.some((key) => resolution.recycle.includes(key))) {
            fail("invalid", "a duplicate is both to keep and to recycle");
          }
        }
        for (const { keep, recycle: going } of resolutions) {
          const kept = keep.length === 1 ? keep[0]! : 0;
          if (kept > 0) {
            for (const album of ownAlbums.values()) {
              if (going.some((key) => album.itemIds.includes(key)) && !album.itemIds.includes(kept)) {
                album.itemIds.push(kept);
              }
            }
          }
          if (keep.length > 1) {
            dismissDuplicates(keep);
          }
        }
        const going = resolutions.flatMap((resolution) => resolution.recycle);
        const recycledNow = recycle({
          items: going.filter((key) => key > 0),
          files: going.filter((key) => key < 0).map((key) => -key),
        });
        return { groups: resolutions.length, recycled: recycledNow, failed: going.length - recycledNow };
      }),
    keepDuplicates: (groups) =>
      answer(() => {
        groups.forEach(dismissDuplicates);
        setTimeout(() => emitChange({ items: false, albums: false, folders: false, duplicates: true }), 0);
      }),
    hideWindow: () =>
      answer(() => {
        windowHidden = true;
      }),
    quit: () =>
      answer(() => {
        quitCalled = true;
      }),
    startupState: () => answer(() => startup),
    setStartWithWindows: (on) =>
      answer(() => {
        if (!startup.available) {
          fail("other", "this Shoebox does not start with Windows");
        }
        startup = { ...startup, enabled: on };
        return startup;
      }),
    onReceiveStatus: (listener) => {
      receiveListeners.add(listener);
      return () => receiveListeners.delete(listener);
    },
    onVideoProgress: (listener) => {
      videoListeners.add(listener);
      return () => videoListeners.delete(listener);
    },
    onCloseRequested: (listener) => {
      closeListeners.add(listener);
      return () => closeListeners.delete(listener);
    },
    onTransferProgress: (listener) => {
      transferListeners.add(listener);
      return () => transferListeners.delete(listener);
    },
    onExplorerDrag: (listener) => {
      explorerListeners.add(listener);
      const stopBrowser = explorerListeners.size === 1 ? browserDrag() : null;
      return () => {
        explorerListeners.delete(listener);
        stopBrowser?.();
      };
    },
    explorerDrop: (dropped, at, held) => {
      lastDrop = [...dropped];
      const keys = { ...NO_KEYS, ...held };
      tellExplorerDrag({ kind: "enter", ...at, count: dropped.length, keys });
      tellExplorerDrag({ kind: "over", ...at, count: dropped.length, keys });
      tellExplorerDrag({ kind: "drop", ...at, count: dropped.length, keys });
    },
  };
  return backend;
}
