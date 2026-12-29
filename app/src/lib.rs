//! Shoebox's app: the window, the commands and events the UI uses, and the protocol that serves thumbnails. The library
//! itself is shoebox-core's; this crate opens it, hands it to the UI and closes it at exit.

mod autostart;
mod commands;
mod data_dir;
mod error;
mod navigation;
mod platform;
mod receiving;
mod startup;
mod system_info;
mod thumbnail_protocol;
mod transfers;
mod tray;
mod words;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use shoebox_core::{EventSink, Library, LibraryEvent, ReceiveState, ReceiveStatus};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, RunEvent, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

/// What every command reaches: the library and the folder its data lives in.
pub(crate) struct AppState {
    pub library: Library,
    pub data_dir: PathBuf,
    /// The copies and moves the UI follows and may stop, and what was last dropped from Explorer.
    pub transfers: Arc<transfers::Transfers>,
}

/// The events the UI listens to (`ui/src/api/tauriBackend.ts`).
const INDEX_STATUS_EVENT: &str = "index-status";
const LIBRARY_CHANGED_EVENT: &str = "library-changed";
const RECEIVE_STATUS_EVENT: &str = "receive-status";
const VIDEO_PROGRESS_EVENT: &str = "video-progress";
/// The window was closed the first time while Shoebox stays in the notification area: the UI says so, once.
const CLOSE_REQUESTED_EVENT: &str = "close-requested";
/// Files and folders dragged from Explorer over the window: where, how many, and the keys held, which the WebView is
/// not told while Explorer drags.
const EXPLORER_DRAG_EVENT: &str = "explorer-drag";

/// The argument `install.ps1` and `uninstall.ps1` start Shoebox with to end the one running: closing its window only
/// hides it in the notification area.
const QUIT_ARGUMENT: &str = "--quit";
/// How long the window waits for the UI to show it (`showWindow`) before it shows itself, so that a UI that failed to
/// start still shows something rather than nothing at all.
const SHOW_WINDOW_FALLBACK: Duration = Duration::from_secs(5);
/// How long a Shoebox started with Windows leaves the PC to the sign-in before it indexes, unless its window opens
/// first.
const BACKGROUND_INDEXING_DELAY: Duration = Duration::from_secs(90);

/// Set while the window is being made, so that two quick asks for it make one.
static MAKING_WINDOW: AtomicBool = AtomicBool::new(false);

pub fn run() {
    let context = tauri::generate_context!();
    if asks_to_quit(std::env::args().skip(1)) {
        quit_running_shoebox(context);
        return;
    }
    let background = asks_for_background(std::env::args().skip(1));
    let data_dir = match data_dir::resolve() {
        Ok(data_dir) => data_dir,
        Err(error) => {
            startup::report_failure(&error, None);
            return;
        }
    };

    let mut builder = tauri::Builder::default();
    // A development build runs beside an installed Shoebox: it keeps data of its own (`data_dir`), and two instances
    // are allowed.
    if !cfg!(debug_assertions) {
        builder = builder.plugin(tauri_plugin_single_instance::init(
            |app, arguments, _working_directory| {
                if asks_to_quit(arguments.iter().skip(1).cloned()) {
                    log::info!("Shoebox was asked to quit");
                    app.exit(0);
                } else if !asks_for_background(arguments.into_iter().skip(1)) {
                    // Started again by the user, it shows itself; started again by Windows, it is running already.
                    show_main_window(app);
                }
            },
        ));
    }
    let setup_data_dir = data_dir.clone();
    let app = builder
        .plugin(logging(&data_dir))
        .register_asynchronous_uri_scheme_protocol("thumb", thumbnail_protocol::handle)
        .invoke_handler(tauri::generate_handler![
            commands::system_info,
            commands::settings,
            commands::set_settings,
            commands::library_folders,
            commands::pick_folder,
            commands::add_library_folders,
            commands::remove_library_folder,
            commands::rescan_library_folder,
            commands::count_folder,
            commands::index_status,
            commands::pause_indexing,
            commands::timeline,
            commands::item_details,
            commands::taken_plan,
            commands::change_taken,
            commands::put_back_taken,
            commands::rotate,
            commands::albums,
            commands::create_album,
            commands::add_to_album,
            commands::remove_from_album,
            commands::rename_album,
            commands::delete_album,
            commands::hide_folder_album,
            commands::copy_to,
            commands::move_to,
            commands::copy_dropped,
            commands::drag_out,
            commands::move_dropped,
            commands::stop_transfer,
            commands::move_to_recycle_bin,
            commands::rename,
            commands::create_folder,
            commands::folders,
            commands::reveal_folder,
            commands::reveal_in_explorer,
            commands::open_in_default_app,
            commands::video_info,
            commands::prepare_video,
            commands::cancel_video_preparation,
            commands::video_cache,
            commands::clear_video_cache,
            commands::save_video_frame,
            commands::open_codec_page,
            commands::thumbnail_cache,
            commands::clear_thumbnails,
            commands::open_data_folder,
            commands::open_licenses,
            commands::receive_status,
            commands::set_receiving,
            commands::set_receive_password,
            commands::pick_receive_folder,
            commands::open_receive_folder,
            commands::pick_receive_files_folder,
            commands::open_files_folder,
            commands::open_received,
            commands::open_file,
            commands::reveal_file,
            commands::search,
            commands::search_overview,
            commands::duplicates,
            commands::resolve_duplicates,
            commands::keep_duplicates,
            commands::hide_window,
            commands::quit,
            commands::startup_state,
            commands::set_start_with_windows,
        ])
        .setup(move |app| {
            // Tauri panics on a setup that fails; Shoebox says why and ends instead.
            if let Err(error) = setup(app, setup_data_dir.clone(), background) {
                log::error!("Shoebox could not start: {error}");
                startup::report_failure(&error.to_string(), Some(&setup_data_dir));
                std::process::exit(1);
            }
            Ok(())
        })
        .build(context);

    match app {
        Ok(app) => app.run(|app, event| {
            if let RunEvent::Exit = event
                && let Some(state) = app.try_state::<AppState>()
            {
                log::info!("Shoebox is closing");
                state.library.stop();
            }
        }),
        Err(error) => {
            log::error!("Shoebox could not start: {error}");
            startup::report_failure(&error.to_string(), Some(&data_dir));
        }
    }
}

/// Whether Shoebox was started to end the one running (`--quit`) rather than to show it.
fn asks_to_quit(mut arguments: impl Iterator<Item = String>) -> bool {
    arguments.any(|argument| argument == QUIT_ARGUMENT)
}

/// Whether Windows started Shoebox at sign-in (`--background`): in the notification area, without its window.
fn asks_for_background(mut arguments: impl Iterator<Item = String>) -> bool {
    arguments.any(|argument| argument == autostart::BACKGROUND_ARGUMENT)
}

/// `Shoebox.exe --quit`: with a Shoebox running, the single instance hands it the arguments while `build` sets up the
/// plugins, and ends this process there, before it opens a window or the library; with none running, there is nothing
/// to end. A development build runs no single instance, so it has nobody to ask.
fn quit_running_shoebox(context: tauri::Context<tauri::Wry>) {
    if cfg!(debug_assertions) {
        return;
    }
    if let Err(error) = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .build(context)
    {
        eprintln!("Shoebox could not ask the one running to quit: {error}");
    }
}

fn setup(app: &mut tauri::App, data_dir: PathBuf, background: bool) -> Result<(), Box<dyn std::error::Error>> {
    log_panics();
    log::info!(
        "Shoebox {} starting{}, its data in {}",
        app.package_info().version,
        if background { " in the background" } else { "" },
        data_dir.display()
    );

    let handle = app.handle().clone();
    let events: EventSink = Arc::new(move |event| forward(&handle, event));
    let library = Library::open(&data_dir, events)?;
    let settings = library.settings()?;
    library.configure_receiving(receiving::setup(app.handle(), &settings.language));
    match library.library_folders() {
        Ok(folders) => {
            for folder in folders {
                allow_originals(app.handle(), Path::new(&folder.path));
            }
        }
        Err(error) => log::warn!("the library folders could not be read: {error}"),
    }
    // The copies of videos converted for the WebView, which it plays as it plays the originals.
    allow_originals(app.handle(), &library.converted_videos_dir());

    app.manage(thumbnail_protocol::ThumbnailServer::start(library.clone()));
    app.manage(AppState {
        library: library.clone(),
        data_dir: data_dir.clone(),
        transfers: Arc::default(),
    });

    if let Some(tray) = tray::create(app.handle(), &settings.language) {
        app.manage(tray);
    } else if background {
        log::warn!("started in the background without an icon in the notification area: starting Shoebox shows it");
    }

    if background {
        // Started with Windows: no window, and the WebView with it, until it is wanted (`show_main_window`). The
        // indexer leaves the PC to the sign-in for a while and then works at the system's background priority.
        library.set_quiet_indexing(true);
        let library = library.clone();
        std::thread::Builder::new()
            .name("index-after-sign-in".into())
            .spawn(move || {
                std::thread::sleep(BACKGROUND_INDEXING_DELAY);
                library.start();
            })?;
    } else {
        make_main_window(app.handle())?;
        library.start();
    }
    if settings.receive_at_start {
        let app = app.handle().clone();
        std::thread::Builder::new()
            .name("receive-at-start".into())
            .spawn(move || set_receiving(&app, &library, true))?;
    }
    Ok(())
}

/// Starts or stops receiving from phones, and lets the WebView show the files that arrive.
pub(crate) fn set_receiving(app: &AppHandle, library: &Library, on: bool) -> Option<ReceiveStatus> {
    match library.set_receiving(on) {
        Ok(status) => {
            if status.state == ReceiveState::On {
                allow_originals(app, Path::new(&status.folder));
            }
            Some(status)
        }
        Err(error) => {
            log::warn!(
                "receiving could not be turned {}: {error}",
                if on { "on" } else { "off" }
            );
            None
        }
    }
}

/// Whether closing the window leaves Shoebox running in the notification area. The window hides, and the first time
/// the UI says so instead (`close-requested`) and hides it itself.
fn keeps_running(app: &AppHandle) -> bool {
    if app.try_state::<tray::Tray>().is_none() {
        return false;
    }
    let Some(settings) = app
        .try_state::<AppState>()
        .and_then(|state| state.library.settings().ok())
    else {
        return false;
    };
    if !settings.stay_in_tray {
        return false;
    }
    if settings.close_hint_shown {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.hide();
        }
    } else if let Err(error) = app.emit(CLOSE_REQUESTED_EVENT, ()) {
        log::warn!("the window could not be asked to close: {error}");
        return false;
    }
    true
}

/// The log: `logs\shoebox.log` in the data folder, a few files of a megabyte kept; the console too in a development
/// build.
fn logging(data_dir: &Path) -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let mut builder = tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::Folder {
            path: data_dir.join("logs"),
            file_name: Some("shoebox".into()),
        }))
        .max_file_size(1_000_000)
        .rotation_strategy(RotationStrategy::KeepSome(3))
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .level(log::LevelFilter::Warn)
        .level_for("shoebox_core", log::LevelFilter::Info)
        .level_for("shoebox_app", log::LevelFilter::Info);
    if cfg!(debug_assertions) {
        builder = builder
            .target(Target::new(TargetKind::Stdout))
            .level_for("shoebox_core", log::LevelFilter::Debug)
            .level_for("shoebox_app", log::LevelFilter::Debug);
    }
    builder.build()
}

/// A panic is written to the log too: a release build has no console to print it to.
fn log_panics() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("{info}");
        print(info);
    }));
}

/// Passes what the library tells on to the UI.
fn forward(app: &AppHandle, event: LibraryEvent) {
    let sent = match event {
        LibraryEvent::Status(status) => app.emit(INDEX_STATUS_EVENT, status),
        LibraryEvent::Changed(change) => app.emit(LIBRARY_CHANGED_EVENT, change),
        LibraryEvent::Receive(status) => {
            if let Some(tray) = app.try_state::<tray::Tray>() {
                tray.show_receiving(status.state == ReceiveState::On);
            }
            app.emit(RECEIVE_STATUS_EVENT, status)
        }
        LibraryEvent::Video(preparation) => app.emit(VIDEO_PROGRESS_EVENT, preparation),
    };
    if let Err(error) = sent {
        log::warn!("an event could not be sent to the window: {error}");
    }
}

/// Lets the asset protocol serve the originals in a library folder and all its subfolders, the WebView's way to show a
/// photo and play a video; and the converted copies of videos in the data folder. Nothing else is served. The folder is allowed as given and, should
/// it reach elsewhere through a link, as it resolves, since the protocol resolves what it is asked for.
pub(crate) fn allow_originals(app: &AppHandle, folder: &Path) {
    let scope = app.asset_protocol_scope();
    if let Err(error) = scope.allow_directory(folder, true) {
        log::warn!("the asset protocol cannot serve {}: {error}", folder.display());
    }
    if let Ok(resolved) = std::fs::canonicalize(folder)
        && resolved != folder
    {
        let _ = scope.allow_directory(&resolved, true);
    }
}

/// Brings the window back to the front: for a second start of Shoebox, and from the notification area. Started with
/// Windows, Shoebox makes its window the first time it is wanted, and the indexer works at the normal priority from
/// then on, at once if it was still waiting for the sign-in to settle.
pub(crate) fn show_main_window(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.library.set_quiet_indexing(false);
        state.library.start();
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    if MAKING_WINDOW.swap(true, Ordering::SeqCst) {
        return;
    }
    // Made on a thread of its own: on Windows a WebView cannot be made while the main loop handles an event, which is
    // where the notification area's clicks and a second start arrive. The UI shows the window once it has drawn it.
    let app = app.clone();
    let made = std::thread::Builder::new().name("make-window".into()).spawn(move || {
        if let Err(error) = make_main_window(&app) {
            log::error!("the window could not be made: {error}");
        }
        MAKING_WINDOW.store(false, Ordering::SeqCst);
    });
    if let Err(error) = made {
        log::error!("the window could not be made: {error}");
        MAKING_WINDOW.store(false, Ordering::SeqCst);
    }
}

/// Files and folders dragged from Explorer over the window, for the UI: the pointer in the window's physical pixels.
#[derive(Debug, Clone, serde::Serialize)]
struct ExplorerDrag {
    kind: &'static str,
    x: f64,
    y: f64,
    /// How many, at `enter` and `drop`; 0 otherwise.
    count: usize,
    keys: platform::Keys,
}

impl ExplorerDrag {
    fn of(drag: &DragDropEvent, keys: platform::Keys) -> ExplorerDrag {
        let (kind, position, count) = match drag {
            DragDropEvent::Enter { paths, position } => ("enter", Some(position), paths.len()),
            DragDropEvent::Over { position } => ("over", Some(position), 0),
            DragDropEvent::Drop { paths, position } => ("drop", Some(position), paths.len()),
            _ => ("leave", None, 0),
        };
        ExplorerDrag {
            kind,
            x: position.map_or(0.0, |position| position.x),
            y: position.map_or(0.0, |position| position.y),
            count,
            keys,
        }
    }
}

/// Makes the window from `tauri.conf.json`'s `main`, hidden until the UI shows it, with the WebView's data in the data
/// folder.
fn make_main_window(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.state::<AppState>().data_dir.clone();
    let window_config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
        .ok_or("tauri.conf.json declares no window `main`")?
        .clone();
    let dev_url = app.config().build.dev_url.clone();
    let window = WebviewWindowBuilder::from_config(app, &window_config)?
        // The WebView keeps its cache and storage beside the library, so that a portable Shoebox writes nothing to the
        // profile and an uninstall that removes the data leaves nothing behind.
        .data_directory(data_dir.join("webview"))
        // F5, Ctrl+R, Ctrl+P and Ctrl+F are the browser's and do nothing useful in Shoebox; a development build keeps
        // them for reloading.
        .browser_accelerator_keys(cfg!(debug_assertions))
        .general_autofill_enabled(false)
        // The window shows Shoebox's own pages alone; a map link opens in the browser.
        .on_navigation(move |url| navigation::navigation(url, dev_url.as_ref()))
        .on_new_window(navigation::new_window)
        .build()?;

    let handle = app.clone();
    #[cfg(windows)]
    let main = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } if keeps_running(&handle) => api.prevent_close(),
        #[cfg(windows)]
        WindowEvent::Resized(size) => keep_page_short_of_the_screen(&main, *size),
        // Files and folders dragged from Explorer: the UI follows them with the keys held, and once they are dropped
        // says which folder they go into and whether they are copied there or moved (`copy_dropped`, `move_dropped`).
        WindowEvent::DragDrop(drag) => {
            if let DragDropEvent::Drop { paths, .. } = drag
                && let Some(state) = handle.try_state::<AppState>()
            {
                state.transfers.dropped(paths.clone());
            }
            let _ = handle.emit(EXPLORER_DRAG_EVENT, ExplorerDrag::of(drag, platform::keys_held()));
        }
        _ => {}
    });

    std::thread::Builder::new()
        .name("show-window-fallback".into())
        .spawn(move || {
            std::thread::sleep(SHOW_WINDOW_FALLBACK);
            if !window.is_visible().unwrap_or(true) {
                log::warn!("the UI did not show the window within {SHOW_WINDOW_FALLBACK:?}; showing it");
                let _ = window.show();
            }
        })?;
    Ok(())
}

/// In full screen the page stops one pixel short of the screen's bottom edge, where the window's own dark background
/// shows. Over a page that fills the whole screen, AMD's Radeon drivers since 26.9.2 freeze the pointer on screen (the
/// screen is then the page's alone, flipped to the display without Windows composing it): it stood still in the viewer's
/// full screen and in a slideshow until Esc, while the page went on. wry sizes the page to the window again at every
/// change of size, so this follows each one.
#[cfg(windows)]
fn keep_page_short_of_the_screen(window: &tauri::WebviewWindow, size: tauri::PhysicalSize<u32>) {
    if size.height <= 1 || !window.is_fullscreen().unwrap_or(false) {
        return;
    }
    let bounds = tauri::Rect {
        position: tauri::PhysicalPosition::new(0, 0).into(),
        size: tauri::PhysicalSize::new(size.width, size.height - 1).into(),
    };
    if let Err(error) = AsRef::<tauri::Webview>::as_ref(window).set_bounds(bounds) {
        log::warn!("could not keep the page short of the screen in full screen: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter().map(|argument| argument.to_string())
    }

    #[test]
    fn tells_the_ui_of_a_drag_from_explorer_with_the_keys_held() {
        let keys = platform::Keys {
            ctrl: true,
            ..platform::Keys::default()
        };
        let position = tauri::PhysicalPosition::new(120.0, 80.0);
        let paths = vec![PathBuf::from("a.jpg"), PathBuf::from("b.pdf")];
        let drop = ExplorerDrag::of(
            &DragDropEvent::Drop {
                paths: paths.clone(),
                position,
            },
            keys,
        );
        assert_eq!(
            (drop.kind, drop.x, drop.y, drop.count, drop.keys),
            ("drop", 120.0, 80.0, 2, keys)
        );
        let over = ExplorerDrag::of(&DragDropEvent::Over { position }, keys);
        assert_eq!((over.kind, over.count), ("over", 0));
        let leave = ExplorerDrag::of(&DragDropEvent::Leave, platform::Keys::default());
        assert_eq!((leave.kind, leave.x, leave.keys.ctrl), ("leave", 0.0, false));
        let json = serde_json::to_value(&drop).unwrap();
        assert_eq!(
            json["keys"],
            serde_json::json!({ "ctrl": true, "shift": false, "alt": false })
        );
    }

    #[test]
    fn starts_in_the_background_only_when_windows_asks() {
        assert!(asks_for_background(arguments(&["--background"])));
        assert!(!asks_for_background(arguments(&[])));
        assert!(!asks_for_background(arguments(&["--quit"])));
    }

    #[test]
    fn quits_only_when_asked_to() {
        assert!(asks_to_quit(arguments(&["--quit"])));
        assert!(asks_to_quit(arguments(&["--verbose", "--quit"])));
        assert!(!asks_to_quit(arguments(&[])));
        assert!(!asks_to_quit(arguments(&["--quiet", "C:\\Pictures\\--quit"])));
    }
}
