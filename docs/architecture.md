# Architecture

Shoebox shows the photos and videos in the folders its user chooses: a timeline grouped by day, albums, and a viewer
with each item's details; and every other file of those folders, by its kind in the timeline and folder by folder on the
page *Folders*. It reads the files where they are and changes none of them; only an operation the user asks for (copy or
move to a folder, rename, make a folder, move to the Recycle Bin, save a video's frame as a new photo beside it) touches
the disk, and receiving from a phone, which puts the files the phone sends into the upload folder and the files folder
as new ones. A video the WebView cannot play is converted with Windows' own codecs into a copy in Shoebox's data folder.
It runs on Windows first; macOS and Linux follow from the same code.

This page records the decisions and how the code carries them out. The screens are in [`ui.md`](ui.md), installing in
[`installation.md`](installation.md).

## The stack

| Part | Choice | Why |
| --- | --- | --- |
| App | [Tauri 2](https://v2.tauri.app) | A program of some 10 to 20 MB on the WebView Windows 10 and 11 normally have (WebView2); one code base for Windows, macOS and Linux. |
| Core | Rust | Scanning, metadata, the database and thumbnails, fast and in parallel, with no runtime to install. A crate of its own, tested without a WebView. |
| UI | React 19, TypeScript, Vite | The shortest way to a modern, themeable timeline that scrolls smoothly through 100,000 items. |
| Database | SQLite through `rusqlite` (bundled) | One file, no server, fast queries by day; WAL mode, so the UI reads while the indexer writes. |
| Metadata | `nom-exif`, and a reader of MP4 and MOV boxes of the core's own | EXIF from JPEG, HEIC/HEIF, TIFF and TIFF-based RAW files, and the size and length of WebM and MKV videos, through `nom-exif`; MP4 and MOV through `core/src/bmff.rs`, which tells Apple's creation date with its zone from the `mvhd` time, reads the rotation and the newer header versions, and reads only the header boxes. |
| Thumbnails | `image`, with `jpeg-decoder`'s reduced-scale decoding; the Windows Shell for the rest | Common formats decoded in Rust; HEIC, RAW and videos by the codecs Windows has, so none are shipped. |
| Watching | `notify` | New, changed and deleted files show up by themselves. |
| Deleting | `trash` | Delete means the Recycle Bin, never gone. |
| Duplicates | `sha2`; MediaPipe's image embedder (MobileNet-V3 small, 4 MB) run by `tract` | Files the same byte for byte by their SHA-256, photos and videos that look alike by an image model in Shoebox.exe, on the CPU in pure Rust: no runtime, no DLL, no download (*Duplicates*). |
| Receiving | `hyper` on `tokio`; tus of Shoebox's own, after [tus-rs](https://github.com/sagikazarmark/tus-rs); Uppy on the phone | A phone sends from its browser, nothing to install, in pieces it resumes after a lost connection; the server is Shoebox's own code, so that every rule is ours. |
| Languages | Typed dictionaries and the WebView's `Intl` | English, German and Italian without a library: TypeScript holds the three to the same keys, and `Intl` writes dates, numbers and plurals as each language and region does. |
| Install | A ZIP with `Shoebox.exe` and `install.ps1` | No admin rights and no installer framework; an update is the new ZIP's `install.ps1`. |

### What else was weighed

- **Electron**: the same web UI, but 150 to 250 MB and a Chromium of its own per app. Tauri gets the same result from
  the system's WebView.
- **.NET (WinUI 3, WPF or Avalonia)**: WinUI and WPF are Windows-only, Avalonia has no video player of its own (LibVLC
  draws in a native window over the UI), and a virtualized, justified timeline is far more work than in a browser
  engine.
- **A local server and the browser** (Immich's way, on one PC): no window of its own, a port and a browser tab to view
  pictures.
- **Flutter**: workable, but video on Windows needs plugins.

## Repository layout

```
Cargo.toml        the workspace
core/             shoebox-core: library folders, scanning, metadata and the date taken, the database, thumbnails,
                  duplicates (and their image model, core/models); no UI
app/              the Tauri app: its window, the commands and events the UI uses, the protocols serving thumbnails and files
ui/               the React UI: timeline, viewer, albums, Folders, search, Duplicates, From phone, settings; and the
                  phone's page
packaging/        install.ps1, uninstall.ps1 and package.ps1, which puts the release ZIP together
docs/
```

`core/` builds and tests without a WebView: `cargo test -p shoebox-core` runs anywhere, in a cloud session and on a Linux
CI runner too. `app/` needs WebView2 on Windows and WebKitGTK on Linux (the session-start hook installs it in cloud
sessions).

## The library

- **Library folders** are the folders the user chose, with all their subfolders at any depth.
- **Scanning** walks each library folder and every folder below it, at start and on request, takes every file and
  compares each one's path, size and modified time with the database: the photos and videos as items (`item`), every
  other file by its kind (`file`, `FileKind` by its extension: a PDF, a document, a spreadsheet, a presentation, audio,
  an archive, a program, or another), of which nothing is read but what the folder tells. A new file is read, a changed
  one read again, a missing one removed (an item with its album entries). A file that turns up elsewhere with the same
  size and modified time keeps its row, so that a renamed or moved file or folder stays in its albums. Windows' own
  folders (`$RECYCLE.BIN`, `System Volume Information`), a NAS's (`@eaDir`, `#recycle`, `#snapshot`), folders and files
  whose name starts with a dot, empty files, hidden and system files that are no item, `Thumbs.db` and `desktop.ini` are
  skipped, and links and junctions are not followed, so that no folder is read twice and no loop is walked.
- **A library folder that is not there** (a disconnected drive) keeps its items as they were and is looked for again
  every minute.
- **Watching** (`notify`, `ReadDirectoryChangesW` on Windows) runs the same comparison on what changed, after a short
  pause so that a folder being copied is read once.
- **OneDrive**: a file kept only online (`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`) is listed by its name and dates but not
  read, as reading it would download it. It is read once it is on the PC.
- **Reading** takes the metadata first, a few kilobytes of the file, the newest files first; the thumbnail is made
  later, in a queue.
- **Moving** (*Move to…*, `Library::move_to`) puts items, files and folders into a folder the user chose, under their
  names or numbered where one is taken (`IMG_1 (2).jpg`, `Trips (2)`), never replacing a file: on the same drive a
  rename, which keeps everything about the file; across drives a copy with its modified time, flushed to the disk before
  the original goes (when the original cannot go, the copy goes instead). A folder never goes into itself or a folder
  below it, and a library folder itself is not moved. Into a library folder, an item keeps its row at once, so its
  albums, its date added and its thumbnails stay with it, and the folder it is in now becomes its album; a file and the
  rows of a folder's items, files and folders follow the same way (`record_file_moves`, `record_folder_move`), and the
  scan of both folders confirms it. Moved anywhere else, or into a folder the scan skips, they leave the library. What
  is in that folder already stays. A move never falls into the indexer's work: the indexer holds a lock while it scans,
  reads a batch or makes a batch of thumbnails, and a move waits for it (`Indexer::hold_files`), as each would otherwise
  find a file gone from where it listed it. A thumbnail asked for that cannot be made because its file has just moved is
  not kept as a failure.
- **Copying, renaming, making and recycling** (`Library::copy_to`, `rename`, `create_folder`, `recycle`, the disk work
  in `core/src/operations.rs`): *Copy to…* copies items, files and folders (with everything in them) the same way,
  numbered where a name is taken; *Rename…* renames an item, a file or a folder where it is, refusing a name Windows
  does not take (`operations::valid_name`: no `\ / : * ? " < > |`, no end in a dot or a space, no `CON` or `NUL`) or one
  there already (`ErrorCode::Exists`), a change of case alone being allowed; *New folder* makes one in a folder of the
  library; *Move to the Recycle Bin* sends items, files and folders there (`trash`), a folder with everything in it. A
  library folder keeps its name and its place: Settings removes it from the library.
- **Following and stopping a copy or a move** (`Library::copy_to_watched`, `move_to_watched`, `copy_paths_to`;
  `core/src/transfer.rs`): what goes is measured first (its files and bytes, a folder's with everything in it), then a
  `Transfer` hears how far it is after each chunk and each file, and its stop is heeded between files and between the
  chunks of one. A file is copied by `platform::copy_file_watched`: on Windows `CopyFileExW` with its progress routine,
  which brings alternate streams (the Mark of the Web) and attributes along as Explorer's copy does; elsewhere a chunk
  at a time. A stop removes the file half copied, and a folder copied, or moved to another drive, only in part goes
  again, so that the original stays whole; what was done before stays (`CopyReport::stopped`, `MoveReport::stopped`). A
  move on the same drive is a rename, done at once. `copy_paths_to` copies files and folders from anywhere, those
  dropped from Explorer, into a folder of the library the same way, numbered where a name is taken; `move_paths_to`
  moves them in instead, as the setting *Dropped from Explorer* says: what the library knew keeps its rows (an item its
  albums, a folder its album), and a library folder, or a folder that holds one, stays where it is.

### The date taken

The first rule that gives a date wins, and its source is stored with it and shown in the details:

1. EXIF `DateTimeOriginal`, with `OffsetTimeOriginal` and `SubSecTimeOriginal` where present.
2. EXIF `DateTimeDigitized`.
3. An MP4 or MOV video's QuickTime `com.apple.quicktime.creationdate`, which carries its zone; else the `mvhd`
   creation time, which is UTC by the standard (some cameras write local time there). WebM and MKV carry only the
   file's creation, which is not when the video was taken: they go on to the next rules.
4. A date in the file name: `IMG_20240521_143012`, `PXL_20240521_143012345`, `VID_20240521_143012`,
   `Screenshot_2024-05-21-14-30-12`, `IMG-20240521-WA0001` (WhatsApp: the day, with the modified time's time of day where
   that falls on the same day, else midnight), `2024-05-21 14.30.12`.
5. The file's modified time.

The rules live in `core/src/taken/` alone (`mod.rs`), tested with files written byte by byte and in several time
zones. A date Shoebox keeps for an item, as *Changing the date taken* below says, has the source `shoebox`.

Each item keeps `taken_local` (the wall-clock time where it was taken), `taken_offset_minutes` where known, `taken_utc`,
`taken_source` and `taken_day`. **A day is the calendar day of the wall clock where the item was taken**, as the camera
showed it: an evening photo taken in New York stays on its day when the library is viewed in Zurich.

### Changing the date taken

The user changes the date taken of many items at once (*Change the date taken…*: each moved by the same span, or all
given one day, each keeping its time of day unless a time is given too) or of one in the viewer's details
(`Library::taken_plan`, `change_taken`, `put_back_taken`; `core/src/taken/change.rs`). A day outside the years a photo
can be from is refused before anything is written.

- **Into the file** where its format holds the date (`core/src/taken/write.rs`): JPEG (the EXIF of its APP1 segment),
  PNG (`eXIf`), WebP (`EXIF`), TIFF, HEIC, HEIF and AVIF (their `Exif` item): `DateTimeOriginal` and
  `DateTimeDigitized` written over in place, each moved by the same span, so that the rules read the new date back and
  the zone stays as it was. A JPEG or PNG with no EXIF, or one holding the orientation alone, gets a small one with the
  date (`DateTimeOriginal`, `OffsetTimeOriginal`, `SubSecTimeOriginal`), as a video's frame does. MP4, MOV, M4V and 3GP:
  their QuickTime `creationdate`, its zone kept, and the `mvhd` creation time.
- **Never over the file where it lies**: it is copied beside itself under a hidden name (`.IMG_1.jpg.shoebox-….tmp`,
  which the scan leaves out), the copy changed and flushed, and then put in its place at once (`ReplaceFileW` on
  Windows, which keeps the file's attributes and streams, the Mark of the Web among them; a rename elsewhere). A failure
  leaves the original as it was and removes the copy. The date modified becomes today.
- **In Shoebox alone** where the file cannot take it, for a reason the dialog tells before and the details after: a RAW
  file (never written, whatever it holds), a format with no date to write (GIF, BMP, WebM, MKV, AVI, …), an EXIF with no
  date field, a file read-only, online only, or one whose writing failed. Such a date has the source `shoebox` and is
  laid over the file's own each time the indexer reads it.
- **Put back** undoes an item's last change, one step: the file's dates written back, an EXIF Shoebox added taken away,
  a date Shoebox keeps given up for the one it kept before or for the file's own. The record of each change is
  `taken_change`; the indexer reads a written file again as any other, and when it finds a date other than the one
  Shoebox left, another program changed it: the record goes, and with it Put back.

### Rotating photos

The user turns photos by a quarter turn, left or right: one in the viewer, or those selected (`Library::rotate`;
`core/src/rotation/`). The rotation is saved, in the file wherever its format has a place for it, so that every program
that follows it shows the photo turned; the picture itself is never decoded and written again. Videos are not rotated.

- **Into the file**: JPEG, PNG, WebP and TIFF keep it as the EXIF orientation, changed in place, or added to an EXIF
  that has none, or in a small EXIF of its own where the file has none. HEIC, HEIF and AVIF keep it as their property
  `irot`, their EXIF orientation being for information alone: that of the main picture, of its embedded thumbnail and of
  its depth or alpha pictures, changed in place, or added, the places of the pictures' data in `iloc` moved with it. The
  file is replaced as for a date taken: a copy beside it, changed, flushed and put in its place.
- **The date modified** becomes today, but where the photo's date taken rests on it (no date in its metadata nor a time
  in its name): there the file keeps it, so that a photo rotated today stays on its day.
- **In Shoebox alone** (`kept_rotation`, in quarter turns clockwise) where the file cannot take it: a RAW file, a GIF or
  a BMP, a file read-only, online only, or one whose writing failed. The indexer lays it over the file's own each time
  it reads the file, the thumbnails and the preview are turned by it, and the details say so. Rotated again, the photo
  is offered all of it once more. When another program changes the file's own orientation, the kept rotation goes. A
  copy made of the file does not carry it.
- **Nothing to put back**: rotating the other way undoes it. Changing the date taken, or putting it back, leaves the
  rotation as it is.
- **On the screen** the viewer turns the photo at once, by CSS, and shows the turned file when its picture has loaded
  (`ui/src/viewer/useRotation.ts`); presses while a file is being written go into it together, in one more write. The
  WebView shows a JPEG and an AVIF turned as their files say, but Chromium passes over a WebP's orientation and WebKit,
  off Windows, over a PNG's, and none knows of a rotation Shoebox keeps: `ItemDetails.viewable` is false for those, and
  the turned preview stands in (a rotated GIF or animated WebP then stands still). Other programs decide for themselves:
  most follow a JPEG's and a HEIC's orientation, some not a PNG's or a WebP's.

### Albums

- **Albums of one's own** (`album`) list the items the user put there; the files stay where they are.
- **Albums from folders** are found by the scan: every folder of a library folder at any depth, the library folder
  itself included, that holds at least one photo or video directly in it is an album, named after the folder (`2026-11
  Alps weekend`) and shown under its parent folder (`D:\Photos\2026`); a folder that holds only other folders is none.
  Such an album follows its folder: files added there or removed join or leave it, and a renamed or moved folder is an
  album under its new name. Items get into it only by being copied or moved into the folder (*Copy to…*, *Move to…*), so
  *Add to album* offers the albums of one's own alone. Settings switches them off as a whole, and each one can be
  hidden.
- **A folder's cover**: an album from a folder shows its newest item (by the date taken, then the id). The folders of
  the tree (`folders::tree`, `FolderNode`) carry the same cover and the first and last days of their items, so that a
  subfolder's tile on the page Folders shows what its album shows; a folder with no item of its own takes those of the
  folders below it, the newest of them all, and one with none anywhere below has no cover.
- **Search** finds albums by their name, their folder's path and their months and years as the language shown writes
  them: a substring, whatever its case and accents (*uber* finds *Über*), those matched by name first. The UI searches
  the list `albums` gives, at once over some thousand albums; SQLite's FTS5 is there should the file names of items
  become searchable too.

### The database

`library.sqlite`, in WAL mode (`core/src/db/library/`):

| Table | Holds |
| --- | --- |
| `library_folder` | `id`, `path`, `added_at`, `watching`, `missing` (a disconnected drive) |
| `folder` | `id`, `library_folder_id`, `parent_id`, `relative_path`, `name`, `hidden_as_album`: every folder the scan found in a library folder, the library folder itself included |
| `item` | `id`, `library_folder_id`, `folder_id`, `relative_path`, `file_name`, `name_key` (the name as it sorts), `kind`, `format`, `mime_type`, `size_bytes`, `modified_at`, `added_at`, `offline` (OneDrive's online-only), `stamp` (changes with the file), `read_state`, `pending_read`, `read_error`, `width`, `height`, `aspect_milli`, `orientation` (the file's), `kept_rotation` (what Shoebox keeps over it, in quarter turns clockwise), `duration_ms`, `taken_local`, `taken_local_ms`, `taken_offset_minutes`, `taken_utc`, `taken_day`, `taken_source`, `camera_make`, `camera_model`, `lens`, `f_number`, `exposure_time`, `iso`, `focal_length_mm`, `latitude`, `longitude`, `altitude_m`, `thumbnail_state`, `sha256` and `hashed_stamp` (the file's hash, when its size is shared, and its stamp then) |
| `file` | `id`, `library_folder_id`, `folder_id`, `relative_path`, `file_name`, `name_key`, `kind` (`FileKind` as JSON names it), `size_bytes`, `modified_at`, `added_at`, `offline`, `stamp`, `sha256`, `hashed_stamp`: every other file the scan found, which is no photo or video |
| `album`, `album_item` | an album's `id`, `name`, `cover_item_id`, `created_at`, `changed_at`; its items with `added_at` |
| `setting` | `key`, `value` (JSON) |
| `item_embedding` | `item_id`, `stamp`, `model`, `vector` (1,024 bytes), `compared`: what an item looks like to the image model, and whether it was compared with those before it |
| `similar_pair` | `first_id`, `second_id`, `distance`: two items that look alike, up to the loosest setting's distance |
| `taken_change` | `item_id`, `before_local_ms`, `before_offset_minutes`, `before_source` (the date shown before the last change), `undo` (JSON: what was written into the file, or why Shoebox keeps the date and the one it kept before), `file_local_ms`, `file_offset_minutes`, `file_source` (the file's own date as Shoebox left it), `kept_local_ms`, `kept_offset_minutes` (the date Shoebox keeps) |
| `duplicate_dismissed` | `first_key`, `second_key`: two members kept both of (*Keep all*), by their keys, items' ids and files' ids made negative |

`taken_local_ms` is the wall clock where the item was taken, in milliseconds as if it were UTC: one index orders the
timeline and groups it into days without a zone. Indices serve it, each other sort (`modified_at`, `added_at`,
`name_key`, `size_bytes`), an album from a folder (`folder_id`), the indexer's two queues (what waits to be read, what
waits for its thumbnail) and the scan (`library_folder_id` and `relative_path`, unique); `file` has its own for a folder
and for each sort. `002_files.sql` adds it to a library made before, and asks for the files folder to join the library
once (`addFilesFolder`); `003_duplicates.sql` adds the hashes and the three tables of duplicates; `004_taken_change.sql` the record of
changed dates taken; `005_rotation.sql` the rotation Shoebox keeps. The schema is SQL
files applied in order at start and counted by `PRAGMA user_version`. At 100,000 items the timeline takes some 70 ms in
a debug build, and every sort under 90 ms (`core/tests/performance.rs`).

## Thumbnails

- **Kept in a database of their own**, `thumbnails.sqlite` (item, size, stamp, bytes): one file rather than hundreds of
  thousands of small ones, which NTFS and Windows Defender's scanning make slow, and deleting it makes them again.
- **Two sizes.** *Grid*: the short edge 360 px (a panorama's long edge at most 1440), JPEG at quality 80, PNG where the
  image is transparent, sharp at twice the timeline's size. *Preview*: the long edge 2560 px, made only when the viewer
  asks for it, for the formats the WebView cannot show itself (HEIC/HEIF, TIFF, RAW) and a photo it would not show
  turned (*Rotating photos*); JPEG, PNG, GIF, WebP, AVIF and BMP originals are shown as they are.
- **Decoding.** The `image` crate for JPEG, PNG, GIF, WebP, BMP and TIFF, with the EXIF orientation applied; a large
  JPEG is decoded at a reduced scale through `jpeg-decoder`. On Windows the Shell's `IShellItemImageFactory` for
  everything else: HEIC and HEIF (with Windows' HEIF and HEVC extensions), RAW (with the Raw Image Extension) and a frame
  of each video (Media Foundation), behind `platform::system_thumbnail`. macOS (QuickLook) and Linux (ffmpeg or the
  desktop's thumbnailers) take their place there later; until then those formats show a placeholder.
- **Order.** What the UI asks for first: the app answers the newest request first, and the indexer's own work waits
  while the UI asks. Then the newest items first, with one fewer thread than the processor has cores, paused on
  battery if the user chose so. A file kept online only gets none, as reading it would download it.
- **Failures.** A file that no decoder reads is remembered as such until the thumbnails are deleted; the UI shows a
  placeholder naming its type, and the file still opens in the default app. A decoder that panics fails that one file
  (which is why the release profile keeps panics unwinding).

## The UI and the core

- **Commands** the UI calls (JSON in and out; `ui/src/api/backend.ts` lists them, `app/src/commands.rs` answers them,
  each on a thread of the blocking pool): `timeline` (every item of the timeline, of an album or of a folder, and the
  files *Show* takes, sorted, filtered and grouped by day, each item as a compact tuple of id, aspect ratio, kind,
  length, minute and stamp and each file as one of id, kind, name, size, minute, stamp and folder, so that 100,000 items
  are a few megabytes and the layout and the scrubber are right from the start, with how many of each kind there are for
  *Show*), `item_details`, `rotate`, `albums` (one's own and those from folders), `create_album`, `add_to_album`,
  `remove_from_album`, `rename_album`, `delete_album`, `hide_folder_album`, `folders` (every folder of the library, for
  the page *Folders* and *Copy to…*), `copy_to` and `move_to` (a selection of items, files and folders, and a folder or
  none, which asks with the system's picker, and a `transfer` id the UI follows), `copy_dropped` and `move_dropped`
  (what was last dropped onto the window from Explorer, into a folder by its id: the paths are the window's, never the
  WebView's), `drag_out` (a selection dragged out of the window into Explorer, below), `stop_transfer`,
  `move_to_recycle_bin`, `rename`, `create_folder`, `reveal_in_explorer`, `reveal_file`, `reveal_folder`,
  `open_in_default_app`, `open_file`, `library_folders`, `pick_folder`, `add_library_folders`, `remove_library_folder`,
  `rescan_library_folder`, `count_folder`, `index_status`, `pause_indexing`, `settings`, `set_settings`,
  `thumbnail_cache`, `clear_thumbnails`, `open_data_folder`, `open_licenses`, `search`, `search_overview`, `duplicates`,
  `resolve_duplicates`, `keep_duplicates` (*Duplicates*) and `system_info`; for videos `video_info`, `prepare_video`,
  `cancel_video_preparation`, `video_cache`, `clear_video_cache`, `save_video_frame` (its JPEG as the request's raw
  body, the item and the moment in its headers) and `open_codec_page`. Album search runs in the UI over `albums`.
- **Events** the core sends and the app passes on: `index-status`, the indexing's progress, a few times a second at
  most; `library-changed`, which says whether items, albums, library folders or duplicates changed, so that the UI
  fetches them again and keeps its place; `video-progress`, a video being converted for the WebView, at most once a
  percent; `transfer-progress`, how far a copy or a move the UI follows is, by its id, at most every 120 ms and at its
  end. The window's own drop of files from Explorer (`WindowEvent::DragDrop`) keeps their paths for `copy_dropped` or
  `move_dropped`, and reaches the UI as `explorer-drag` (`enter`, `over`, `drop`, `leave`) with where the pointer is and
  the keys held, which the app reads from Windows (`GetAsyncKeyState`): while Explorer drags, the WebView is told none.
- **Dragging out into Explorer.** A drag in the UI is the pointer's; once the pointer leaves the window with the button
  still down, the UI calls `drag_out` with the selection and whether Explorer is to move it, decided then from the
  settings and the key held. The app finds the paths (`Library::paths_of`, never a library folder itself) and, on the
  window's thread, starts the Shell's own drag (`SHDoDragDrop`) of the Shell's data object of those items, with its
  picture of them and its own drop source (dropped where the button is let go, cancelled by Esc). It offers Explorer
  one effect only, copy or move, so that Explorer's Ctrl and Shift cannot change what was decided; Explorer falls back
  to it, as for the files of a disc. Explorer does the copy or the move itself, on its own thread: what it does is
  the user's own operation in Explorer, which watching the folders shows the library, as any change made in Explorer.
  A drag that comes back over the window is one from Explorer. macOS and Linux do not drag out yet: there the drag
  stays in the window.
- **Protocols.** `thumb` (`http://thumb.localhost/<id>?size=grid|preview&v=<stamp>` on Windows) serves thumbnails out of
  `thumbnails.sqlite`, made then and there when one is missing, cached by the WebView for good as the stamp changes with
  the file; `/file/<id>` serves a file's first page as the Shell draws it (`Library::file_thumbnail`, made each time),
  and fails where it draws none, so that the tile shows the kind's icon. A few threads of the app's own answer it, the
  newest request first: what the timeline asked for last is what is on screen. Originals come through Tauri's asset
  protocol, scoped to the library folders and the converted videos alone, with range requests so that videos seek; a
  photo's address carries its stamp (`?v=`), which the protocol passes over, so that the WebView fetches a file that
  changed again.
- **Dialogs.** The folder pickers are `rfd`'s, over the window, in Windows' own language.
- **Capabilities.** The WebView gets these commands, the events and three calls on its window (`show`, `setTheme`,
  `setFullscreen`), and nothing else: no file system, dialog or shell of its own (`app/capabilities/main.json`).
- **The window** has Windows' own title bar and buttons, dark or light with the theme, or following Windows while the
  theme does (a forced light or dark would set the WebView's `prefers-color-scheme` too). It starts hidden and is shown
  once the UI has put its first screen in the page, so that no white page flashes: from the effect that follows the
  first render, not from an animation frame, which a hidden window never draws. Should the UI never get there, the
  window shows itself after five seconds. Full screen is the window's (`setFullscreen`): F11, the viewer's button and a
  slideshow fill the screen with it, never the DOM's `requestFullscreen`, which would fill only the WebView. On Windows
  the page then stops one pixel short of the screen's bottom edge, the window's dark background showing in that row
  (`keep_page_short_of_the_screen`, `app/src/lib.rs`, at every change of size, as wry sizes the page to the window
  again): over a page that fills the whole screen, which Windows then hands to the display without composing it, AMD's
  Radeon drivers since 26.9.2 freeze the pointer on screen until full screen ends.
- **Navigation.** The window shows Shoebox's own pages alone; a location's OpenStreetMap page opens in the system's
  browser, and any other navigation or new window is refused (`app/src/navigation.rs`).

### The timeline

- The core returns the months with each day's count. The UI lays out every day's justified rows from the items' aspect
  ratios (rows of one height, as Google Photos and Immich have them) without loading every item, so the scroll height and
  the scrubber are right from the start.
- Only the rows near the viewport are in the page (virtualized); their items are fetched a month at a time and cached.
- **Selecting.** A day's circle (a month's, grouped by month) selects or deselects the whole day or month, its files
  too, a half-selected one shows a dash. A tile (an item, a file, a subfolder) goes as the setting `clicks` says
  (`ClickSettings`, Settings › *Clicks and selection*), by default as in Explorer: a click selects it alone, Ctrl-click
  or its circle (on hover, and on every tile while something is selected) one more or one less, Shift-click a range; a
  double-click or Enter opens it; Ctrl+A selects everything shown, and Esc or a press where there is nothing clears. Set
  otherwise, one click opens a photo, a file or a folder, a click while something is selected adds or still opens, the
  mouse held (`ui/src/clicks/press.ts`) selects or opens Shoebox's menu, a right-click selects, the circles show always
  or never, a press where there is nothing keeps the selection, and a tap and a finger held (the system's long press, a
  `contextmenu`) go as set for the touchscreen; Ctrl, Shift, the double-click, Enter and Space stay as they are. The
  decision is one pure module, `ui/src/clicks/clicks.ts`: each tile tells what was done to it (`tileEvents`,
  `ui/src/timeline/Cells.tsx`) and the view decides, as do the four tiles of *Try it*. A right-click, the menu key or
  Shift+F10 opens Shoebox's own menu (`ui/src/components/ContextMenu.tsx`) for the tile, selected alone first unless it
  is selected, or for all that is selected with it; the browser's own menu shows only in a field and in text that can be
  selected. A double-click counts only where both of its clicks were (`ui/src/components/doubleClick.ts`), so that one
  whose first click opened something does nothing to what then lies under the pointer, nor zooms the viewer. While
  something is selected, the top bar carries the selection's actions. One selection holds items by their ids and files
  by their ids made negative (`fileKey`), and on the page *Folders* the subfolders apart; the viewer and the slideshow
  go through the items alone.
- **Sorting.** Date taken (the default), date modified, date added, name and file size, newest or oldest first. The
  dates group into days, or into months (the setting `groupBy`); name and size show one grid.
- **Show and files.** *Show* (`ShowFilter`) is photos and videos (`all`, the first), photos, videos, one kind of the
  other files (`documents`: PDFs, documents, spreadsheets, presentations; `audio`; `archives`; `other`, programs too) or
  `everything`. The core merges items and files in the sort's order (a file by its date modified when the sort is by the
  date taken, as the wall clock of this PC); a day lists its items, then its files. By name or size the one group tells
  the whole order (`sequence`, `i` an item, `f` a file) and each item's name and size (`item_facts`), as the grid shows
  every tile alike. An album and a search take items alone. The UI lays a day's files out after its rows as tiles of one
  size, their padding reaching into the margin so that their previews line up with the photos, each kind under a
  subtitle where the day holds more than one (`layoutTimeline`). `counts` says how many of each kind the library, or the
  folder shown, holds.
- **By month.** The core groups into days whichever the grouping, so that the timeline's data, the viewer's place in
  its day and the selection's days stay as they are. The UI lays out a month's days as one run of rows
  (`ui/src/layout/justified.ts`), each tile pointing at its item's place in the whole order, and takes the month from the
  day's first seven characters, so that no date is worked out again. Switching keeps the item at the top where it was.

### Videos

The viewer plays a video in the WebView's `<video>`, with controls of its own (`docs/ui.md`, *The video player*). The
WebView plays H.264 and AAC in MP4 and MOV, VP9 and AV1 in WebM, and through its demuxer Matroska with those codecs;
HEVC only where the graphics card decodes it. Whatever else Windows decodes, Shoebox converts once with Windows' own
codecs, so that it ships none:

- **What a video is** (`core/src/video/`, `Library::video_info`): its tracks' formats from its MP4 or MOV boxes
  (`bmff::read_tracks`: the codec and its profile from `avcC`, `hvcC`, `av1C` or `vpcC`, the frame rate from `stts`,
  HDR from `colr` or Dolby Vision's box, the sound from `esds`), and on Windows what Media Foundation reads of any video
  and whether it has the decoders (`platform/media_foundation.rs`). The core gives the file's type with its codecs as
  RFC 6381 writes them (`video/mp4; codecs="hvc1.2.4.L153.B0, mp4a.40.2"`), and the UI asks the WebView
  (`canPlayType`, `ui/src/viewer/playback.ts`): only the WebView knows what it plays.
- **How it plays.** As it is where the WebView says it may; converted where it does not but Windows decodes the
  picture, or where playing it as it is failed; else the viewer says what Windows lacks (HEVC's, AV1's, VP9's or
  MPEG-2's extension from the Microsoft Store, or a Windows N's Media Feature Pack, `open_codec_page`) and offers the
  default app. macOS and Linux convert nothing yet.
- **Converting** (`Library::prepare_video`, `core/src/video/preparation.rs`): Media Foundation's Source Reader decodes
  the picture to NV12 (progressive, resized to what the encoder takes: 4096 × 2304 pixels' worth, even sides) and the
  sound to 16-bit PCM, which Shoebox mixes down to two channels and makes 48 kHz unless it is 44.1 or 48 kHz already;
  the Sink Writer encodes H.264 High (about 0.12 bits a pixel a frame, 1 to 40 Mbit/s) and AAC into an MP4 file,
  on the graphics card's encoder where there is one. The rotation a phone wrote is kept. One video at a time, on a
  thread of its own: the viewer asks for the one it shows, and moving on stops it. A sound Windows cannot decode leaves
  the copy silent, and the viewer says so.
- **The copies** are kept in `videos\` in the data folder, one per item and version (`<item>-<stamp>.mp4`), up to
  10 GB: beyond it the copies played longest ago go; a copy on its way is a `.partial.mp4` of its own, and what an end
  of the program cut off goes at the next start. Settings shows their space and deletes them.
- **Media Foundation is loaded when first needed** (`LoadLibraryExW`), not linked: a Windows N without its Media Feature
  Pack has no `mfplat.dll`, and Shoebox starts there all the same.
- **A frame saved as a photo** (`Library::save_video_frame`): the UI draws the frame on the screen from a `<video>` of
  its own, which asks for the file with CORS so that the canvas may be read, and sends it as a JPEG; the core writes it
  beside the video, named after it and the moment (`IMG_0931_00m12s.jpg`), numbered where that is taken and never over
  a file, with the moment as its date taken in an EXIF segment (`DateTimeOriginal`, `OffsetTimeOriginal`,
  `SubSecTimeOriginal`), so that it lands on the video's day, and indexes it at once.

### Where the data lives

`%LOCALAPPDATA%\Shoebox\` holds `library.sqlite`, `thumbnails.sqlite`, `videos\` (the converted videos), `logs\` and
`webview\`, WebView2's own cache and storage, which the app points there so that nothing of Shoebox's lies elsewhere. With an empty file named
`portable` beside `Shoebox.exe`, everything is kept in `data\` beside it instead, for a USB stick. A development build
keeps its data in `%LOCALAPPDATA%\Shoebox Development\`, and `SHOEBOX_DATA_DIR` names any other folder
(`app/src/data_dir.rs`). Shoebox was called Gallery in its first version: a folder `Gallery` (`Gallery Development`)
beside no `Shoebox` is renamed to it at the first start, the library with it, and kept in use if that fails; `install.ps1`
removes an installed Gallery (`docs/installation.md`, *Coming from Gallery*).

### Privacy

Shoebox makes no network requests: no telemetry, no update check unless one is added and switched on, no map tiles (a
location opens in the browser when asked). While *Receive* is on, it answers on the local network: the phone's page and
the files a phone sends, nothing else (*Receiving from a phone*).

### Ports

Shoebox's own, never a tool's default: 27320 the UI's development server (`npm run dev:mock`), 27321 its preview,
27322 the phone's page's development server (`npm run dev:phone`), 27330 receiving from a phone, and 27331 receiving in
a development build, so that it runs beside an installed Shoebox.

## Receiving from a phone

A phone sends any file to the PC from its browser, over a network both are on: the phone's hotspot, which the PC joins,
or a Wi-Fi both are on. Nothing is installed on the phone and nothing goes over the internet. Photos and videos join
the library through the upload folder; every other file goes into the files folder, a library folder too, which the
page *Folders* shows: a program, a script or a shortcut as well, marked as from elsewhere as a browser marks a download.

- **Connecting.** While *Receive* is on, the core's server (`core/src/receive/`) listens on port 27330 of every
  address of the PC. The page *From phone* shows a QR code of `http://<address>:27330` for the address of the network
  most likely shared with a phone (Wi-Fi with a router first; Ethernet next), so nobody types an address; another
  network is a click away, and the address stands beside the code for a phone without a camera. The addresses come
  from the adapters that are up, private ones only, without virtual machines', containers' and VPNs'
  (`platform::local_addresses`). The PC's own adapter on a Hyper-V switch counts when it has a gateway: the switch is
  then an external one, which carries the PC's connection in place of the Wi-Fi or Ethernet adapter it is bound to (an
  internal one, the Default Switch or WSL's, has none). The network's name and whether Windows treats it as public come
  from the Network List Manager. The WLAN API would tell the Wi-Fi's name too, but asks for the location since
  Windows 11 24H2.
- **The phone's page** (`ui/src/phone/`, built into `ui/dist/phone` and served from Shoebox.exe's own files) sends with
  [Uppy](https://uppy.io) and its tus plugin, set up as [Share](https://github.com/eschgi/share) sets it up: pieces of
  20 MiB, three files at a time, a failed piece tried again after 0, 1, 3, 5, 10, 20, 30 and 60 seconds, an answer that
  trying again cannot change ending the file instead, the upload's address forgotten once it is done. Golden Retriever
  keeps the queue when the page closes: files of up to 20 MiB come back by themselves, larger ones must be chosen again
  and go on where they stopped. The picker has no `accept`, so an iPhone hands over its HEIC files rather than JPEG
  copies, and any file can be chosen. The page says where each kind goes (`/api/info` names both folders).
- **The protocol** is tus 1.0.0 with *creation*, *termination* and *expiration* (`receive/tus.rs`), Shoebox's own code
  modelled on [tus-rs](https://github.com/sagikazarmark/tus-rs). An upload is a record (JSON) and a data file whose size
  is its offset: a PATCH streams its body into the file and flushes it before it answers; one that breaks off, stays
  silent for 60 seconds or ends before its `Content-Length` keeps nothing of itself (the file is cut back), so the file
  always holds what arrived in order. One request at a time works on an upload, and one asking for an upload makes the
  one holding it let go at once, as in tusd: a phone that woke up resumes without waiting for the old request to time
  out. An upload idle for 7 days is gone (410) and dropped.
- **The guard** in front of the protocol (`receive/server.rs`), as Share's in front of tusd: requests from a private
  network or the PC itself only; a `Host` that names this PC (the address the request came in on, its name, or
  localhost), which keeps out a web page whose name only leads here; an `Origin`, when there is one, that is the page's
  own; `X-HTTP-Method-Override` ignored. Each phone's browser gets a session (a random token in a cookie, kept in
  `sessions.json`), its uploads are its own and another's look like none, at most 200 unfinished at once; a phone sends
  at most 4 pieces at once and all phones 16, others wait and hear *503, try again in 5 s*. A new upload must fit the
  drive's file system of the folder it goes to (FAT32 takes no file of 4 GiB) and leave 256 MiB free there besides
  what is on its way.
- **The password** is off until it is set (Settings, *Ask for a password*). With one, a session sends once its phone
  gave it (`/api/session`); Shoebox keeps a salted PBKDF2-HMAC-SHA256 hash (600,000 rounds, `receive/password.rs`), and a
  new password asks every phone again. Five wrong ones from an address make it wait 30 seconds. Over plain HTTP, the
  password keeps other phones out, not someone recording the Wi-Fi's traffic.
- **Plain HTTP.** No certificate can be had for an address on a home network, and a self-signed one makes the phone
  warn. The page therefore has what browsers give an insecure page: no service worker (the larger files to choose
  again), no wake lock (the page asks to stay open), and `crypto.getRandomValues` but not `randomUUID`.
- **Where a file goes** is decided by its name when its upload starts (`receive::place_for`): a photo or a video
  (`files::kind_of`) into the upload folder; any other file into the files folder, a program, an installer, a script,
  a shortcut or a file that changes Windows' settings (`files::PROGRAM_EXTENSIONS`: `exe`, `msi`, `bat`, `ps1`, `js`,
  `lnk`, `url`, `reg` and their kin) as well. The name keeps what the phone called it, made safe, without the marks that
  turn text around (`invoice\u{202E}fdp.exe` would show as `invoiceexe.pdf`).
- **Finishing** (`receive/finish.rs`), before the last PATCH is answered: the phone's name made safe for NTFS, exFAT and
  ext4, numbered when taken (`IMG_1 (2).jpg`, compared without case), the bytes renamed into its folder without ever
  replacing a file, and the date modified the phone said. A file the folder holds already, byte for byte, is not kept
  twice. A finish that fails answers 500, and the phone's next HEAD finishes it again rather than starting over. The
  file is indexed at once, and every file but a photo or a video gets the *Mark of the Web* a browser gives a download
  (the stream `Zone.Identifier`, zone 3, `platform::mark_from_elsewhere`): Windows asks before it runs a program and
  Office opens a document protected. A finished upload answers as complete for a week (`received.json`),
  so that a phone whose last answer got lost hears it is done.
- **Programs** a phone sent run nowhere by themselves: in the files folder, marked, a program runs only when opened,
  and Windows asks first. What a Shoebox before 0.1 kept in `receiving\held\` until the user kept it goes into the files
  folder at the next start, under a free name and marked again, and its entry in `received.json` follows it
  (`Library::release_held`).
- **Where things are.** The upload folder is `Pictures\From phone` and the files folder `Downloads\From phone` (in the
  UI's language) until the user chooses others in Settings, both made when receiving first starts; each is a library
  folder of its own unless one holds it already (the files folder joins once even before, at start). The rest is in
  `receiving\` in the data folder: `sessions.json`, `received.json` and `uploads\`, the uploads' records and,
  when it is their folder's drive, their bytes; on another drive the bytes wait in a hidden `.shoebox-receiving` in that
  folder, so that finishing stays a rename (and OneDrive does not sync a half-sent file kept beside the records).
- **What arrived** (`received.json`, a week): the page *From phone* lists it as deliveries, the files a phone chose at
  once (its batch), and leaves out every file no longer where it arrived: deleted in Explorer or in Shoebox, moved
  away. The entries stay for the protocol's answers; whether their files are there is looked at again every few
  seconds, and at once, with the page told, after Shoebox moved or deleted files itself or a scan found files gone
  (`scan::Outcome::files_gone`: what the watcher sees Explorer delete or move away); the page asks again when it opens,
  for a library whose folders are not watched. The week's count counts only what is still there.
- **The page *From phone*** hears `receive-status`: soon after a change, every second while a phone sends (*iPhone is
  sending 14 files · 9 of 14 · 182 of 310 MB · about 1 minute left*, from the batch the phone chose and the speed of the
  last ten seconds), and when the PC's addresses change.

## Files that are no photo or video

Every other file of a library folder is in the table `file`: its folder, its name and how it sorts, its kind by its
extension, its size, its dates and a stamp that changes with it. The scan keeps it as it keeps an item, and the
operations name it by its id (`open_file`, `reveal_file`, `copy_to`, `move_to`, `rename`, `move_to_recycle_bin`), never
by a path the UI hands over. The timeline shows it under *Show*, the page *Folders* in its folder, the search by its
name and its folders. Its tile shows its first page as the Shell makes it (`thumb://…/file/<id>`), else the icon of its
kind. What a phone sends that is no photo or video lands in the files folder, `Downloads\From phone`, a library folder
of its own: the page *From phone* shows a delivery's files there with *Show in Folders*.

## Duplicates

The page *Duplicates* shows, after Immich's (its *duplicate detection* job and *Review duplicates* page), the groups of
files that are the same byte for byte, any file of the library, and of photos and videos that look alike, with one of
each group suggested to keep and the others to move to the Recycle Bin (`core/src/duplicates/`). All of it runs on the
PC: nothing to install, nothing downloaded, nothing sent.

- **The same byte for byte.** Only files whose size another file of the library shares can be the same, so only those
  are read, items and other files alike, through SHA-256 (`hash.rs`, a few threads at a time: the disk sets the pace).
  The hash is kept with the file's stamp, and a file that changes is read again. A file kept online only is left out,
  as reading it would download it.
- **Look alike.** Immich asks CLIP (ViT-B-32 by default, run by ONNX Runtime in a Python container of its own) for each
  photo's vector and calls two photos duplicates when their cosine distance is at most 0.01. Shoebox does the same
  with a model it can hold: Google's MediaPipe Image Embedder (MobileNet-V3 small, 4 MB, Apache 2.0, `core/models/`),
  in Shoebox.exe (`include_bytes!`) and run on the CPU by `tract`, which is pure Rust, so the program has no DLL to
  ship and no runtime to install. Its input is the item's grid thumbnail, which the indexer has made already: a photo
  as Windows or `image` decoded it, a video's frame as the Shell drew it; so HEIC, RAW and videos are compared where
  the system makes their thumbnails (Windows), and only byte for byte elsewhere. A vector is 1,024 numbers, kept as
  bytes (`embedding.rs`, scaled so that the largest is 127), which changes cosines by less than 0.001; it takes some
  5 ms to make.
- **Comparing.** Each item is compared once, with every item compared before it (`compare.rs`, in parallel, the dot
  product with AVX2 where the processor has it): its 64 nearest within the loosest setting's distance are kept in
  `similar_pair`. A photo is compared with photos, a video with videos whose length is within 2 % or a second. At
  100,000 items, one item takes some 20 ms. The vectors stay in memory while there is something to compare (some 100 MB
  at 100,000 items) and are dropped once the indexer is idle. A new model is a new `MODEL` number, and what the old one
  found is made again.
- **The setting** (*Photos and videos that look alike*: *Off*, *Strict*, *Normal*, *Loose*) is a distance, measured
  on Shoebox's own thumbnails: a copy a messenger sent is some 0.003 from its original, one made half the size and
  saved at JPEG quality 50 0.02, one cropped by 2 % on each side 0.03 to 0.12, two different photos 0.4 and more.
  *Strict* is 0.025, *Normal* (the default) 0.06, *Loose* 0.12, which takes photos taken one after the other of the
  same thing too. Changing it changes no stored pair: the groups are made when the page asks.
- **Groups** (`Library::duplicates`): the files of one hash and the items closer than the setting, joined where they
  meet (union-find), less the pairs kept both of; the newest first, with how much is still to compare. 1,000 groups
  of each kind take some 200 ms in a debug build (`core/tests/performance.rs`).
- **The one suggested** is the one with the most pixels, then the largest file (Immich's first rule), then the most
  details of its own (Immich's second: the camera, the exposure, the place), then the one found first, the original
  rather than its copy. The most pixels come first because a copy a messenger made smaller can be larger on the disk.
- **Resolving** (`resolve_duplicates`): what is not kept goes to the Recycle Bin, as any deletion; when one alone is
  kept, it joins the albums of one's own those that went were in, as Immich merges them. When more than one is kept,
  they are kept both of. *Keep all* (`keep_duplicates`) keeps every two of a group both of: they are not shown together
  again.
- **When.** The indexer does it after the thumbnails, at the background's pace, in batches between which it stops for
  anything else, and on battery not at all where *Pause on battery* is on. The sidebar says *Looking for duplicates*.

What else was weighed: **CLIP through ONNX Runtime**, as Immich, finds more kinds of likeness, but ships a DLL of some
10 MB and a model of 90 to 350 MB; **a perceptual hash** (dHash, pHash) needs no model, but misses copies cropped or
edited, which the model finds; **ONNX Runtime with the small model** would have needed the DLL all the same.

## Search

The search window (Ctrl K, or *Search* in the sidebar) and its page of results look through the albums, the items and
the other files (`core/src/search.rs`). Every word of the text must be found, its case and accents folded
(`names::fold`, as file names sort): in an album's name; in an item's file name, its folders below the library folder,
its camera's make and model, or the names of its own albums; in a file's name and its folders below the library folder,
the last modified first (`SearchQuery::file_limit` of them listed, all counted). The filters narrow it: days (from, to),
a camera (its model, else its make) and an extension; a filter that is no album's finds no album, a camera no file. The
items' part runs in the timeline's own query (`TimelineQuery::search`): the filters in SQL, the words over each row's
names in Rust, which keeps 100,000 items within a fraction of a second; a search's page of results is therefore a
timeline like any other, with its circles, its selection and its viewer. The core reads no language: the UI reads the
words for the filters they could mean, in its own (`ui/src/search/query.ts`: `november` the Novembers with items, `2024`
a year, `28 november` a day, `iphone` a camera, `pdf` an extension, `videos` a kind), from what there is to search
(`Library::search_overview`: the counts, the months, the cameras, the extensions), and offers them to add with Tab. The
latest searches are a setting (`recent_searches`).
- **The notification area.** Shoebox keeps an icon there (*Open Shoebox*, *Receive from phone*, *Quit Shoebox*); with
  *Stay in the notification area* on, closing the window hides it and Shoebox goes on receiving and watching. The first
  time, the window says so before it hides. Starting Shoebox again (the Start menu) brings the window back, through
  the single instance, and `Shoebox.exe --quit`, which `install.ps1` and `uninstall.ps1` run, ends it. Where the system
  has no notification area, closing quits.
- **Starting with Windows** (*Start with Windows*, off until it is turned on, `app/src/autostart.rs`): the current
  user's startup entry, `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Shoebox`, runs `"…\Shoebox.exe"
  --background` at sign-in; it needs no administrator, and Windows' *Settings → Apps → Startup* lists it. That page can
  switch it off, which Windows notes beside the entry (`…\Explorer\StartupApproved\Run`, an odd first byte): Settings
  shows the switch as Windows has it, and turning it on in Shoebox takes Windows' note away. Started that way, Shoebox
  makes no window, and with it no WebView, until it is opened (the icon, or starting Shoebox again); the indexer waits
  90 seconds for the sign-in to settle, then works at Windows' background priority (`Library::set_quiet_indexing`,
  `THREAD_MODE_BACKGROUND_BEGIN`), at the normal one again once the window opens. Receiving starts at sign-in only with
  *Receive from the phone at start* on. A portable Shoebox, a development build and one whose data folder
  `SHOEBOX_DATA_DIR` names do not offer it, and `uninstall.ps1` removes the entry.

## Languages

Shoebox speaks English, German and Italian.

- **The choice.** *Same as Windows*, the default, takes Windows' display language when it is German or Italian and
  English otherwise; Settings (*Language*) and the first start can choose one of the three instead. A change applies at
  once, without a restart, and is kept in the database's settings.
- **The words** live in one dictionary per language in `ui/src/i18n/`: `en.ts` is the source, and `de.ts` and `it.ts` are
  typed by it, so a key missing or left over in either fails `npm run typecheck`. A string that holds a number is a
  function that picks its plural through `Intl.PluralRules`; no sentence is put together from translated pieces in a
  component. German addresses the user as *Sie* and Italian as *tu*, as Windows does in each; Windows' own parts keep
  Windows' names (*Explorer*, *Papierkorb*, *Esplora file*, *Cestino*), and so do its known folders (*Pictures* shows as
  *Bilder* and *Immagini*, from the Shell's display name).
- **Dates and numbers** go through `Intl` (`DateTimeFormat` with `formatRange`, `NumberFormat`, `PluralRules`,
  `DisplayNames`) in a locale made of the language and Windows' region: German in Switzerland is `de-CH` and writes
  *18’207*, in Germany `de-DE` and *18.207*. The core hands the UI ISO dates and plain numbers, never formatted text.
- **The core speaks no language.** Errors and states reach the UI as codes (`ReadError::Unsupported`,
  `IndexState::Paused`), which the UI puts into words.
- **What stays as it is**: file and folder names, and with them the names of albums from folders; the names users give
  their albums; camera makes and models; the name *Shoebox*.
- **Sorting by name** comes close to Explorer's: a key stored and indexed with each item (`core/src/names.rs`) ignores
  case, folds the accents of Latin letters and takes numbers by their value, so that `IMG_9.jpg` comes before
  `IMG_10.jpg` and *Über* among the *U*s.
- **Checks.** A test runs every dictionary function with 0, 1, 2 and 1,000 to catch a wrong plural, and the key screens
  are captured in all three languages for review, where German's longer words find a button too narrow.

## Builds and releases

- **CI** on GitHub Actions (`.github/workflows/build.yml`, for pull requests, `main` and by hand): Ubuntu runs every
  check (the UI's lint, types, tests and build, `cargo fmt`, `cargo clippy` and `cargo test` of the workspace, the Git
  hook's tests); `windows-latest` tests the Rust code, builds the program and its ZIP (`tauri build --no-bundle`, then
  `packaging/package.ps1`), installs it with Windows PowerShell 5.1, starts it (its window and WebView shown; with
  `--background` neither, until a second start makes them), uninstalls it with PowerShell 7 and keeps the ZIP as the
  run's artifact.
- **Licenses.** `LICENSES.txt` lists what the program ships: the Rust crates through `cargo-about`, the UI's npm
  packages from `package-lock.json`, Inter and the image model (`packaging/licenses/`). A component under a license not
  accepted there fails the ZIP.
- **One version** for the app, in the workspace's `Cargo.toml`: `app/tauri.conf.json` has none, so Tauri takes it from
  there, and `package.ps1` and `licenses.mjs` read it there. A release is a tag `v<version>` with its ZIP attached.
  `ui/package.json` keeps a copy that is never shipped: change it with the rest.
- **Unsigned** at first: `install.ps1` unblocks the files it copies, so that SmartScreen does not stop a program it
  installed itself.
