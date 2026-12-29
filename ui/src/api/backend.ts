// Everything the UI asks of the app: its commands, its events and the addresses of thumbnails and originals. The app
// (app/src/commands.rs) answers in the window; mock.ts answers in a browser, for development and the UI's tests.

import type {
  AlbumList,
  AlbumSummary,
  CacheInfo,
  CopyReport,
  DuplicateList,
  DuplicateOutcome,
  DuplicateResolution,
  FolderCount,
  FolderNode,
  IndexStatus,
  ItemDetails,
  LibraryChange,
  LibraryFolderInfo,
  MissingCodec,
  MoveReport,
  ReceiveStatus,
  RotateReport,
  SavedFrame,
  SearchOverview,
  SearchQuery,
  SearchResults,
  Selection,
  Settings,
  StartupState,
  SettingsPatch,
  SystemInfo,
  TakenChange,
  TakenPlanItem,
  TakenReport,
  Target,
  Timeline,
  TimelineQuery,
  TransferProgress,
  VideoCacheInfo,
  VideoInfo,
  VideoPreparation,
} from "./types";

export type ThumbnailSize = "grid" | "preview";

export interface Backend {
  systemInfo(): Promise<SystemInfo>;

  settings(): Promise<Settings>;
  setSettings(patch: SettingsPatch): Promise<Settings>;

  libraryFolders(): Promise<LibraryFolderInfo[]>;
  /** Opens the system's folder picker; null when the user cancels. */
  pickFolder(): Promise<string | null>;
  addLibraryFolders(paths: string[]): Promise<LibraryFolderInfo[]>;
  removeLibraryFolder(id: number): Promise<void>;
  /** One library folder, or all of them with null. */
  rescanLibraryFolder(id: number | null): Promise<void>;
  countFolder(path: string): Promise<FolderCount>;

  indexStatus(): Promise<IndexStatus>;
  pauseIndexing(paused: boolean): Promise<IndexStatus>;

  timeline(query: TimelineQuery): Promise<Timeline>;
  itemDetails(id: number): Promise<ItemDetails>;
  /** The items of a change of the date taken, as its dialog lists them. */
  takenPlan(itemIds: number[]): Promise<TakenPlanItem[]>;
  /** Changes the items' date taken: into the files that take it, else in Shoebox. */
  changeTaken(itemIds: number[], change: TakenChange): Promise<TakenReport>;
  /** Puts the items' date taken back as it was before its last change. */
  putBackTaken(itemIds: number[]): Promise<TakenReport>;
  /** Turns photos by quarter turns, clockwise, or counter-clockwise below 0: in the files that take it, else in
   *  Shoebox. Videos among them are left as they are. */
  rotate(itemIds: number[], quarterTurns: number): Promise<RotateReport>;

  albums(): Promise<AlbumList>;
  createAlbum(name: string, itemIds: number[]): Promise<AlbumSummary>;
  addToAlbum(albumId: number, itemIds: number[]): Promise<AlbumSummary>;
  removeFromAlbum(albumId: number, itemIds: number[]): Promise<void>;
  renameAlbum(albumId: number, name: string): Promise<AlbumSummary>;
  deleteAlbum(albumId: number): Promise<void>;
  hideFolderAlbum(folderId: number, hidden: boolean): Promise<void>;

  /**
   * Copies items, files and folders into a folder of the library, or with none given asks for one first; null when
   * the user cancels the picker. With a transfer id, onTransferProgress tells how far it is and stopTransfer stops it.
   */
  copyTo(selection: Selection, destination?: string | null, transfer?: number): Promise<CopyReport | null>;
  /**
   * Moves items, files and folders into a folder of the library, or with none given asks for one first; null when the
   * user cancels the picker. With a transfer id, onTransferProgress tells how far it is and stopTransfer stops it.
   */
  moveTo(selection: Selection, destination?: string | null, transfer?: number): Promise<MoveReport | null>;
  /** Copies what was last dropped onto the window from Explorer into a folder of the library. */
  copyDropped(folderId: number, transfer?: number): Promise<CopyReport>;
  /** Moves what was last dropped onto the window from Explorer into a folder of the library. */
  moveDropped(folderId: number, transfer?: number): Promise<MoveReport>;
  /** Drags a selection out of the window into Explorer, which copies it into the folder it is dropped on, or moves it
   * there with `moving`; settled once it is dropped or the drag is cancelled. The left mouse button must still be down:
   * the drag that left the window goes on as Windows' own. Windows only (`canDragOut`). */
  dragOut(selection: Selection, moving: boolean): Promise<void>;
  /** Stops a copy or a move started with this transfer id: it stops between files and keeps what it did. */
  stopTransfer(transfer: number): Promise<void>;
  /** Moves items, files and folders to the Recycle Bin; returns how many went. */
  moveToRecycleBin(selection: Selection): Promise<number>;
  /** Renames an item, a file or a folder where it is; returns its name now. A name taken fails with `exists`. */
  rename(target: Target, name: string): Promise<string>;
  /** Makes a folder in a folder of the library; a name taken fails with `exists`. */
  createFolder(parentId: number, name: string): Promise<FolderNode>;
  /** Every folder of the library folders, each library folder before those below it. */
  folders(): Promise<FolderNode[]>;
  revealInExplorer(itemId: number): Promise<void>;
  openInDefaultApp(itemId: number): Promise<void>;
  /** Shows a folder in Explorer, chosen in the folder it is in. */
  revealFolder(folderId: number): Promise<void>;
  /** Opens a file that is no photo or video in its own program. */
  openFile(fileId: number): Promise<void>;
  revealFile(fileId: number): Promise<void>;

  /** A video's facts, its type with its codecs for the WebView's `canPlayType`, and whether Shoebox can convert it. */
  videoInfo(id: number): Promise<VideoInfo>;
  /** The video converted for the window: ready at once where it was before, else on its way (onVideoProgress). */
  prepareVideo(id: number): Promise<VideoPreparation>;
  cancelVideoPreparation(id: number): Promise<void>;
  videoCache(): Promise<VideoCacheInfo>;
  clearVideoCache(): Promise<void>;
  /** Saves a frame (a JPEG) of the video as a photo beside it; the moment in milliseconds. */
  saveVideoFrame(id: number, positionMs: number, jpeg: Uint8Array): Promise<SavedFrame>;
  /** Opens the Microsoft Store at the extension Windows lacks, or Settings at its optional features. */
  openCodecPage(codec: MissingCodec): Promise<void>;

  thumbnailCache(): Promise<CacheInfo>;
  clearThumbnails(): Promise<void>;
  openDataFolder(): Promise<void>;
  openLicenses(): Promise<void>;

  /** The window starts hidden and is shown once the UI has drawn, so that no blank page flashes. */
  showWindow(): Promise<void>;
  /**
   * Gives the native title bar the theme's light or dark, or with null Windows' own, for *Same as Windows*: a forced
   * light or dark sets the WebView's `prefers-color-scheme` too, which would then no longer follow Windows.
   */
  setWindowTheme(theme: "light" | "dark" | null): Promise<void>;
  /** Fills the screen with the window, without its title bar and the taskbar, or gives it its size back. */
  setFullscreen(fullscreen: boolean): Promise<void>;

  thumbnailUrl(id: number, stamp: number, size: ThumbnailSize): string;
  /** A file that is no photo or video as the system draws it (a PDF's first page); it fails where it draws none. */
  fileThumbnailUrl(fileId: number, stamp: number, size: ThumbnailSize): string;
  /** The original file, for what the WebView shows itself (ItemDetails.viewable). A photo's stamp makes the address of
   *  a file that changed another one, or the WebView would go on showing the picture it holds of the old. */
  originalUrl(path: string, stamp?: number): string;

  /** Receiving from a phone, as the page From phone shows it. */
  receiveStatus(): Promise<ReceiveStatus>;
  /** Starts or stops receiving; a start that fails says why in the status. */
  setReceiving(on: boolean): Promise<ReceiveStatus>;
  /** A password phones give before they send, or none with null. */
  setReceivePassword(password: string | null): Promise<ReceiveStatus>;
  /** Asks for the upload folder; null when the user cancels the picker. */
  pickReceiveFolder(): Promise<ReceiveStatus | null>;
  openReceiveFolder(): Promise<void>;
  /** Asks for the files folder, for every file that is no photo or video; null when the user cancels the picker. */
  pickReceiveFilesFolder(): Promise<ReceiveStatus | null>;
  openFilesFolder(): Promise<void>;
  /** Opens a file a phone sent in its own program. */
  openReceived(id: string): Promise<void>;

  /** Searches the albums, the items and the files; a search for nothing finds nothing. */
  search(query: SearchQuery): Promise<SearchResults>;
  /** What there is to search, for the search window's suggestions. */
  searchOverview(): Promise<SearchOverview>;

  /** The groups of duplicates, the newest first, and how much is still to compare. */
  duplicates(): Promise<DuplicateList>;
  /** Moves what each group is to lose to the Recycle Bin; one kept joins the albums of one's own the others were in. */
  resolveDuplicates(resolutions: DuplicateResolution[]): Promise<DuplicateOutcome>;
  /** Keeps every member of each group, by their keys: they are not shown together again. */
  keepDuplicates(groups: number[][]): Promise<void>;
  /** Hides the window: Shoebox goes on in the notification area. */
  hideWindow(): Promise<void>;
  quit(): Promise<void>;
  /** Whether Shoebox starts with Windows, and whether it can. */
  startupState(): Promise<StartupState>;
  setStartWithWindows(on: boolean): Promise<StartupState>;

  /** Returns a function that stops listening. */
  onIndexStatus(listener: (status: IndexStatus) => void): () => void;
  onLibraryChanged(listener: (change: LibraryChange) => void): () => void;
  onReceiveStatus(listener: (status: ReceiveStatus) => void): () => void;
  /** A video being converted came further, is ready or failed. */
  onVideoProgress(listener: (preparation: VideoPreparation) => void): () => void;
  /** The window was closed the first time while Shoebox stays in the notification area: the UI says so, then hides it. */
  onCloseRequested(listener: () => void): () => void;
  /** How far a copy or a move started with a transfer id is. */
  onTransferProgress(listener: (transfer: number, progress: TransferProgress) => void): () => void;
  /** Files and folders dragged from Explorer over the window: where the pointer is, and when they are dropped. */
  onExplorerDrag(listener: (drag: ExplorerDrag) => void): () => void;
}

/** Files and folders dragged from Explorer over the window, the pointer in the page's pixels. */
export interface ExplorerDrag {
  kind: "enter" | "over" | "drop" | "leave";
  x: number;
  y: number;
  /** How many files and folders, as Explorer gives them; 0 where it does not tell. */
  count: number;
  /** The keys held, which the window reads from Windows: the WebView is told none while Explorer drags. */
  keys: DragKeys;
}

/** The keys held while dragging. */
export interface DragKeys {
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
}

/** Whether a drag can leave the window into Explorer: Windows' own drag of files, on Windows alone. */
export function canDragOut(platform: string): boolean {
  return platform === "windows";
}
