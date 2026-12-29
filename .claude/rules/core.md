---
paths:
  - "core/**"
---

# The core

- `core/` is `shoebox-core`: all Shoebox knows and does, without a UI. `Library` (`src/lib.rs`) is its whole API and
  `src/model.rs` its values, which `ui/src/api/types.ts` mirrors field for field: a change to one is a change to the
  other, and to `app/src/commands.rs` where a command passes it on.
- The date taken has its rules in `src/taken/mod.rs` alone, stored with their source; every other module reads
  `taken_*` from the database. Changing it (`src/taken/change.rs`) writes it into the file through `src/taken/write.rs`
  alone: only the date fields the rules read, moved by one span and as long as they were (an EXIF of its own where a
  JPEG or PNG has none), into a hidden copy beside the file that `platform::replace_file` puts in its place, under
  `Indexer::hold_files`. A RAW file is never written; its date, and any the file cannot take, is kept in `taken_change`
  and laid over the file's by `change::applied` each time the indexer reads it.
- A photo's rotation (`src/rotation/`) is written the same way, by `operations::rewrite`, never by decoding the picture:
  the EXIF orientation of a JPEG, PNG, WebP or TIFF, the `irot` property of a HEIF or AVIF, for its thumbnail and
  auxiliary pictures too. What the file cannot take is `item.kept_rotation`: `width`, `height` and `aspect_milli` are as
  displayed, with it, and whatever decodes a file turns the picture by `orientation` and then by it. Where metadata lies
  in a file, and putting it back in, is `src/exif.rs`, for the date and the rotation alike.
- The schema is `src/db/library/*.sql` and `src/db/thumbnails/*.sql`, applied in order and counted by
  `PRAGMA user_version`. Until the first release `001_initial.sql` changes in place; after it, a change is a new
  numbered file, and one that shipped is never edited.
- Files are read, never written: only the operations the user asks for touch the disk, through `src/operations.rs`
  (`copy_file`, `move_file`, `copy_folder`, `move_folder`, `rename`, never replacing a file: a name taken gets a number,
  `names`; a folder never goes into itself) and `Library`'s `copy_to`, `move_to`, `recycle`, `rename` and
  `create_folder` on a `Selection` of items, files (the table `file`, by id) and folders: across drives a move copies,
  flushes and then removes the original; the disk changes first, under `Indexer::hold_files` so that the indexer's step
  never finds a file gone, then the rows follow (`record_file_moves`, `record_folder_move`) so that an item keeps its
  albums and its date added, and the scan of both folders confirms it. A library folder itself is neither moved, renamed
  nor recycled: Settings removes it. A copy and a move go through a `Transfer` (`src/transfer.rs`, `*_watched`):
  measured first, told how far after each chunk and file, stopped between them; a stop leaves no file half copied and no
  folder in part; what is dropped from Explorer is `copy_paths_to` or `move_paths_to`, the latter keeping the rows of
  what the library knew and leaving a library folder where it is; what is dragged out into Explorer goes by
  `paths_of`, which leaves a library folder out, and Explorer copies or moves it. A file's bytes go through
  `platform::copy_file_watched` (`CopyFileExW` on Windows, which brings the Mark of the Web along), never a copy of
  Shoebox's own there. `move_to_recycle_bin` is the `trash` crate, on a thread of its own: it sets COM up
  apartment-threaded and panics on a thread that has it multithreaded, as one that asked for the network names has.
  Receiving (`src/receive/finish.rs`) puts what a phone sends as new files renamed without ever replacing one: photos
  and videos into the upload folder, every other file into the files folder, programs, scripts and shortcuts as well;
  all but photos and videos marked from elsewhere, `platform::mark_from_elsewhere`. `save_video_frame` (`src/frame.rs`)
  writes a new JPEG beside the video, `create_new` under a free name. `change_taken` writes the date taken alone into
  the file and `rotate` the rotation (above). Converted videos go into `videos\` in the data folder alone
  (`src/video/cache.rs`).
- Videos (`src/video/`): the core tells a video's codecs (`bmff::read_tracks`, and Media Foundation on Windows) and
  whether the system decodes it; the WebView decides what it plays as it is (`canPlayType` in the UI). Converting is
  `platform::convert_video` behind `video::Preparations`, one at a time, which takes the converter as a function so
  that its tests run anywhere. Media Foundation is loaded with `LoadLibraryExW` when first needed, never linked
  (`src/platform/media_foundation.rs`): its functions through `GetProcAddress`, its objects through their COM
  interfaces, so that Shoebox starts on a Windows N without it. Its tests build an MJPEG AVI byte by byte and run on
  Windows (CI).
- Receiving is `src/receive/`: the tus protocol (`tus.rs`, after tus-rs: the data file's size is the offset, a PATCH
  that fails keeps nothing), the HTTP server and its guard (`server.rs`: private peers, `Host`, `Origin`, sessions, the
  password, the limits), finishing (`finish.rs`) and what lasts in `<data>\receiving` (`sessions.rs`, `received.rs`,
  `store.rs`). It runs a tokio runtime of its own while it is on. `tests/receive.rs` drives the real server over
  loopback.
- Windows neither cuts back a file opened to append nor flushes one opened only to read: a file to be cut or flushed is
  opened to write (the data file at its offset).
- The core speaks no language: a failure is an `Error` with its `ErrorCode`, a state an enum; the UI words them.
- `Library::set_quiet_indexing` runs the indexer's thread and its workers at the system's background priority
  (`platform::background_thread`, Windows' background mode): for a Shoebox started with Windows, until its window
  opens. A thread switches itself only: the indexer's between steps, a worker when a batch starts it.
- Windows' calls live in `src/platform/windows.rs` (the Shell's thumbnails, the power state, the network addresses and
  names through IP Helper and the Network List Manager, free space, a rename that never replaces) and
  `src/platform/media_foundation.rs` (reading and converting videos), Linux's and macOS's in `src/platform/unix.rs`,
  and `src/platform/mod.rs` chooses. The Shell is asked for thumbnails only (`SIIGBF_THUMBNAILONLY`): otherwise a file
  it has none of gets its type's icon. The WLAN API is not used: it asks for the location since Windows 11 24H2. Lint
  them for Windows:
  `cargo clippy -p shoebox-core --target x86_64-pc-windows-gnu --all-targets -- -D warnings` (MinGW).
- The tests write their files byte by byte (`tests/common/`), with no binary fixtures; `tests/performance.rs` holds a
  library of 100,000 items to its time limits, in a debug build too.
- Decoding runs under `catch_unwind`, so that a decoder that panics fails one file and not the app: the release
  profile must never set `panic = "abort"`.
- Every file of a library folder is indexed: items in `item`, every other file in `file` (its kind by its extension,
  `files::kind_of`; nothing read from it but what the folder tells), both reconciled by the scan, a file that turns up
  elsewhere with the same size and modified time keeping its row. Hidden and system files that are no item, `Thumbs.db`
  and `desktop.ini` are left out. The files folder is a library folder of its own, added once at start and when
  receiving starts; `received.json` keeps a week of what arrived for the protocol's answers, and the status leaves out
  what is no longer there (`ReceivedList::gone`, looked at again every few seconds, and at once, with the page told,
  through `Inner::received_may_be_gone`: after Shoebox's own operations, and after a scan that found files gone, as a
  deletion in Explorer makes one).
- The search (`src/search.rs`) folds words as names sort (`names::fold`) and runs its items' part in the timeline's own
  query (`TimelineQuery::search`): filters in SQL, words in Rust. It reads no language; the UI turns words into filters.
- Duplicates (`src/duplicates/`, `docs/architecture.md`, *Duplicates*) are the indexer's last work, after the
  thumbnails: SHA-256 of the files whose size another shares (`hash.rs`), a vector of each item's grid thumbnail from
  the image model Shoebox.exe holds (`embedding.rs`: `core/models/image-embedder.tflite` by `include_bytes!`, run by
  `tract-tflite`, pure Rust, no DLL and nothing downloaded), and each item compared once with those before it
  (`compare.rs`). Groups are made when asked, from the hashes and `similar_pair` by the setting's distance: a setting
  never changes what is stored. Another model is a new `MODEL` number, its license added to
  `packaging/licenses/licenses.mjs`; its thresholds (`distance_for`) are measured again on real photos.
