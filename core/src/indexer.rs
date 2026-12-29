//! The indexer: one thread that scans what changed, reads what is new or changed, then makes the missing thumbnails,
//! the newest first, with one fewer worker than the processor has cores. It waits while the user pauses it, and on
//! battery when the setting says so; it reports its progress through the event sink.

use std::collections::{BTreeSet, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rusqlite::{Connection, TransactionBehavior, params};

use crate::duplicates;
use crate::error::Result;
use crate::files;
use crate::folders::{self, LibraryFolder};
use crate::metadata::{self, Metadata};
use crate::model::{IndexState, IndexStatus, ItemKind, LibraryChange, LibraryEvent, PauseReason};
use crate::scan::{self, Scope};
use crate::taken::{self, Taken};
use crate::thumbnails;
use crate::{Inner, ThumbnailSize, platform};

const READ_BATCH: usize = 256;
const THUMBNAIL_BATCH: usize = 32;
/// How often the status goes out while it changes.
const STATUS_INTERVAL: Duration = Duration::from_millis(250);
/// How often the UI hears that items changed while the indexer works.
const CHANGE_INTERVAL: Duration = Duration::from_millis(1500);
/// How often the items are counted for the status while the indexer works.
const COUNT_INTERVAL: Duration = Duration::from_secs(1);
/// How often a missing library folder is looked for while nothing else is to be done.
const MISSING_CHECK: Duration = Duration::from_secs(60);

/// What is to be scanned.
#[derive(Debug, Default)]
struct Jobs {
    all: bool,
    library_folders: BTreeSet<i64>,
    paths: Vec<PathBuf>,
}

impl Jobs {
    fn is_empty(&self) -> bool {
        !self.all && self.library_folders.is_empty() && self.paths.is_empty()
    }
}

struct State {
    jobs: Jobs,
    status: IndexStatus,
    /// The library folders being scanned now.
    scanning: BTreeSet<i64>,
    last_status: Option<Instant>,
    /// Set to have the thread look again at what there is to do.
    woken: bool,
}

/// What the API and the watcher share with the indexer's thread.
pub(crate) struct Indexer {
    state: Mutex<State>,
    wake: Condvar,
    stop: AtomicBool,
    user_paused: AtomicBool,
    /// Thumbnails the UI is waiting for now; the background ones wait for them.
    pub(crate) on_demand: AtomicUsize,
    /// Held while the thread scans, reads a batch or makes a batch of thumbnails, and while items are moved: a move
    /// never falls in the middle of one, which would find a file gone from where it listed it.
    files: Mutex<()>,
    /// Whether the work runs at the system's background priority: started with Windows, until the window opens.
    quiet: AtomicBool,
}

impl Indexer {
    pub(crate) fn new(status: IndexStatus) -> Indexer {
        Indexer {
            state: Mutex::new(State {
                jobs: Jobs::default(),
                status,
                scanning: BTreeSet::new(),
                last_status: None,
                woken: false,
            }),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
            user_paused: AtomicBool::new(false),
            on_demand: AtomicUsize::new(0),
            files: Mutex::new(()),
            quiet: AtomicBool::new(false),
        }
    }

    /// Lets the work run at the system's background priority, or at the normal one again; a running step finishes as
    /// it began.
    pub(crate) fn set_quiet(&self, quiet: bool) {
        self.quiet.store(quiet, Ordering::Relaxed);
    }

    pub(crate) fn quiet(&self) -> bool {
        self.quiet.load(Ordering::Relaxed)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Waits for the step the thread is in, and keeps it from starting another until dropped.
    pub(crate) fn hold_files(&self) -> MutexGuard<'_, ()> {
        self.files.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn status(&self) -> IndexStatus {
        self.lock().status.clone()
    }

    pub(crate) fn scanning(&self) -> Vec<i64> {
        self.lock().scanning.iter().copied().collect()
    }

    pub(crate) fn queue_all(&self) {
        self.lock().jobs.all = true;
        self.wake.notify_all();
    }

    pub(crate) fn queue_library_folder(&self, id: i64) {
        self.lock().jobs.library_folders.insert(id);
        self.wake.notify_all();
    }

    pub(crate) fn queue_paths(&self, paths: Vec<PathBuf>) {
        self.lock().jobs.paths.extend(paths);
        self.wake.notify_all();
    }

    /// Has the thread look again at what there is to do: after a setting changed, or the thumbnails were deleted.
    pub(crate) fn wake(&self) {
        self.lock().woken = true;
        self.wake.notify_all();
    }

    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.lock().woken = true;
        self.wake.notify_all();
    }

    pub(crate) fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Pauses or resumes at the user's request; returns the status right away.
    pub(crate) fn set_user_paused(&self, paused: bool) -> IndexStatus {
        self.user_paused.store(paused, Ordering::Relaxed);
        let mut state = self.lock();
        if paused {
            state.status.state = IndexState::Paused;
            state.status.paused_reason = Some(PauseReason::User);
        } else if state.status.paused_reason == Some(PauseReason::User) {
            // What the thread goes back to, as far as the counts tell; it sets the state itself in a moment.
            let status = &state.status;
            let next = if !state.jobs.is_empty() {
                IndexState::Scanning
            } else if status.items_read < status.items_total {
                IndexState::Reading
            } else if status.thumbnails_done < status.thumbnails_total {
                IndexState::Thumbnails
            } else {
                IndexState::Idle
            };
            state.status.state = next;
            state.status.paused_reason = None;
        }
        state.woken = true;
        let status = state.status.clone();
        drop(state);
        self.wake.notify_all();
        status
    }

    pub(crate) fn keep_going(&self) -> bool {
        !self.stopping() && !self.user_paused.load(Ordering::Relaxed)
    }

    fn take_jobs(&self) -> Option<Jobs> {
        let mut state = self.lock();
        if state.jobs.is_empty() {
            None
        } else {
            Some(std::mem::take(&mut state.jobs))
        }
    }

    fn has_jobs(&self) -> bool {
        !self.lock().jobs.is_empty()
    }

    /// Waits until it is woken, or for at most `timeout`; with `for_jobs`, also until something is queued.
    fn wait(&self, timeout: Duration, for_jobs: bool) {
        let mut state = self.lock();
        let deadline = Instant::now() + timeout;
        while (!for_jobs || state.jobs.is_empty()) && !state.woken && !self.stopping() {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            state = self
                .wake
                .wait_timeout(state, deadline - now)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
        state.woken = false;
    }

    /// Changes the status; returns it when it is to go out (its state changed, or the interval passed).
    fn update(&self, change: impl FnOnce(&mut IndexStatus)) -> Option<IndexStatus> {
        let mut state = self.lock();
        let before = state.status.clone();
        change(&mut state.status);
        if state.status == before {
            return None;
        }
        let state_changed = state.status.state != before.state || state.status.paused_reason != before.paused_reason;
        let due = state.last_status.is_none_or(|last| last.elapsed() >= STATUS_INTERVAL);
        if state_changed || due {
            state.last_status = Some(Instant::now());
            Some(state.status.clone())
        } else {
            None
        }
    }

    fn set_scanning(&self, library_folders: BTreeSet<i64>) {
        self.lock().scanning = library_folders;
    }
}

/// What changed since the UI last heard, told at most every 1.5 seconds while the indexer works.
struct Changes {
    pending: LibraryChange,
    last: Instant,
}

impl Changes {
    fn add(&mut self, change: LibraryChange) {
        self.pending.items |= change.items;
        self.pending.albums |= change.albums;
        self.pending.folders |= change.folders;
        self.pending.duplicates |= change.duplicates;
    }

    fn flush(&mut self, inner: &Inner, now: bool) {
        let pending = self.pending;
        if pending == LibraryChange::default() || (!now && self.last.elapsed() < CHANGE_INTERVAL) {
            return;
        }
        self.pending = LibraryChange::default();
        self.last = Instant::now();
        inner.emit(LibraryEvent::Changed(pending));
    }
}

/// The indexer's thread.
pub(crate) fn run(inner: &Inner) {
    let (mut library, thumbnail_db) = match (inner.library.connect(), inner.thumbnails.connect()) {
        (Ok(library), Ok(thumbnails)) => (library, thumbnails),
        (Err(error), _) | (_, Err(error)) => {
            log::error!("the indexer cannot open the databases: {error}");
            return;
        }
    };
    let workers = std::thread::available_parallelism().map_or(1, |cores| cores.get().saturating_sub(1).max(1));
    let mut changes = Changes {
        pending: LibraryChange::default(),
        last: Instant::now(),
    };
    let mut counted = Instant::now();
    let mut missing_checked = Instant::now();
    let mut purged = false;
    let mut duplicates = duplicates::Work::default();
    inner.refresh_watcher();
    if let Err(error) = refresh_counts(inner, &library) {
        log::warn!("counting the items: {error}");
    }
    let mut quiet = false;
    while !inner.indexer.stopping() {
        if inner.indexer.quiet() != quiet {
            quiet = !quiet;
            platform::background_thread(quiet);
        }
        let step = step(
            inner,
            &mut library,
            &thumbnail_db,
            workers,
            &mut changes,
            &mut counted,
            &mut duplicates,
        );
        match step {
            Ok(Step::Worked) => {
                changes.flush(inner, false);
                continue;
            }
            Ok(Step::Paused(reason)) => {
                let _ = refresh_counts(inner, &library);
                changes.flush(inner, true);
                inner.status_changed(|status| {
                    status.state = IndexState::Paused;
                    status.paused_reason = Some(reason);
                    status.current_folder = None;
                });
                // Paused, what is queued waits too; resuming wakes the thread, and the battery is looked at again.
                inner.indexer.wait(Duration::from_secs(10), false);
            }
            Ok(Step::Idle) => {
                duplicates.rest();
                let _ = refresh_counts(inner, &library);
                changes.flush(inner, true);
                inner.status_changed(|status| {
                    status.state = IndexState::Idle;
                    status.paused_reason = None;
                    status.current_folder = None;
                });
                if !purged {
                    purged = true;
                    if let Err(error) = purge_orphan_thumbnails(&library, &thumbnail_db) {
                        log::warn!("removing thumbnails of items gone: {error}");
                    }
                }
                if missing_checked.elapsed() >= MISSING_CHECK {
                    missing_checked = Instant::now();
                    look_for_missing(inner, &library);
                }
                inner.indexer.wait(MISSING_CHECK, true);
            }
            Err(error) => {
                log::error!("indexing: {error}");
                changes.flush(inner, true);
                inner.indexer.wait(Duration::from_secs(5), false);
            }
        }
    }
    changes.flush(inner, true);
}

enum Step {
    Worked,
    Paused(PauseReason),
    Idle,
}

fn step(
    inner: &Inner,
    library: &mut Connection,
    thumbnail_db: &Connection,
    workers: usize,
    changes: &mut Changes,
    counted: &mut Instant,
    duplicates: &mut duplicates::Work,
) -> Result<Step> {
    if inner.indexer.user_paused.load(Ordering::Relaxed) {
        return Ok(Step::Paused(PauseReason::User));
    }
    if inner.settings().pause_on_battery && platform::on_battery() && has_work(inner, library)? {
        return Ok(Step::Paused(PauseReason::Battery));
    }
    if *counted + COUNT_INTERVAL <= Instant::now() {
        refresh_counts(inner, library)?;
        *counted = Instant::now();
    }
    if let Some(jobs) = inner.indexer.take_jobs() {
        run_jobs(inner, library, thumbnail_db, jobs, changes)?;
        refresh_counts(inner, library)?;
        *counted = Instant::now();
        return Ok(Step::Worked);
    }
    if read_batch(inner, library, workers, changes)? {
        return Ok(Step::Worked);
    }
    if thumbnail_batch(inner, library, workers, changes)? {
        return Ok(Step::Worked);
    }
    // Comparing for duplicates is the processor's and the disk's work too: it waits on battery, as it would paused.
    if inner.settings().pause_on_battery && platform::on_battery() {
        return Ok(Step::Idle);
    }
    if let Some(changed) = duplicates::step(inner, library, thumbnail_db, workers, duplicates)? {
        changes.add(LibraryChange {
            duplicates: changed,
            ..LibraryChange::default()
        });
        return Ok(Step::Worked);
    }
    Ok(Step::Idle)
}

fn has_work(inner: &Inner, library: &Connection) -> Result<bool> {
    if inner.indexer.has_jobs() {
        return Ok(true);
    }
    let pending: bool = library.query_row(
        "select exists (select 1 from item where pending_read = 1 and offline = 0)
             or exists (select 1 from item where thumbnail_state = 0 and read_state != 0 and offline = 0)",
        [],
        |row| row.get(0),
    )?;
    Ok(pending)
}

fn refresh_counts(inner: &Inner, library: &Connection) -> Result<()> {
    let (total, read, thumbnails_total, thumbnails_done, files_total): (u32, u32, u32, u32, u32) = library.query_row(
        "select count(*), coalesce(sum(pending_read = 0 or offline = 1), 0),
             coalesce(sum(offline = 0 and read_state != 0), 0),
             coalesce(sum(offline = 0 and read_state != 0 and thumbnail_state != 0), 0),
             (select count(*) from file)
         from item",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    )?;
    inner.status_changed(|status| {
        status.items_total = total;
        status.items_read = read;
        status.files_total = files_total;
        status.thumbnails_total = thumbnails_total;
        status.thumbnails_done = thumbnails_done;
    });
    Ok(())
}

/// Deletes the thumbnails of items no longer in the library: those made while their item left, or left behind by
/// an exit in the middle of it.
fn purge_orphan_thumbnails(library: &Connection, thumbnail_db: &Connection) -> Result<()> {
    let items: HashSet<i64> = {
        let mut statement = library.prepare("select id from item")?;
        statement
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    let kept: Vec<i64> = {
        let mut statement = thumbnail_db.prepare("select distinct item_id from thumbnail")?;
        statement
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    let orphans: Vec<i64> = kept.into_iter().filter(|id| !items.contains(id)).collect();
    if !orphans.is_empty() {
        log::info!(
            "removing the thumbnails of {} items no longer in the library",
            orphans.len()
        );
    }
    thumbnails::delete_items(thumbnail_db, &orphans)
}

/// A library folder that was not there is scanned once it is back.
fn look_for_missing(inner: &Inner, library: &Connection) {
    let missing: Vec<(i64, String)> = match library
        .prepare("select id, path from library_folder where missing = 1")
        .and_then(|mut statement| statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?.collect())
    {
        Ok(missing) => missing,
        Err(error) => {
            log::warn!("looking for missing library folders: {error}");
            return;
        }
    };
    for (id, path) in missing {
        if Path::new(&path).is_dir() {
            inner.indexer.queue_library_folder(id);
        }
    }
}

fn run_jobs(
    inner: &Inner,
    library: &mut Connection,
    thumbnail_db: &Connection,
    jobs: Jobs,
    changes: &mut Changes,
) -> Result<()> {
    let library_folders = folders::all(library)?;
    let mut scopes: Vec<Scope> = Vec::new();
    if jobs.all {
        scopes.extend(library_folders.iter().map(|folder| Scope::whole(folder.id)));
    } else {
        for id in &jobs.library_folders {
            if library_folders.iter().any(|folder| folder.id == *id) {
                scopes.push(Scope::whole(*id));
            }
        }
        for path in &jobs.paths {
            let Some(scope) = scope_for_path(&library_folders, path) else {
                continue;
            };
            let covered = scopes.iter().any(|other| {
                other.library_folder_id == scope.library_folder_id
                    && (other == &scope || (other.recursive && other.relative_dir.is_empty()))
            });
            if !covered {
                scopes.push(scope);
            }
        }
    }
    if scopes.is_empty() {
        return Ok(());
    }
    inner
        .indexer
        .set_scanning(scopes.iter().map(|scope| scope.library_folder_id).collect());
    inner.status_changed(|status| {
        status.state = IndexState::Scanning;
        status.paused_reason = None;
    });
    let mut on_folder = |path: &Path| {
        let folder = path.to_string_lossy().into_owned();
        inner.status_changed(|status| status.current_folder = Some(folder));
    };
    let outcome = {
        // No move comes between listing a folder and writing down what it holds.
        let _files = inner.indexer.hold_files();
        scan::scan(library, &scopes, &inner.indexer.stop, &mut on_folder)
    };
    inner.indexer.set_scanning(BTreeSet::new());
    let outcome = outcome?;
    thumbnails::delete_items(thumbnail_db, &outcome.removed_items)?;
    if outcome.added > 0 || outcome.moved > 0 || !outcome.removed_items.is_empty() {
        log::info!(
            "scanned: {} added, {} moved, {} removed",
            outcome.added,
            outcome.moved,
            outcome.removed_items.len()
        );
    }
    changes.add(LibraryChange {
        items: outcome.items_changed,
        albums: outcome.items_changed || outcome.folders_changed,
        folders: outcome.folders_changed,
        duplicates: outcome.items_changed,
    });
    if outcome.folders_changed {
        // A library folder that is back is watched again.
        inner.refresh_watcher();
    }
    if outcome.files_gone {
        // Deleted or moved away in Explorer, as anywhere: what a phone sent there leaves the page From phone.
        inner.received_may_be_gone();
    }
    Ok(())
}

/// The scope a changed path asks for: the folder it is in, or the library folder itself.
fn scope_for_path(library_folders: &[LibraryFolder], path: &Path) -> Option<Scope> {
    let library_folder = library_folders
        .iter()
        .filter(|folder| folders::contains(&folder.path, path))
        .max_by_key(|folder| folder.path.components().count())?;
    let relative = folders::relative(&library_folder.path, path)?;
    let relative_dir = match folders::parent(&relative) {
        Some(parent) => parent.to_string(),
        None => String::new(),
    };
    // A change in a folder the scan leaves out (`.shoebox-receiving`, `$RECYCLE.BIN`) asks for nothing.
    if relative_dir
        .split('/')
        .any(|name| !name.is_empty() && !files::folder_is_scanned(name))
    {
        return None;
    }
    Some(Scope {
        library_folder_id: library_folder.id,
        relative_dir,
        recursive: false,
    })
}

/// Runs `work` on the items with up to `workers` threads, at the system's background priority when `quiet`, as long as
/// `keep_going` says so. `None` for each item not reached.
pub(crate) fn parallel<T: Sync, R: Send>(
    items: &[T],
    workers: usize,
    quiet: bool,
    keep_going: &(dyn Fn() -> bool + Sync),
    work: &(dyn Fn(&T) -> R + Sync),
) -> Vec<Option<R>> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..workers.min(items.len()).max(1) {
            scope.spawn(|| {
                if quiet {
                    platform::background_thread(true);
                }
                while keep_going() {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        break;
                    };
                    let result = work(item);
                    results.lock().unwrap_or_else(|poisoned| poisoned.into_inner())[index] = Some(result);
                }
            });
        }
    });
    results.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct ToRead {
    id: i64,
    stamp: i64,
    path: PathBuf,
    file_name: String,
    kind: ItemKind,
    modified_ms: i64,
    /// The file's orientation as it was read before, if it was.
    orientation: Option<u8>,
    /// The rotation Shoebox keeps for it, in quarter turns (`rotation`).
    kept_rotation: u8,
}

enum Read {
    Done(Box<Metadata>, Taken),
    Failed(&'static str),
}

/// Reads a batch of items' metadata. No move comes between the query that picks them and what they read is written.
fn read_batch(inner: &Inner, library: &mut Connection, workers: usize, changes: &mut Changes) -> Result<bool> {
    let _files = inner.indexer.hold_files();
    let batch: Vec<ToRead> = {
        let mut statement = library.prepare_cached(
            "select i.id, i.stamp, i.relative_path, l.path, i.file_name, i.kind, i.modified_at,
                 case when i.read_state = 1 then i.orientation end, i.kept_rotation
             from item i join library_folder l on l.id = i.library_folder_id
             where i.pending_read = 1 and i.offline = 0
             order by i.modified_at desc limit ?1",
        )?;
        statement
            .query_map([READ_BATCH as i64], |row| {
                let relative: String = row.get(2)?;
                let root: String = row.get(3)?;
                let kind: i64 = row.get(5)?;
                Ok(ToRead {
                    id: row.get(0)?,
                    stamp: row.get(1)?,
                    path: folders::absolute(Path::new(&root), &relative),
                    file_name: row.get(4)?,
                    kind: if kind == 1 { ItemKind::Video } else { ItemKind::Photo },
                    modified_ms: row.get(6)?,
                    orientation: row.get(7)?,
                    kept_rotation: row.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?
    };
    let Some(first) = batch.first() else {
        return Ok(false);
    };
    let folder = first.path.parent().map(|parent| parent.to_string_lossy().into_owned());
    inner.status_changed(|status| {
        status.state = IndexState::Reading;
        status.paused_reason = None;
        status.current_folder = folder;
    });
    let results = parallel(
        &batch,
        workers,
        inner.indexer.quiet(),
        &|| inner.indexer.keep_going(),
        &|item: &ToRead| read_one(item),
    );

    let mut gone = Vec::new();
    let transaction = library.transaction_with_behavior(TransactionBehavior::Immediate)?;
    {
        let mut done = transaction.prepare_cached(
            // Read again, a file whose format or orientation changed gets a new stamp, so that no thumbnail made
            // from what was known before stays.
            "update item set
                 stamp = case when read_state != 0 and (format != ?3 or orientation != ?8) then stamp + 1 else stamp end,
                 thumbnail_state =
                     case when read_state != 0 and (format != ?3 or orientation != ?8) then 0 else thumbnail_state end,
                 format = ?3, mime_type = ?4, width = ?5, height = ?6, aspect_milli = ?7,
                 orientation = ?8, duration_ms = ?9, taken_local = ?10, taken_local_ms = ?11,
                 taken_offset_minutes = ?12, taken_utc = ?13, taken_day = ?14, taken_source = ?15,
                 camera_make = ?16, camera_model = ?17, lens = ?18, f_number = ?19, exposure_time = ?20, iso = ?21,
                 focal_length_mm = ?22, latitude = ?23, longitude = ?24, altitude_m = ?25, kept_rotation = ?26,
                 read_state = 1, read_error = null, pending_read = 0
             where id = ?1 and stamp = ?2",
        )?;
        let mut failed = transaction.prepare_cached(
            "update item set read_state = 2, read_error = ?3, pending_read = 0 where id = ?1 and stamp = ?2",
        )?;
        for (item, result) in batch.iter().zip(results) {
            match result {
                Some(Read::Done(metadata, taken)) => {
                    let taken = taken::change::applied(&transaction, item.id, taken)?;
                    // Turned by another program meanwhile, the file tells its rotation, and Shoebox keeps none.
                    let kept_rotation = match item.orientation {
                        Some(orientation) if orientation != metadata.orientation => 0,
                        _ => item.kept_rotation,
                    };
                    let (width, height) = if kept_rotation % 2 == 1 {
                        (metadata.height, metadata.width)
                    } else {
                        (metadata.width, metadata.height)
                    };
                    let aspect = width.zip(height).map(|(width, height)| aspect_milli(width, height));
                    let camera = metadata.camera.clone().unwrap_or_default();
                    let location = metadata.location.clone();
                    done.execute(params![
                        item.id,
                        item.stamp,
                        metadata.format,
                        files::mime_type(&metadata.format),
                        width,
                        height,
                        aspect,
                        metadata.orientation,
                        metadata.duration_ms,
                        taken.local_text(),
                        taken.local_ms(),
                        taken.offset_minutes,
                        taken.utc_ms,
                        taken.day_text(),
                        taken::source_code(taken.source),
                        camera.make,
                        camera.model,
                        camera.lens,
                        camera.f_number,
                        camera.exposure_time,
                        camera.iso,
                        camera.focal_length_mm,
                        location.as_ref().map(|location| location.latitude),
                        location.as_ref().map(|location| location.longitude),
                        location.as_ref().and_then(|location| location.altitude_m),
                        kept_rotation,
                    ])?;
                }
                Some(Read::Failed(code)) => {
                    failed.execute(params![item.id, item.stamp, code])?;
                    if code == "notFound" {
                        gone.push(item.path.clone());
                    }
                }
                None => {}
            }
        }
    }
    transaction.commit()?;
    if !gone.is_empty() {
        // Gone since the scan: its folder is scanned, and the item leaves.
        inner.indexer.queue_paths(gone);
    }
    changes.add(LibraryChange {
        items: true,
        albums: true,
        folders: false,
        duplicates: false,
    });
    Ok(true)
}

fn read_one(item: &ToRead) -> Read {
    match catch_unwind(AssertUnwindSafe(|| metadata::read(&item.path, item.kind))) {
        Ok(Ok(metadata)) => {
            let taken = taken::decide(&metadata.found, &item.file_name, item.modified_ms);
            Read::Done(Box::new(metadata), taken)
        }
        Ok(Err(error)) => {
            log::warn!("could not read {}: {error}", item.path.display());
            Read::Failed(if error.kind() == std::io::ErrorKind::NotFound {
                "notFound"
            } else {
                "io"
            })
        }
        Err(_) => {
            log::warn!("reading {} failed: its metadata is malformed", item.path.display());
            Read::Failed("malformed")
        }
    }
}

/// Width / height × 1000.
pub(crate) fn aspect_milli(width: u32, height: u32) -> u32 {
    if height == 0 {
        return 1000;
    }
    let aspect = (u64::from(width) * 1000 + u64::from(height) / 2) / u64::from(height);
    u32::try_from(aspect).unwrap_or(u32::MAX).clamp(50, 20_000)
}

/// Makes a batch of thumbnails. No move comes between the query that picks the items and what was made is written.
fn thumbnail_batch(inner: &Inner, library: &mut Connection, workers: usize, changes: &mut Changes) -> Result<bool> {
    let _files = inner.indexer.hold_files();
    let batch: Vec<(i64, i64)> = {
        let mut statement = library.prepare_cached(
            "select id, stamp from item where thumbnail_state = 0 and read_state != 0 and offline = 0
             order by taken_local_ms desc limit ?1",
        )?;
        statement
            .query_map([THUMBNAIL_BATCH as i64], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    if batch.is_empty() {
        return Ok(false);
    }
    inner.status_changed(|status| {
        status.state = IndexState::Thumbnails;
        status.paused_reason = None;
        status.current_folder = None;
    });
    let results = parallel(
        &batch,
        workers,
        inner.indexer.quiet(),
        &|| inner.indexer.keep_going(),
        &|&(id, _): &(i64, i64)| {
            // What the UI waits for goes first.
            while inner.indexer.on_demand.load(Ordering::Relaxed) > 0 && inner.indexer.keep_going() {
                std::thread::sleep(Duration::from_millis(20));
            }
            match inner.grid_thumbnail_for_indexer(id) {
                Ok(result) => result,
                Err(error) => {
                    log::warn!("thumbnail of item {id}: {error}");
                    None
                }
            }
        },
    );
    let transaction = library.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut sizes_learned = false;
    {
        let mut statement = transaction.prepare_cached(
            "update item set thumbnail_state = ?3, aspect_milli = coalesce(aspect_milli, ?4) where id = ?1 and stamp = ?2",
        )?;
        for (&(id, stamp), result) in batch.iter().zip(results) {
            let Some(Some(grid)) = result else {
                continue;
            };
            if grid.stamp != stamp {
                continue;
            }
            let aspect = grid.size.map(|(width, height)| aspect_milli(width, height));
            let changed = statement.execute(params![id, stamp, if grid.made { 1 } else { 2 }, aspect])?;
            sizes_learned |= changed > 0 && aspect.is_some();
        }
    }
    transaction.commit()?;
    if sizes_learned {
        changes.add(LibraryChange {
            items: true,
            albums: false,
            folders: false,
            duplicates: false,
        });
    }
    Ok(true)
}

/// What making an item's grid thumbnail tells the indexer.
struct Grid {
    /// Whether a decoder could read the file.
    made: bool,
    /// The item's stamp it was made for.
    stamp: i64,
    /// The thumbnail's size, which gives the aspect ratio where the metadata did not.
    size: Option<(u32, u32)>,
}

impl Inner {
    /// The grid thumbnail for the indexer; `None` when the item is gone.
    fn grid_thumbnail_for_indexer(&self, id: i64) -> Result<Option<Grid>> {
        let Some(item) = self.thumbnail_item(id)? else {
            return Ok(None);
        };
        let bytes = self.thumbnail_bytes(&item, ThumbnailSize::Grid)?;
        let size = bytes.as_deref().and_then(thumbnails::dimensions);
        Ok(Some(Grid {
            made: bytes.is_some(),
            stamp: item.stamp,
            size,
        }))
    }

    /// Sends a status that changed, when it is due.
    pub(crate) fn status_changed(&self, change: impl FnOnce(&mut IndexStatus)) {
        if let Some(status) = self.indexer.update(change) {
            self.emit(LibraryEvent::Status(status));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aspect_ratios() {
        assert_eq!(aspect_milli(4032, 3024), 1333);
        assert_eq!(aspect_milli(1080, 1920), 563);
        assert_eq!(aspect_milli(100, 0), 1000);
        assert_eq!(aspect_milli(100_000, 10), 20_000);
    }

    #[test]
    fn a_changed_path_scans_its_folder() {
        let root = folders::normalize(Path::new("/photos")).unwrap();
        let nested = folders::normalize(Path::new("/photos/2026/nested")).unwrap();
        let library_folders = vec![
            LibraryFolder {
                id: 1,
                path: root.clone(),
            },
            LibraryFolder {
                id: 2,
                path: nested.clone(),
            },
        ];
        let scope = scope_for_path(&library_folders, &root.join("2026").join("a.jpg")).unwrap();
        assert_eq!(
            scope,
            Scope {
                library_folder_id: 1,
                relative_dir: "2026".into(),
                recursive: false
            }
        );
        let scope = scope_for_path(&library_folders, &nested.join("b.jpg")).unwrap();
        assert_eq!(
            scope,
            Scope {
                library_folder_id: 2,
                relative_dir: String::new(),
                recursive: false
            }
        );
        let scope = scope_for_path(&library_folders, &root).unwrap();
        assert_eq!(scope.relative_dir, "");
        assert_eq!(scope_for_path(&library_folders, Path::new("/elsewhere/c.jpg")), None);
    }

    #[test]
    fn parallel_runs_every_item_once() {
        let items: Vec<u32> = (0..100).collect();
        let results = parallel(&items, 4, false, &|| true, &|item: &u32| item * 2);
        assert_eq!(
            results.into_iter().map(Option::unwrap).collect::<Vec<_>>(),
            (0..100).map(|i| i * 2).collect::<Vec<_>>()
        );
        let none = parallel(&items, 4, true, &|| false, &|item: &u32| *item);
        assert!(none.iter().all(Option::is_none));
    }
}
