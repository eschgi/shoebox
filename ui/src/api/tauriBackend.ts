// The backend in Shoebox's window: the app's commands over Tauri's IPC.

import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Backend, ExplorerDrag } from "./backend";
import type { IndexStatus, LibraryChange, ReceiveStatus, TransferProgress, VideoPreparation } from "./types";

/** The window's drag and drop of files from Explorer (`explorer-drag`, the pointer in the window's physical pixels and
 * the keys held), the pointer in the page's pixels. */
function explorerDrag(listener: (drag: ExplorerDrag) => void): () => void {
  let count = 0;
  return subscribe<ExplorerDrag>("explorer-drag", (drag) => {
    if (drag.kind === "enter") {
      count = drag.count;
    }
    const scale = window.devicePixelRatio || 1;
    listener({ ...drag, count: drag.count || count, x: drag.x / scale, y: drag.y / scale });
  });
}

function subscribe<T>(event: string, listener: (payload: T) => void): () => void {
  let stop: (() => void) | undefined;
  let stopped = false;
  void listen<T>(event, (message) => listener(message.payload)).then((unlisten) => {
    if (stopped) {
      unlisten();
    } else {
      stop = unlisten;
    }
  });
  return () => {
    stopped = true;
    stop?.();
  };
}

export const tauriBackend: Backend = {
  systemInfo: () => invoke("system_info"),

  settings: () => invoke("settings"),
  setSettings: (patch) => invoke("set_settings", { patch }),

  libraryFolders: () => invoke("library_folders"),
  pickFolder: () => invoke("pick_folder"),
  addLibraryFolders: (paths) => invoke("add_library_folders", { paths }),
  removeLibraryFolder: (id) => invoke("remove_library_folder", { id }),
  rescanLibraryFolder: (id) => invoke("rescan_library_folder", { id }),
  countFolder: (path) => invoke("count_folder", { path }),

  indexStatus: () => invoke("index_status"),
  pauseIndexing: (paused) => invoke("pause_indexing", { paused }),

  timeline: (query) => invoke("timeline", { query }),
  itemDetails: (id) => invoke("item_details", { id }),
  takenPlan: (itemIds) => invoke("taken_plan", { itemIds }),
  changeTaken: (itemIds, change) => invoke("change_taken", { itemIds, change }),
  putBackTaken: (itemIds) => invoke("put_back_taken", { itemIds }),
  rotate: (itemIds, quarterTurns) => invoke("rotate", { itemIds, quarterTurns }),

  albums: () => invoke("albums"),
  createAlbum: (name, itemIds) => invoke("create_album", { name, itemIds }),
  addToAlbum: (albumId, itemIds) => invoke("add_to_album", { albumId, itemIds }),
  removeFromAlbum: (albumId, itemIds) => invoke("remove_from_album", { albumId, itemIds }),
  renameAlbum: (albumId, name) => invoke("rename_album", { albumId, name }),
  deleteAlbum: (albumId) => invoke("delete_album", { albumId }),
  hideFolderAlbum: (folderId, hidden) => invoke("hide_folder_album", { folderId, hidden }),

  copyTo: (selection, destination, transfer) =>
    invoke("copy_to", { selection, destination: destination ?? null, transfer: transfer ?? null }),
  moveTo: (selection, destination, transfer) =>
    invoke("move_to", { selection, destination: destination ?? null, transfer: transfer ?? null }),
  dragOut: (selection, moving) => invoke("drag_out", { selection, moving }),
  copyDropped: (folderId, transfer) => invoke("copy_dropped", { folderId, transfer: transfer ?? null }),
  moveDropped: (folderId, transfer) => invoke("move_dropped", { folderId, transfer: transfer ?? null }),
  stopTransfer: (transfer) => invoke("stop_transfer", { transfer }),
  moveToRecycleBin: (selection) => invoke("move_to_recycle_bin", { selection }),
  rename: (target, name) => invoke("rename", { target, name }),
  createFolder: (parentId, name) => invoke("create_folder", { parentId, name }),
  folders: () => invoke("folders"),
  revealInExplorer: (itemId) => invoke("reveal_in_explorer", { itemId }),
  openInDefaultApp: (itemId) => invoke("open_in_default_app", { itemId }),
  revealFolder: (folderId) => invoke("reveal_folder", { folderId }),
  openFile: (fileId) => invoke("open_file", { fileId }),
  revealFile: (fileId) => invoke("reveal_file", { fileId }),

  videoInfo: (id) => invoke("video_info", { id }),
  prepareVideo: (id) => invoke("prepare_video", { id }),
  cancelVideoPreparation: (id) => invoke("cancel_video_preparation", { id }),
  videoCache: () => invoke("video_cache"),
  clearVideoCache: () => invoke("clear_video_cache"),
  // The JPEG as the request's body, so that a frame of 4K is not sent as JSON.
  saveVideoFrame: (id, positionMs, jpeg) =>
    invoke("save_video_frame", jpeg, {
      headers: { "item-id": String(id), "position-ms": String(Math.max(0, Math.round(positionMs))) },
    }),
  openCodecPage: (codec) => invoke("open_codec_page", { codec }),

  thumbnailCache: () => invoke("thumbnail_cache"),
  clearThumbnails: () => invoke("clear_thumbnails"),
  openDataFolder: () => invoke("open_data_folder"),
  openLicenses: () => invoke("open_licenses"),

  showWindow: () => getCurrentWindow().show(),
  setWindowTheme: (theme) => getCurrentWindow().setTheme(theme),
  setFullscreen: (fullscreen) => getCurrentWindow().setFullscreen(fullscreen),

  thumbnailUrl: (id, stamp, size) => `${convertFileSrc(String(id), "thumb")}?size=${size}&v=${stamp}`,
  // The id after `file/`, added on its own: convertFileSrc would encode the slash.
  fileThumbnailUrl: (fileId, stamp, size) => `${convertFileSrc("file", "thumb")}/${fileId}?size=${size}&v=${stamp}`,
  // The asset protocol reads the path alone and passes over the stamp.
  originalUrl: (path, stamp) => (stamp === undefined ? convertFileSrc(path) : `${convertFileSrc(path)}?v=${stamp}`),

  receiveStatus: () => invoke("receive_status"),
  setReceiving: (on) => invoke("set_receiving", { on }),
  setReceivePassword: (password) => invoke("set_receive_password", { password }),
  pickReceiveFolder: () => invoke("pick_receive_folder"),
  openReceiveFolder: () => invoke("open_receive_folder"),
  pickReceiveFilesFolder: () => invoke("pick_receive_files_folder"),
  openFilesFolder: () => invoke("open_files_folder"),
  openReceived: (id) => invoke("open_received", { id }),

  search: (query) => invoke("search", { query }),
  searchOverview: () => invoke("search_overview"),
  duplicates: () => invoke("duplicates"),
  resolveDuplicates: (resolutions) => invoke("resolve_duplicates", { resolutions }),
  keepDuplicates: (groups) => invoke("keep_duplicates", { groups }),
  hideWindow: () => invoke("hide_window"),
  quit: () => invoke("quit"),
  startupState: () => invoke("startup_state"),
  setStartWithWindows: (on) => invoke("set_start_with_windows", { on }),

  onIndexStatus: (listener) => subscribe<IndexStatus>("index-status", listener),
  onLibraryChanged: (listener) => subscribe<LibraryChange>("library-changed", listener),
  onReceiveStatus: (listener) => subscribe<ReceiveStatus>("receive-status", listener),
  onVideoProgress: (listener) => subscribe<VideoPreparation>("video-progress", listener),
  onTransferProgress: (listener) =>
    subscribe<{ id: number; progress: TransferProgress }>("transfer-progress", (event) =>
      listener(event.id, event.progress),
    ),
  onExplorerDrag: explorerDrag,
  onCloseRequested: (listener) => subscribe<null>("close-requested", () => listener()),
};
