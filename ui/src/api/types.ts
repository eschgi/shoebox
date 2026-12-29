// The values the app hands to the UI. Mirrors core/src/model.rs field for field: a change there is a change here in the
// same commit.

export type ItemKind = "photo" | "video";

/** What any file is, by its extension: for its icon, the search's kinds and what receiving does with it. */
export type FileKind =
  | "photo"
  | "video"
  | "pdf"
  | "document"
  | "spreadsheet"
  | "presentation"
  | "audio"
  | "archive"
  /** A program, an installer, a script or a shortcut: marked as from elsewhere, so that Windows asks before it runs. */
  | "program"
  | "other";

/** Where an item's date taken came from, the most trusted first. */
export type TakenSource =
  | "exifOriginal"
  | "exifDigitized"
  | "quickTimeCreationDate"
  | "quickTimeMovieHeader"
  | "fileName"
  | "fileModified"
  /** A date the user gave a file Shoebox does not write into: Shoebox keeps it in its own place of the file's. */
  | "shoebox";

/** A change of the date taken of items: all moved by the same span, or all given the same day. */
export type TakenChange =
  | { kind: "shift"; seconds: number }
  /** `date` is `2026-11-28`; `time` `16:42` or `16:42:07`, or null to keep each one's time of day. */
  | { kind: "set"; date: string; time: string | null };

/** Why an item's date taken stays in Shoebox rather than in its file. */
export type KeptReason = "raw" | "format" | "noDateField" | "readOnly" | "offline" | "failed";

/** An item as the dialog Change the date taken lists it, before the change. */
export interface TakenPlanItem {
  id: number;
  fileName: string;
  kind: ItemKind;
  takenLocal: string;
  /** Why its date will stay in Shoebox, where that is known before its file is read. */
  kept: KeptReason | null;
}

export interface TakenKept {
  id: number;
  fileName: string;
  reason: KeptReason;
}

/** What a change of the date taken, or putting it back, did. */
export interface TakenReport {
  changed: number;
  /** Of those, the ones whose files took it. */
  written: number;
  kept: TakenKept[];
}

/** What rotating photos did. */
export interface RotateReport {
  /** The photos turned. */
  rotated: number;
  /** Of those, the ones whose rotation Shoebox keeps, as their files cannot take it. */
  kept: number;
  /** The ones left as they were, as their files are not there now. */
  missing: number;
}

/** The last change of an item's date taken, while it can be put back. */
export interface TakenChangeInfo {
  beforeLocal: string;
  beforeOffsetMinutes: number | null;
  beforeSource: TakenSource;
  /** Shoebox keeps the date rather than the file, and why. */
  kept: KeptReason | null;
}

export type SortField = "taken" | "modified" | "added" | "name" | "size";
export type SortOrder = "desc" | "asc";
/**
 * What the timeline shows: photos and videos (`all`, as it always did), one of them, one kind of the other files
 * (documents: PDFs, texts, spreadsheets and presentations; other: programs and the rest), or everything.
 */
export type ShowFilter = "all" | "photos" | "videos" | "documents" | "audio" | "archives" | "other" | "everything";
/** How the timeline groups its items while sorted by a date: each day, or each month's days together. */
export type GroupBy = "day" | "month";

export type AlbumRef = { kind: "own"; id: number } | { kind: "folder"; id: number };

export interface TimelineQuery {
  sort: SortField;
  order: SortOrder;
  show: ShowFilter;
  /** Only this album's items, when set. */
  album: AlbumRef | null;
  /** Only the items a search found, when set (the page of a search's results). */
  search?: SearchFilter | null;
  /** Only what is in this folder itself, items and files, when set (the page Folders). */
  folder?: number | null;
}

/**
 * One item of the timeline: id, aspect ratio × 1000 (as displayed), 0 photo | 1 video, a video's length in ms (0 for a
 * photo), the minute of the day of the sorted date, and a stamp that changes when the file changes.
 */
export type TimelineEntry = [id: number, aspectMilli: number, kind: 0 | 1, durationMs: number, minuteOfDay: number, stamp: number];

/**
 * One file of the timeline that is no photo or video: id, kind, name, size in bytes, the minute of the day of the
 * sorted date, a stamp that changes when the file changes, and the folder it is in.
 */
export type TimelineFile = [
  id: number,
  kind: FileKind,
  name: string,
  sizeBytes: number,
  minuteOfDay: number,
  stamp: number,
  folderId: number,
];

export interface TimelineGroup {
  /**
   * `2026-11-28`; null when the sort is by name or size, which shows one grid. A file that is no photo or video goes by
   * its date modified when the sort is by the date taken.
   */
  day: string | null;
  items: TimelineEntry[];
  /** The files that are no photo or video, in order, when what is shown takes them. */
  files?: TimelineFile[];
  /** In a group of name or size that holds both, the whole order: `i` the next item, `f` the next file. */
  sequence?: string | null;
  /** In that group, each item's name and size in the items' order: the grid names an item as it names a file. */
  itemFacts?: [name: string, sizeBytes: number][];
}

/** How many of each kind the timeline could show, whatever it shows: the menu Show names them. */
export interface KindCounts {
  photos: number;
  videos: number;
  documents: number;
  audio: number;
  archives: number;
  other: number;
}

export interface Timeline {
  /** The items. */
  total: number;
  /** The files that are no photo or video. */
  files?: number;
  /** In the whole library or the folder asked for; zeros for an album or a search. */
  counts?: KindCounts;
  grouped: boolean;
  groups: TimelineGroup[];
}

export interface CameraInfo {
  make: string | null;
  model: string | null;
  lens: string | null;
  fNumber: number | null;
  /** `1/250`, `2.5`. */
  exposureTime: string | null;
  iso: number | null;
  focalLengthMm: number | null;
}

export interface Location {
  latitude: number;
  longitude: number;
  altitudeM: number | null;
}

export type AlbumLink = AlbumRef & { name: string };

export interface ItemDetails {
  id: number;
  kind: ItemKind;
  fileName: string;
  path: string;
  folderPath: string;
  /** The folder it is in: Show in Folders opens it. */
  folderId: number;
  sizeBytes: number;
  width: number | null;
  height: number | null;
  durationMs: number | null;
  /** `JPEG`, `HEIC`, `MP4`… */
  format: string;
  /** The wall-clock time where it was taken, `2026-11-28T16:42:07`. */
  takenLocal: string;
  takenOffsetMinutes: number | null;
  takenSource: TakenSource;
  takenChange: TakenChangeInfo | null;
  /** RFC 3339, UTC. */
  modifiedAt: string;
  /** RFC 3339, UTC. */
  addedAt: string;
  camera: CameraInfo | null;
  location: Location | null;
  albums: AlbumLink[];
  /** The WebView shows the original itself, turned as the photo is; otherwise the preview thumbnail stands in. */
  viewable: boolean;
  /** Shoebox keeps a rotation of the photo its file could not take. */
  rotationKept: boolean;
  /** Changes when the file changes, as in the timeline. */
  stamp: number;
}

export type AlbumSummary = AlbumRef & {
  name: string;
  itemCount: number;
  firstDay: string | null;
  lastDay: string | null;
  coverItemId: number | null;
  coverStamp: number | null;
  /** An album from a folder: the folder. */
  path: string | null;
  /** An album from a folder: the folder it is in, the group it is shown under. */
  parentPath: string | null;
  /** An album of one's own: when it last changed, RFC 3339. */
  changedAt: string | null;
  hidden: boolean;
};

export interface AlbumList {
  own: AlbumSummary[];
  folders: AlbumSummary[];
}

export type ThemeChoice = "system" | "graphite" | "onyx" | "charcoal" | "midnight" | "light";
export type DarkTheme = "graphite" | "onyx" | "charcoal" | "midnight";
export type Accent = "blue" | "violet" | "teal" | "lime" | "amber" | "rose";
export type LanguageChoice = "system" | "en" | "de" | "it";

export interface Settings {
  /** ThemeChoice; the core keeps it as text. */
  theme: string;
  /** DarkTheme. */
  nightTheme: string;
  /** Accent. */
  accent: string;
  /** LanguageChoice. */
  language: string;
  folderAlbums: boolean;
  watchFolders: boolean;
  pauseOnBattery: boolean;
  /** 1 (smallest) to 5. */
  thumbnailSize: number;
  sort: SortField;
  order: SortOrder;
  show: ShowFilter;
  /** Days or months, while the sort is by a date. */
  groupBy: GroupBy;
  firstRunDone: boolean;
  /** How long a slideshow shows a photo, in seconds: 3, 5, 10 or 20. */
  slideshowSeconds: number;
  slideshowShuffle: boolean;
  /** The folder photos and videos from a phone go into; empty until receiving first starts and makes the default one. */
  receiveFolder: string;
  /** The folder every other file from a phone goes into (`Downloads\From phone`); empty until receiving first starts. */
  receiveFilesFolder: string;
  receiveAtStart: boolean;
  /** Closing the window leaves Shoebox in the notification area, receiving and watching. */
  stayInTray: boolean;
  /** The window, closed the first time, said that Shoebox stays in the notification area. */
  closeHintShown: boolean;
  /** The viewer's volume for videos, 0 to 100. */
  videoVolume: number;
  /** The viewer plays videos without sound. */
  videoMuted: boolean;
  /** What was searched for lately, the latest first (at most 5). */
  recentSearches: string[];
  /** How a click, a press and a drag work on photos, files and folders. */
  clicks: ClickSettings;
  /** How alike photos and videos must look to be shown as duplicates; files the same byte for byte always are. */
  similarDuplicates: SimilarDuplicates;
}

export type SettingsPatch = Partial<Settings>;

/** Where the click settings came from: a preset, or the user's own choices. */
export type ClickPreset = "explorer" | "phone" | "own";
/** What one click, or a tap, on a tile does. */
export type TileClick = "select" | "open";
/** What one click does while something is selected: selects only it, adds it or takes it away, or opens it. */
export type WhileSelected = "only" | "add" | "open";
export type HoldAction = "select" | "menu" | "nothing";
/** How long a press is held before it counts: 0.3, 0.5 or 0.8 seconds. */
export type HoldTime = "short" | "normal" | "long";
export type RightClick = "menu" | "select";
/** When the circle on each tile shows: under the pointer (and on every tile while something is selected), always, never. */
export type Circles = "hover" | "always" | "never";
/** What a drag onto a folder does, unless the key that changes it is held: moves, copies, or asks. */
export type DragMode = "move" | "copy" | "ask";
/** What files and folders dropped from Explorer do, unless the key that changes it is held. */
export type DropMode = "copy" | "move" | "ask";
/** What is dragged out of the window into a folder of Explorer does, unless the key that changes it is held: Explorer
 * copies or moves it, and cannot ask. */
export type OutMode = "copy" | "move";
/** The key that, held while dragging, changes what a drop does: Ctrl copies and Shift moves, as in Explorer; or one key
 * that does the other of what is set. */
export type DragKey = "ctrlShift" | "ctrl" | "shift" | "alt";
export type TouchHold = "select" | "menu";

/** How clicks, presses and drags work on the tiles of every page: a preset, and every choice behind it. */
export interface ClickSettings {
  preset: ClickPreset;
  /** One click, with nothing selected, on a photo or a video, on another file, and on a folder. */
  photoClick: TileClick;
  fileClick: TileClick;
  folderClick: TileClick;
  whileSelected: WhileSelected;
  /** The mouse button held down on a tile, and for how long. */
  pressAndHold: HoldAction;
  holdTime: HoldTime;
  rightClick: RightClick;
  circles: Circles;
  /** Whether a click where there is nothing clears the selection. */
  emptyClickClears: boolean;
  /** A drag onto a folder, a drop from Explorer, a drag out into Explorer, and the key that changes each. */
  drag: DragMode;
  fromExplorer: DropMode;
  toExplorer: OutMode;
  dragKey: DragKey;
  /** A tap, and a finger held, on a touchscreen. */
  tap: TileClick;
  touchHold: TouchHold;
}

/** What Windows lacks to decode a video: an extension from the Microsoft Store, or its media features (Windows N). */
export type MissingCodec = "hevc" | "av1" | "vp9" | "mpeg2" | "mediaFeaturePack";

/** A video's facts, and what the viewer needs to play it. */
export interface VideoInfo {
  durationMs: number | null;
  /** As displayed. */
  width: number | null;
  height: number | null;
  /** Frames a second, on average. */
  frameRate: number | null;
  /** `H.264`, `HEVC`, `AV1`, `Motion JPEG`… */
  videoCodec: string | null;
  /** PQ, HLG or Dolby Vision. */
  hdr: boolean;
  /** The whole file's, bits a second. */
  bitRate: number | null;
  /** `AAC`, `PCM`, `Dolby Digital`…; null without sound. */
  audioCodec: string | null;
  audioChannels: number | null;
  audioSampleRate: number | null;
  /** The file's type with its codecs, as the WebView is asked whether it plays it (`canPlayType`); null for a container it does not read. */
  mimeType: string | null;
  /** The system decodes the picture: Shoebox can convert the video for the window. */
  convertible: boolean;
  /** It decodes the sound too; converted without it, the video plays silent. */
  audioConvertible: boolean;
  missing: MissingCodec | null;
}

export type PreparationState = "preparing" | "ready" | "failed";

/** A video converted for the window, or on its way there (the event `video-progress`). */
export interface VideoPreparation {
  itemId: number;
  state: PreparationState;
  /** While preparing, 0 to 1. */
  progress: number;
  /** Once ready: the converted copy. */
  path: string | null;
  /** Once failed: why. */
  error: ErrorCode | null;
}

/** The converted videos kept to play them again at once. */
export interface VideoCacheInfo {
  bytes: number;
  videos: number;
  /** Beyond it, the copies played longest ago go. */
  limitBytes: number;
}

/** A video's frame saved as a photo beside it. */
export interface SavedFrame {
  path: string;
  fileName: string;
}

export type IndexState = "idle" | "scanning" | "reading" | "thumbnails" | "duplicates" | "paused";
export type PauseReason = "user" | "battery";

export interface IndexStatus {
  state: IndexState;
  itemsTotal: number;
  itemsRead: number;
  /** The other files known: what the folder tells of them is all there is to read. */
  filesTotal: number;
  thumbnailsTotal: number;
  thumbnailsDone: number;
  currentFolder: string | null;
  pausedReason: PauseReason | null;
}

export type FolderState = "upToDate" | "indexing" | "missing";

export interface LibraryFolderInfo {
  id: number;
  path: string;
  itemCount: number;
  /** The files in it that are no photo or video. */
  fileCount: number;
  folderCount: number;
  state: FolderState;
  progress: number | null;
}

export interface FolderCount {
  files: number;
  folders: number;
}

/** A folder of a library folder, the library folder itself included, for the page Folders and Copy to…, Move to…. */
export interface FolderNode {
  id: number;
  libraryFolderId: number;
  /** The folder it is in; null for a library folder. */
  parentId: number | null;
  name: string;
  path: string;
  /** The items in it, not counting the folders below. */
  items: number;
  /** The other files in it, not counting the folders below. */
  files: number;
  /** The first and last days its items were taken; with no item of its own, those of the folders below. */
  firstDay: string | null;
  lastDay: string | null;
  /** What its tile shows: its newest item, as its album from a folder has; else the newest of the folders below. */
  coverItemId: number | null;
  coverStamp: number | null;
}

/** What an operation works on: items, other files and folders, by their ids. */
export interface Selection {
  items?: number[];
  files?: number[];
  folders?: number[];
}

/** One thing to rename. */
export type Target = { kind: "item"; id: number } | { kind: "file"; id: number } | { kind: "folder"; id: number };

export interface CopyReport {
  copied: number;
  failed: number;
  destination: string;
  /** Whether the user stopped it: what was copied stays, the rest was not, and a folder half copied went again. */
  stopped: boolean;
}

/** What *Move to…* did. */
export interface MoveReport {
  moved: number;
  /** Files that could not be moved (gone, in use, or not allowed). */
  failed: number;
  /** Items already in the folder, left where they are. */
  alreadyThere: number;
  /** Whether the folder is in the library. Moved anywhere else, the items left it. */
  inLibrary: boolean;
  destination: string;
  /** Whether the user stopped it: what moved stays moved, the rest is where it was, a folder whole. */
  stopped: boolean;
}

/** How far a copy or a move is, as it goes: the files and the bytes done of all it has to do. */
export interface TransferProgress {
  filesDone: number;
  filesTotal: number;
  bytesDone: number;
  bytesTotal: number;
}

export interface CacheInfo {
  bytes: number;
  thumbnails: number;
  path: string;
}

export interface LibraryChange {
  items: boolean;
  albums: boolean;
  folders: boolean;
  /** Duplicates were found, or went. */
  duplicates: boolean;
}

export type SuggestedFolderKind = "pictures" | "videos" | "oneDrivePictures";

export interface SuggestedFolder {
  kind: SuggestedFolderKind;
  path: string;
  /** The name Windows shows for it in its language. */
  displayName: string;
}

/** Whether Shoebox starts with Windows (`app/src/autostart.rs`). */
export interface StartupState {
  /** Whether this Shoebox can: not a portable copy, a development build, or Shoebox off Windows. */
  available: boolean;
  /** Whether it does, as Windows' Startup apps has it. */
  enabled: boolean;
}

export interface SystemInfo {
  version: string;
  /** `windows`, `macos` or `linux`. */
  platform: string;
  /** The display languages, preferred first: `["de-CH", "en-US"]`. */
  uiLanguages: string[];
  /** The regional format dates and numbers follow: `de-CH`. */
  regionLocale: string;
  dataDir: string;
  suggestedFolders: SuggestedFolder[];
}

/** `exists`: a name is taken, a file or a folder of that name is there already. */
export type ErrorCode = "notFound" | "invalid" | "exists" | "database" | "io" | "decode" | "other";

/** What a command rejects with. The UI words it by its code; the message is for the log. */
export interface CommandError {
  code: ErrorCode;
  message: string;
}

/* Receiving from a phone */

export type DeviceKind = "iPhone" | "iPad" | "android" | "other";
export type ReceiveState = "off" | "on" | "failed";
export type ReceiveFailure = "portInUse" | "folder" | "other";
export type NetworkKind = "wifi" | "ethernet" | "other";

/** An address of this PC that a phone on the same network reaches, the likeliest one first. */
export interface ReceiveAddress {
  address: string;
  /** What the phone opens: `http://172.20.10.4:27330`. */
  url: string;
  /** The Wi-Fi's name, a phone's hotspot's too, when the system tells it. */
  network: string | null;
  /** The adapter's name: WLAN, Ethernet. */
  interface: string;
  kind: NetworkKind;
  /** Whether Windows treats the network as public, which its firewall asks about separately. */
  public: boolean | null;
}

export interface SendingFile {
  id: string;
  name: string;
  kind: FileKind;
  sizeBytes: number;
  receivedBytes: number;
}

/** A phone that sends now, with the batch it chose. */
export interface SendingPhone {
  id: string;
  device: DeviceKind;
  filesDone: number;
  filesTotal: number;
  bytesDone: number;
  bytesTotal: number;
  secondsLeft: number | null;
  /** The files it chose at once: those of them that arrived carry it too. */
  batch: string | null;
  files: SendingFile[];
}

/**
 * Where a file from a phone went: a photo or a video into the upload folder (the timeline), any other file, programs
 * too, into the files folder (the page Folders).
 */
export type ReceivedPlace = "library" | "files";

/** A file that arrived and is still there: one deleted since leaves the list. */
export interface ReceivedFile {
  id: string;
  /** Its name in its folder. */
  name: string;
  sizeBytes: number;
  kind: FileKind;
  place: ReceivedPlace;
  receivedAt: string;
  device: DeviceKind;
  /** The phone that sent it, as SendingPhone.id tells it. */
  sender: string;
  /** The files the phone chose at once: the page shows them as one delivery. */
  batch: string | null;
  /** The folder held this very file already: it was not kept twice. */
  duplicate: boolean;
  /** Its item, once the library has read it. */
  itemId: number | null;
  stamp: number | null;
}

export interface ReceiveStatus {
  state: ReceiveState;
  failure: ReceiveFailure | null;
  port: number;
  /** The upload folder, for photos and videos. */
  folder: string;
  /** The folder for every other file. */
  filesFolder: string;
  addresses: ReceiveAddress[];
  /** Whether a phone gives a password before it sends. */
  password: boolean;
  computerName: string;
  sending: SendingPhone[];
  /** The latest files that arrived and are still there, the newest first. */
  received: ReceivedFile[];
  /** The files that arrived in the last week, were kept and are still there: those already there are not counted. */
  receivedThisWeek: number;
}

/** A file of the library that is no photo or video, as the search finds it. */
export interface FileEntry {
  id: number;
  name: string;
  sizeBytes: number;
  kind: FileKind;
  /** The folder it is in, and its whole path. */
  folderId: number;
  folder: string;
  /** When Shoebox first found it, RFC 3339 in UTC. */
  addedAt: string;
  modifiedAt: string;
  /** Changes when the file changes, so that its thumbnail is asked for again. */
  stamp: number;
}

/**
 * What a search looks for: every word of the text, ignoring case and accents, in an album's name, an item's file name,
 * folders, camera or albums, a file's name; the filters narrow it further.
 */
export interface SearchFilter {
  text: string;
  /** Taken (an item) or modified (a file) on these days, both included: `2026-11-01`. */
  fromDay?: string | null;
  toDay?: string | null;
  /** As CameraCount.camera names it; only items have one. */
  camera?: string | null;
  /** Lowercase without its dot: `pdf`. */
  extension?: string | null;
}

export interface SearchQuery {
  filter: SearchFilter;
  /** Which items it lists; it counts them all. */
  show: ShowFilter;
  /** At most this many items, the latest taken first. */
  limit: number;
  /** At most this many files that are no photo or video, the last modified first. */
  fileLimit: number;
}

export interface SearchResults {
  albums: AlbumSummary[];
  photos: number;
  videos: number;
  /** The latest items found, grouped into days. */
  items: TimelineGroup[];
  /** How many files that are no photo or video it found, whatever it lists. */
  fileCount: number;
  /** The latest files found, the last modified first. */
  files: FileEntry[];
}

export interface MonthCount {
  /** `2026-11`. */
  month: string;
  count: number;
}

/** A camera: its model as the metadata names it, else its make. */
export interface CameraCount {
  camera: string;
  make: string | null;
  count: number;
}

export interface ExtensionCount {
  extension: string;
  items: number;
  files: number;
}

/** What there is to search, for the search window's suggestions. */
export interface SearchOverview {
  photos: number;
  videos: number;
  albums: number;
  files: number;
  /** The newest first. */
  months: MonthCount[];
  /** The most used first. */
  cameras: CameraCount[];
  /** The most used first. */
  extensions: ExtensionCount[];
}

/**
 * How alike two photos or two videos must look to be shown as duplicates: only copies made smaller or saved again
 * (strict), also those cropped a little or edited (normal), also photos taken one after the other (loose), or none.
 */
export type SimilarDuplicates = "off" | "strict" | "normal" | "loose";

/** The duplicates found, for the page Duplicates. */
export interface DuplicateList {
  /** The newest first. */
  groups: DuplicateGroup[];
  /** What is still to compare: files to read, photos and videos to look at. */
  pending: number;
}

/** Files that are duplicates of each other: the same byte for byte, or photos or videos that look alike. */
export interface DuplicateGroup {
  /** Its members' smallest key, which names it while it stays. */
  key: number;
  /** Whether all its members are the same byte for byte. */
  identical: boolean;
  /** The one to keep, as suggested: the most pixels, the largest file, the most details, the one found first. */
  keep: number;
  members: DuplicateMember[];
}

/** An item or a file of a group of duplicates. */
export interface DuplicateMember {
  /** An item by its id, a file by its id made negative, as a selection holds them. */
  key: number;
  itemKind: ItemKind | null;
  fileKind: FileKind | null;
  name: string;
  folderId: number;
  /** The folder's whole path. */
  folder: string;
  sizeBytes: number;
  modifiedAt: string;
  addedAt: string;
  stamp: number;
  width: number | null;
  height: number | null;
  durationMs: number | null;
  format: string | null;
  /** An item's date taken, the wall clock where it was taken. */
  takenLocal: string | null;
  camera: string | null;
  /** How many facts its own metadata tells: the camera, the exposure, the place, a date taken of its own. */
  details: number;
  /** How many albums of one's own it is in. */
  albums: number;
}

/** What to do with a group: the members to keep, those to move to the Recycle Bin. One kept joins the others' albums. */
export interface DuplicateResolution {
  keep: number[];
  recycle: number[];
}

/** What resolving duplicates did. */
export interface DuplicateOutcome {
  groups: number;
  recycled: number;
  failed: number;
}
