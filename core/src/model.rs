//! The values the core hands to the app, and the app to the UI as JSON (camelCase).
//!
//! This is the contract between the three parts: `ui/src/api/types.ts` mirrors every type here, field for field. A
//! change here is a change there in the same commit.

use serde::{Deserialize, Serialize};

/// What an item is: a photo or a video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemKind {
    Photo,
    Video,
}

/// What any file is, by its extension: for its icon, the search's kinds and what receiving does with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Photo,
    Video,
    Pdf,
    /// A text, or a word processor's document.
    Document,
    Spreadsheet,
    Presentation,
    Audio,
    Archive,
    /// A program, an installer, a script or a shortcut: what Shoebox holds until the user keeps it.
    Program,
    Other,
}

/// Where an item's date taken came from, the most trusted first (`docs/architecture.md`, *The date taken*).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TakenSource {
    /// EXIF `DateTimeOriginal`.
    ExifOriginal,
    /// EXIF `DateTimeDigitized`.
    ExifDigitized,
    /// QuickTime's `com.apple.quicktime.creationdate`, which carries its zone.
    QuickTimeCreationDate,
    /// The `mvhd` box's creation time, UTC by the standard.
    QuickTimeMovieHeader,
    /// A date in the file's name.
    FileName,
    /// The file's modified time, when nothing else tells.
    FileModified,
    /// A date the user gave a file Shoebox does not write into: Shoebox keeps it in its own place of the file's.
    Shoebox,
}

/// A change of the date taken of items, as the user asks for it (`Library::change_taken`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TakenChange {
    /// Every item moves by the same span, so that they keep their order and their distance.
    Shift { seconds: i64 },
    /// Every item gets the same day, `2026-11-28`, and the time `16:42` or `16:42:07`; without one, each keeps its own
    /// time of day.
    Set { date: String, time: Option<String> },
}

/// Why an item's date taken stays in Shoebox rather than in its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeptReason {
    /// A RAW file, which Shoebox leaves as the camera wrote it.
    Raw,
    /// A format without a date Shoebox can write: GIF, BMP, WebM, MKV, AVI, WMV, MPEG, MTS.
    Format,
    /// Its EXIF has no date field to move, or a WebP has no EXIF.
    NoDateField,
    /// The file is read-only.
    ReadOnly,
    /// The file is online only (OneDrive): writing would download it.
    Offline,
    /// Writing failed: the file is in use, or the drive refused.
    Failed,
}

/// An item as the dialog *Change the date taken* lists it, before the change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenPlanItem {
    pub id: i64,
    pub file_name: String,
    pub kind: ItemKind,
    /// `2026-11-28T16:42:07`.
    pub taken_local: String,
    /// Why its date will stay in Shoebox, where it is known before the file is read.
    pub kept: Option<KeptReason>,
}

/// An item whose new date stays in Shoebox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenKept {
    pub id: i64,
    pub file_name: String,
    pub reason: KeptReason,
}

/// What a change of the date taken, or putting it back, did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenReport {
    /// The items whose date changed.
    pub changed: u32,
    /// Of those, the ones whose files took it.
    pub written: u32,
    /// The ones whose date Shoebox keeps instead, and why; putting back, those whose files could not be written.
    pub kept: Vec<TakenKept>,
}

/// What rotating photos did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RotateReport {
    /// The photos turned.
    pub rotated: u32,
    /// Of those, the ones whose rotation Shoebox keeps, as their files cannot take it.
    pub kept: u32,
    /// The ones left as they were, as their files are not there now: a drive disconnected, a file just deleted.
    pub missing: u32,
}

/// The last change of an item's date taken, which *Put back* undoes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakenChangeInfo {
    /// The date before it, `2026-11-28T16:42:07`, its offset and where it came from.
    pub before_local: String,
    pub before_offset_minutes: Option<i32>,
    pub before_source: TakenSource,
    /// Whether Shoebox keeps the date rather than the file, and why.
    pub kept: Option<KeptReason>,
}

/// What the timeline is sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SortField {
    #[default]
    Taken,
    Modified,
    Added,
    Name,
    Size,
}

/// Newest (largest, Z) first, or oldest (smallest, A) first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SortOrder {
    #[default]
    Desc,
    Asc,
}

/// What the timeline shows: photos and videos (`All`, as it always did), one of them, one kind of the other files, or
/// everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ShowFilter {
    /// Photos and videos.
    #[default]
    All,
    Photos,
    Videos,
    /// PDFs, texts, spreadsheets and presentations.
    Documents,
    Audio,
    Archives,
    /// Every file of no kind above: programs among them.
    Other,
    /// Every item and every file.
    Everything,
}

impl ShowFilter {
    /// Which items it shows: none, every one (`Some(None)`), or one kind.
    pub fn items(self) -> Option<Option<ItemKind>> {
        match self {
            ShowFilter::All | ShowFilter::Everything => Some(None),
            ShowFilter::Photos => Some(Some(ItemKind::Photo)),
            ShowFilter::Videos => Some(Some(ItemKind::Video)),
            _ => None,
        }
    }

    /// Whether it shows files of this kind (no photo or video: those are items).
    pub fn shows_file(self, kind: FileKind) -> bool {
        match self {
            ShowFilter::Everything => true,
            ShowFilter::Documents => matches!(
                kind,
                FileKind::Pdf | FileKind::Document | FileKind::Spreadsheet | FileKind::Presentation
            ),
            ShowFilter::Audio => kind == FileKind::Audio,
            ShowFilter::Archives => kind == FileKind::Archive,
            ShowFilter::Other => matches!(kind, FileKind::Program | FileKind::Other),
            ShowFilter::All | ShowFilter::Photos | ShowFilter::Videos => false,
        }
    }

    /// Whether it shows any file that is no photo or video.
    pub fn shows_files(self) -> bool {
        self.items().is_none() || self == ShowFilter::Everything
    }
}

/// How the timeline groups its items when sorted by a date: each day under its heading, or each month's days together
/// under the month's. The core groups into days alone (`Timeline`); the UI runs a month's days together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum GroupBy {
    #[default]
    Day,
    Month,
}

/// An album: one of the user's own, or one the scan found for a folder. JSON: `{ "kind": "own", "id": 3 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AlbumRef {
    Own { id: i64 },
    Folder { id: i64 },
}

/// What the timeline (or an album's page) asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TimelineQuery {
    pub sort: SortField,
    pub order: SortOrder,
    pub show: ShowFilter,
    /// Only this album's items, when set.
    pub album: Option<AlbumRef>,
    /// Only the items a search found, when set (the page of a search's results).
    #[serde(default)]
    pub search: Option<SearchFilter>,
    /// Only what is in this folder itself, items and files, when set (the page *Folders*).
    #[serde(default)]
    pub folder: Option<i64>,
}

/// One item of the timeline, as a tuple so that 100,000 of them stay small:
/// `[id, aspect ratio × 1000 (as displayed, the orientation applied), 0 photo | 1 video, a video's length in ms (0 for
/// a photo), the minute of the day of the sorted date (0–1439), stamp]`. The stamp changes when the file changes; the
/// UI puts it into the thumbnail's address so that a changed file shows its new thumbnail.
pub type TimelineEntry = (i64, u32, u8, u32, u16, i64);

/// One file of the timeline that is no photo or video, as a tuple: `[id, kind, name, size in bytes, the minute of the
/// day of the sorted date (0–1439), stamp, the folder it is in]`.
pub type TimelineFile = (i64, FileKind, String, u64, u16, i64, i64);

/// The items and files of one day, or all of them in one group when the sort is by name or size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineGroup {
    /// The day, `2026-11-28`: the date taken's wall-clock day, or the day of the date sorted by (a file that is no
    /// photo or video goes by its date modified when the sort is by the date taken). `None` when the sort is by name or
    /// size, which shows one grid.
    pub day: Option<String>,
    pub items: Vec<TimelineEntry>,
    /// The files that are no photo or video, in order, when what is shown takes them.
    #[serde(default)]
    pub files: Vec<TimelineFile>,
    /// In a group of name or size that holds both, the whole order: `i` the next item, `f` the next file.
    #[serde(default)]
    pub sequence: Option<String>,
    /// In that group, each item's name and size in the items' order: the grid names an item as it names a file.
    #[serde(default)]
    pub item_facts: Vec<ItemFacts>,
}

/// An item's name and size in bytes, where items share one grid with files.
pub type ItemFacts = (String, u64);

/// How many of each kind the timeline could show, whatever it shows: the menu *Show* names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct KindCounts {
    pub photos: u32,
    pub videos: u32,
    pub documents: u32,
    pub audio: u32,
    pub archives: u32,
    pub other: u32,
}

/// The whole timeline: every item and file shown, grouped, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    /// The items.
    pub total: u32,
    /// The files that are no photo or video.
    #[serde(default)]
    pub files: u32,
    /// How many of each kind there are, in the whole library or the folder asked for; none for an album or a search.
    #[serde(default)]
    pub counts: KindCounts,
    /// Whether the groups are days (date sorts) or one group (name and size).
    pub grouped: bool,
    pub groups: Vec<TimelineGroup>,
}

/// The camera's settings for a photo, as far as its metadata tells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CameraInfo {
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
    pub f_number: Option<f64>,
    /// As photographers write it: `1/250`, `2.5`.
    pub exposure_time: Option<String>,
    pub iso: Option<u32>,
    pub focal_length_mm: Option<f64>,
}

/// Where an item was taken.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub latitude: f64,
    pub longitude: f64,
    pub altitude_m: Option<f64>,
}

/// An album an item is in, for the viewer's details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumLink {
    #[serde(flatten)]
    pub album: AlbumRef,
    pub name: String,
}

/// Everything the viewer's details show about one item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDetails {
    pub id: i64,
    pub kind: ItemKind,
    pub file_name: String,
    /// The file's full path.
    pub path: String,
    /// The folder it is in, and its id: *Show in Folders* opens it.
    pub folder_path: String,
    pub folder_id: i64,
    pub size_bytes: u64,
    /// As displayed, the orientation applied.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<u32>,
    /// `JPEG`, `HEIC`, `PNG`, `MP4`, `MOV`: the file's format, by its content where known, else its extension.
    pub format: String,
    /// The wall-clock time where it was taken, `2026-11-28T16:42:07`.
    pub taken_local: String,
    /// The zone's offset from UTC in minutes, where known.
    pub taken_offset_minutes: Option<i32>,
    pub taken_source: TakenSource,
    /// The last change of the date taken, while it can be put back.
    pub taken_change: Option<TakenChangeInfo>,
    /// The file's modified time, RFC 3339 in UTC.
    pub modified_at: String,
    /// When Shoebox first found the file, RFC 3339 in UTC.
    pub added_at: String,
    pub camera: Option<CameraInfo>,
    pub location: Option<Location>,
    pub albums: Vec<AlbumLink>,
    /// Whether the WebView shows the original itself (JPEG, PNG, GIF, WebP, AVIF, BMP; MP4, MOV, WebM, M4V). The others
    /// are shown through their preview thumbnail, or opened in the default app; a photo the WebView would not show
    /// turned too: one whose rotation Shoebox keeps, and a WebP, or off Windows a PNG, turned by its EXIF.
    pub viewable: bool,
    /// Whether Shoebox keeps a rotation of the photo its file could not take.
    pub rotation_kept: bool,
    /// Changes when the file changes, as in the timeline.
    pub stamp: i64,
}

/// An album as its card and its page show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    #[serde(flatten)]
    pub album: AlbumRef,
    pub name: String,
    pub item_count: u32,
    /// The first and last day of its items, `2026-11-01`.
    pub first_day: Option<String>,
    pub last_day: Option<String>,
    pub cover_item_id: Option<i64>,
    pub cover_stamp: Option<i64>,
    /// An album from a folder: the folder's full path.
    pub path: Option<String>,
    /// An album from a folder: the folder it is in, the group it is shown under.
    pub parent_path: Option<String>,
    /// An album of one's own: when its items or name last changed, RFC 3339 in UTC.
    pub changed_at: Option<String>,
    /// An album from a folder the user hid from Albums.
    pub hidden: bool,
}

/// All albums: one's own, the most recently changed first, and those from folders, newest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AlbumList {
    pub own: Vec<AlbumSummary>,
    pub folders: Vec<AlbumSummary>,
}

/// The settings, kept in the library's database. The core keeps the UI's choices without reading them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `system`, `graphite`, `onyx`, `charcoal`, `midnight` or `light`.
    pub theme: String,
    /// The dark theme `system` shows while Windows is dark.
    pub night_theme: String,
    /// `blue`, `violet`, `teal`, `lime`, `amber` or `rose`.
    pub accent: String,
    /// `system`, `en`, `de` or `it`.
    pub language: String,
    pub folder_albums: bool,
    pub watch_folders: bool,
    pub pause_on_battery: bool,
    /// The timeline's row height, 1 (smallest) to 5.
    pub thumbnail_size: u8,
    pub sort: SortField,
    pub order: SortOrder,
    pub show: ShowFilter,
    /// Days or months, while the sort is by a date.
    pub group_by: GroupBy,
    /// The first start is done once the user pressed *Start*.
    pub first_run_done: bool,
    /// How long a slideshow shows a photo, in seconds (1 to 60; the UI offers 3, 5, 10 and 20).
    pub slideshow_seconds: u8,
    /// Whether a slideshow plays its items in a random order.
    pub slideshow_shuffle: bool,
    /// The folder photos and videos from a phone go into; empty until receiving first starts, which makes the default
    /// one (`Pictures\From phone` in the UI's language).
    pub receive_folder: String,
    /// The folder every other file from a phone goes into; empty until receiving first starts, which makes the default
    /// one (`Downloads\From phone` in the UI's language). It is no library folder: the page *Files* lists it.
    pub receive_files_folder: String,
    /// Whether Shoebox receives from phones as soon as it starts.
    pub receive_at_start: bool,
    /// Whether closing the window leaves Shoebox in the notification area, receiving and watching.
    pub stay_in_tray: bool,
    /// Whether the window, closed the first time, said that Shoebox stays in the notification area.
    pub close_hint_shown: bool,
    /// The viewer's volume for videos, 0 to 100.
    pub video_volume: u8,
    /// Whether the viewer plays videos without sound.
    pub video_muted: bool,
    /// What was searched for lately, the latest first (at most 5), for the search to offer again.
    pub recent_searches: Vec<String>,
    /// How a click, a press and a drag work on photos, files and folders.
    pub clicks: ClickSettings,
    /// How alike photos and videos must look to be shown as duplicates; files the same byte for byte always are.
    pub similar_duplicates: SimilarDuplicates,
}

/// How clicks, presses and drags work on the tiles of every page: a preset, and every choice behind it. The UI reads
/// it; the core keeps it, as one setting: a choice missing takes its default, and one this version cannot read takes
/// them all back to the default, as in Explorer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClickSettings {
    /// What the choices below came from: a preset, or the user's own.
    pub preset: ClickPreset,
    /// One click, with nothing selected, on a photo or a video, on another file, and on a folder.
    pub photo_click: TileClick,
    pub file_click: TileClick,
    pub folder_click: TileClick,
    /// One click while something is selected.
    pub while_selected: WhileSelected,
    /// The mouse button held down on a tile, and for how long.
    pub press_and_hold: HoldAction,
    pub hold_time: HoldTime,
    pub right_click: RightClick,
    /// The circle on each tile, which adds or takes away one.
    pub circles: Circles,
    /// Whether a click where there is nothing clears the selection.
    pub empty_click_clears: bool,
    /// What a drag onto a folder does, what is dropped from Explorer, and what is dragged out of the window into
    /// Explorer; and the key that changes each while it is held.
    pub drag: DragMode,
    pub from_explorer: DropMode,
    pub to_explorer: OutMode,
    pub drag_key: DragKey,
    /// A tap, and a finger held, on a touchscreen.
    pub tap: TileClick,
    pub touch_hold: TouchHold,
}

impl Default for ClickSettings {
    /// As in Explorer: one click selects, a double-click opens.
    fn default() -> Self {
        Self {
            preset: ClickPreset::Explorer,
            photo_click: TileClick::Select,
            file_click: TileClick::Select,
            folder_click: TileClick::Select,
            while_selected: WhileSelected::Only,
            press_and_hold: HoldAction::Nothing,
            hold_time: HoldTime::Normal,
            right_click: RightClick::Menu,
            circles: Circles::Hover,
            empty_click_clears: true,
            drag: DragMode::Move,
            from_explorer: DropMode::Move,
            to_explorer: OutMode::Move,
            drag_key: DragKey::CtrlShift,
            tap: TileClick::Select,
            touch_hold: TouchHold::Menu,
        }
    }
}

/// Where the click settings came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ClickPreset {
    /// One click selects, a double-click opens.
    #[default]
    Explorer,
    /// One click opens; press and hold selects, and then a click adds one more.
    Phone,
    /// The user's own choices.
    Own,
}

/// What one click on a tile does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TileClick {
    #[default]
    Select,
    Open,
}

/// What one click does while something is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WhileSelected {
    /// Selects only the tile clicked, as in Explorer.
    #[default]
    Only,
    /// Adds the tile, or takes it away, as on a phone.
    Add,
    /// Opens it, as with nothing selected.
    Open,
}

/// What pressing and holding on a tile does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum HoldAction {
    Select,
    Menu,
    #[default]
    Nothing,
}

/// How long a press is held before it counts: 0.3, 0.5 or 0.8 seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum HoldTime {
    Short,
    #[default]
    Normal,
    Long,
}

/// What a right-click on a tile does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RightClick {
    /// Shoebox's own menu.
    #[default]
    Menu,
    /// Adds the tile, or takes it away.
    Select,
}

/// When the circle on each tile shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Circles {
    /// Under the pointer, and on every tile while something is selected.
    #[default]
    Hover,
    Always,
    Never,
}

/// What a drag onto a folder does, unless the key that changes it is held (`DragKey`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum DragMode {
    /// Moves it, as in Explorer.
    #[default]
    Move,
    Copy,
    /// Asks: Move here, or Copy here.
    Ask,
}

/// What files and folders dropped from Explorer do, unless the key that changes it is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum DropMode {
    Copy,
    /// Moves it in, as a drag onto a folder moves by default.
    #[default]
    Move,
    Ask,
}

/// What is dragged out of the window into a folder of Explorer does, unless the key that changes it is held: Explorer
/// then copies or moves it, and cannot ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum OutMode {
    Copy,
    #[default]
    Move,
}

/// The key that, held while dragging, changes what a drop does, in Shoebox, from Explorer and into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum DragKey {
    /// As in Explorer: Ctrl copies and Shift moves, whatever is set.
    #[default]
    CtrlShift,
    /// This key held does the other: it copies what would move, and moves what would copy.
    Ctrl,
    Shift,
    Alt,
}

/// What a finger held on a tile does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TouchHold {
    Select,
    #[default]
    Menu,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "graphite".into(),
            night_theme: "graphite".into(),
            accent: "blue".into(),
            language: "system".into(),
            folder_albums: true,
            watch_folders: true,
            pause_on_battery: true,
            thumbnail_size: 3,
            sort: SortField::Taken,
            order: SortOrder::Desc,
            show: ShowFilter::All,
            group_by: GroupBy::Day,
            first_run_done: false,
            slideshow_seconds: 5,
            slideshow_shuffle: false,
            receive_folder: String::new(),
            receive_files_folder: String::new(),
            receive_at_start: false,
            stay_in_tray: true,
            close_hint_shown: false,
            video_volume: 100,
            video_muted: false,
            recent_searches: Vec::new(),
            clicks: ClickSettings::default(),
            similar_duplicates: SimilarDuplicates::default(),
        }
    }
}

/// A change to some settings; what is absent stays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub theme: Option<String>,
    pub night_theme: Option<String>,
    pub accent: Option<String>,
    pub language: Option<String>,
    pub folder_albums: Option<bool>,
    pub watch_folders: Option<bool>,
    pub pause_on_battery: Option<bool>,
    pub thumbnail_size: Option<u8>,
    pub sort: Option<SortField>,
    pub order: Option<SortOrder>,
    pub show: Option<ShowFilter>,
    pub group_by: Option<GroupBy>,
    pub first_run_done: Option<bool>,
    pub slideshow_seconds: Option<u8>,
    pub slideshow_shuffle: Option<bool>,
    pub receive_folder: Option<String>,
    pub receive_files_folder: Option<String>,
    pub receive_at_start: Option<bool>,
    pub stay_in_tray: Option<bool>,
    pub close_hint_shown: Option<bool>,
    pub video_volume: Option<u8>,
    pub video_muted: Option<bool>,
    pub recent_searches: Option<Vec<String>>,
    pub clicks: Option<ClickSettings>,
    pub similar_duplicates: Option<SimilarDuplicates>,
}

/// What the indexer is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IndexState {
    Idle,
    Scanning,
    Reading,
    Thumbnails,
    /// Comparing files and photos to find duplicates.
    Duplicates,
    Paused,
}

/// Why the indexer waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PauseReason {
    User,
    Battery,
}

/// The library's state, for the sidebar's card and Settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub state: IndexState,
    /// The items known so far.
    pub items_total: u32,
    /// The items whose metadata is read.
    pub items_read: u32,
    /// The other files known so far: what the folder tells of them is all there is to read.
    pub files_total: u32,
    pub thumbnails_total: u32,
    pub thumbnails_done: u32,
    /// The folder being read, while scanning or reading.
    pub current_folder: Option<String>,
    pub paused_reason: Option<PauseReason>,
}

/// A library folder's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FolderState {
    UpToDate,
    Indexing,
    /// The folder is not there (a disconnected drive): its items stay, shown as they were.
    Missing,
}

/// A library folder as Settings shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFolderInfo {
    pub id: i64,
    pub path: String,
    pub item_count: u32,
    /// The files in it that are no photo or video.
    pub file_count: u32,
    /// The folders below it, itself included, that the scan found.
    pub folder_count: u32,
    pub state: FolderState,
    /// 0 to 1 while indexing.
    pub progress: Option<f64>,
}

/// A folder of a library folder, the library folder itself included, for the page *Folders* and *Copy to…* and *Move
/// to…*.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderNode {
    pub id: i64,
    pub library_folder_id: i64,
    /// The folder it is in; `None` for a library folder.
    pub parent_id: Option<i64>,
    pub name: String,
    pub path: String,
    /// The items in it, not counting those of the folders below.
    pub items: u32,
    /// The other files in it, not counting those of the folders below.
    pub files: u32,
    /// The first and last days its items were taken (`taken_day`); with no item of its own, those of the folders below.
    pub first_day: Option<String>,
    pub last_day: Option<String>,
    /// What its tile shows: its newest item, as its album from a folder has; with no item of its own, the newest of
    /// the folders below. `None` where there is none at all.
    pub cover_item_id: Option<i64>,
    pub cover_stamp: Option<i64>,
}

/// What an operation works on: items, other files and folders, by their ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    #[serde(default)]
    pub items: Vec<i64>,
    #[serde(default)]
    pub files: Vec<i64>,
    #[serde(default)]
    pub folders: Vec<i64>,
}

/// One thing to rename: an item, another file or a folder. JSON: `{ "kind": "file", "id": 3 }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    Item { id: i64 },
    File { id: i64 },
    Folder { id: i64 },
}

/// The photo and video files in a folder and all its subfolders, and the folders, for the first start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FolderCount {
    pub files: u32,
    pub folders: u32,
}

/// What *Copy to…* did: items, files and folders, each counted once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyReport {
    pub copied: u32,
    /// What could not be copied (gone, or unreadable).
    pub failed: u32,
    pub destination: String,
    /// Whether the user stopped it: what was copied stays, the rest was not, and a folder half copied went again.
    pub stopped: bool,
}

/// What *Move to…* did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveReport {
    pub moved: u32,
    /// Files that could not be moved (gone, in use, or not allowed).
    pub failed: u32,
    /// Items already in the folder, left where they are.
    pub already_there: u32,
    /// Whether the folder is in the library. Moved anywhere else, the items left it.
    pub in_library: bool,
    pub destination: String,
    /// Whether the user stopped it: what moved stays moved, the rest is where it was, a folder whole.
    pub stopped: bool,
}

/// How far a copy or a move is, as it goes: the files and the bytes done of all it has to do. A move on the same drive
/// is a rename, done at once; one to another drive and a copy go at the pace of the disks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress {
    pub files_done: u32,
    pub files_total: u32,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

/// The thumbnails' database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    pub bytes: u64,
    pub thumbnails: u32,
    pub path: String,
}

/// A video's facts, as its file tells them, and what the viewer needs to play it (`Library::video_info`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoInfo {
    pub duration_ms: Option<u64>,
    /// As displayed, its rotation applied.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Frames a second, on average.
    pub frame_rate: Option<f64>,
    /// The picture's format by its name: `H.264`, `HEVC`, `AV1`, `VP9`, `Motion JPEG`, `MPEG-2`, `DV`…
    pub video_codec: Option<String>,
    /// PQ, HLG or Dolby Vision.
    pub hdr: bool,
    /// The whole file's, bits a second.
    pub bit_rate: Option<u64>,
    /// The sound's format by its name: `AAC`, `MP3`, `PCM`, `Dolby Digital`…; `None` without sound.
    pub audio_codec: Option<String>,
    pub audio_channels: Option<u32>,
    pub audio_sample_rate: Option<u32>,
    /// The file's type with its codecs (RFC 6381), as the WebView is asked whether it plays the file as it is
    /// (`canPlayType`): `video/mp4; codecs="avc1.640028, mp4a.40.2"`. `None` for a container the WebView does not read.
    pub mime_type: Option<String>,
    /// Whether the system decodes the picture, so that Shoebox can convert the video for the WebView.
    pub convertible: bool,
    /// Whether it decodes the sound too: converted without it, a video plays silent.
    pub audio_convertible: bool,
    /// What the system lacks to decode the picture, where Microsoft offers it.
    pub missing: Option<MissingCodec>,
}

/// What Windows lacks to decode a video: an extension from the Microsoft Store, or its media features.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MissingCodec {
    /// *HEVC Video Extensions*.
    Hevc,
    /// *AV1 Video Extension*.
    Av1,
    /// *VP9 Video Extensions*.
    Vp9,
    /// *MPEG-2 Video Extension*.
    Mpeg2,
    /// Windows' media features themselves: an N edition without its *Media Feature Pack*.
    MediaFeaturePack,
}

/// A video converted for the WebView, or on its way there (`Library::prepare_video`; the event `video-progress`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoPreparation {
    pub item_id: i64,
    pub state: PreparationState,
    /// While it is prepared, 0 to 1.
    pub progress: f32,
    /// Once it is ready: the converted copy, which the WebView plays.
    pub path: Option<String>,
    /// Once it failed: why.
    pub error: Option<crate::ErrorCode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreparationState {
    Preparing,
    Ready,
    Failed,
}

/// The videos converted for the WebView, kept to play them again at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoCacheInfo {
    pub bytes: u64,
    pub videos: u32,
    /// The most kept: beyond it, the copies played longest ago go.
    pub limit_bytes: u64,
}

/// A video's frame, saved as a photo beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFrame {
    pub path: String,
    pub file_name: String,
}

/// What changed in the library, so that the UI fetches it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibraryChange {
    pub items: bool,
    pub albums: bool,
    pub folders: bool,
    /// Duplicates were found, or went.
    #[serde(default)]
    pub duplicates: bool,
}

/// What the core tells the app, which passes it on to the UI as the events `index-status`, `library-changed`,
/// `receive-status` and `video-progress`.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryEvent {
    Status(IndexStatus),
    Changed(LibraryChange),
    /// Receiving from phones changed: started or stopped, a phone sent, a file arrived (`receive-status`).
    Receive(ReceiveStatus),
    /// A video being converted for the WebView came further, is ready or failed (`video-progress`).
    Video(VideoPreparation),
}

/// A known folder the first start suggests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SuggestedFolderKind {
    Pictures,
    Videos,
    OneDrivePictures,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedFolder {
    pub kind: SuggestedFolderKind,
    pub path: String,
    /// The name Windows shows for it in its language (*Bilder*, *Immagini*).
    pub display_name: String,
}

/// The system the app runs on, for the first start, the language and the About section. The app fills it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub version: String,
    /// `windows`, `macos` or `linux`.
    pub platform: String,
    /// The display languages, preferred first: `["de-CH", "en-US"]`.
    pub ui_languages: Vec<String>,
    /// The regional format dates and numbers follow: `de-CH`.
    pub region_locale: String,
    pub data_dir: String,
    pub suggested_folders: Vec<SuggestedFolder>,
}

/// The kind of phone a session sends from, as its browser tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceKind {
    IPhone,
    IPad,
    Android,
    Other,
}

/// Whether Shoebox receives from phones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReceiveState {
    Off,
    On,
    /// It was to start and could not: [`ReceiveStatus::failure`] says why.
    Failed,
}

/// Why receiving could not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReceiveFailure {
    /// Another program, or another Shoebox, listens on the port.
    PortInUse,
    /// The upload folder cannot be made or written to.
    Folder,
    Other,
}

/// How a network reaches this PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NetworkKind {
    Wifi,
    Ethernet,
    Other,
}

/// An address of this PC that a phone on the same network reaches, the likeliest one first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveAddress {
    /// `172.20.10.4`.
    pub address: String,
    /// What the phone opens: `http://172.20.10.4:27330`.
    pub url: String,
    /// The Wi-Fi's name, a phone's hotspot's too, when the system tells it.
    pub network: Option<String>,
    /// The adapter's name: *WLAN*, *Ethernet*.
    pub interface: String,
    pub kind: NetworkKind,
    /// Whether Windows treats the network as public, which its firewall asks about separately.
    pub public: Option<bool>,
}

/// A file a phone is sending now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendingFile {
    pub id: String,
    pub name: String,
    pub kind: FileKind,
    pub size_bytes: u64,
    pub received_bytes: u64,
}

/// A phone that sends now, with the batch it chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendingPhone {
    /// Tells the phones apart; not its session's secret.
    pub id: String,
    pub device: DeviceKind,
    pub files_done: u32,
    pub files_total: u32,
    pub bytes_done: u64,
    pub bytes_total: u64,
    /// At the speed of the last moments; none until that is known.
    pub seconds_left: Option<u32>,
    /// The files it chose at once: those of them that arrived carry it too ([`ReceivedFile::batch`]).
    pub batch: Option<String>,
    pub files: Vec<SendingFile>,
}

/// Where a file from a phone went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ReceivedPlace {
    /// A photo or a video, into the upload folder, a library folder: the timeline shows it.
    #[default]
    Library,
    /// Any other file, programs, scripts and shortcuts too, into the files folder, a library folder too: the page
    /// *Folders* shows it. `held`, from before programs arrived as any other file, reads as this.
    #[serde(alias = "held")]
    Files,
}

/// A file that arrived, and is still there: one deleted since leaves the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceivedFile {
    pub id: String,
    /// Its name in its folder.
    pub name: String,
    pub size_bytes: u64,
    pub kind: FileKind,
    pub place: ReceivedPlace,
    pub received_at: String,
    pub device: DeviceKind,
    /// The phone that sent it, as [`SendingPhone::id`] tells it.
    pub sender: String,
    /// The files the phone chose at once: the page shows them as one delivery.
    pub batch: Option<String>,
    /// The folder held this very file already: it was not kept twice.
    pub duplicate: bool,
    /// Its item, once the library has read it.
    pub item_id: Option<i64>,
    pub stamp: Option<i64>,
}

/// Receiving from phones, for the page *From phone*.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveStatus {
    pub state: ReceiveState,
    pub failure: Option<ReceiveFailure>,
    pub port: u16,
    /// The upload folder, for photos and videos.
    pub folder: String,
    /// The folder for every other file.
    pub files_folder: String,
    pub addresses: Vec<ReceiveAddress>,
    /// Whether a phone gives a password before it sends.
    pub password: bool,
    /// The PC's name, as the phone's page shows it.
    pub computer_name: String,
    pub sending: Vec<SendingPhone>,
    /// The latest files that arrived and are still there, the newest first.
    pub received: Vec<ReceivedFile>,
    /// The files that arrived in the last week, were kept and are still there: those already there are not counted.
    pub received_this_week: u32,
}

/// A file of the library that is no photo or video, as the search finds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub id: i64,
    pub name: String,
    pub size_bytes: u64,
    pub kind: FileKind,
    /// The folder it is in, and its whole path.
    pub folder_id: i64,
    pub folder: String,
    /// When Shoebox first found it, RFC 3339 in UTC.
    pub added_at: String,
    /// RFC 3339 in UTC.
    pub modified_at: String,
    /// Changes when the file changes, so that its thumbnail is asked for again.
    pub stamp: i64,
}

/// What a search looks for. Every word of the text must be found, ignoring case and accents: in an album's name, an
/// item's file name, its folders below the library folder, its camera or the names of its albums, a file's name. The
/// filters narrow it further: what does not apply to albums leaves them out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SearchFilter {
    #[serde(default)]
    pub text: String,
    /// Taken (an item) or modified (a file) on these days, both included: `2026-11-01`, `2026-11-30`.
    #[serde(default)]
    pub from_day: Option<String>,
    #[serde(default)]
    pub to_day: Option<String>,
    /// Taken with this camera, as [`CameraCount::camera`] names it; only items have one.
    #[serde(default)]
    pub camera: Option<String>,
    /// Files with this extension, lowercase without its dot: `pdf`, `heic`.
    #[serde(default)]
    pub extension: Option<String>,
}

/// A search as the search window asks it: what it looks for, which items it lists (it counts them all), and how many.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub filter: SearchFilter,
    pub show: ShowFilter,
    /// At most this many items, the latest taken first.
    pub limit: u32,
    /// At most this many files that are no photo or video, the last modified first.
    #[serde(default)]
    pub file_limit: u32,
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub albums: Vec<AlbumSummary>,
    /// How many photos and videos it found, whatever it lists.
    pub photos: u32,
    pub videos: u32,
    /// The latest items found, at most the limit, grouped into days as the timeline does.
    pub items: Vec<TimelineGroup>,
    /// How many files that are no photo or video it found, whatever it lists.
    pub file_count: u32,
    /// The latest files found, the last modified first, at most the limit.
    pub files: Vec<FileEntry>,
}

/// How many items were taken in a month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthCount {
    /// `2026-11`.
    pub month: String,
    pub count: u32,
}

/// A camera the items were taken with: its model as the metadata names it, else its make.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraCount {
    pub camera: String,
    pub make: Option<String>,
    pub count: u32,
}

/// An extension among the items and the files, and how many of each have it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionCount {
    /// Lowercase without its dot: `heic`.
    pub extension: String,
    pub items: u32,
    pub files: u32,
}

/// What there is to search, for the search window's suggestions: the counts, the months, the cameras, the extensions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOverview {
    pub photos: u32,
    pub videos: u32,
    pub albums: u32,
    pub files: u32,
    /// The newest first.
    pub months: Vec<MonthCount>,
    /// The most used first.
    pub cameras: Vec<CameraCount>,
    /// The most used first.
    pub extensions: Vec<ExtensionCount>,
}

/// How alike two photos or two videos must look to be shown as duplicates: their distance to the image embedder
/// (`duplicates::Similarity`), as Immich's *Maximum detection distance*.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SimilarDuplicates {
    /// Only files the same byte for byte.
    Off,
    /// Copies made smaller or saved again, as a messenger sends them.
    Strict,
    /// Copies, and those slightly cropped, turned lighter or darker, or edited.
    #[default]
    Normal,
    /// Also photos taken one after the other of the same thing.
    Loose,
}

/// The duplicates found, for the page *Duplicates*.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateList {
    /// The newest first.
    pub groups: Vec<DuplicateGroup>,
    /// What is still to compare: files to read, photos and videos to look at.
    pub pending: u32,
}

/// Files that are duplicates of each other: the same byte for byte, or photos or videos that look alike.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    /// Its members' smallest key, which names it while it stays.
    pub key: i64,
    /// Whether all its members are the same byte for byte.
    pub identical: bool,
    /// The one to keep, as suggested: the most pixels, then the largest file, then the most details, then the one
    /// found first.
    pub keep: i64,
    pub members: Vec<DuplicateMember>,
}

/// An item or a file of a group of duplicates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateMember {
    /// An item by its id, a file by its id made negative, as the UI's selection holds them.
    pub key: i64,
    /// A photo or a video; `None` for another file.
    pub item_kind: Option<ItemKind>,
    /// Another file's kind; `None` for an item.
    pub file_kind: Option<FileKind>,
    pub name: String,
    /// The folder it is in, and its whole path.
    pub folder_id: i64,
    pub folder: String,
    pub size_bytes: u64,
    /// RFC 3339 in UTC.
    pub modified_at: String,
    /// When Shoebox first found it, RFC 3339 in UTC.
    pub added_at: String,
    /// Changes when the file changes, for its thumbnail.
    pub stamp: i64,
    /// An item's, as displayed.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<u32>,
    /// An item's format: `JPEG`, `HEIC`, `MP4`.
    pub format: Option<String>,
    /// An item's date taken, the wall clock where it was taken.
    pub taken_local: Option<String>,
    /// An item's camera, its make and model.
    pub camera: Option<String>,
    /// How many facts its own metadata tells: the camera, the exposure, the place, a date taken of its own.
    pub details: u32,
    /// How many albums of one's own it is in.
    pub albums: u32,
}

/// What to do with a group of duplicates: the members to keep, and those to move to the Recycle Bin. With one kept,
/// it joins the albums of one's own the others were in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateResolution {
    pub keep: Vec<i64>,
    pub recycle: Vec<i64>,
}

/// What resolving duplicates did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateOutcome {
    /// The groups resolved.
    pub groups: u32,
    /// The items and files moved to the Recycle Bin.
    pub recycled: u32,
    /// Those that could not be moved there.
    pub failed: u32,
}
