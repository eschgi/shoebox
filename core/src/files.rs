//! The files Shoebox shows: the names it takes, what their content is, and listing a folder as the scan sees it.

use std::fs::{self, Metadata};
use std::io;
use std::path::Path;

use crate::model::{FileKind, ItemKind};
use crate::time;

const PHOTO_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "gif", "webp", "avif", "bmp", "heic", "heif", "hif", "tif", "tiff",
];

/// Raw files, shown through the system's codecs.
pub(crate) const RAW_EXTENSIONS: &[&str] = &[
    "dng", "cr2", "cr3", "crw", "nef", "nrw", "arw", "srf", "sr2", "orf", "rw2", "raf", "pef", "srw", "x3f", "3fr",
    "iiq", "erf", "kdc", "dcr", "mrw", "rwl", "raw",
];

const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "m4v", "mov", "qt", "3gp", "3g2", "webm", "mkv", "avi", "wmv", "asf", "mts", "m2ts", "mpg", "mpeg",
];

/// Whether a file is a photo or a video, by its extension; `None` for any other file.
pub(crate) fn kind_of(name: &str) -> Option<ItemKind> {
    let extension = extension(name);
    if PHOTO_EXTENSIONS.contains(&extension.as_str()) || RAW_EXTENSIONS.contains(&extension.as_str()) {
        Some(ItemKind::Photo)
    } else if VIDEO_EXTENSIONS.contains(&extension.as_str()) {
        Some(ItemKind::Video)
    } else {
        None
    }
}

/// Files that run, or make Windows run something, when opened: programs and installers, scripts, shortcuts, and the
/// files that change the system's settings ([`FileKind::Program`]). A phone sends them as any other file: into the
/// files folder, marked as from elsewhere, so that Windows asks before it runs one.
pub(crate) const PROGRAM_EXTENSIONS: &[&str] = &[
    "exe",
    "com",
    "scr",
    "pif",
    "cpl",
    "msi",
    "msp",
    "msix",
    "msixbundle",
    "appx",
    "appxbundle",
    "appinstaller",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "psd1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "hta",
    "jar",
    "py",
    "pyw",
    "lnk",
    "url",
    "scf",
    "reg",
    "inf",
    "msc",
    "chm",
    "application",
    "appref-ms",
    "gadget",
    "diagcab",
    "settingcontent-ms",
    "library-ms",
    "search-ms",
    "searchconnector-ms",
];

/// Whether a file of this name runs, or makes Windows run something, when opened.
pub(crate) fn is_program(name: &str) -> bool {
    PROGRAM_EXTENSIONS.contains(&extension(name).as_str())
}

/// What any file is, by its extension.
pub(crate) fn file_kind(name: &str) -> FileKind {
    match kind_of(name) {
        Some(ItemKind::Photo) => return FileKind::Photo,
        Some(ItemKind::Video) => return FileKind::Video,
        None => {}
    }
    if is_program(name) {
        return FileKind::Program;
    }
    match extension(name).as_str() {
        "pdf" => FileKind::Pdf,
        "doc" | "docx" | "docm" | "dot" | "dotx" | "odt" | "ott" | "rtf" | "txt" | "md" | "pages" | "wpd" | "wps"
        | "epub" | "tex" | "log" => FileKind::Document,
        "xls" | "xlsx" | "xlsm" | "xlsb" | "xlt" | "xltx" | "ods" | "ots" | "csv" | "tsv" | "numbers" => {
            FileKind::Spreadsheet
        }
        "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "pot" | "potx" | "odp" | "otp" | "key" => FileKind::Presentation,
        "mp3" | "m4a" | "aac" | "wav" | "flac" | "ogg" | "oga" | "opus" | "wma" | "aif" | "aiff" | "amr" | "mid"
        | "midi" | "caf" => FileKind::Audio,
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "cab" | "iso" => FileKind::Archive,
        _ => FileKind::Other,
    }
}

/// The extension in lowercase, without its dot; empty when there is none.
pub(crate) fn extension(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => extension.to_ascii_lowercase(),
        _ => String::new(),
    }
}

/// A file's format as the details show it, by its extension alone (before the file is read).
pub(crate) fn format_by_extension(name: &str) -> String {
    let extension = extension(name);
    let format = match extension.as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" => "JPEG",
        "png" => "PNG",
        "gif" => "GIF",
        "webp" => "WebP",
        "avif" => "AVIF",
        "bmp" => "BMP",
        "heic" => "HEIC",
        "heif" | "hif" => "HEIF",
        "tif" | "tiff" => "TIFF",
        "mp4" => "MP4",
        "m4v" => "M4V",
        "mov" | "qt" => "MOV",
        "3gp" | "3g2" => "3GP",
        "webm" => "WebM",
        "mkv" => "MKV",
        "avi" => "AVI",
        "wmv" | "asf" => "WMV",
        "mts" | "m2ts" => "MTS",
        "mpg" | "mpeg" => "MPEG",
        _ => return extension.to_ascii_uppercase(),
    };
    format.to_string()
}

/// A file's format by its first bytes, where they tell; else by its extension.
pub(crate) fn format_by_content(head: &[u8], name: &str) -> String {
    let extension = extension(name);
    let starts = |prefix: &[u8]| head.starts_with(prefix);
    let at = |offset: usize, bytes: &[u8]| head.get(offset..offset + bytes.len()) == Some(bytes);
    let format = if starts(&[0xFF, 0xD8, 0xFF]) {
        "JPEG"
    } else if starts(b"\x89PNG\r\n\x1a\n") {
        "PNG"
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        "GIF"
    } else if starts(b"RIFF") && at(8, b"WEBP") {
        "WebP"
    } else if starts(b"RIFF") && at(8, b"AVI ") {
        "AVI"
    } else if starts(b"BM") && extension == "bmp" {
        "BMP"
    } else if starts(b"II*\0") || starts(b"MM\0*") || starts(b"IIRO") || starts(b"IIRS") || starts(b"IIU\0") {
        if RAW_EXTENSIONS.contains(&extension.as_str()) {
            return extension.to_ascii_uppercase();
        }
        "TIFF"
    } else if starts(b"FUJIFILMCCD-RAW") {
        "RAF"
    } else if at(4, b"ftyp") {
        return iso_format(head);
    } else if [b"moov", b"mdat", b"wide", b"free", b"skip", b"pnot"]
        .iter()
        .any(|kind| at(4, *kind))
    {
        "MOV"
    } else if starts(&[0x1A, 0x45, 0xDF, 0xA3]) {
        if head.windows(4).any(|window| window == b"webm") {
            "WebM"
        } else {
            "MKV"
        }
    } else if starts(&[0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11]) {
        "WMV"
    } else if starts(&[0x00, 0x00, 0x01, 0xBA]) || starts(&[0x00, 0x00, 0x01, 0xB3]) {
        "MPEG"
    } else {
        return format_by_extension(name);
    };
    format.to_string()
}

/// The format of an ISO base media file by its `ftyp` box: its major brand, and its compatible brands for HEIF.
fn iso_format(head: &[u8]) -> String {
    let size = head
        .get(0..4)
        .map_or(0, |bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
    let end = usize::try_from(size).unwrap_or(usize::MAX).min(head.len());
    let major = head.get(8..12).unwrap_or_default();
    let (compatible, _) = head.get(16..end).unwrap_or_default().as_chunks::<4>();
    let has = |brand: &[u8; 4]| major == brand || compatible.contains(brand);
    let format = match major {
        b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" => "HEIC",
        b"avif" | b"avis" => "AVIF",
        b"mif1" | b"msf1" | b"MiHE" | b"miaf" => {
            if has(b"avif") {
                "AVIF"
            } else if has(b"heic") || has(b"heix") {
                "HEIC"
            } else {
                "HEIF"
            }
        }
        b"crx " => "CR3",
        b"qt  " => "MOV",
        b"M4V " | b"M4VH" | b"M4VP" => "M4V",
        brand if brand.starts_with(b"3g") => "3GP",
        _ => "MP4",
    };
    format.to_string()
}

pub(crate) fn mime_type(format: &str) -> &'static str {
    match format {
        "JPEG" => "image/jpeg",
        "PNG" => "image/png",
        "GIF" => "image/gif",
        "WebP" => "image/webp",
        "AVIF" => "image/avif",
        "BMP" => "image/bmp",
        "HEIC" => "image/heic",
        "HEIF" => "image/heif",
        "TIFF" => "image/tiff",
        "DNG" => "image/x-adobe-dng",
        "CR2" | "CR3" | "CRW" => "image/x-canon-raw",
        "NEF" | "NRW" => "image/x-nikon-nef",
        "ARW" | "SRF" | "SR2" => "image/x-sony-arw",
        "MP4" => "video/mp4",
        "M4V" => "video/x-m4v",
        "MOV" => "video/quicktime",
        "3GP" => "video/3gpp",
        "WebM" => "video/webm",
        "MKV" => "video/x-matroska",
        "AVI" => "video/x-msvideo",
        "WMV" => "video/x-ms-wmv",
        "MTS" => "video/mp2t",
        "MPEG" => "video/mpeg",
        _ if RAW_EXTENSIONS.contains(&format.to_ascii_lowercase().as_str()) => "image/x-raw",
        _ => "application/octet-stream",
    }
}

/// Whether the WebView shows the original itself.
pub(crate) fn is_viewable(format: &str) -> bool {
    matches!(
        format,
        "JPEG" | "PNG" | "GIF" | "WebP" | "AVIF" | "BMP" | "MP4" | "MOV" | "M4V" | "WebM"
    )
}

/// Whether the WebView shows an original turned as its EXIF orientation says: Chromium, WebView2's on Windows, passes
/// over a WebP's, and WebKit over a PNG's.
pub(crate) fn is_turned_by_webview(format: &str) -> bool {
    format != "WebP" && (format != "PNG" || cfg!(windows))
}

/// Whether the format is an ISO base media video, whose metadata `bmff` reads.
pub(crate) fn is_iso_video(format: &str) -> bool {
    matches!(format, "MP4" | "MOV" | "M4V" | "3GP")
}

pub(crate) fn is_heif(format: &str) -> bool {
    matches!(format, "HEIC" | "HEIF" | "AVIF")
}

/// Whether the scan goes into a folder: not Windows' own (`$RECYCLE.BIN`, `System Volume Information`), not one whose
/// name starts with a dot, and not a NAS's thumbnails or recycle bin (`@eaDir`, `#recycle`, `#snapshot`).
pub(crate) fn folder_is_scanned(name: &str) -> bool {
    !(name.starts_with('.')
        || name.eq_ignore_ascii_case("$RECYCLE.BIN")
        || name.eq_ignore_ascii_case("System Volume Information")
        || name.eq_ignore_ascii_case("@eaDir")
        || name.eq_ignore_ascii_case("#recycle")
        || name.eq_ignore_ascii_case("#snapshot"))
}

/// A file found in a folder: a photo or a video, which is an item, or any other file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListedFile {
    pub name: String,
    pub kind: FileKind,
    pub size: u64,
    pub modified_ms: i64,
    /// Kept online only (OneDrive): reading it would download it.
    pub offline: bool,
}

impl ListedFile {
    /// The item it is, a photo or a video; `None` for any other file.
    pub(crate) fn item_kind(&self) -> Option<ItemKind> {
        item_kind(self.kind)
    }
}

/// The item a file of this kind is; `None` for every kind but a photo and a video.
pub(crate) fn item_kind(kind: FileKind) -> Option<ItemKind> {
    match kind {
        FileKind::Photo => Some(ItemKind::Photo),
        FileKind::Video => Some(ItemKind::Video),
        _ => None,
    }
}

/// A file's kind as the database keeps it: its name in JSON.
pub(crate) fn kind_code(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Photo => "photo",
        FileKind::Video => "video",
        FileKind::Pdf => "pdf",
        FileKind::Document => "document",
        FileKind::Spreadsheet => "spreadsheet",
        FileKind::Presentation => "presentation",
        FileKind::Audio => "audio",
        FileKind::Archive => "archive",
        FileKind::Program => "program",
        FileKind::Other => "other",
    }
}

/// A file's kind from the database's code.
pub(crate) fn kind_from_code(code: &str) -> FileKind {
    match code {
        "photo" => FileKind::Photo,
        "video" => FileKind::Video,
        "pdf" => FileKind::Pdf,
        "document" => FileKind::Document,
        "spreadsheet" => FileKind::Spreadsheet,
        "presentation" => FileKind::Presentation,
        "audio" => FileKind::Audio,
        "archive" => FileKind::Archive,
        "program" => FileKind::Program,
        _ => FileKind::Other,
    }
}

/// What a folder holds, as far as Shoebox cares: its files and the folders the scan goes into.
#[derive(Debug, Default)]
pub(crate) struct Listing {
    pub files: Vec<ListedFile>,
    pub folders: Vec<String>,
}

/// Files a folder holds for the system's sake: Explorer's thumbnails and a folder's look.
fn is_system_file(name: &str) -> bool {
    name.eq_ignore_ascii_case("Thumbs.db") || name.eq_ignore_ascii_case("desktop.ini")
}

/// Lists a folder. Links and junctions are not followed; names starting with a dot (`._IMG_1234.JPG` from a Mac),
/// empty files, files the system hides (`desktop.ini`, `Thumbs.db`) and names that are not valid Unicode are left out.
pub(crate) fn list(dir: &Path) -> io::Result<Listing> {
    let mut listing = Listing::default();
    for entry in fs::read_dir(dir)? {
        let Ok(entry) = entry else {
            continue;
        };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if folder_is_scanned(&name) {
                listing.folders.push(name);
            }
            continue;
        }
        if !file_type.is_file() || name.starts_with('.') || is_system_file(&name) {
            continue;
        }
        let kind = file_kind(&name);
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.len() == 0 || (item_kind(kind).is_none() && is_hidden(&metadata)) {
            continue;
        }
        listing.files.push(ListedFile {
            name,
            kind,
            size: metadata.len(),
            modified_ms: metadata.modified().map(time::system_time_ms).unwrap_or(0),
            offline: is_offline(&metadata),
        });
    }
    Ok(listing)
}

#[cfg(windows)]
fn is_offline(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_OFFLINE: u32 = 0x1000;
    const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x4_0000;
    const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    metadata.file_attributes()
        & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        != 0
}

#[cfg(not(windows))]
fn is_offline(_metadata: &Metadata) -> bool {
    false
}

/// Whether Windows hides the file: one the system keeps for itself, or one a program hid.
#[cfg(windows)]
fn is_hidden(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
    metadata.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
}

#[cfg(not(windows))]
fn is_hidden(_metadata: &Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_photos_and_videos_by_their_extension() {
        assert_eq!(kind_of("IMG_0001.JPG"), Some(ItemKind::Photo));
        assert_eq!(kind_of("DSC_1.nef"), Some(ItemKind::Photo));
        assert_eq!(kind_of("clip.MOV"), Some(ItemKind::Video));
        assert_eq!(kind_of("notes.txt"), None);
        assert_eq!(kind_of("jpg"), None);
        assert_eq!(kind_of(".jpg"), None);
    }

    #[test]
    fn tells_any_file_by_its_extension() {
        assert_eq!(file_kind("IMG_0001.HEIC"), FileKind::Photo);
        assert_eq!(file_kind("clip.mp4"), FileKind::Video);
        assert_eq!(file_kind("Boarding pass.PDF"), FileKind::Pdf);
        assert_eq!(file_kind("Recipes.docx"), FileKind::Document);
        assert_eq!(file_kind("Budget 2026.xlsx"), FileKind::Spreadsheet);
        assert_eq!(file_kind("Talk.pptx"), FileKind::Presentation);
        assert_eq!(file_kind("Voice memo 14.m4a"), FileKind::Audio);
        assert_eq!(file_kind("Holiday plans.zip"), FileKind::Archive);
        assert_eq!(file_kind("setup.exe"), FileKind::Program);
        assert_eq!(file_kind("Contacts.vcf"), FileKind::Other);
        assert_eq!(file_kind("README"), FileKind::Other);
    }

    #[test]
    fn holds_what_runs_when_opened() {
        for name in [
            "setup.exe",
            "SETUP.EXE",
            "install.msi",
            "run.bat",
            "script.ps1",
            "link.lnk",
            "page.url",
            "a.js",
        ] {
            assert!(is_program(name), "{name}");
        }
        for name in [
            "photo.jpg",
            "notes.txt",
            "invoice.pdf",
            "archive.zip",
            "exe",
            ".exe",
            "contacts.vcf",
        ] {
            assert!(!is_program(name), "{name}");
        }
    }

    #[test]
    fn tells_the_format_by_the_content() {
        assert_eq!(format_by_content(&[0xFF, 0xD8, 0xFF, 0xE1], "a.png"), "JPEG");
        assert_eq!(format_by_content(b"\x89PNG\r\n\x1a\n....", "a.png"), "PNG");
        assert_eq!(format_by_content(b"RIFF\0\0\0\0WEBPVP8 ", "a.webp"), "WebP");
        assert_eq!(format_by_content(b"II*\0\x08\0\0\0", "a.nef"), "NEF");
        assert_eq!(format_by_content(b"II*\0\x08\0\0\0", "a.tif"), "TIFF");
        assert_eq!(
            format_by_content(b"\0\0\0\x18ftypheic\0\0\0\0mif1heic", "a.heic"),
            "HEIC"
        );
        assert_eq!(
            format_by_content(b"\0\0\0\x18ftypmif1\0\0\0\0mif1heic", "a.jpg"),
            "HEIC"
        );
        assert_eq!(
            format_by_content(b"\0\0\0\x18ftypmif1\0\0\0\0mif1avif", "a.avif"),
            "AVIF"
        );
        assert_eq!(format_by_content(b"\0\0\0\x14ftypqt  \0\0\0\0qt  ", "a.mov"), "MOV");
        assert_eq!(format_by_content(b"\0\0\0\x18ftypisom\0\0\0\0isomiso2", "a.mov"), "MP4");
        assert_eq!(format_by_content(b"\0\0\0\x08wide\0\0\0\0mdat", "a.mov"), "MOV");
        assert_eq!(format_by_content(b"nothing known", "a.heic"), "HEIC");
        assert_eq!(format_by_content(b"", "a.Cr2"), "CR2");
    }

    #[test]
    fn viewable_formats() {
        assert!(is_viewable("JPEG"));
        assert!(is_viewable("MOV"));
        assert!(!is_viewable("HEIC"));
        assert!(!is_viewable("NEF"));
    }

    #[test]
    fn leaves_out_system_and_hidden_folders() {
        assert!(folder_is_scanned("2026-11 Alps weekend"));
        assert!(!folder_is_scanned("$RECYCLE.BIN"));
        assert!(!folder_is_scanned("System Volume Information"));
        assert!(!folder_is_scanned(".thumbnails"));
        assert!(!folder_is_scanned("@eaDir"));
    }

    #[test]
    fn lists_every_file_and_the_folders() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.jpg"), b"x").unwrap();
        fs::write(dir.path().join("b.mp4"), b"x").unwrap();
        fs::write(dir.path().join("c.txt"), b"x").unwrap();
        fs::write(dir.path().join("._a.jpg"), b"x").unwrap();
        fs::write(dir.path().join("empty.jpg"), b"").unwrap();
        fs::write(dir.path().join("Thumbs.db"), b"x").unwrap();
        fs::write(dir.path().join("desktop.ini"), b"x").unwrap();
        fs::create_dir(dir.path().join("sub")).unwrap();
        fs::create_dir(dir.path().join(".hidden")).unwrap();
        let mut listing = list(dir.path()).unwrap();
        listing.files.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<&str> = listing.files.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(names, ["a.jpg", "b.mp4", "c.txt"]);
        assert_eq!(listing.files[1].item_kind(), Some(ItemKind::Video));
        assert_eq!(listing.files[2].kind, FileKind::Document);
        assert_eq!(listing.files[2].item_kind(), None);
        assert_eq!(listing.folders, ["sub"]);
    }

    #[test]
    fn keeps_every_kind_by_its_code() {
        for kind in [
            FileKind::Photo,
            FileKind::Video,
            FileKind::Pdf,
            FileKind::Document,
            FileKind::Spreadsheet,
            FileKind::Presentation,
            FileKind::Audio,
            FileKind::Archive,
            FileKind::Program,
            FileKind::Other,
        ] {
            assert_eq!(kind_from_code(kind_code(kind)), kind);
            assert_eq!(serde_json::to_value(kind).unwrap(), kind_code(kind));
        }
    }
}
