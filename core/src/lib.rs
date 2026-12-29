//! shoebox-core: Shoebox's library without a UI.
//!
//! The library keeps the folders the user chose, the items and the other files found in them and all their subfolders,
//! the albums and the thumbnails, in two SQLite databases in its data folder (`docs/architecture.md`). It reads files
//! and never writes them: only [`Library::copy_to`], [`Library::move_to`], [`Library::rename`],
//! [`Library::create_folder`], [`Library::recycle`], [`Library::save_video_frame`], [`Library::change_taken`],
//! [`Library::rotate`] and receiving from a phone touch the disk, when the user asks. Videos the WebView does not play
//! are converted into copies of its own, in the data folder ([`Library::prepare_video`]).
//!
//! [`Library`] is the whole API the app uses. It is cheap to clone, and every method may be called from any thread.

pub mod error;
pub mod model;
pub mod platform;

mod albums;
mod bmff;
mod db;
mod duplicates;
mod exif;
mod files;
mod folders;
mod frame;
mod indexer;
mod metadata;
mod names;
mod operations;
mod receive;
mod rotation;
mod scan;
mod search;
mod settings;
mod taken;
mod thumbnails;
mod time;
mod timeline;
mod transfer;
mod video;
mod watcher;

use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use rusqlite::{OptionalExtension, TransactionBehavior, params};

pub use error::{Error, ErrorCode, Result};
pub use model::*;
pub use receive::{PageAsset, PageAssets, ReceiveSetup};
pub use transfer::Transfer;

use db::Db;
use indexer::Indexer;
use transfer::Measure;
use watcher::{Change, Watcher};

/// Receives what the library tells: its status while it indexes, and what changed. Called from the library's threads.
pub type EventSink = Arc<dyn Fn(LibraryEvent) + Send + Sync>;

/// Which thumbnail: the timeline's, or the viewer's preview of what the WebView cannot show itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThumbnailSize {
    /// The short edge 360 px.
    Grid,
    /// The long edge 2560 px.
    Preview,
}

/// A thumbnail's bytes and their media type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail {
    pub bytes: Vec<u8>,
    pub mime_type: &'static str,
}

/// The library, kept in a data folder.
#[derive(Clone)]
pub struct Library {
    inner: Arc<Inner>,
}

/// What the library's handles and its threads share.
pub(crate) struct Inner {
    data_dir: PathBuf,
    events: EventSink,
    pub(crate) library: Db,
    pub(crate) thumbnails: Db,
    /// The settings as last stored, for the threads that follow them.
    settings: Mutex<Settings>,
    pub(crate) indexer: Arc<Indexer>,
    in_flight: thumbnails::InFlight,
    watcher: Mutex<Option<Watcher>>,
    threads: Mutex<Vec<JoinHandle<()>>>,
    started: AtomicBool,
    /// Receiving from phones, off until the app turns it on.
    pub(crate) receiving: receive::Receiving,
    /// The copies of videos converted for the WebView.
    videos: Arc<video::VideoCache>,
    /// Converting a video, one at a time.
    preparations: video::Preparations,
}

/// A video as the viewer plays it, converts it or saves a frame of it.
struct VideoItem {
    path: PathBuf,
    format: String,
    size_bytes: u64,
    stamp: i64,
    taken_local: String,
    taken_offset_minutes: Option<i32>,
}

/// An item as its thumbnail is made from it.
pub(crate) struct ThumbnailItem {
    id: i64,
    path: PathBuf,
    format: String,
    orientation: u8,
    kept_rotation: u8,
    size: Option<(u32, u32)>,
    pub(crate) stamp: i64,
    offline: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Inner {
    pub(crate) fn emit(&self, event: LibraryEvent) {
        (self.events)(event);
    }

    fn changed(&self, items: bool, albums: bool, folders: bool) {
        self.emit(LibraryEvent::Changed(LibraryChange {
            items,
            albums,
            folders,
            // Items and files that went or moved may leave a group of duplicates.
            duplicates: items,
        }));
    }

    /// Files went from where they were, by Shoebox or in Explorer: the status of receiving looks again at what a phone
    /// sent, leaves out what is gone, and goes to the UI.
    pub(crate) fn received_may_be_gone(&self) {
        if let Ok(persisted) = self.receiving.persisted() {
            persisted.received.look_again();
        }
        self.emit(LibraryEvent::Receive(self.receiving.status(self)));
    }

    pub(crate) fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    /// Watches the library folders while the library runs and the setting is on, and stops watching otherwise.
    pub(crate) fn refresh_watcher(&self) {
        let wanted = self.started.load(Ordering::Relaxed) && !self.indexer.stopping() && self.settings().watch_folders;
        let mut watcher = lock(&self.watcher);
        if !wanted {
            if let Some(watcher) = watcher.take() {
                watcher.stop();
            }
            return;
        }
        let library_folders = match self.library.get().and_then(|connection| folders::all(&connection)) {
            Ok(library_folders) => library_folders,
            Err(error) => {
                log::warn!("watching: {error}");
                return;
            }
        };
        if watcher.is_none() {
            let indexer = Arc::clone(&self.indexer);
            match Watcher::new(move |change| match change {
                Change::Paths(paths) => indexer.queue_paths(paths),
                Change::Rescan => indexer.queue_all(),
            }) {
                Ok(created) => *watcher = Some(created),
                Err(error) => {
                    log::warn!("{error}");
                    return;
                }
            }
        }
        if let Some(watcher) = watcher.as_mut() {
            let paths: Vec<PathBuf> = library_folders.into_iter().map(|folder| folder.path).collect();
            watcher.watch(&paths);
            log::debug!("watching {} library folders", watcher.watched().len());
        }
    }

    fn thumbnail_item(&self, id: i64) -> Result<Option<ThumbnailItem>> {
        let connection = self.library.get()?;
        let item = connection
            .prepare_cached(
                "select i.relative_path, l.path, i.format, i.orientation, i.width, i.height, i.stamp, i.offline,
                     i.kept_rotation
                 from item i join library_folder l on l.id = i.library_folder_id where i.id = ?1",
            )?
            .query_row([id], |row| {
                let relative: String = row.get(0)?;
                let root: String = row.get(1)?;
                let width: Option<u32> = row.get(4)?;
                let height: Option<u32> = row.get(5)?;
                Ok(ThumbnailItem {
                    id,
                    path: folders::absolute(Path::new(&root), &relative),
                    format: row.get(2)?,
                    orientation: row.get(3)?,
                    size: width.zip(height),
                    stamp: row.get(6)?,
                    offline: row.get(7)?,
                    kept_rotation: row.get(8)?,
                })
            })
            .optional()?;
        Ok(item)
    }

    /// A video's file, its version and its date taken; a photo is refused.
    fn video_item(&self, id: i64) -> Result<VideoItem> {
        let connection = self.library.get()?;
        let item = connection
            .prepare_cached(
                "select i.kind, i.relative_path, l.path, i.format, i.size_bytes, i.stamp, i.taken_local,
                     i.taken_offset_minutes
                 from item i join library_folder l on l.id = i.library_folder_id where i.id = ?1",
            )?
            .query_row([id], |row| {
                let kind: i64 = row.get(0)?;
                let relative: String = row.get(1)?;
                let root: String = row.get(2)?;
                Ok((
                    kind,
                    VideoItem {
                        path: folders::absolute(Path::new(&root), &relative),
                        format: row.get(3)?,
                        size_bytes: row.get(4)?,
                        stamp: row.get(5)?,
                        taken_local: row.get(6)?,
                        taken_offset_minutes: row.get(7)?,
                    },
                ))
            })
            .optional()?;
        match item {
            Some((kind, item)) if kind == scan::kind_code(ItemKind::Video) => Ok(item),
            Some(_) => Err(Error::Invalid(format!("item {id} is no video"))),
            None => Err(Error::NotFound(format!("item {id}"))),
        }
    }

    /// The thumbnail kept, or made now and kept. `None` when no decoder can read the file.
    fn thumbnail_bytes(&self, item: &ThumbnailItem, size: ThumbnailSize) -> Result<Option<Vec<u8>>> {
        let non_empty = |bytes: Vec<u8>| (!bytes.is_empty()).then_some(bytes);
        let connection = self.thumbnails.get()?;
        if let Some(bytes) = thumbnails::stored(&connection, item.id, size, item.stamp)? {
            return Ok(non_empty(bytes));
        }
        let Some(_flight) = self.in_flight.begin(item.id, size) else {
            // Another thread made it meanwhile.
            return Ok(thumbnails::stored(&connection, item.id, size, item.stamp)?.and_then(non_empty));
        };
        if let Some(bytes) = thumbnails::stored(&connection, item.id, size, item.stamp)? {
            return Ok(non_empty(bytes));
        }
        let source = thumbnails::Source {
            path: &item.path,
            format: &item.format,
            orientation: item.orientation,
            kept_rotation: item.kept_rotation,
            size: item.size,
        };
        let made = catch_unwind(AssertUnwindSafe(|| thumbnails::make(&source, size))).unwrap_or_else(|_| {
            log::warn!(
                "making the thumbnail of {} failed: the file is malformed",
                item.path.display()
            );
            None
        });
        if made.is_none() && !item.path.exists() {
            // Moved meanwhile, or gone: no failure is kept that would stand for the file where it is now.
            return Ok(None);
        }
        let bytes = made.map(|made| made.bytes).unwrap_or_default();
        thumbnails::store(&connection, item.id, size, item.stamp, &bytes)?;
        Ok(non_empty(bytes))
    }

    fn item_paths(&self, ids: &[i64]) -> Result<Vec<(i64, Option<PathBuf>)>> {
        self.paths("item", ids)
    }

    /// The paths of items (`item`) or other files (`file`), `None` for one the library does not know.
    fn paths(&self, table: &str, ids: &[i64]) -> Result<Vec<(i64, Option<PathBuf>)>> {
        let connection = self.library.get()?;
        let mut statement = connection.prepare_cached(&format!(
            "select x.relative_path, l.path from {table} x join library_folder l on l.id = x.library_folder_id
             where x.id = ?1"
        ))?;
        let mut paths = Vec::with_capacity(ids.len());
        for &id in ids {
            let path = statement
                .query_row([id], |row| {
                    let relative: String = row.get(0)?;
                    let root: String = row.get(1)?;
                    Ok(folders::absolute(Path::new(&root), &relative))
                })
                .optional()?;
            paths.push((id, path));
        }
        Ok(paths)
    }

    /// The item (`true`) or the other file (`false`) a path is in the library, by its id; `None` for a path the library
    /// does not know.
    fn row_at(&self, path: &Path) -> Result<Option<(bool, i64)>> {
        let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
            return Ok(None);
        };
        let Some((library_folder, relative_dir)) = self.place_of(folder)? else {
            return Ok(None);
        };
        let relative_path = folders::join(&relative_dir, &name.to_string_lossy());
        let connection = self.library.get()?;
        for (table, item) in [("item", true), ("file", false)] {
            let id: Option<i64> = connection
                .prepare_cached(&format!(
                    "select id from {table} where library_folder_id = ?1 and relative_path = ?2"
                ))?
                .query_row(params![library_folder.id, relative_path], |row| row.get(0))
                .optional()?;
            if let Some(id) = id {
                return Ok(Some((item, id)));
            }
        }
        Ok(None)
    }

    /// Takes items out of the library, with their thumbnails.
    fn remove_items(&self, ids: &[i64]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        {
            let connection = self.library.get()?;
            let transaction = connection.unchecked_transaction()?;
            {
                let mut statement = transaction.prepare_cached("delete from item where id = ?1")?;
                for id in ids {
                    statement.execute([id])?;
                }
            }
            transaction.commit()?;
        }
        thumbnails::delete_items(&*self.thumbnails.get()?, ids)
    }

    /// Where a folder is in the library: its library folder and its path below it. `None` outside every library
    /// folder, and in a folder the scan leaves out (`$RECYCLE.BIN`, a folder whose name starts with a dot).
    fn place_of(&self, folder: &Path) -> Result<Option<(folders::LibraryFolder, String)>> {
        let library_folders = folders::all(&*self.library.get()?)?;
        let Some(library_folder) = library_folders
            .into_iter()
            .filter(|library_folder| folders::contains(&library_folder.path, folder))
            .max_by_key(|library_folder| library_folder.path.components().count())
        else {
            return Ok(None);
        };
        let Some(relative) = folders::relative(&library_folder.path, folder) else {
            return Ok(None);
        };
        if relative
            .split('/')
            .any(|name| !name.is_empty() && !files::folder_is_scanned(name))
        {
            return Ok(None);
        }
        Ok(Some((library_folder, relative)))
    }

    /// A folder's library folder and its path below it.
    fn folder_place(&self, id: i64) -> Result<(folders::LibraryFolder, String)> {
        let (library_folder_id, relative): (i64, String) = self
            .library
            .get()?
            .prepare_cached("select library_folder_id, relative_path from folder where id = ?1")?
            .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("folder {id}")))?;
        let library_folder = folders::get(&*self.library.get()?, library_folder_id)?;
        Ok((library_folder, relative))
    }

    /// Writes down where moved files that are no photo or video are now (file, before, now): in a library folder a file
    /// keeps its row and its date added; anywhere else it leaves the library.
    fn record_file_moves(
        &self,
        moved: &[(i64, PathBuf, PathBuf)],
        place: Option<&(folders::LibraryFolder, String)>,
    ) -> Result<()> {
        if moved.is_empty() {
            return Ok(());
        }
        let mut connection = self.library.get()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match place {
            None => {
                let mut remove = transaction.prepare_cached("delete from file where id = ?1")?;
                for (id, _, _) in moved {
                    remove.execute([id])?;
                }
            }
            Some((library_folder, relative_dir)) => {
                let folder_id = scan::folder_row(&transaction, library_folder.id, &library_folder.path, relative_dir)?;
                let mut stale = transaction.prepare_cached(
                    "delete from file where library_folder_id = ?1 and relative_path = ?2 and id != ?3",
                )?;
                let mut update = transaction.prepare_cached(
                    "update file set library_folder_id = ?2, folder_id = ?3, relative_path = ?4, file_name = ?5,
                         name_key = ?6, kind = ?7
                     where id = ?1",
                )?;
                for (id, _, target) in moved {
                    let name = target
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let relative_path = folders::join(relative_dir, &name);
                    stale.execute(params![library_folder.id, relative_path, id])?;
                    update.execute(params![
                        id,
                        library_folder.id,
                        folder_id,
                        relative_path,
                        name,
                        names::name_key(&name),
                        files::kind_code(files::file_kind(&name))
                    ])?;
                }
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Writes down that a folder, with everything in it, is now elsewhere: in a library folder its rows follow it, those
    /// of the folders below and of their items and files, so that the items keep their albums and the folder its album;
    /// anywhere else it leaves the library.
    fn record_folder_move(
        &self,
        from: &folders::LibraryFolder,
        from_relative: &str,
        to: Option<&(folders::LibraryFolder, String)>,
    ) -> Result<()> {
        let Some((to_library, to_relative)) = to else {
            return self.forget_folder(from.id, from_relative);
        };
        let removed = {
            let mut connection = self.library.get()?;
            let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            // Rows still at the new place are of files gone without the library seeing it: the names were free.
            let removed = delete_below(&transaction, to_library.id, to_relative)?;
            let (low, high) = folders::below(from_relative);
            let length = i64::try_from(from_relative.chars().count()).unwrap_or(i64::MAX);
            transaction.execute(
                "update folder set library_folder_id = ?1, relative_path = ?2 || substr(relative_path, ?3 + 1)
                 where library_folder_id = ?4 and (relative_path = ?5 or (relative_path >= ?6 and relative_path < ?7))",
                params![to_library.id, to_relative, length, from.id, from_relative, low, high],
            )?;
            for table in ["item", "file"] {
                transaction.execute(
                    &format!(
                        "update {table} set library_folder_id = ?1, relative_path = ?2 || substr(relative_path, ?3 + 1)
                         where library_folder_id = ?4 and relative_path >= ?5 and relative_path < ?6"
                    ),
                    params![to_library.id, to_relative, length, from.id, low, high],
                )?;
            }
            let parent = folders::parent(to_relative).unwrap_or_default();
            let parent_id = scan::folder_row(&transaction, to_library.id, &to_library.path, parent)?;
            transaction.execute(
                "update folder set parent_id = ?1, name = ?2 where library_folder_id = ?3 and relative_path = ?4",
                params![
                    parent_id,
                    folders::name(to_relative, &to_library.path),
                    to_library.id,
                    to_relative
                ],
            )?;
            transaction.commit()?;
            removed
        };
        thumbnails::delete_items(&*self.thumbnails.get()?, &removed)
    }

    /// Takes a folder out of the library, with everything below it and the thumbnails of its items.
    fn forget_folder(&self, library_folder_id: i64, relative: &str) -> Result<()> {
        let removed = {
            let mut connection = self.library.get()?;
            let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let removed = delete_below(&transaction, library_folder_id, relative)?;
            transaction.commit()?;
            removed
        };
        thumbnails::delete_items(&*self.thumbnails.get()?, &removed)
    }

    /// Writes down where moved items' files are now (item, file before, file now): in a library folder an item keeps
    /// its row, with its albums, its date added and its thumbnails; anywhere else it leaves the library.
    fn record_moves(
        &self,
        moved: &[(i64, PathBuf, PathBuf)],
        place: Option<&(folders::LibraryFolder, String)>,
    ) -> Result<()> {
        if moved.is_empty() {
            return Ok(());
        }
        let Some((library_folder, relative_dir)) = place else {
            let ids: Vec<i64> = moved.iter().map(|(id, _, _)| *id).collect();
            return self.remove_items(&ids);
        };
        let mut replaced = Vec::new();
        {
            let mut connection = self.library.get()?;
            let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let folder_id = scan::folder_row(&transaction, library_folder.id, &library_folder.path, relative_dir)?;
            {
                let mut stale = transaction.prepare_cached(
                    "select id from item where library_folder_id = ?1 and relative_path = ?2 and id != ?3",
                )?;
                let mut remove = transaction.prepare_cached("delete from item where id = ?1")?;
                let mut update = transaction.prepare_cached(
                    "update item set library_folder_id = ?2, folder_id = ?3, relative_path = ?4, file_name = ?5,
                         name_key = ?6, pending_read = case when file_name = ?5 then pending_read else 1 end
                     where id = ?1",
                )?;
                for (id, _, target) in moved {
                    let name = target
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let relative_path = folders::join(relative_dir, &name);
                    // A row still at that path is a file gone without the library seeing it: the name was free.
                    let gone: Vec<i64> = stale
                        .query_map(params![library_folder.id, relative_path, id], |row| row.get(0))?
                        .collect::<rusqlite::Result<_>>()?;
                    for gone in gone {
                        remove.execute([gone])?;
                        replaced.push(gone);
                    }
                    // A new name may carry another date in it, so the item is read again.
                    update.execute(params![
                        id,
                        library_folder.id,
                        folder_id,
                        relative_path,
                        name,
                        names::name_key(&name)
                    ])?;
                }
            }
            transaction.commit()?;
        }
        thumbnails::delete_items(&*self.thumbnails.get()?, &replaced)
    }
}

/// Deletes the rows of a folder and of everything below it: the folders, the items and the other files. Returns the
/// items', whose thumbnails go too.
fn delete_below(transaction: &rusqlite::Transaction<'_>, library_folder_id: i64, relative: &str) -> Result<Vec<i64>> {
    let (low, high) = folders::below(relative);
    let items: Vec<i64> = transaction
        .prepare_cached(
            "select id from item where library_folder_id = ?1 and relative_path >= ?2 and relative_path < ?3",
        )?
        .query_map(params![library_folder_id, low, high], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for table in ["item", "file"] {
        transaction.execute(
            &format!("delete from {table} where library_folder_id = ?1 and relative_path >= ?2 and relative_path < ?3"),
            params![library_folder_id, low, high],
        )?;
    }
    transaction.execute(
        "delete from folder where library_folder_id = ?1
             and (relative_path = ?2 or (relative_path >= ?3 and relative_path < ?4))",
        params![library_folder_id, relative, low, high],
    )?;
    Ok(items)
}

/// What an operation's io error is to the UI: a name taken, or the disk's error.
fn taken(error: std::io::Error, name: &str) -> Error {
    if error.kind() == std::io::ErrorKind::AlreadyExists {
        Error::Exists(name.to_string())
    } else if error.kind() == std::io::ErrorKind::InvalidInput {
        Error::Invalid(format!("{name}: {error}"))
    } else {
        Error::Io(error)
    }
}

impl Library {
    /// Opens the library in `data_dir`, creating `library.sqlite` and `thumbnails.sqlite` the first time and bringing
    /// their schema up to date. Nothing runs in the background until [`Library::start`].
    pub fn open(data_dir: &Path, events: EventSink) -> Result<Library> {
        fs::create_dir_all(data_dir)?;
        let library = Db::open(data_dir.join("library.sqlite"), db::Kind::Library)?;
        let thumbnails = Db::open(data_dir.join("thumbnails.sqlite"), db::Kind::Thumbnails)?;
        let settings = settings::load(&*library.get()?)?;
        let status = {
            let connection = library.get()?;
            let (items_total, items_read, thumbnails_total, thumbnails_done, files_total) = connection.query_row(
                "select count(*), coalesce(sum(pending_read = 0 or offline = 1), 0),
                     coalesce(sum(offline = 0 and read_state != 0), 0),
                     coalesce(sum(offline = 0 and read_state != 0 and thumbnail_state != 0), 0),
                     (select count(*) from file)
                 from item",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
            )?;
            IndexStatus {
                state: IndexState::Idle,
                items_total,
                items_read,
                files_total,
                thumbnails_total,
                thumbnails_done,
                current_folder: None,
                paused_reason: None,
            }
        };
        Ok(Library {
            inner: Arc::new(Inner {
                data_dir: data_dir.to_path_buf(),
                events,
                library,
                thumbnails,
                settings: Mutex::new(settings),
                indexer: Arc::new(Indexer::new(status)),
                in_flight: thumbnails::InFlight::default(),
                watcher: Mutex::new(None),
                threads: Mutex::new(Vec::new()),
                started: AtomicBool::new(false),
                receiving: receive::Receiving::new(data_dir),
                videos: Arc::new(video::VideoCache::new(data_dir)),
                preparations: video::Preparations::new(platform::convert_video),
            }),
        })
        .inspect(|library: &Library| library.inner.videos.remove_partials())
    }

    /// The folder the library keeps its databases in.
    pub fn data_dir(&self) -> &Path {
        &self.inner.data_dir
    }

    /// Starts the background work: scans every library folder and all its subfolders, reads what is new or changed,
    /// removes what is gone, then makes the missing thumbnails, the newest first; and watches the folders while the
    /// setting is on. Reports its progress through the event sink.
    pub fn start(&self) {
        if self.inner.started.swap(true, Ordering::SeqCst) || self.inner.indexer.stopping() {
            return;
        }
        if let Err(error) = self.add_files_folder_once() {
            log::warn!("the files folder could not join the library: {error}");
        }
        if let Err(error) = self.release_held() {
            log::warn!("what waited to be kept could not go into the files folder: {error}");
        }
        self.inner.indexer.queue_all();
        // The indexer's thread starts watching: a recursive watch walks every folder on Linux.
        let inner = Arc::clone(&self.inner);
        match std::thread::Builder::new()
            .name("shoebox-indexer".into())
            .spawn(move || indexer::run(&inner))
        {
            Ok(handle) => lock(&self.inner.threads).push(handle),
            Err(error) => log::error!("cannot start the indexer: {error}"),
        }
    }

    /// Once, after the update that made every file part of the library: the files folder, which a page of its own used to
    /// list, becomes a library folder, as receiving makes it from then on.
    fn add_files_folder_once(&self) -> Result<()> {
        let marked = self
            .inner
            .library
            .get()?
            .execute("delete from setting where key = 'addFilesFolder'", [])?
            > 0;
        let folder = self.inner.settings().receive_files_folder;
        if !marked || folder.is_empty() || !Path::new(&folder).is_dir() {
            return Ok(());
        }
        self.cover(Path::new(&folder))
    }

    /// Once, after programs stopped waiting to be kept: what a phone sent that still waits in `receiving\held` goes into
    /// the files folder as any other file does, under its name or a numbered one, marked as from elsewhere, and the list
    /// of what arrived follows it. The emptied folder goes.
    fn release_held(&self) -> Result<()> {
        let held = self.inner.receiving.former_held_dir();
        let Ok(waiting) = fs::read_dir(&held) else {
            return Ok(());
        };
        let waiting: Vec<PathBuf> = waiting
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .collect();
        if !waiting.is_empty() {
            let folder = self.files_folder()?;
            fs::create_dir_all(&folder)?;
            let received = self.inner.receiving.persisted()?;
            let mut released = Vec::new();
            for path in waiting {
                match operations::move_file(&path, &folder, &Transfer::unwatched()) {
                    Ok(target) => {
                        platform::mark_from_elsewhere(&target);
                        received.received.released(&path, &target);
                        released.push(target);
                    }
                    Err(error) => log::warn!("{} could not go into the files folder: {error}", path.display()),
                }
            }
            log::info!(
                "{} files that waited to be kept are in the files folder",
                released.len()
            );
            self.inner.indexer.queue_paths(released);
        }
        // Only an empty folder goes.
        let _ = fs::remove_dir(&held);
        Ok(())
    }

    /// Makes a folder a library folder, unless one holds it already.
    fn cover(&self, folder: &Path) -> Result<()> {
        let covered = folders::all(&*self.inner.library.get()?)?
            .iter()
            .any(|library_folder| folders::contains(&library_folder.path, folder));
        if !covered {
            self.add_library_folders(&[folder.to_path_buf()])?;
        }
        Ok(())
    }

    /// Lets the indexer work at the system's background priority (Windows' background mode), so that the PC hardly
    /// notices it: for a Shoebox started with Windows, while its window is not open. Switched back, the work goes on at
    /// the normal priority from its next step.
    pub fn set_quiet_indexing(&self, quiet: bool) {
        self.inner.indexer.set_quiet(quiet);
    }

    /// Stops the background work, at exit.
    pub fn stop(&self) {
        self.inner.receiving.stop();
        self.inner.indexer.stop();
        if let Some(watcher) = lock(&self.inner.watcher).take() {
            watcher.stop();
        }
        let handles: Vec<JoinHandle<()>> = lock(&self.inner.threads).drain(..).collect();
        let current = std::thread::current().id();
        for handle in handles {
            if handle.thread().id() != current {
                let _ = handle.join();
            }
        }
    }

    /// What the indexer is doing now.
    pub fn status(&self) -> IndexStatus {
        self.inner.indexer.status()
    }

    /// Pauses or resumes the indexer at the user's request.
    pub fn set_paused(&self, paused: bool) -> IndexStatus {
        let status = self.inner.indexer.set_user_paused(paused);
        self.inner.emit(LibraryEvent::Status(status.clone()));
        status
    }

    pub fn settings(&self) -> Result<Settings> {
        let settings = settings::load(&*self.inner.library.get()?)?;
        *lock(&self.inner.settings) = settings.clone();
        Ok(settings)
    }

    /// Applies a change to the settings and returns them all. Turning watching on or off takes effect at once.
    pub fn update_settings(&self, patch: SettingsPatch) -> Result<Settings> {
        let before = self.inner.settings();
        let settings = settings::update(&*self.inner.library.get()?, &patch)?;
        *lock(&self.inner.settings) = settings.clone();
        if settings.watch_folders != before.watch_folders {
            self.inner.refresh_watcher();
            if settings.watch_folders && self.inner.started.load(Ordering::Relaxed) {
                // What changed while nobody watched.
                self.inner.indexer.queue_all();
            }
        }
        if settings.pause_on_battery != before.pause_on_battery {
            self.inner.indexer.wake();
        }
        if settings.folder_albums != before.folder_albums {
            self.inner.changed(false, true, false);
        }
        if settings.similar_duplicates != before.similar_duplicates {
            // Turned on, the photos are looked at; any change shows other groups.
            self.inner.indexer.wake();
            self.inner.emit(LibraryEvent::Changed(LibraryChange {
                duplicates: true,
                ..LibraryChange::default()
            }));
        }
        Ok(settings)
    }

    pub fn library_folders(&self) -> Result<Vec<LibraryFolderInfo>> {
        folders::infos(&*self.inner.library.get()?, &self.inner.indexer.scanning())
    }

    /// Adds folders to the library and scans them. A folder already in the library, or inside one, adds nothing; a
    /// folder that contains library folders takes their place.
    pub fn add_library_folders(&self, paths: &[PathBuf]) -> Result<Vec<LibraryFolderInfo>> {
        let added = {
            let mut connection = self.inner.library.get()?;
            folders::add(&mut connection, paths, time::now_ms())?
        };
        for id in &added.added {
            self.inner.indexer.queue_library_folder(*id);
        }
        if !added.added.is_empty() {
            self.inner.refresh_watcher();
            self.inner.changed(!added.replaced.is_empty(), true, true);
        }
        self.library_folders()
    }

    /// Removes a folder from the library with its items, their thumbnails and their places in albums. No file is
    /// touched.
    pub fn remove_library_folder(&self, id: i64) -> Result<()> {
        let item_ids = {
            let mut connection = self.inner.library.get()?;
            folders::remove(&mut connection, id)?
        };
        thumbnails::delete_items(&*self.inner.thumbnails.get()?, &item_ids)?;
        self.inner.refresh_watcher();
        self.inner.changed(true, true, true);
        Ok(())
    }

    /// Scans one library folder again, or all of them.
    pub fn rescan(&self, library_folder_id: Option<i64>) -> Result<()> {
        match library_folder_id {
            Some(id) => {
                folders::get(&*self.inner.library.get()?, id)?;
                self.inner.indexer.queue_library_folder(id);
            }
            None => self.inner.indexer.queue_all(),
        }
        Ok(())
    }

    /// Counts the photo and video files in a folder and all its subfolders, and the folders, for the first start.
    pub fn count_folder(path: &Path) -> Result<FolderCount> {
        if !path.is_dir() {
            return Err(Error::NotFound(format!("folder {}", path.display())));
        }
        let mut count = FolderCount::default();
        let mut stack = vec![path.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(listing) = files::list(&dir) else {
                continue;
            };
            count.folders += 1;
            let items = listing.files.iter().filter(|file| file.item_kind().is_some()).count();
            count.files += u32::try_from(items).unwrap_or(u32::MAX);
            stack.extend(listing.folders.iter().map(|name| dir.join(name)));
        }
        Ok(count)
    }

    /// The timeline, or an album's items, sorted and grouped as asked.
    pub fn timeline(&self, query: &TimelineQuery) -> Result<Timeline> {
        timeline::timeline(&*self.inner.library.get()?, query)
    }

    pub fn item_details(&self, id: i64) -> Result<ItemDetails> {
        let connection = self.inner.library.get()?;
        let details = connection
            .prepare_cached(
                "select i.kind, i.file_name, i.relative_path, l.path, i.size_bytes, i.width, i.height, i.duration_ms,
                     i.format, i.taken_local, i.taken_offset_minutes, i.taken_source, i.modified_at, i.added_at,
                     i.camera_make, i.camera_model, i.lens, i.f_number, i.exposure_time, i.iso, i.focal_length_mm,
                     i.latitude, i.longitude, i.altitude_m, i.stamp, i.folder_id, i.kept_rotation,
                     i.offline, i.orientation
                 from item i join library_folder l on l.id = i.library_folder_id where i.id = ?1",
            )?
            .query_row([id], |row| {
                let kind: i64 = row.get(0)?;
                let relative: String = row.get(2)?;
                let root: String = row.get(3)?;
                let path = folders::absolute(Path::new(&root), &relative);
                let format: String = row.get(8)?;
                let source: String = row.get(11)?;
                let modified_at: i64 = row.get(12)?;
                let added_at: i64 = row.get(13)?;
                let camera = CameraInfo {
                    make: row.get(14)?,
                    model: row.get(15)?,
                    lens: row.get(16)?,
                    f_number: row.get(17)?,
                    exposure_time: row.get(18)?,
                    iso: row.get(19)?,
                    focal_length_mm: row.get(20)?,
                };
                let latitude: Option<f64> = row.get(21)?;
                let longitude: Option<f64> = row.get(22)?;
                let altitude_m: Option<f64> = row.get(23)?;
                let location = latitude.zip(longitude).map(|(latitude, longitude)| Location {
                    latitude,
                    longitude,
                    altitude_m,
                });
                let folder_id: i64 = row.get(25)?;
                let rotation_kept = row.get::<_, u8>(26)? != 0;
                let offline: bool = row.get(27)?;
                // A photo the WebView would show unturned is shown by its preview, which is turned: it passes over the
                // orientation of some formats, and knows nothing of a rotation Shoebox keeps. A file online only has
                // no preview.
                let turned_in_preview =
                    rotation_kept || (row.get::<_, u8>(28)? != 1 && !files::is_turned_by_webview(&format));
                Ok((
                    ItemDetails {
                        id,
                        kind: if kind == 1 { ItemKind::Video } else { ItemKind::Photo },
                        file_name: row.get(1)?,
                        folder_path: path
                            .parent()
                            .map(|parent| parent.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        path: path.to_string_lossy().into_owned(),
                        folder_id: row.get(25)?,
                        size_bytes: row.get(4)?,
                        width: row.get(5)?,
                        height: row.get(6)?,
                        duration_ms: row.get(7)?,
                        viewable: files::is_viewable(&format) && (!turned_in_preview || offline),
                        rotation_kept,
                        format,
                        taken_local: row.get(9)?,
                        taken_offset_minutes: row.get(10)?,
                        taken_source: taken::source_from_code(&source),
                        taken_change: None,
                        modified_at: time::rfc3339(modified_at),
                        added_at: time::rfc3339(added_at),
                        camera: (camera != CameraInfo::default()).then_some(camera),
                        location,
                        albums: Vec::new(),
                        stamp: row.get(24)?,
                    },
                    folder_id,
                ))
            })
            .optional()?;
        let (mut details, folder_id) = details.ok_or_else(|| Error::NotFound(format!("item {id}")))?;
        details.albums = albums::links(&connection, id, folder_id, self.inner.settings().folder_albums)?;
        details.taken_change = taken::change::info(&connection, id)?;
        Ok(details)
    }

    /// The items of a change of the date taken, as its dialog lists them: each one's date now, and why its new date
    /// would stay in Shoebox, where that is known before its file is read.
    pub fn taken_plan(&self, item_ids: &[i64]) -> Result<Vec<TakenPlanItem>> {
        taken::change::plan(&self.inner, item_ids)
    }

    /// Changes the items' date taken (`docs/architecture.md`, *Changing the date taken*): written into each file
    /// whose format takes it, a copy beside it put in its place, and kept in Shoebox for the others. Only the last
    /// change of each item can be put back.
    pub fn change_taken(&self, item_ids: &[i64], change: &TakenChange) -> Result<TakenReport> {
        taken::change::change(&self.inner, item_ids, change)
    }

    /// Puts the items' date taken back as it was before its last change: *Put back* in the details, and *Undo* after
    /// a change.
    pub fn put_back_taken(&self, item_ids: &[i64]) -> Result<TakenReport> {
        taken::change::put_back(&self.inner, item_ids)
    }

    /// Turns photos by quarter turns, clockwise, or counter-clockwise below 0 (`docs/architecture.md`, *Rotating
    /// photos*): written into each file whose format takes it, a copy beside it put in its place, and kept in Shoebox
    /// for the others. Videos among them are left as they are.
    pub fn rotate(&self, item_ids: &[i64], quarter_turns: i32) -> Result<RotateReport> {
        rotation::rotate(&self.inner, item_ids, quarter_turns)
    }

    /// The item's file, for *Show in Explorer* and *Open in the default app*.
    pub fn item_path(&self, id: i64) -> Result<PathBuf> {
        let mut paths = self.inner.item_paths(&[id])?;
        paths
            .pop()
            .and_then(|(_, path)| path)
            .ok_or_else(|| Error::NotFound(format!("item {id}")))
    }

    /// The albums of one's own and those from folders (none while the setting is off).
    pub fn albums(&self) -> Result<AlbumList> {
        albums::list(&*self.inner.library.get()?, self.inner.settings().folder_albums)
    }

    pub fn create_album(&self, name: &str, item_ids: &[i64]) -> Result<AlbumSummary> {
        let summary = albums::create(&mut *self.inner.library.get()?, name, item_ids)?;
        self.inner.changed(false, true, false);
        Ok(summary)
    }

    /// Adds items to an album of one's own; items already in it stay once.
    pub fn add_to_album(&self, album_id: i64, item_ids: &[i64]) -> Result<AlbumSummary> {
        let summary = albums::add(&mut *self.inner.library.get()?, album_id, item_ids)?;
        self.inner.changed(false, true, false);
        Ok(summary)
    }

    pub fn remove_from_album(&self, album_id: i64, item_ids: &[i64]) -> Result<()> {
        albums::remove(&mut *self.inner.library.get()?, album_id, item_ids)?;
        self.inner.changed(false, true, false);
        Ok(())
    }

    pub fn rename_album(&self, album_id: i64, name: &str) -> Result<AlbumSummary> {
        let summary = albums::rename(&*self.inner.library.get()?, album_id, name)?;
        self.inner.changed(false, true, false);
        Ok(summary)
    }

    /// Deletes an album of one's own. Its items and their files stay.
    pub fn delete_album(&self, album_id: i64) -> Result<()> {
        albums::delete(&*self.inner.library.get()?, album_id)?;
        self.inner.changed(false, true, false);
        Ok(())
    }

    /// Hides an album from a folder, or shows it again.
    pub fn set_folder_album_hidden(&self, folder_id: i64, hidden: bool) -> Result<()> {
        albums::set_folder_hidden(&*self.inner.library.get()?, folder_id, hidden)?;
        self.inner.changed(false, true, false);
        Ok(())
    }

    /// Copies items' files into a folder. A name already there gets ` (2)`, ` (3)` before its extension; nothing is
    /// overwritten.
    pub fn copy_items(&self, item_ids: &[i64], destination: &Path) -> Result<CopyReport> {
        let selection = Selection {
            items: item_ids.to_vec(),
            files: Vec::new(),
            folders: Vec::new(),
        };
        self.copy_to(&selection, destination)
    }

    /// Moves items' files into a folder under their names, or ` (2)`, ` (3)` where a name is taken: nothing is
    /// replaced. Into a library folder an item keeps its albums, its date added and its thumbnails; moved anywhere else
    /// it leaves the library. An item already in that folder stays where it is.
    pub fn move_items(&self, item_ids: &[i64], destination: &Path) -> Result<MoveReport> {
        let selection = Selection {
            items: item_ids.to_vec(),
            files: Vec::new(),
            folders: Vec::new(),
        };
        self.move_to(&selection, destination)
    }

    /// Moves items' files to the Recycle Bin (the trash elsewhere) and takes them out of the library. Returns how many
    /// were moved.
    pub fn move_to_recycle_bin(&self, item_ids: &[i64]) -> Result<u32> {
        let paths = self.inner.item_paths(item_ids)?;
        let known: Vec<(i64, PathBuf)> = paths
            .into_iter()
            .filter_map(|(id, path)| path.map(|path| (id, path)))
            .collect();
        let files: Vec<PathBuf> = known.iter().map(|(_, path)| path.clone()).collect();
        let moved = operations::move_to_recycle_bin(&files);
        // Those moved, and those whose file was already gone, leave the library.
        let leaving: Vec<i64> = known
            .iter()
            .zip(&moved)
            .filter(|((_, path), moved)| **moved || !path.exists())
            .map(|((id, _), _)| *id)
            .collect();
        self.inner.remove_items(&leaving)?;
        if !leaving.is_empty() {
            self.inner.changed(true, true, false);
            // Those a phone sent leave the page *From phone* too.
            self.files_changed();
        }
        Ok(u32::try_from(moved.iter().filter(|moved| **moved).count()).unwrap_or(u32::MAX))
    }

    /// An item's thumbnail, made now when it is missing. `None` when no decoder can read the file.
    pub fn thumbnail(&self, id: i64, size: ThumbnailSize) -> Result<Option<Thumbnail>> {
        let item = self
            .inner
            .thumbnail_item(id)?
            .ok_or_else(|| Error::NotFound(format!("item {id}")))?;
        if item.offline {
            // Reading it would download it.
            return Ok(None);
        }
        let indexer = &self.inner.indexer;
        indexer.on_demand.fetch_add(1, Ordering::Relaxed);
        let bytes = self.inner.thumbnail_bytes(&item, size);
        indexer.on_demand.fetch_sub(1, Ordering::Relaxed);
        Ok(bytes?.map(|bytes| Thumbnail {
            mime_type: thumbnails::mime_type(&bytes),
            bytes,
        }))
    }

    pub fn thumbnail_cache(&self) -> Result<CacheInfo> {
        let path = self.inner.thumbnails.path().to_path_buf();
        let size = |path: &Path| fs::metadata(path).map(|metadata| metadata.len()).unwrap_or(0);
        let mut wal = path.clone().into_os_string();
        wal.push("-wal");
        let thumbnails: u32 = self.inner.thumbnails.get()?.query_row(
            "select count(*) from thumbnail where length(bytes) > 0",
            [],
            |row| row.get(0),
        )?;
        Ok(CacheInfo {
            bytes: size(&path) + size(Path::new(&wal)),
            thumbnails,
            path: path.to_string_lossy().into_owned(),
        })
    }

    /// Deletes every thumbnail; the indexer makes them again.
    pub fn clear_thumbnails(&self) -> Result<()> {
        {
            let connection = self.inner.thumbnails.get()?;
            connection.execute("delete from thumbnail", [])?;
            // Gives the space back; a thread making a thumbnail just now may keep it from that, which is no harm.
            if let Err(error) = connection.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);") {
                log::info!("compacting the thumbnails: {error}");
            }
        }
        self.inner.library.get()?.execute(
            "update item set thumbnail_state = 0 where thumbnail_state != 0",
            params![],
        )?;
        self.inner.status_changed(|status| status.thumbnails_done = 0);
        self.inner.indexer.wake();
        Ok(())
    }

    /// A video's facts for the details, the file's type with its codecs, which the UI asks the WebView whether it
    /// plays, and whether the system can convert it for the WebView.
    pub fn video_info(&self, id: i64) -> Result<VideoInfo> {
        let item = self.inner.video_item(id)?;
        Ok(video::info(&item.path, &item.format, item.size_bytes))
    }

    /// The video converted for the WebView: at once where it was before, else on its way, telling how far it came
    /// with `video-progress` events ([`LibraryEvent::Video`]) until it is ready or failed. One video at a time: asking
    /// for another stops the one before. The file itself is only read; the copy is kept in the data folder, the copies
    /// played longest ago giving way beyond a limit.
    pub fn prepare_video(&self, id: i64) -> Result<VideoPreparation> {
        let item = self.inner.video_item(id)?;
        let library = Arc::downgrade(&self.inner);
        let tell: video::Tell = Arc::new(move |preparation| {
            if let Some(inner) = library.upgrade() {
                inner.emit(LibraryEvent::Video(preparation));
            }
        });
        Ok(self
            .inner
            .preparations
            .prepare(id, item.stamp, item.path, &self.inner.videos, tell)?)
    }

    /// Stops converting the video, when the viewer moved on from it before it was ready.
    pub fn cancel_video_preparation(&self, id: i64) {
        self.inner.preparations.cancel(id);
    }

    /// The folder the converted videos are kept in, which the app lets the WebView play from.
    pub fn converted_videos_dir(&self) -> PathBuf {
        let dir = self.inner.videos.dir().to_path_buf();
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn video_cache(&self) -> VideoCacheInfo {
        self.inner.videos.info()
    }

    /// Deletes the converted videos; each is converted again when it is played next.
    pub fn clear_video_cache(&self) -> Result<()> {
        Ok(self.inner.videos.clear()?)
    }

    /// Saves a frame of a video, as the viewer drew it (a JPEG), as a new photo beside the video: named after the
    /// video and the moment, numbered where that name is taken and never over a file, with the moment's date taken in
    /// its EXIF. The library reads it at once.
    pub fn save_video_frame(&self, id: i64, position_ms: u64, jpeg: &[u8]) -> Result<SavedFrame> {
        let item = self.inner.video_item(id)?;
        let taken = chrono::NaiveDateTime::parse_from_str(&item.taken_local, "%Y-%m-%dT%H:%M:%S")
            .map_err(|error| Error::Other(format!("the video's date taken {}: {error}", item.taken_local)))?
            + chrono::Duration::milliseconds(i64::try_from(position_ms).unwrap_or(i64::MAX));
        let bytes = frame::with_date_taken(jpeg, taken, item.taken_offset_minutes)
            .ok_or_else(|| Error::Invalid("the frame is no JPEG".into()))?;
        let file_name = item
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let folder = item
            .path
            .parent()
            .ok_or_else(|| Error::NotFound(format!("the folder of item {id}")))?;
        let saved = frame::save(folder, &frame::name(&file_name, position_ms), bytes.as_slice())?;
        // Indexed at once, without waiting for the watcher.
        if let Ok(path) = folders::normalize(&saved) {
            self.inner.indexer.queue_paths(vec![path]);
        }
        Ok(SavedFrame {
            file_name: saved
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: saved.to_string_lossy().into_owned(),
        })
    }

    /// Tells the library how to receive from phones: the port, the folder to use until the user chooses one, and the
    /// phone's page. Nothing starts until [`Library::set_receiving`].
    pub fn configure_receiving(&self, setup: ReceiveSetup) {
        self.inner.receiving.configure(setup);
    }

    /// Receiving from phones as the page *From phone* shows it.
    pub fn receive_status(&self) -> ReceiveStatus {
        self.inner.receiving.status(&self.inner)
    }

    /// Starts or stops receiving from phones. Starting makes the upload folder and the files folder when they are not
    /// there and makes them library folders unless one holds them already. A start that fails says why in the status it
    /// returns.
    pub fn set_receiving(&self, on: bool) -> Result<ReceiveStatus> {
        if on {
            self.start_receiving()?;
        } else {
            self.inner.receiving.stop();
            self.inner.receiving.set_failure(None);
        }
        let status = self.receive_status();
        self.inner.emit(LibraryEvent::Receive(status.clone()));
        Ok(status)
    }

    fn start_receiving(&self) -> Result<()> {
        if self.inner.receiving.is_running() {
            return Ok(());
        }
        let setup = self
            .inner
            .receiving
            .setup()
            .ok_or_else(|| Error::Invalid("receiving is not set up".into()))?;
        let settings = self.inner.settings();
        let chosen = |chosen: &str, default: &Path| {
            if chosen.is_empty() {
                default.to_path_buf()
            } else {
                PathBuf::from(chosen)
            }
        };
        let (chosen, chosen_files) = (
            chosen(&settings.receive_folder, &setup.default_folder),
            chosen(&settings.receive_files_folder, &setup.default_files_folder),
        );
        for folder in [&chosen, &chosen_files] {
            if let Err(error) = fs::create_dir_all(folder) {
                log::warn!("the folder {} cannot be made: {error}", folder.display());
                self.inner.receiving.set_failure(Some(ReceiveFailure::Folder));
                return Ok(());
            }
        }
        let folder = folders::normalize(&chosen)?;
        let files_folder = folders::normalize(&chosen_files)?;
        if settings.receive_folder.is_empty() || settings.receive_files_folder.is_empty() {
            self.update_settings(SettingsPatch {
                receive_folder: Some(folder.to_string_lossy().into_owned()),
                receive_files_folder: Some(files_folder.to_string_lossy().into_owned()),
                ..SettingsPatch::default()
            })?;
        }
        // Both are library folders, unless one holds them already: the timeline shows what arrives, Folders all of it.
        self.cover(&folder)?;
        self.cover(&files_folder)?;
        // A failure is kept for the status; the call itself went as asked.
        let folders = receive::ReceiveFolders {
            library: folder,
            files: files_folder,
        };
        let _ = self.inner.receiving.start(&self.inner, folders, &setup);
        Ok(())
    }

    /// Asks phones for a password before they send, or no longer with `None`. A new password asks every phone again.
    pub fn set_receive_password(&self, password: Option<&str>) -> Result<ReceiveStatus> {
        if password.is_some_and(|password| password.trim().is_empty()) {
            return Err(Error::Invalid("a password is not empty".into()));
        }
        self.inner
            .receiving
            .persisted()?
            .sessions
            .set_password(password, receive::password::ITERATIONS)?;
        Ok(self.receive_changed())
    }

    /// Chooses the upload folder, for photos and videos. While receiving, the files that arrive from now on go there.
    pub fn set_receive_folder(&self, folder: &Path) -> Result<ReceiveStatus> {
        fs::create_dir_all(folder)?;
        let folder = folders::normalize(folder)?;
        self.update_settings(SettingsPatch {
            receive_folder: Some(folder.to_string_lossy().into_owned()),
            ..SettingsPatch::default()
        })?;
        self.restart_receiving()
    }

    /// Chooses the files folder, for every other file. While receiving, the files that arrive from now on go there.
    pub fn set_receive_files_folder(&self, folder: &Path) -> Result<ReceiveStatus> {
        fs::create_dir_all(folder)?;
        let folder = folders::normalize(folder)?;
        self.update_settings(SettingsPatch {
            receive_files_folder: Some(folder.to_string_lossy().into_owned()),
            ..SettingsPatch::default()
        })?;
        self.restart_receiving()
    }

    fn restart_receiving(&self) -> Result<ReceiveStatus> {
        if self.inner.receiving.is_running() {
            self.inner.receiving.stop();
            self.start_receiving()?;
        }
        Ok(self.receive_changed())
    }

    /// Tells the UI receiving's status, which changed, and returns it.
    fn receive_changed(&self) -> ReceiveStatus {
        let status = self.receive_status();
        self.inner.emit(LibraryEvent::Receive(status.clone()));
        status
    }

    /// The entry of a file a phone sent that is still there.
    fn received(&self, id: &str) -> Result<receive::received::Received> {
        self.inner
            .receiving
            .persisted()?
            .received
            .get(id)
            .filter(|entry| entry.path.is_file())
            .ok_or_else(|| Error::NotFound(format!("received file {id}")))
    }

    /// Where a file a phone sent is, to open it: a photo or a video, or a file in the files folder.
    pub fn received_path(&self, id: &str) -> Result<PathBuf> {
        Ok(self.received(id)?.path)
    }

    /// The files folder: the chosen one, else the default, which receiving makes when it first starts.
    fn files_folder(&self) -> Result<PathBuf> {
        self.inner
            .receiving
            .folders(&self.inner)
            .map(|folders| folders.files)
            .ok_or_else(|| Error::NotFound("the files folder".into()))
    }

    /// Every folder of the library folders, each library folder before those below it, with what each holds itself: for
    /// the page *Folders*, and where *Copy to…* and *Move to…* go.
    pub fn folders(&self) -> Result<Vec<FolderNode>> {
        folders::tree(&*self.inner.library.get()?)
    }

    /// The path of a file that is no photo or video, by its id: to open it, or show it in Explorer.
    pub fn file_path(&self, id: i64) -> Result<PathBuf> {
        self.inner
            .paths("file", &[id])?
            .pop()
            .and_then(|(_, path)| path)
            .ok_or_else(|| Error::NotFound(format!("file {id}")))
    }

    /// A folder's path, by its id.
    pub fn folder_path(&self, id: i64) -> Result<PathBuf> {
        let (library_folder, relative) = self.inner.folder_place(id)?;
        Ok(folders::absolute(&library_folder.path, &relative))
    }

    /// The paths of a selection's items, files and folders, in that order, for a drag out of the window into
    /// Explorer, which then copies or moves them itself. A library folder itself is left out, as Shoebox never moves
    /// one, and so is what the library does not know or is no longer on the disk.
    pub fn paths_of(&self, selection: &Selection) -> Result<Vec<PathBuf>> {
        let mut paths: Vec<PathBuf> = self
            .inner
            .item_paths(&selection.items)?
            .into_iter()
            .chain(self.inner.paths("file", &selection.files)?)
            .filter_map(|(_, path)| path)
            .collect();
        for &id in &selection.folders {
            if let Ok((library_folder, relative)) = self.inner.folder_place(id)
                && !relative.is_empty()
            {
                paths.push(folders::absolute(&library_folder.path, &relative));
            }
        }
        paths.retain(|path| path.exists());
        Ok(paths)
    }

    /// A file's thumbnail as the system makes it (a PDF's first page, a document's), made each time it is asked for:
    /// `None` where the system makes none.
    pub fn file_thumbnail(&self, id: i64, size: ThumbnailSize) -> Result<Option<Thumbnail>> {
        let path = self.file_path(id)?;
        let format = files::format_by_extension(&path.to_string_lossy());
        let source = thumbnails::Source {
            path: &path,
            format: &format,
            orientation: 1,
            kept_rotation: 0,
            size: None,
        };
        let made = catch_unwind(AssertUnwindSafe(|| thumbnails::make(&source, size))).unwrap_or(None);
        Ok(made.map(|made| Thumbnail {
            mime_type: thumbnails::mime_type(&made.bytes),
            bytes: made.bytes,
        }))
    }

    /// Copies items, files and folders into a folder: a name there already gets ` (2)`, ` (3)`, and nothing is
    /// overwritten. What lands in a library folder joins the library without waiting for the watcher.
    pub fn copy_to(&self, selection: &Selection, destination: &Path) -> Result<CopyReport> {
        self.copy_to_watched(selection, destination, &Transfer::unwatched())
    }

    /// `copy_to`, telling `transfer` how far it is as it goes: told to stop, it stops between files, and a folder half
    /// copied goes again; what was copied stays.
    pub fn copy_to_watched(
        &self,
        selection: &Selection,
        destination: &Path,
        transfer: &Transfer,
    ) -> Result<CopyReport> {
        let destination = self.copy_destination(destination)?;
        let mut report = CopyReport {
            copied: 0,
            failed: 0,
            destination: destination.to_string_lossy().into_owned(),
            stopped: false,
        };
        let mut sources: Vec<(PathBuf, bool)> = Vec::new();
        let known = self
            .inner
            .paths("item", &selection.items)?
            .into_iter()
            .chain(self.inner.paths("file", &selection.files)?);
        for (_, path) in known {
            match path {
                Some(path) => sources.push((path, false)),
                None => report.failed += 1,
            }
        }
        for &id in &selection.folders {
            match self.folder_path(id) {
                Ok(path) => sources.push((path, true)),
                Err(error) => {
                    log::warn!("could not copy folder {id}: {error}");
                    report.failed += 1;
                }
            }
        }
        self.copy_sources(&sources, &destination, transfer, &mut report);
        Ok(report)
    }

    /// Copies files and folders from anywhere, as dropped from Explorer, into a folder as `copy_to` does: a name taken
    /// gets a number, nothing is overwritten, a folder comes whole or not at all, and a stop keeps what came so far.
    pub fn copy_paths_to(&self, paths: &[PathBuf], destination: &Path, transfer: &Transfer) -> Result<CopyReport> {
        let destination = self.copy_destination(destination)?;
        let mut report = CopyReport {
            copied: 0,
            failed: 0,
            destination: destination.to_string_lossy().into_owned(),
            stopped: false,
        };
        let sources: Vec<(PathBuf, bool)> = paths
            .iter()
            .map(|path| {
                let folder = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir());
                (path.clone(), folder)
            })
            .collect();
        self.copy_sources(&sources, &destination, transfer, &mut report);
        Ok(report)
    }

    /// Moves files and folders from anywhere, as dropped from Explorer, into a folder as `move_to` does: a name taken
    /// gets a number and nothing is replaced. What the library knows keeps its rows, an item its albums and a folder
    /// its album; a library folder, and a folder that holds one, stays where it is. Told to stop, it stops between
    /// them: what moved stays moved, and the rest stays where it was, a folder whole.
    pub fn move_paths_to(&self, paths: &[PathBuf], destination: &Path, transfer: &Transfer) -> Result<MoveReport> {
        let destination = self.copy_destination(destination)?;
        let place = self.inner.place_of(&destination)?;
        let mut report = MoveReport {
            moved: 0,
            failed: 0,
            already_there: 0,
            in_library: place.is_some(),
            destination: destination.to_string_lossy().into_owned(),
            stopped: false,
        };
        let library_folders = folders::all(&*self.inner.library.get()?)?;
        let measures: Vec<Measure> = paths.iter().map(|path| Measure::of(path)).collect();
        transfer.expect(measures.iter().fold(Measure::default(), |all, one| all.plus(*one)));
        let mut items: Vec<(i64, PathBuf, PathBuf)> = Vec::new();
        let mut files: Vec<(i64, PathBuf, PathBuf)> = Vec::new();
        let mut queued: Vec<PathBuf> = Vec::new();
        {
            // As in `move_to_watched`: not in the middle of the indexer's step.
            let _files = self.inner.indexer.hold_files();
            for (path, measure) in paths.iter().zip(measures) {
                if transfer.stopped() {
                    report.stopped = true;
                    break;
                }
                let folder = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir());
                if path
                    .parent()
                    .is_some_and(|parent| folders::key(parent) == folders::key(&destination))
                {
                    report.already_there += 1;
                } else if library_folders
                    .iter()
                    .any(|library_folder| folders::contains(path, &library_folder.path))
                {
                    // A library folder itself stays where it is: Settings removes it.
                    report.failed += 1;
                } else {
                    let row = if folder { None } else { self.inner.row_at(path)? };
                    let from = if folder { self.inner.place_of(path)? } else { None };
                    let moved = if folder {
                        operations::move_folder(path, &destination, transfer)
                    } else {
                        operations::move_file(path, &destination, transfer)
                    };
                    match moved {
                        Ok(target) => {
                            report.moved += 1;
                            match row {
                                Some((true, id)) => items.push((id, path.clone(), target.clone())),
                                Some((false, id)) => files.push((id, path.clone(), target.clone())),
                                None => {}
                            }
                            if let Some((library_folder, relative)) = from.filter(|(_, relative)| !relative.is_empty())
                            {
                                let target_place = self.inner.place_of(&target)?;
                                if let Err(error) =
                                    self.inner
                                        .record_folder_move(&library_folder, &relative, target_place.as_ref())
                                {
                                    log::error!(
                                        "the library could not follow the moved folder {}: {error}",
                                        path.display()
                                    );
                                }
                            }
                            queued.push(path.clone());
                            queued.push(target);
                        }
                        Err(error) if transfer::is_stop(&error) => {
                            report.stopped = true;
                            break;
                        }
                        Err(error) => {
                            log::warn!(
                                "could not move {} to {}: {error}",
                                path.display(),
                                destination.display()
                            );
                            report.failed += 1;
                        }
                    }
                }
                transfer.settle(measure);
            }
            // The files have moved: a database that cannot follow is put right by the scan below.
            if let Err(error) = self.inner.record_moves(&items, place.as_ref()) {
                log::error!("the library could not follow {} moved items: {error}", items.len());
            }
            if let Err(error) = self.inner.record_file_moves(&files, place.as_ref()) {
                log::error!("the library could not follow {} moved files: {error}", files.len());
            }
        }
        if !queued.is_empty() {
            // Both ends are scanned: what came from outside the library joins it, and what left a folder of it goes.
            self.inner.indexer.queue_paths(queued);
            self.inner.changed(true, true, true);
            self.files_changed();
        }
        Ok(report)
    }

    fn copy_destination(&self, destination: &Path) -> Result<PathBuf> {
        if !destination.is_dir() {
            return Err(Error::NotFound(format!("folder {}", destination.display())));
        }
        Ok(folders::normalize(destination)?)
    }

    /// Copies files (`false`) and folders (`true`) into a folder, one after another, measured first so that `transfer`
    /// knows how much there is; the copies join the library when they land in it.
    fn copy_sources(
        &self,
        sources: &[(PathBuf, bool)],
        destination: &Path,
        transfer: &Transfer,
        report: &mut CopyReport,
    ) {
        let measures: Vec<Measure> = sources.iter().map(|(path, _)| Measure::of(path)).collect();
        transfer.expect(measures.iter().fold(Measure::default(), |all, one| all.plus(*one)));
        let mut copies = Vec::new();
        for ((source, folder), measure) in sources.iter().zip(measures) {
            if transfer.stopped() {
                report.stopped = true;
                break;
            }
            let copied = if *folder {
                operations::copy_folder(source, destination, transfer)
            } else {
                operations::copy_file(source, destination, transfer)
            };
            match copied {
                Ok(copy) => {
                    report.copied += 1;
                    copies.push(copy);
                }
                Err(error) if transfer::is_stop(&error) => {
                    report.stopped = true;
                    break;
                }
                Err(error) => {
                    log::warn!(
                        "could not copy {} to {}: {error}",
                        source.display(),
                        destination.display()
                    );
                    report.failed += 1;
                }
            }
            transfer.settle(measure);
        }
        let copies: Vec<PathBuf> = copies.iter().filter_map(|copy| folders::normalize(copy).ok()).collect();
        if !copies.is_empty() {
            self.inner.indexer.queue_paths(copies);
        }
    }

    /// Moves items, files and folders into a folder under their names, or ` (2)`, ` (3)` where a name is taken: nothing
    /// is replaced. Into a library folder they keep their rows (an item its albums, a folder its album); anywhere else
    /// they leave the library. What is in that folder already stays where it is; a library folder itself is not moved.
    pub fn move_to(&self, selection: &Selection, destination: &Path) -> Result<MoveReport> {
        self.move_to_watched(selection, destination, &Transfer::unwatched())
    }

    /// `move_to`, telling `transfer` how far it is as it goes. On the same drive a move is a rename, done at once; to
    /// another drive each file, and each folder with everything in it, is copied before its original goes. Told to
    /// stop, it stops between them: what moved stays moved, and the rest stays where it was, a folder whole.
    pub fn move_to_watched(
        &self,
        selection: &Selection,
        destination: &Path,
        transfer: &Transfer,
    ) -> Result<MoveReport> {
        if !destination.is_dir() {
            return Err(Error::NotFound(format!("folder {}", destination.display())));
        }
        let destination = folders::normalize(destination)?;
        let place = self.inner.place_of(&destination)?;
        let mut report = MoveReport {
            moved: 0,
            failed: 0,
            already_there: 0,
            in_library: place.is_some(),
            destination: destination.to_string_lossy().into_owned(),
            stopped: false,
        };
        let in_destination = |path: &Path| {
            path.parent()
                .is_some_and(|folder| folders::key(folder) == folders::key(&destination))
        };
        let items = self.inner.item_paths(&selection.items)?;
        let files = self.inner.paths("file", &selection.files)?;
        let mut folder_moves = Vec::new();
        for &id in &selection.folders {
            match self.inner.folder_place(id) {
                // A library folder itself stays where it is: Settings removes it.
                Ok((library_folder, relative)) if !relative.is_empty() => {
                    let path = folders::absolute(&library_folder.path, &relative);
                    folder_moves.push((library_folder, relative, path));
                }
                _ => report.failed += 1,
            }
        }
        let measure_of = |path: &Option<PathBuf>| path.as_deref().map(Measure::of).unwrap_or_default();
        let item_measures: Vec<Measure> = items.iter().map(|(_, path)| measure_of(path)).collect();
        let file_measures: Vec<Measure> = files.iter().map(|(_, path)| measure_of(path)).collect();
        let folder_measures: Vec<Measure> = folder_moves.iter().map(|(_, _, path)| Measure::of(path)).collect();
        transfer.expect(
            item_measures
                .iter()
                .chain(&file_measures)
                .chain(&folder_measures)
                .fold(Measure::default(), |all, one| all.plus(*one)),
        );

        let mut queued: Vec<PathBuf> = Vec::new();
        let mut files_moved = false;
        {
            // Not in the middle of the indexer's scan, reading or thumbnails: each would find a file gone from where it
            // was listed.
            let _files = self.inner.indexer.hold_files();
            for (table, paths, measures) in [("item", &items, &item_measures), ("file", &files, &file_measures)] {
                let mut moved: Vec<(i64, PathBuf, PathBuf)> = Vec::new();
                for ((id, path), measure) in paths.iter().zip(measures) {
                    if transfer.stopped() {
                        report.stopped = true;
                        break;
                    }
                    match path {
                        None => report.failed += 1,
                        Some(path) if in_destination(path) => report.already_there += 1,
                        Some(path) => match operations::move_file(path, &destination, transfer) {
                            Ok(target) => moved.push((*id, path.clone(), target)),
                            Err(error) if transfer::is_stop(&error) => {
                                report.stopped = true;
                                break;
                            }
                            Err(error) => {
                                log::warn!(
                                    "could not move {} to {}: {error}",
                                    path.display(),
                                    destination.display()
                                );
                                report.failed += 1;
                            }
                        },
                    }
                    transfer.settle(*measure);
                }
                // The files have moved: a database that cannot follow is put right by the scan below.
                let recorded = if table == "item" {
                    self.inner.record_moves(&moved, place.as_ref())
                } else {
                    self.inner.record_file_moves(&moved, place.as_ref())
                };
                if let Err(error) = recorded {
                    log::error!("the library could not follow {} moved files: {error}", moved.len());
                }
                report.moved += u32::try_from(moved.len()).unwrap_or(u32::MAX);
                files_moved |= table == "file" && !moved.is_empty();
                queued.extend(moved.into_iter().flat_map(|(_, from, to)| [from, to]));
                if report.stopped {
                    break;
                }
            }
            for ((library_folder, relative, path), measure) in folder_moves.iter().zip(&folder_measures) {
                if report.stopped || transfer.stopped() {
                    report.stopped = true;
                    break;
                }
                if in_destination(path) {
                    report.already_there += 1;
                } else {
                    match operations::move_folder(path, &destination, transfer) {
                        Ok(target) => {
                            let target_place = self.inner.place_of(&target)?;
                            if let Err(error) =
                                self.inner
                                    .record_folder_move(library_folder, relative, target_place.as_ref())
                            {
                                log::error!(
                                    "the library could not follow the moved folder {}: {error}",
                                    path.display()
                                );
                            }
                            report.moved += 1;
                            files_moved = true;
                            queued.push(path.clone());
                            queued.push(target);
                        }
                        Err(error) if transfer::is_stop(&error) => {
                            report.stopped = true;
                            break;
                        }
                        Err(error) => {
                            log::warn!(
                                "could not move {} to {}: {error}",
                                path.display(),
                                destination.display()
                            );
                            report.failed += 1;
                        }
                    }
                }
                transfer.settle(*measure);
            }
        }
        if !queued.is_empty() {
            // Both ends are scanned too: what a row cannot know, as a file kept online only that arrived downloaded.
            self.inner.indexer.queue_paths(queued);
            self.inner.changed(true, true, true);
            if files_moved {
                self.files_changed();
            }
        }
        Ok(report)
    }

    /// Moves items, files and folders to the Recycle Bin (the trash elsewhere) and takes them out of the library. A
    /// library folder itself is not moved: Settings removes it from the library. Returns how many were moved.
    pub fn recycle(&self, selection: &Selection) -> Result<u32> {
        let mut done = if selection.items.is_empty() {
            0
        } else {
            self.move_to_recycle_bin(&selection.items)?
        };
        let known: Vec<(i64, PathBuf)> = self
            .inner
            .paths("file", &selection.files)?
            .into_iter()
            .filter_map(|(id, path)| path.map(|path| (id, path)))
            .collect();
        let mut places: Vec<(folders::LibraryFolder, String)> = Vec::new();
        for &id in &selection.folders {
            if let Ok((library_folder, relative)) = self.inner.folder_place(id)
                && !relative.is_empty()
            {
                places.push((library_folder, relative));
            }
        }
        let paths: Vec<PathBuf> = known
            .iter()
            .map(|(_, path)| path.clone())
            .chain(
                places
                    .iter()
                    .map(|(library_folder, relative)| folders::absolute(&library_folder.path, relative)),
            )
            .collect();
        if paths.is_empty() {
            return Ok(done);
        }
        let moved = {
            let _files = self.inner.indexer.hold_files();
            operations::move_to_recycle_bin(&paths)
        };
        done += u32::try_from(moved.iter().filter(|moved| **moved).count()).unwrap_or(u32::MAX);
        // Those moved, and those already gone, leave the library.
        let leaving: Vec<i64> = known
            .iter()
            .zip(&moved)
            .filter(|((_, path), moved)| **moved || !path.exists())
            .map(|((id, _), _)| *id)
            .collect();
        {
            let connection = self.inner.library.get()?;
            let mut remove = connection.prepare_cached("delete from file where id = ?1")?;
            for id in &leaving {
                remove.execute([id])?;
            }
        }
        for ((library_folder, relative), moved) in places.iter().zip(&moved[known.len()..]) {
            if *moved || !folders::absolute(&library_folder.path, relative).exists() {
                self.inner.forget_folder(library_folder.id, relative)?;
            }
        }
        self.inner.changed(true, true, true);
        self.files_changed();
        Ok(done)
    }

    /// Renames an item, a file or a folder (not a library folder) where it is, and returns its name now. A name taken
    /// fails (`Error::Exists`): nothing is replaced. The library follows: an item keeps its albums, a folder its album;
    /// a file renamed into a photo or a video, or out of one, is found again as what it is now.
    pub fn rename(&self, target: Target, name: &str) -> Result<String> {
        if !operations::valid_name(name) {
            return Err(Error::Invalid(format!("{name:?} is no name for a file")));
        }
        match target {
            Target::Item { id } | Target::File { id } => {
                let item = matches!(target, Target::Item { .. });
                let path = self
                    .inner
                    .paths(if item { "item" } else { "file" }, &[id])?
                    .pop()
                    .and_then(|(_, path)| path)
                    .ok_or_else(|| Error::NotFound(format!("{id}")))?;
                if path.file_name().is_some_and(|current| current == name) {
                    return Ok(name.to_string());
                }
                let renamed = {
                    let _files = self.inner.indexer.hold_files();
                    let renamed = operations::rename(&path, name).map_err(|error| taken(error, name))?;
                    let folder = renamed.parent().unwrap_or(&renamed).to_path_buf();
                    let place = self.inner.place_of(&folder)?;
                    let moved = [(id, path.clone(), renamed.clone())];
                    let still = files::item_kind(files::file_kind(name)).is_some() == item;
                    let recorded = match (still, item) {
                        (true, true) => self.inner.record_moves(&moved, place.as_ref()),
                        (true, false) => self.inner.record_file_moves(&moved, place.as_ref()),
                        (false, true) => self.inner.remove_items(&[id]),
                        (false, false) => self.inner.record_file_moves(&moved, None),
                    };
                    if let Err(error) = recorded {
                        log::error!("the library could not follow {} renamed: {error}", path.display());
                    }
                    renamed
                };
                self.inner.indexer.queue_paths(vec![path, renamed]);
            }
            Target::Folder { id } => {
                let (library_folder, relative) = self.inner.folder_place(id)?;
                if relative.is_empty() {
                    return Err(Error::Invalid("a library folder keeps its name".into()));
                }
                if !files::folder_is_scanned(name) {
                    return Err(Error::Invalid(format!("{name:?}: Shoebox leaves such folders out")));
                }
                let path = folders::absolute(&library_folder.path, &relative);
                if path.file_name().is_some_and(|current| current == name) {
                    return Ok(name.to_string());
                }
                let renamed = {
                    let _files = self.inner.indexer.hold_files();
                    let renamed = operations::rename(&path, name).map_err(|error| taken(error, name))?;
                    let to = folders::join(folders::parent(&relative).unwrap_or_default(), name);
                    let place = (library_folder.clone(), to);
                    if let Err(error) = self.inner.record_folder_move(&library_folder, &relative, Some(&place)) {
                        log::error!("the library could not follow {} renamed: {error}", path.display());
                    }
                    renamed
                };
                self.inner.indexer.queue_paths(vec![path, renamed]);
            }
        }
        self.inner.changed(true, true, true);
        self.files_changed();
        Ok(name.to_string())
    }

    /// Makes a folder in a folder of the library. A name taken fails (`Error::Exists`).
    pub fn create_folder(&self, parent_id: i64, name: &str) -> Result<FolderNode> {
        if !operations::valid_name(name) || !files::folder_is_scanned(name) {
            return Err(Error::Invalid(format!("{name:?} is no name for a folder")));
        }
        let (library_folder, parent) = self.inner.folder_place(parent_id)?;
        let path = folders::absolute(&library_folder.path, &parent).join(name);
        fs::create_dir(&path).map_err(|error| taken(error, name))?;
        let relative = folders::join(&parent, name);
        let id = {
            let mut connection = self.inner.library.get()?;
            let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let id = scan::folder_row(&transaction, library_folder.id, &library_folder.path, &relative)?;
            transaction.commit()?;
            id
        };
        self.inner.changed(false, false, true);
        Ok(FolderNode {
            id,
            library_folder_id: library_folder.id,
            parent_id: Some(parent_id),
            name: name.to_string(),
            path: path.to_string_lossy().into_owned(),
            items: 0,
            files: 0,
            first_day: None,
            last_day: None,
            cover_item_id: None,
            cover_stamp: None,
        })
    }

    /// Files a phone sent may have been moved away, renamed or deleted: the page *From phone* leaves them out.
    fn files_changed(&self) {
        self.inner.received_may_be_gone();
    }

    /// The groups of duplicates, the newest first, and how much is still to compare (`docs/architecture.md`,
    /// *Duplicates*): files the same byte for byte, and photos and videos that look alike as the setting
    /// `similar_duplicates` says.
    pub fn duplicates(&self) -> Result<DuplicateList> {
        let similar = duplicates::distance_for(self.inner.settings().similar_duplicates);
        let connection = self.inner.library.get()?;
        let mut list = duplicates::list(&connection, similar)?;
        list.pending = duplicates::pending(&connection, similar.is_some())?;
        Ok(list)
    }

    /// Resolves groups of duplicates as Immich does: the members to recycle go to the Recycle Bin, and where one is
    /// kept, it joins every album of one's own the others were in; several kept are not shown together again. A
    /// member both to keep and to recycle is refused.
    pub fn resolve_duplicates(&self, resolutions: &[DuplicateResolution]) -> Result<DuplicateOutcome> {
        for resolution in resolutions {
            if resolution.keep.iter().any(|key| resolution.recycle.contains(key)) {
                return Err(Error::Invalid("a duplicate is both to keep and to recycle".into()));
            }
        }
        let mut albums_changed = false;
        {
            let mut connection = self.inner.library.get()?;
            for resolution in resolutions {
                if let [kept] = resolution.keep[..]
                    && kept > 0
                {
                    let others: Vec<i64> = resolution.recycle.iter().copied().filter(|key| *key > 0).collect();
                    for album in duplicates::own_albums_of(&connection, &others)? {
                        albums::add(&mut connection, album, &[kept])?;
                        albums_changed = true;
                    }
                }
            }
            let kept: Vec<Vec<i64>> = resolutions
                .iter()
                .filter(|resolution| resolution.keep.len() > 1)
                .map(|resolution| resolution.keep.clone())
                .collect();
            duplicates::dismiss(&connection, &kept)?;
        }
        let keys: Vec<i64> = resolutions
            .iter()
            .flat_map(|resolution| resolution.recycle.iter().copied())
            .collect();
        let selection = Selection {
            items: keys.iter().copied().filter(|key| *key > 0).collect(),
            files: keys.iter().copied().filter(|key| *key < 0).map(|key| -key).collect(),
            folders: Vec::new(),
        };
        let recycled = if keys.is_empty() {
            self.inner.emit(LibraryEvent::Changed(LibraryChange {
                items: albums_changed,
                albums: albums_changed,
                folders: false,
                duplicates: true,
            }));
            0
        } else {
            self.recycle(&selection)?
        };
        let total = u32::try_from(keys.len()).unwrap_or(u32::MAX);
        Ok(DuplicateOutcome {
            groups: u32::try_from(resolutions.len()).unwrap_or(u32::MAX),
            recycled,
            failed: total.saturating_sub(recycled),
        })
    }

    /// Keeps every member of each group, as *Keep all* does: they are not shown together again.
    pub fn keep_duplicates(&self, groups: &[Vec<i64>]) -> Result<()> {
        duplicates::dismiss(&*self.inner.library.get()?, groups)?;
        self.inner.emit(LibraryEvent::Changed(LibraryChange {
            duplicates: true,
            ..LibraryChange::default()
        }));
        Ok(())
    }

    /// Searches the albums, the items and the files (`search.rs`). It counts every photo and video found, and lists
    /// the latest of those `show` asks for, at most `limit`. A search for nothing finds nothing.
    pub fn search(&self, query: &SearchQuery) -> Result<SearchResults> {
        let filter = &query.filter;
        let mut results = SearchResults {
            albums: Vec::new(),
            photos: 0,
            videos: 0,
            items: Vec::new(),
            file_count: 0,
            files: Vec::new(),
        };
        if search::is_empty(filter) {
            return Ok(results);
        }
        let connection = self.inner.library.get()?;
        let found = timeline::timeline(
            &connection,
            &TimelineQuery {
                sort: SortField::Taken,
                order: SortOrder::Desc,
                show: ShowFilter::All,
                album: None,
                search: Some(filter.clone()),
                folder: None,
            },
        )?;
        let mut listed = 0u32;
        for group in found.groups {
            let mut items = Vec::new();
            for entry in group.items {
                let video = entry.2 == 1;
                if video {
                    results.videos += 1;
                } else {
                    results.photos += 1;
                }
                let shown = match query.show {
                    ShowFilter::Photos => !video,
                    ShowFilter::Videos => video,
                    _ => true,
                };
                if shown && listed < query.limit {
                    items.push(entry);
                    listed += 1;
                }
            }
            if !items.is_empty() {
                results.items.push(TimelineGroup {
                    day: group.day,
                    items,
                    files: Vec::new(),
                    sequence: None,
                    item_facts: Vec::new(),
                });
            }
        }
        results.albums = search::albums(albums::list(&connection, self.inner.settings().folder_albums)?, filter);
        (results.file_count, results.files) = search::files(&connection, filter, query.file_limit)?;
        Ok(results)
    }

    /// What there is to search, for the search window's suggestions.
    pub fn search_overview(&self) -> Result<SearchOverview> {
        let connection = self.inner.library.get()?;
        let items = search::item_overview(&connection)?;
        let list = albums::list(&connection, self.inner.settings().folder_albums)?;
        let albums = list.own.len() + list.folders.iter().filter(|album| !album.hidden).count();
        let (files, extensions) = search::file_overview(&connection)?;
        Ok(SearchOverview {
            photos: items.photos,
            videos: items.videos,
            albums: u32::try_from(albums).unwrap_or(u32::MAX),
            files,
            months: items.months,
            cameras: items.cameras,
            extensions: search::extensions(items.extensions, extensions),
        })
    }
}
