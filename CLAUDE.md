# CLAUDE.md

Shoebox is a simple viewer for the photos and videos in its user's own folders, for Windows first and macOS and Linux
later, in English, German and Italian: a timeline grouped by day where one click selects a whole day, albums, and a
viewer with each item's details, every folder of the library with all its files on the page *Folders*, a search over
albums, items and files, the duplicates among them (the same byte for byte, or photos and videos that look alike to an
image model it holds); and any file a phone on the same network sends, from its browser: photos and videos into the
upload folder, the rest into the files folder, both library folders. It reads the files where they are and changes none
of them unless the user asks. It is a Tauri 2 app: a Rust core (scanning, metadata, SQLite, thumbnails, receiving) under
a React UI in the system's WebView, installed from a ZIP with a PowerShell script.

**Status: 0.1, the first version.** The architecture is `docs/architecture.md`, the screens `docs/ui.md`, the
installation `docs/installation.md`. Windows is the platform it ships for; on macOS and Linux it builds and runs, but
without the system's thumbnails of HEIC, RAW and videos, and unpackaged.

## Vocabulary
- An **item** is a photo or a video (`Item`, `ItemKind::Photo`, `ItemKind::Video`): never *asset*, *media* or *picture*
  for both, in code or on the screen.
- The **date taken** (`taken_*`) comes from the item's own metadata by the rules in `docs/architecture.md`; the **date
  modified** is the file's, the **date added** when Shoebox first found it.
- A **day** is the calendar day of the wall clock where the item was taken (`taken_day`), not the viewer's zone.
- A **file** is any file (`FileKind`); one that is no photo or video is indexed in the table `file` and shows in the
  timeline under *Show* by its kind and on the page *Folders*; operations name it by its id. The **files folder**
  (`Downloads\From phone`) is where what a phone sends that is no photo or video arrives, a library folder of its own.
- A **library folder** (`LibraryFolder`) is a folder the user chose, with all its subfolders. An **album** lists items
  without moving them: one of the user's own (`Album`), or one **from a folder** (`FolderAlbum`), which the scan finds
  for every folder holding photos or videos and which follows that folder.
- Names are spelled out: `thumbnail`, not `thumb` (the `thumb://` scheme aside); `library_folder`, not `root`.

## Repository layout
- `Cargo.toml`: the workspace of `core/` and `app/`.
- `core/`: `shoebox-core`, the library without a UI: library folders, scanning and watching, metadata and the date
  taken, the database, thumbnails, duplicates (`src/duplicates/`, its image model in `models/`), and receiving from a
  phone (`src/receive/`: tus, its guard, finishing). It builds
  and tests without a WebView.
- `app/`: the Tauri app: its window, the commands and events the UI uses, the protocols that serve thumbnails and files,
  its icon in the notification area. `app/icons/` holds the icon's two drawings (`icon.svg`, and `icon-small.svg` for 16
  to 32 px) and the files `ui/scripts/icons.mjs` makes of them.
- `ui/`: the React UI (Vite, TypeScript): timeline, viewer, albums, Folders, From phone, settings; and the phone's page
  (`ui/phone`, `ui/src/phone`), a build of its own that the app serves to the phone.
- `packaging/`: `install.ps1`, `uninstall.ps1` and `package.ps1`, which puts the release ZIP together.
- `docs/`: the decisions, for those who work on the code.

## Git branch conventions
- `main` is the one long-lived branch and the default one: pull requests target it, and every release is a tag on it.
- New features and bugfixes go on a `feature/XXX` branch off `main`, merged back by pull request. **Do not** use
  `claude/XXX` branches unless a session's own setup requires one.
- The PreToolUse hook `.claude/hooks/confirm-risky-git-commands.mjs` asks before anything reaches `main` (a push there, a
  bare `git push` while on it, a merge or branch move through `gh api`) and before a force push, a remote deletion, a tag
  push or a `git reset --hard`; `gh pr merge` asks too. Its tests:
  `node --test .claude/hooks/confirm-risky-git-commands.test.mjs`.

## Rules
- **Files are read, never written.** Only an operation the user asked for touches the disk: copying or moving items,
  files and folders to a folder and renaming them (never replacing a file), making a folder, moving to the Recycle Bin
  (never deleting outright), receiving from a phone, which puts what it sends into the upload folder or the files folder
  as new files, never over one (every file but a photo or a video gets the Mark of the Web a browser gives a download),
  saving a video's frame as a new photo beside it, never over a file, changing the date taken and rotating photos. The
  date taken and a photo's rotation are the one metadata written into a file, and only into those whose format holds it,
  never the picture itself: a copy beside the file is changed and then replaces it; a RAW file and every other format
  keeps its new date or rotation in Shoebox alone. A video the WebView cannot play is converted into a copy in the data
  folder, never beside the original.
- **The date taken has one home**: one module of `core/` holds its rules, tested with real sample files, and every view
  reads `taken_day` and `taken_local` from the database rather than working a date out again.
- **No network requests** from the app: no telemetry, no fetched fonts or map tiles. While *Receive* is on, it answers
  on the local network: the phone's page and tus, to private addresses only (`docs/architecture.md`, *Receiving from a
  phone*).
- **The WebView gets only what it needs**: the app's commands through Tauri's capabilities, originals through the asset
  protocol scoped to the library folders and the converted videos. No file system or shell plugin for the UI.
- **Themes** come from the tokens in `docs/ui.md`; the accent is chosen apart from the theme and marks only the primary
  action, the selection, the active page and focus.
- **The UI's words** follow the table in `docs/ui.md`; no pop-up the browser draws (select, date picker): the app's own.
- **Three languages**: every word the UI shows comes from its dictionaries in English, German and Italian
  (`docs/architecture.md`, *Languages*), the phone's page's from `ui/src/phone/words.ts` and the app's few from
  `app/src/words.rs` and `app/src/startup.rs`; a new string lands in all three in the same change. Dates, numbers and
  plurals go through `Intl`, never by hand; the core returns codes and ISO values, never sentences.
- **PowerShell** scripts run in Windows PowerShell 5.1 and PowerShell 7, are ASCII or UTF-8 with a BOM, and end lines
  with CRLF (`.gitattributes`).
- **Rust**: `cargo fmt` (`rustfmt.toml`: `max_width = 120`) and `cargo clippy -- -D warnings` clean, for Windows too,
  with the latest stable Rust, which CI lints with: an older clippy misses its new lints.
  **TypeScript** 7: strict, and oxlint clean (`ui/.oxlintrc.json`), as typescript-eslint does not run on TypeScript 7.
  Tests sit beside the code they test.
- Definition of done: what was touched builds, its tests pass, and no unrelated file is modified.

## Build and test
```sh
cargo test --workspace                         # the core and the app; the core alone builds and tests without a WebView
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings   # the Windows code, with MinGW
cargo fmt --all --check
npm ci                                         # once, at the root
npm test; npm run lint; npm run typecheck; npm run build   # in ui/
npm run dev:mock                               # in ui/: the UI in a browser on the mock backend, port 27320
npm run dev:phone                              # in ui/: the phone's page, port 27322, sending to a dev build (27331)
node scripts/screenshots.mjs <folder>          # in ui/: the key screens in three languages, on the mock
node scripts/icons.mjs                         # in ui/: the app's icon files in app/icons, from icon.svg and icon-small.svg
npx tauri dev                                  # in app/: the app on its UI's dev server
./packaging/package.ps1                        # on Windows: Shoebox.exe built and zipped (docs/installation.md)
```

CI (`.github/workflows/build.yml`) runs all of it for every pull request: the checks on Ubuntu, and on Windows the ZIP,
installed, started and uninstalled. In a cloud session the session-start hook (`.claude/hooks/session-start.sh`)
installs Tauri's Linux libraries, so the app crate compiles there too; under Xvfb the app itself runs, with
`SHOEBOX_DATA_DIR` naming a data folder of its own.

## Where things are written down
- What a change built, and why, goes into the code, the area's doc in `docs/` and the pull request. This file and
  `.claude/rules/` take only the rules future work would otherwise get wrong: `.claude/rules/` holds each area's
  (`core.md`, `app.md`, `ui.md`, `packaging.md`), loaded when Claude reads or edits the area's files.
- Mockups are drafts and are never committed: they live on the Design canvas `docs/ui.md` links, and what was decided
  goes into `docs/ui.md`.
- The skill `pr-description` writes a pull request's description from the branch's net diff.
