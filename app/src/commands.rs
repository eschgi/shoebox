//! The commands the UI calls (`ui/src/api/tauriBackend.ts`), JSON in and out. Each runs the library's work on a thread
//! of the blocking pool, so that neither the window nor the async runtime waits on SQLite or the disk.

use std::path::{Path, PathBuf};

use shoebox_core::{
    AlbumList, AlbumSummary, CacheInfo, CopyReport, DuplicateList, DuplicateOutcome, DuplicateResolution, ErrorCode,
    FolderCount, FolderNode, IndexStatus, ItemDetails, Library, LibraryFolderInfo, MissingCodec, MoveReport,
    ReceiveState, ReceiveStatus, RotateReport, SavedFrame, SearchOverview, SearchQuery, SearchResults, Selection,
    Settings, SettingsPatch, SystemInfo, TakenChange, TakenPlanItem, TakenReport, Target, Timeline, TimelineQuery,
    VideoCacheInfo, VideoInfo, VideoPreparation,
};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::AppState;
use crate::autostart::{self, StartupState};
use crate::error::CommandError;

type CommandResult<T> = Result<T, CommandError>;

/// The file beside the program that lists the open-source components it ships and their licenses (`LICENSES.txt` in
/// the release ZIP, `docs/installation.md`).
const LICENSES_FILE: &str = "LICENSES.txt";

/// Runs blocking work on the blocking pool and waits for it.
async fn blocking<T, F>(work: F) -> CommandResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> CommandResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(CommandError::other)?
}

/// Runs the library's work on the blocking pool.
async fn with_library<T, F>(state: &State<'_, AppState>, work: F) -> CommandResult<T>
where
    T: Send + 'static,
    F: FnOnce(&Library) -> shoebox_core::Result<T> + Send + 'static,
{
    let library = state.library.clone();
    blocking(move || work(&library).map_err(CommandError::from)).await
}

/// The system's folder picker, over the window; `None` when the user cancels it.
async fn pick_a_folder(window: &WebviewWindow) -> Option<PathBuf> {
    let picked = rfd::AsyncFileDialog::new().set_parent(window).pick_folder().await;
    picked.map(|folder| folder.path().to_path_buf())
}

/// The folder an operation goes to: the one the UI chose among the library's, else one the user picks now.
async fn destination_of(window: &WebviewWindow, destination: Option<String>) -> Option<PathBuf> {
    match destination {
        Some(destination) => Some(PathBuf::from(destination)),
        None => pick_a_folder(window).await,
    }
}

#[tauri::command]
pub async fn system_info(app: AppHandle, state: State<'_, AppState>) -> CommandResult<SystemInfo> {
    let version = app.package_info().version.to_string();
    let data_dir = state.data_dir.clone();
    blocking(move || Ok(crate::system_info::collect(version, &data_dir))).await
}

/// Whether Shoebox starts with Windows, and whether this Shoebox can.
#[tauri::command]
pub async fn startup_state() -> CommandResult<StartupState> {
    blocking(|| Ok(autostart::state())).await
}

#[tauri::command]
pub async fn set_start_with_windows(on: bool) -> CommandResult<StartupState> {
    blocking(move || autostart::set(on).map_err(CommandError::other)).await
}

#[tauri::command]
pub async fn settings(state: State<'_, AppState>) -> CommandResult<Settings> {
    with_library(&state, |library| library.settings()).await
}

#[tauri::command]
pub async fn set_settings(app: AppHandle, state: State<'_, AppState>, patch: SettingsPatch) -> CommandResult<Settings> {
    let language_changed = patch.language.is_some();
    let settings = with_library(&state, move |library| library.update_settings(patch)).await?;
    if language_changed && let Some(tray) = app.try_state::<crate::tray::Tray>() {
        let receiving = state.library.receive_status().state == ReceiveState::On;
        tray.set_language(&settings.language, receiving);
    }
    Ok(settings)
}

#[tauri::command]
pub async fn library_folders(state: State<'_, AppState>) -> CommandResult<Vec<LibraryFolderInfo>> {
    with_library(&state, |library| library.library_folders()).await
}

#[tauri::command]
pub async fn pick_folder(window: WebviewWindow) -> CommandResult<Option<String>> {
    Ok(pick_a_folder(&window)
        .await
        .map(|folder| folder.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn add_library_folders(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<PathBuf>,
) -> CommandResult<Vec<LibraryFolderInfo>> {
    // The originals become reachable before the scan finds the first of them.
    for path in &paths {
        crate::allow_originals(&app, path);
    }
    let folders = with_library(&state, move |library| library.add_library_folders(&paths)).await?;
    for folder in &folders {
        crate::allow_originals(&app, Path::new(&folder.path));
    }
    Ok(folders)
}

#[tauri::command]
pub async fn remove_library_folder(state: State<'_, AppState>, id: i64) -> CommandResult<()> {
    with_library(&state, move |library| library.remove_library_folder(id)).await
}

#[tauri::command]
pub async fn rescan_library_folder(state: State<'_, AppState>, id: Option<i64>) -> CommandResult<()> {
    with_library(&state, move |library| library.rescan(id)).await
}

#[tauri::command]
pub async fn count_folder(path: PathBuf) -> CommandResult<FolderCount> {
    blocking(move || Library::count_folder(&path).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn index_status(state: State<'_, AppState>) -> CommandResult<IndexStatus> {
    Ok(state.library.status())
}

#[tauri::command]
pub async fn pause_indexing(state: State<'_, AppState>, paused: bool) -> CommandResult<IndexStatus> {
    Ok(state.library.set_paused(paused))
}

#[tauri::command]
pub async fn timeline(state: State<'_, AppState>, query: TimelineQuery) -> CommandResult<Timeline> {
    with_library(&state, move |library| library.timeline(&query)).await
}

#[tauri::command]
pub async fn item_details(state: State<'_, AppState>, id: i64) -> CommandResult<ItemDetails> {
    with_library(&state, move |library| library.item_details(id)).await
}

/// The items of a change of the date taken, as its dialog lists them.
#[tauri::command]
pub async fn taken_plan(state: State<'_, AppState>, item_ids: Vec<i64>) -> CommandResult<Vec<TakenPlanItem>> {
    with_library(&state, move |library| library.taken_plan(&item_ids)).await
}

/// Changes the items' date taken: into the files that take it, else in Shoebox.
#[tauri::command]
pub async fn change_taken(
    state: State<'_, AppState>,
    item_ids: Vec<i64>,
    change: TakenChange,
) -> CommandResult<TakenReport> {
    with_library(&state, move |library| library.change_taken(&item_ids, &change)).await
}

/// Puts the items' date taken back as it was before its last change.
#[tauri::command]
pub async fn put_back_taken(state: State<'_, AppState>, item_ids: Vec<i64>) -> CommandResult<TakenReport> {
    with_library(&state, move |library| library.put_back_taken(&item_ids)).await
}

/// Turns photos by quarter turns, clockwise, or counter-clockwise below 0: in the files that take it, else in Shoebox.
#[tauri::command]
pub async fn rotate(state: State<'_, AppState>, item_ids: Vec<i64>, quarter_turns: i32) -> CommandResult<RotateReport> {
    with_library(&state, move |library| library.rotate(&item_ids, quarter_turns)).await
}

#[tauri::command]
pub async fn albums(state: State<'_, AppState>) -> CommandResult<AlbumList> {
    with_library(&state, |library| library.albums()).await
}

#[tauri::command]
pub async fn create_album(state: State<'_, AppState>, name: String, item_ids: Vec<i64>) -> CommandResult<AlbumSummary> {
    with_library(&state, move |library| library.create_album(&name, &item_ids)).await
}

#[tauri::command]
pub async fn add_to_album(
    state: State<'_, AppState>,
    album_id: i64,
    item_ids: Vec<i64>,
) -> CommandResult<AlbumSummary> {
    with_library(&state, move |library| library.add_to_album(album_id, &item_ids)).await
}

#[tauri::command]
pub async fn remove_from_album(state: State<'_, AppState>, album_id: i64, item_ids: Vec<i64>) -> CommandResult<()> {
    with_library(&state, move |library| library.remove_from_album(album_id, &item_ids)).await
}

#[tauri::command]
pub async fn rename_album(state: State<'_, AppState>, album_id: i64, name: String) -> CommandResult<AlbumSummary> {
    with_library(&state, move |library| library.rename_album(album_id, &name)).await
}

#[tauri::command]
pub async fn delete_album(state: State<'_, AppState>, album_id: i64) -> CommandResult<()> {
    with_library(&state, move |library| library.delete_album(album_id)).await
}

#[tauri::command]
pub async fn hide_folder_album(state: State<'_, AppState>, folder_id: i64, hidden: bool) -> CommandResult<()> {
    with_library(&state, move |library| {
        library.set_folder_album_hidden(folder_id, hidden)
    })
    .await
}

/// Copies items, files and folders into a folder of the library, or with none given one the user picks now; `None`
/// when the user cancels the picker. With a `transfer` id the UI follows it (`transfer-progress`) and may stop it.
#[tauri::command]
pub async fn copy_to(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    selection: Selection,
    destination: Option<String>,
    transfer: Option<u32>,
) -> CommandResult<Option<CopyReport>> {
    let Some(destination) = destination_of(&window, destination).await else {
        return Ok(None);
    };
    let transfers = state.transfers.clone();
    with_library(&state, move |library| {
        transfers.run(&app, transfer, |watch| {
            library.copy_to_watched(&selection, &destination, watch)
        })
    })
    .await
    .map(Some)
}

/// Moves items, files and folders into a folder of the library, or with none given one the user picks now; `None`
/// when the user cancels the picker. With a `transfer` id the UI follows it (`transfer-progress`) and may stop it.
#[tauri::command]
pub async fn move_to(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    selection: Selection,
    destination: Option<String>,
    transfer: Option<u32>,
) -> CommandResult<Option<MoveReport>> {
    let Some(destination) = destination_of(&window, destination).await else {
        return Ok(None);
    };
    let transfers = state.transfers.clone();
    with_library(&state, move |library| {
        transfers.run(&app, transfer, |watch| {
            library.move_to_watched(&selection, &destination, watch)
        })
    })
    .await
    .map(Some)
}

/// Copies what was last dropped onto the window from Explorer into a folder of the library, by its id: the paths are
/// the window's own, never the WebView's. With a `transfer` id the UI follows it and may stop it.
#[tauri::command]
pub async fn copy_dropped(
    app: AppHandle,
    state: State<'_, AppState>,
    folder_id: i64,
    transfer: Option<u32>,
) -> CommandResult<CopyReport> {
    let paths = state.transfers.take_dropped();
    if paths.is_empty() {
        return Err(shoebox_core::Error::NotFound("what was dropped".into()).into());
    }
    let transfers = state.transfers.clone();
    with_library(&state, move |library| {
        let destination = library.folder_path(folder_id)?;
        transfers.run(&app, transfer, |watch| {
            library.copy_paths_to(&paths, &destination, watch)
        })
    })
    .await
}

/// Moves what was last dropped onto the window from Explorer into a folder of the library, by its id, as
/// `copy_dropped` copies it: what the library knew keeps its rows, and a library folder stays where it is.
#[tauri::command]
pub async fn move_dropped(
    app: AppHandle,
    state: State<'_, AppState>,
    folder_id: i64,
    transfer: Option<u32>,
) -> CommandResult<MoveReport> {
    let paths = state.transfers.take_dropped();
    if paths.is_empty() {
        return Err(shoebox_core::Error::NotFound("what was dropped".into()).into());
    }
    let transfers = state.transfers.clone();
    with_library(&state, move |library| {
        let destination = library.folder_path(folder_id)?;
        transfers.run(&app, transfer, |watch| {
            library.move_paths_to(&paths, &destination, watch)
        })
    })
    .await
}

/// Drags a selection out of the window into Explorer, which copies it into the folder it is dropped on, or moves it
/// there when `moving`: the UI decides which from the settings and the key held as the pointer left the window. It
/// returns once it is dropped or the drag is cancelled. A library folder itself is never dragged out.
#[tauri::command]
pub async fn drag_out(
    window: WebviewWindow,
    state: State<'_, AppState>,
    selection: Selection,
    moving: bool,
) -> CommandResult<()> {
    let paths = with_library(&state, move |library| library.paths_of(&selection)).await?;
    if paths.is_empty() {
        return Err(shoebox_core::Error::NotFound("what was dragged".into()).into());
    }
    let handle = window_handle(&window)?;
    // The drag runs on the window's thread, in a loop of its own that keeps the window going until it ends.
    let (sender, receiver) = std::sync::mpsc::channel();
    window
        .run_on_main_thread(move || {
            let _ = sender.send(crate::platform::drag_out(handle, &paths, moving));
        })
        .map_err(CommandError::other)?;
    blocking(move || Ok(receiver.recv().map_err(CommandError::other)??)).await
}

/// The window's handle, as a number that can go to its thread.
fn window_handle(window: &WebviewWindow) -> CommandResult<isize> {
    #[cfg(windows)]
    {
        Ok(window.hwnd().map_err(CommandError::other)?.0 as isize)
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        Ok(0)
    }
}

/// Stops a copy or a move the UI started with this `transfer` id: it stops between files, and keeps what it did.
#[tauri::command]
pub async fn stop_transfer(state: State<'_, AppState>, transfer: u32) -> CommandResult<()> {
    state.transfers.stop(transfer);
    Ok(())
}

/// Moves items, files and folders to the Recycle Bin; returns how many went.
#[tauri::command]
pub async fn move_to_recycle_bin(state: State<'_, AppState>, selection: Selection) -> CommandResult<u32> {
    with_library(&state, move |library| library.recycle(&selection)).await
}

/// Renames an item, a file or a folder where it is; returns its name now.
#[tauri::command]
pub async fn rename(state: State<'_, AppState>, target: Target, name: String) -> CommandResult<String> {
    with_library(&state, move |library| library.rename(target, &name)).await
}

/// Makes a folder in a folder of the library.
#[tauri::command]
pub async fn create_folder(state: State<'_, AppState>, parent_id: i64, name: String) -> CommandResult<FolderNode> {
    with_library(&state, move |library| library.create_folder(parent_id, &name)).await
}

/// Every folder of the library folders, for the page Folders and where Copy to… and Move to… go.
#[tauri::command]
pub async fn folders(state: State<'_, AppState>) -> CommandResult<Vec<FolderNode>> {
    with_library(&state, |library| library.folders()).await
}

/// Shows a folder in Explorer, chosen in the folder it is in.
#[tauri::command]
pub async fn reveal_folder(state: State<'_, AppState>, folder_id: i64) -> CommandResult<()> {
    let path = with_library(&state, move |library| library.folder_path(folder_id)).await?;
    blocking(move || Ok(tauri_plugin_opener::reveal_item_in_dir(path)?)).await
}

#[tauri::command]
pub async fn reveal_in_explorer(state: State<'_, AppState>, item_id: i64) -> CommandResult<()> {
    let path = with_library(&state, move |library| library.item_path(item_id)).await?;
    blocking(move || Ok(tauri_plugin_opener::reveal_item_in_dir(path)?)).await
}

#[tauri::command]
pub async fn open_in_default_app(state: State<'_, AppState>, item_id: i64) -> CommandResult<()> {
    let path = with_library(&state, move |library| library.item_path(item_id)).await?;
    blocking(move || Ok(tauri_plugin_opener::open_path(path, None::<&str>)?)).await
}

#[tauri::command]
pub async fn video_info(state: State<'_, AppState>, id: i64) -> CommandResult<VideoInfo> {
    with_library(&state, move |library| library.video_info(id)).await
}

#[tauri::command]
pub async fn prepare_video(state: State<'_, AppState>, id: i64) -> CommandResult<VideoPreparation> {
    with_library(&state, move |library| library.prepare_video(id)).await
}

#[tauri::command]
pub async fn cancel_video_preparation(state: State<'_, AppState>, id: i64) -> CommandResult<()> {
    with_library(&state, move |library| {
        library.cancel_video_preparation(id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn video_cache(state: State<'_, AppState>) -> CommandResult<VideoCacheInfo> {
    with_library(&state, |library| Ok(library.video_cache())).await
}

#[tauri::command]
pub async fn clear_video_cache(state: State<'_, AppState>) -> CommandResult<()> {
    with_library(&state, |library| library.clear_video_cache()).await
}

/// Saves a frame of a video as a photo beside it. The JPEG comes as the request's body and the item and the moment in
/// its headers (`item-id`, `position-ms`), so that a frame of 4K is not sent as JSON.
#[tauri::command]
pub async fn save_video_frame(state: State<'_, AppState>, request: Request<'_>) -> CommandResult<SavedFrame> {
    let InvokeBody::Raw(jpeg) = request.body() else {
        return Err(CommandError::new(
            ErrorCode::Invalid,
            "the frame comes as the request's body",
        ));
    };
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|text| text.parse::<u64>().ok())
    };
    let (Some(id), Some(position_ms)) = (header("item-id"), header("position-ms")) else {
        return Err(CommandError::new(
            ErrorCode::Invalid,
            "the frame's item and moment are missing",
        ));
    };
    let id = i64::try_from(id).map_err(CommandError::other)?;
    let jpeg = jpeg.clone();
    with_library(&state, move |library| library.save_video_frame(id, position_ms, &jpeg)).await
}

/// Opens what lets Windows decode a video: the Microsoft Store at its extension, or, on a Windows N, Settings at its
/// optional features, where the Media Feature Pack is. Shoebox itself fetches nothing.
#[tauri::command]
pub async fn open_codec_page(codec: MissingCodec) -> CommandResult<()> {
    let page = match codec {
        MissingCodec::Hevc => "ms-windows-store://pdp/?ProductId=9NMZLZ57R3T7",
        MissingCodec::Av1 => "ms-windows-store://pdp/?ProductId=9MVZQVXJBQ9V",
        MissingCodec::Vp9 => "ms-windows-store://pdp/?ProductId=9N4D0MSMP0PT",
        MissingCodec::Mpeg2 => "ms-windows-store://pdp/?ProductId=9N95Q1ZZPMH4",
        MissingCodec::MediaFeaturePack => "ms-settings:optionalfeatures",
    };
    blocking(move || Ok(tauri_plugin_opener::open_url(page, None::<&str>)?)).await
}

#[tauri::command]
pub async fn thumbnail_cache(state: State<'_, AppState>) -> CommandResult<CacheInfo> {
    with_library(&state, |library| library.thumbnail_cache()).await
}

#[tauri::command]
pub async fn clear_thumbnails(state: State<'_, AppState>) -> CommandResult<()> {
    with_library(&state, |library| library.clear_thumbnails()).await
}

#[tauri::command]
pub async fn open_data_folder(state: State<'_, AppState>) -> CommandResult<()> {
    let data_dir = state.data_dir.clone();
    blocking(move || Ok(tauri_plugin_opener::open_path(data_dir, None::<&str>)?)).await
}

/// Opens `LICENSES.txt` beside the program in the default text editor. A development build has none.
#[tauri::command]
pub async fn open_licenses() -> CommandResult<()> {
    blocking(|| {
        let program = std::env::current_exe()?;
        let licenses = program
            .parent()
            .map(|folder| folder.join(LICENSES_FILE))
            .ok_or_else(|| CommandError::new(shoebox_core::ErrorCode::NotFound, "the program's folder is unknown"))?;
        Ok(tauri_plugin_opener::open_path(licenses, None::<&str>)?)
    })
    .await
}

#[tauri::command]
pub async fn receive_status(state: State<'_, AppState>) -> CommandResult<ReceiveStatus> {
    with_library(&state, |library| Ok(library.receive_status())).await
}

/// Starts or stops receiving from phones; a start that fails says why in the status.
#[tauri::command]
pub async fn set_receiving(app: AppHandle, state: State<'_, AppState>, on: bool) -> CommandResult<ReceiveStatus> {
    let library = state.library.clone();
    blocking(move || {
        let status = library.set_receiving(on)?;
        if status.state == ReceiveState::On {
            crate::allow_originals(&app, Path::new(&status.folder));
        }
        Ok(status)
    })
    .await
}

/// A password phones give before they send, or none.
#[tauri::command]
pub async fn set_receive_password(
    state: State<'_, AppState>,
    password: Option<String>,
) -> CommandResult<ReceiveStatus> {
    with_library(&state, move |library| library.set_receive_password(password.as_deref())).await
}

/// Asks for the upload folder; `None` when the user cancels the picker.
#[tauri::command]
pub async fn pick_receive_folder(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> CommandResult<Option<ReceiveStatus>> {
    let Some(folder) = pick_a_folder(&window).await else {
        return Ok(None);
    };
    let status = with_library(&state, move |library| library.set_receive_folder(&folder)).await?;
    if status.state == ReceiveState::On {
        crate::allow_originals(&app, Path::new(&status.folder));
    }
    Ok(Some(status))
}

/// Opens the upload folder in Explorer, making it when it is not there yet.
#[tauri::command]
pub async fn open_receive_folder(state: State<'_, AppState>) -> CommandResult<()> {
    let folder = with_library(&state, |library| Ok(library.receive_status().folder)).await?;
    blocking(move || {
        std::fs::create_dir_all(&folder)?;
        Ok(tauri_plugin_opener::open_path(folder, None::<&str>)?)
    })
    .await
}

/// Asks for the files folder, for every file that is no photo or video; `None` when the user cancels the picker.
#[tauri::command]
pub async fn pick_receive_files_folder(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> CommandResult<Option<ReceiveStatus>> {
    let Some(folder) = pick_a_folder(&window).await else {
        return Ok(None);
    };
    with_library(&state, move |library| library.set_receive_files_folder(&folder))
        .await
        .map(Some)
}

/// Opens the files folder in Explorer, making it when it is not there yet.
#[tauri::command]
pub async fn open_files_folder(state: State<'_, AppState>) -> CommandResult<()> {
    let folder = with_library(&state, |library| Ok(library.receive_status().files_folder)).await?;
    blocking(move || {
        std::fs::create_dir_all(&folder)?;
        Ok(tauri_plugin_opener::open_path(folder, None::<&str>)?)
    })
    .await
}

/// Opens a file a phone sent in its own program: a photo, a video, or a file of the files folder.
#[tauri::command]
pub async fn open_received(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    let path = with_library(&state, move |library| library.received_path(&id)).await?;
    blocking(move || Ok(tauri_plugin_opener::open_path(path, None::<&str>)?)).await
}

/// Opens a file that is no photo or video in its own program.
#[tauri::command]
pub async fn open_file(state: State<'_, AppState>, file_id: i64) -> CommandResult<()> {
    let path = with_library(&state, move |library| library.file_path(file_id)).await?;
    blocking(move || Ok(tauri_plugin_opener::open_path(path, None::<&str>)?)).await
}

/// Shows a file that is no photo or video in Explorer, chosen in its folder.
#[tauri::command]
pub async fn reveal_file(state: State<'_, AppState>, file_id: i64) -> CommandResult<()> {
    let path = with_library(&state, move |library| library.file_path(file_id)).await?;
    blocking(move || Ok(tauri_plugin_opener::reveal_item_in_dir(path)?)).await
}

#[tauri::command]
pub async fn search(state: State<'_, AppState>, query: SearchQuery) -> CommandResult<SearchResults> {
    with_library(&state, move |library| library.search(&query)).await
}

#[tauri::command]
pub async fn search_overview(state: State<'_, AppState>) -> CommandResult<SearchOverview> {
    with_library(&state, |library| library.search_overview()).await
}

/// The groups of duplicates, and how much is still to compare.
#[tauri::command]
pub async fn duplicates(state: State<'_, AppState>) -> CommandResult<DuplicateList> {
    with_library(&state, |library| library.duplicates()).await
}

/// Resolves groups of duplicates: what is to go goes to the Recycle Bin, and one kept joins the others' albums.
#[tauri::command]
pub async fn resolve_duplicates(
    state: State<'_, AppState>,
    resolutions: Vec<DuplicateResolution>,
) -> CommandResult<DuplicateOutcome> {
    with_library(&state, move |library| library.resolve_duplicates(&resolutions)).await
}

/// Keeps every member of each group, by their keys: they are not shown together again.
#[tauri::command]
pub async fn keep_duplicates(state: State<'_, AppState>, groups: Vec<Vec<i64>>) -> CommandResult<()> {
    with_library(&state, move |library| library.keep_duplicates(&groups)).await
}

/// Hides the window: Shoebox goes on in the notification area.
#[tauri::command]
pub async fn hide_window(window: WebviewWindow) -> CommandResult<()> {
    window.hide().map_err(CommandError::other)
}

#[tauri::command]
pub async fn quit(app: AppHandle) -> CommandResult<()> {
    app.exit(0);
    Ok(())
}
