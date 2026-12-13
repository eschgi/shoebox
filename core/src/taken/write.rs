//! The date taken written into a file, when the user changes it (`Library::change_taken`, `docs/architecture.md`,
//! *Changing the date taken*): every date the rules read from the file moves by the same span, so that it reads the
//! new date back by the same rules and its other dates keep their distance; a photo with no EXIF at all, JPEG or PNG,
//! gets one that holds the date alone, and a video whose `mvhd` has no creation time gets one.
//!
//! - JPEG: the EXIF of its APP1 segment; PNG: its `eXIf` chunk, summed again; WebP: its `EXIF` chunk; TIFF: the file;
//!   HEIC, HEIF and AVIF: their `Exif` item. In each, `DateTimeOriginal` and `DateTimeDigitized` of the EXIF IFD,
//!   written over in place, as long as they were.
//! - MP4, MOV, M4V and 3GP: `com.apple.quicktime.creationdate`, its zone kept, and the `mvhd` creation time.
//!
//! A file is never written over where it lies: it is copied beside itself under a hidden name, the copy changed and
//! flushed, and then put in its place at once (`platform::replace_file`). What it was before is known by what was
//! done (`Written`), which undoes it. Every other format keeps its date in Shoebox alone.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};

use chrono::{NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};

use crate::{bmff, files, platform};

/// Whether Shoebox writes the date taken into a format's files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Writes {
    Yes,
    /// A RAW file: its maker's own format, which Shoebox leaves as the camera wrote it.
    Raw,
    /// A format without a date Shoebox can write: GIF, BMP, WebM, MKV, AVI, WMV, MPEG, MTS.
    No,
}

pub(crate) fn writes(format: &str) -> Writes {
    match format {
        "JPEG" | "PNG" | "WebP" | "TIFF" | "HEIC" | "HEIF" | "AVIF" => Writes::Yes,
        format if files::is_iso_video(format) => Writes::Yes,
        "CR3" | "RAF" => Writes::Raw,
        format if files::RAW_EXTENSIONS.iter().any(|raw| raw.eq_ignore_ascii_case(format)) => Writes::Raw,
        _ => Writes::No,
    }
}

/// A change of the date taken, as a file takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    /// How far a wall clock in the file moves (EXIF, QuickTime's creation date), in seconds.
    pub wall_seconds: i64,
    /// How far an instant in it moves (the `mvhd` creation time), in seconds.
    pub instant_seconds: i64,
    /// The new date, for a file that holds none yet.
    pub wall_clock: NaiveDateTime,
    pub offset_minutes: Option<i32>,
    pub utc_ms: i64,
}

/// What was written into a file, which undoes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(crate) enum Written {
    /// Every date the file holds moved: its wall clocks by `wall_seconds`, its instants by `instant_seconds`.
    Shifted { wall_seconds: i64, instant_seconds: i64 },
    /// A video's `mvhd` that had no creation time got one; `raw` is what it held.
    MovieHeader { raw: u64 },
    /// A photo without EXIF got an EXIF block of the date alone.
    Added,
}

/// What to do to a file's dates.
#[derive(Debug, Clone, Copy)]
enum Op<'a> {
    /// Move every date; where there is none, write `otherwise` as a new one.
    Shift {
        wall_seconds: i64,
        instant_seconds: i64,
        otherwise: Option<&'a Target>,
    },
    SetMovieHeader(u64),
    RemoveAdded,
}

/// Writes a change of the date taken into the file: `None` when the file holds no date to move and takes none (an
/// EXIF without date fields, a WebP without EXIF), so that Shoebox keeps it.
pub(crate) fn change(path: &Path, format: &str, target: &Target) -> io::Result<Option<Written>> {
    rewrite(
        path,
        format,
        Op::Shift {
            wall_seconds: target.wall_seconds,
            instant_seconds: target.instant_seconds,
            otherwise: Some(target),
        },
    )
}

/// Undoes what was written: false when the file no longer holds it.
pub(crate) fn undo(path: &Path, format: &str, written: Written) -> io::Result<bool> {
    let op = match written {
        Written::Shifted {
            wall_seconds,
            instant_seconds,
        } => Op::Shift {
            wall_seconds: -wall_seconds,
            instant_seconds: -instant_seconds,
            otherwise: None,
        },
        Written::MovieHeader { raw } => Op::SetMovieHeader(raw),
        Written::Added => Op::RemoveAdded,
    };
    Ok(rewrite(path, format, op)?.is_some())
}

fn rewrite(path: &Path, format: &str, op: Op<'_>) -> io::Result<Option<Written>> {
    if writes(format) != Writes::Yes {
        return Ok(None);
    }
    if files::is_iso_video(format) {
        let found = edit_video(&mut File::open(path)?, op)?;
        let Some((written, patches)) = found else {
            return Ok(None);
        };
        replace(path, |copy| {
            for (at, bytes) in &patches {
                copy.seek(SeekFrom::Start(*at))?;
                copy.write_all(bytes)?;
            }
            Ok(())
        })?;
        Ok(Some(written))
    } else {
        let mut bytes = fs::read(path)?;
        let Some(written) = edit_image(&mut bytes, format, op) else {
            return Ok(None);
        };
        replace(path, |copy| {
            copy.set_len(0)?;
            copy.seek(SeekFrom::Start(0))?;
            copy.write_all(&bytes)
        })?;
        Ok(Some(written))
    }
}

/// Copies the file beside itself under a hidden name (the scan leaves names with a dot out), the system's own copy
/// on Windows bringing its streams and attributes along; lets `write` change the copy; flushes it; and puts it in the
/// file's place. On failure the copy goes and the file stays as it was.
fn replace(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let temporary = beside(path)?;
    let result = platform::copy_file_watched(path, &temporary, &mut |_| true)
        .and_then(|()| {
            let mut copy = OpenOptions::new().write(true).open(&temporary)?;
            write(&mut copy)?;
            copy.sync_all()
        })
        .and_then(|()| platform::replace_file(path, &temporary));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// `.IMG_0931.jpg.shoebox-3f9a….tmp`, in the file's folder.
fn beside(path: &Path) -> io::Result<PathBuf> {
    let folder = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let random = getrandom::u64().map_err(io::Error::other)?;
    Ok(folder.join(format!(".{name}.shoebox-{random:016x}.tmp")))
}

// The dates as text.

/// EXIF's `2024:05:21 14:30:12`.
const EXIF_TEXT: &str = "%Y:%m:%d %H:%M:%S";
/// QuickTime's `2024-05-21T14:30:12+0200`, whose zone stays as it is.
const QUICKTIME_TEXT: &str = "%Y-%m-%dT%H:%M:%S";
const TEXT_LENGTH: usize = 19;

fn read_text(bytes: &[u8], pattern: &str) -> Option<NaiveDateTime> {
    let text = std::str::from_utf8(bytes.get(..TEXT_LENGTH)?).ok()?;
    NaiveDateTime::parse_from_str(text, pattern)
        .ok()
        .filter(|date| super::plausible(*date))
}

/// The text moved by `seconds`, as long as it was.
fn shifted_text(bytes: &[u8], pattern: &str, seconds: i64) -> Option<Vec<u8>> {
    let date = read_text(bytes, pattern)?.checked_add_signed(chrono::Duration::seconds(seconds))?;
    let text = date.format(pattern).to_string();
    (text.len() == TEXT_LENGTH).then(|| text.into_bytes())
}

// Photos.

/// Where a photo's EXIF is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Block {
    /// Its TIFF data.
    tiff: Range<usize>,
    /// The APP1 segment or the chunk that holds it, whole.
    holder: Range<usize>,
    /// A PNG chunk's start, whose sum follows its data.
    png_chunk: Option<usize>,
}

#[derive(Debug, Default)]
struct Photo {
    blocks: Vec<Block>,
    /// Where an EXIF block goes in a JPEG or PNG that has none.
    insert_at: Option<usize>,
}

fn edit_image(bytes: &mut Vec<u8>, format: &str, op: Op<'_>) -> Option<Written> {
    let photo = match format {
        "JPEG" => jpeg(bytes),
        "PNG" => png(bytes),
        "WebP" => webp(bytes),
        "TIFF" => Photo {
            blocks: vec![Block {
                tiff: 0..bytes.len(),
                holder: 0..bytes.len(),
                png_chunk: None,
            }],
            insert_at: None,
        },
        "HEIC" | "HEIF" | "AVIF" => Photo {
            blocks: heif(bytes).into_iter().collect(),
            insert_at: None,
        },
        _ => return None,
    };
    match op {
        Op::Shift {
            wall_seconds,
            instant_seconds,
            otherwise,
        } => {
            let fields: Vec<usize> = photo
                .blocks
                .iter()
                .flat_map(|block| exif_date_fields(bytes, &block.tiff))
                .collect();
            if !fields.is_empty() {
                let mut moved = false;
                for at in fields {
                    if let Some(text) = shifted_text(&bytes[at..], EXIF_TEXT, wall_seconds) {
                        bytes[at..at + TEXT_LENGTH].copy_from_slice(&text);
                        moved = true;
                    }
                }
                sum_png_chunks(bytes, &photo.blocks);
                return moved.then_some(Written::Shifted {
                    wall_seconds,
                    instant_seconds,
                });
            }
            let target = otherwise?;
            if !photo.blocks.is_empty() {
                return None;
            }
            let at = photo.insert_at?;
            let tiff = date_exif(target.wall_clock, target.offset_minutes);
            let holder = if format == "JPEG" {
                jpeg_segment(&tiff)?
            } else {
                png_chunk(b"eXIf", &tiff)
            };
            bytes.splice(at..at, holder);
            Some(Written::Added)
        }
        Op::SetMovieHeader(_) => None,
        Op::RemoveAdded => {
            let [block] = photo.blocks.as_slice() else {
                return None;
            };
            if !is_added(bytes, &block.tiff) {
                return None;
            }
            bytes.drain(block.holder.clone());
            Some(Written::Added)
        }
    }
}

fn be_u16(bytes: &[u8], at: usize) -> Option<usize> {
    let pair = bytes.get(at..at + 2)?;
    Some(usize::from(u16::from_be_bytes([pair[0], pair[1]])))
}

fn be_u32(bytes: &[u8], at: usize) -> Option<usize> {
    let four = bytes.get(at..at + 4)?;
    usize::try_from(u32::from_be_bytes([four[0], four[1], four[2], four[3]])).ok()
}

fn be_uint(bytes: &[u8], at: usize, size: usize) -> Option<u64> {
    let field = bytes.get(at..at + size)?;
    Some(field.iter().fold(0u64, |value, byte| (value << 8) | u64::from(*byte)))
}

/// A JPEG's segments up to its picture: the APP1 segments of EXIF, and the place for one after the start or after
/// the JFIF segment that comes first.
fn jpeg(bytes: &[u8]) -> Photo {
    let mut photo = Photo::default();
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return photo;
    }
    photo.insert_at = Some(2);
    let mut at = 2;
    let mut first = true;
    while bytes.get(at) == Some(&0xFF) {
        let mut marker_at = at + 1;
        while bytes.get(marker_at) == Some(&0xFF) {
            marker_at += 1;
        }
        let Some(&marker) = bytes.get(marker_at) else {
            break;
        };
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            at = marker_at + 1;
            continue;
        }
        let Some(length) = be_u16(bytes, marker_at + 1).filter(|length| *length >= 2) else {
            break;
        };
        let data = marker_at + 3..marker_at + 1 + length;
        if data.end > bytes.len() {
            break;
        }
        if marker == 0xE1 && bytes[data.clone()].starts_with(b"Exif\0\0") {
            photo.blocks.push(Block {
                tiff: data.start + 6..data.end,
                holder: at..data.end,
                png_chunk: None,
            });
        }
        if first && marker == 0xE0 {
            photo.insert_at = Some(data.end);
        }
        first = false;
        at = data.end;
    }
    photo
}

/// A PNG's `eXIf` chunk, and the place for one after `IHDR`.
fn png(bytes: &[u8]) -> Photo {
    let mut photo = Photo::default();
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return photo;
    }
    let mut at = 8;
    while let Some(length) = be_u32(bytes, at) {
        let kind = &bytes.get(at + 4..at + 8).unwrap_or_default();
        let data = at + 8..at + 8 + length;
        let end = data.end + 4;
        if end > bytes.len() {
            break;
        }
        match *kind {
            b"IHDR" => photo.insert_at = Some(end),
            b"eXIf" => {
                let prefix = if bytes[data.clone()].starts_with(b"Exif\0\0") {
                    6
                } else {
                    0
                };
                photo.blocks.push(Block {
                    tiff: data.start + prefix..data.end,
                    holder: at..end,
                    png_chunk: Some(at),
                });
            }
            b"IEND" => break,
            _ => {}
        }
        at = end;
    }
    photo
}

/// A WebP's `EXIF` chunk.
fn webp(bytes: &[u8]) -> Photo {
    let mut photo = Photo::default();
    let mut at = 12;
    while let Some(four) = bytes.get(at + 4..at + 8) {
        let length = u32::from_le_bytes([four[0], four[1], four[2], four[3]]) as usize;
        let data = at + 8..at + 8 + length;
        if data.end > bytes.len() {
            break;
        }
        if &bytes[at..at + 4] == b"EXIF" {
            let prefix = if bytes[data.clone()].starts_with(b"Exif\0\0") {
                6
            } else {
                0
            };
            photo.blocks.push(Block {
                tiff: data.start + prefix..data.end,
                holder: at..data.end + (length & 1),
                png_chunk: None,
            });
        }
        at = data.end + (length & 1);
    }
    photo
}

/// The boxes in a range of the bytes: their kinds and where their bodies are.
fn boxes_in(bytes: &[u8], range: Range<usize>) -> Vec<([u8; 4], Range<usize>)> {
    let mut found = Vec::new();
    let mut at = range.start;
    while at + 8 <= range.end && found.len() < 4096 {
        let Some(mut size) = be_u32(bytes, at) else {
            break;
        };
        let kind = [bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]];
        let mut header = 8;
        if size == 1 {
            let Some(large) = be_uint(bytes, at + 8, 8).and_then(|large| usize::try_from(large).ok()) else {
                break;
            };
            size = large;
            header = 16;
        } else if size == 0 {
            size = range.end - at;
        }
        if size < header || at + size > range.end {
            break;
        }
        found.push((kind, at + header..at + size));
        at += size;
    }
    found
}

fn child(boxes: &[([u8; 4], Range<usize>)], kind: &[u8; 4]) -> Option<Range<usize>> {
    boxes
        .iter()
        .find(|(found, _)| found == kind)
        .map(|(_, body)| body.clone())
}

/// A HEIF image's `Exif` item: its `infe` in `iinf`, its place in `iloc`, in the file or in `idat`. Its data starts
/// with the length of what comes before the TIFF data (`Exif\0\0`, as a rule).
fn heif(bytes: &[u8]) -> Option<Block> {
    let top = boxes_in(bytes, 0..bytes.len());
    let meta = child(&top, b"meta")?;
    let inner = boxes_in(bytes, meta.start + 4..meta.end);
    let iinf = child(&inner, b"iinf")?;
    let iloc = child(&inner, b"iloc")?;

    let entries_at = if bytes.get(iinf.start) == Some(&0) { 6 } else { 8 };
    let id = boxes_in(bytes, iinf.start + entries_at..iinf.end)
        .into_iter()
        .filter(|(kind, _)| kind == b"infe")
        .find_map(|(_, infe)| {
            let version = *bytes.get(infe.start)?;
            let (id, kind_at) = match version {
                2 => (be_u16(bytes, infe.start + 4)?, infe.start + 8),
                3 => (be_u32(bytes, infe.start + 4)?, infe.start + 10),
                _ => return None,
            };
            (bytes.get(kind_at..kind_at + 4)? == b"Exif").then_some(id)
        })?;

    let version = *bytes.get(iloc.start)?;
    let sizes = *bytes.get(iloc.start + 4)?;
    let (offset_size, length_size) = (usize::from(sizes >> 4), usize::from(sizes & 15));
    let sizes = *bytes.get(iloc.start + 5)?;
    let base_size = usize::from(sizes >> 4);
    let index_size = if version == 1 || version == 2 {
        usize::from(sizes & 15)
    } else {
        0
    };
    let (count, mut at) = if version < 2 {
        (be_u16(bytes, iloc.start + 6)?, iloc.start + 8)
    } else {
        (be_u32(bytes, iloc.start + 6)?, iloc.start + 10)
    };
    for _ in 0..count.min(4096) {
        let item = if version < 2 {
            at += 2;
            be_u16(bytes, at - 2)?
        } else {
            at += 4;
            be_u32(bytes, at - 4)?
        };
        let method = if version == 1 || version == 2 {
            at += 2;
            be_u16(bytes, at - 2)? & 15
        } else {
            0
        };
        let reference = be_u16(bytes, at)?;
        let base = be_uint(bytes, at + 2, base_size)?;
        let extents = be_u16(bytes, at + 2 + base_size)?;
        at += 4 + base_size;
        let extent_size = index_size + offset_size + length_size;
        if item == id {
            if extents != 1 || reference != 0 {
                return None;
            }
            let offset = be_uint(bytes, at + index_size, offset_size)?;
            let length = be_uint(bytes, at + index_size + offset_size, length_size)?;
            let start = match method {
                0 => 0,
                1 => child(&inner, b"idat")?.start as u64,
                _ => return None,
            } + base
                + offset;
            let start = usize::try_from(start).ok()?;
            let end = start.checked_add(usize::try_from(length).ok()?)?;
            let header = be_u32(bytes, start)?;
            let tiff = start.checked_add(4 + header)?..end;
            if tiff.end > bytes.len() || tiff.start >= tiff.end {
                return None;
            }
            return Some(Block {
                tiff,
                holder: start..end,
                png_chunk: None,
            });
        }
        at += extents * extent_size;
    }
    None
}

/// The TIFF data's byte order and an IFD's entries: tag, type, count and where the value field is.
struct Tiff<'a> {
    data: &'a [u8],
    little: bool,
}

impl<'a> Tiff<'a> {
    fn new(data: &'a [u8]) -> Option<Tiff<'a>> {
        let little = match data.get(..4)? {
            b"II*\0" => true,
            b"MM\0*" => false,
            _ => return None,
        };
        Some(Tiff { data, little })
    }

    fn u16(&self, at: usize) -> Option<u16> {
        let pair = [*self.data.get(at)?, *self.data.get(at + 1)?];
        Some(if self.little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        })
    }

    fn u32(&self, at: usize) -> Option<usize> {
        let four: [u8; 4] = self.data.get(at..at + 4)?.try_into().ok()?;
        usize::try_from(if self.little {
            u32::from_le_bytes(four)
        } else {
            u32::from_be_bytes(four)
        })
        .ok()
    }

    /// The entries of the IFD at `at`: tag, type, count, and where the value field is.
    fn entries(&self, at: usize) -> Vec<(u16, u16, usize, usize)> {
        let count = self.u16(at).map_or(0, usize::from).min(512);
        (0..count)
            .map_while(|index| {
                let entry = at + 2 + 12 * index;
                Some((self.u16(entry)?, self.u16(entry + 2)?, self.u32(entry + 4)?, entry + 8))
            })
            .collect()
    }

    fn exif_ifd(&self) -> Option<usize> {
        let first = self.u32(4)?;
        let (_, _, _, value) = self
            .entries(first)
            .into_iter()
            .find(|(tag, _, count, _)| *tag == EXIF_IFD && *count == 1)?;
        self.u32(value)
    }
}

const ASCII: u16 = 2;
const SHORT: u16 = 3;
const LONG: u16 = 4;
const ORIENTATION: u16 = 0x0112;
const EXIF_IFD: u16 = 0x8769;
const DATE_TIME_ORIGINAL: u16 = 0x9003;
const DATE_TIME_DIGITIZED: u16 = 0x9004;
const OFFSET_TIME_ORIGINAL: u16 = 0x9011;
const SUB_SEC_TIME_ORIGINAL: u16 = 0x9291;

/// Where `DateTimeOriginal` and `DateTimeDigitized` are, in the whole bytes, when they hold a date.
fn exif_date_fields(bytes: &[u8], tiff: &Range<usize>) -> Vec<usize> {
    let Some(data) = bytes.get(tiff.clone()) else {
        return Vec::new();
    };
    let Some(reader) = Tiff::new(data) else {
        return Vec::new();
    };
    let Some(exif_ifd) = reader.exif_ifd() else {
        return Vec::new();
    };
    reader
        .entries(exif_ifd)
        .into_iter()
        .filter(|(tag, kind, count, _)| {
            [DATE_TIME_ORIGINAL, DATE_TIME_DIGITIZED].contains(tag) && *kind == ASCII && *count >= TEXT_LENGTH
        })
        .filter_map(|(_, _, _, value)| reader.u32(value))
        .filter(|at| read_text(data.get(*at..).unwrap_or_default(), EXIF_TEXT).is_some())
        .map(|at| tiff.start + at)
        .collect()
}

/// Whether the EXIF is the one `date_exif` makes, unchanged in its shape: the orientation and the EXIF IFD, which
/// holds the date, its offset and its sub-seconds, and nothing else.
fn is_added(bytes: &[u8], tiff: &Range<usize>) -> bool {
    let Some(reader) = bytes.get(tiff.clone()).and_then(Tiff::new) else {
        return false;
    };
    let Some(first) = reader.u32(4) else {
        return false;
    };
    let tags: Vec<u16> = reader.entries(first).iter().map(|entry| entry.0).collect();
    let next = reader.u32(first + 2 + 12 * tags.len());
    let Some(exif_ifd) = reader.exif_ifd() else {
        return false;
    };
    let dates = reader.entries(exif_ifd);
    tags == [ORIENTATION, EXIF_IFD]
        && next == Some(0)
        && dates.first().map(|entry| entry.0) == Some(DATE_TIME_ORIGINAL)
        && dates
            .iter()
            .all(|entry| [DATE_TIME_ORIGINAL, OFFSET_TIME_ORIGINAL, SUB_SEC_TIME_ORIGINAL].contains(&entry.0))
}

/// The TIFF data of an EXIF block of the date taken alone, little-endian: the first IFD with the orientation (as
/// stored, upright) and the pointer to the EXIF IFD, which holds `DateTimeOriginal`, `OffsetTimeOriginal` where the
/// offset is known, and `SubSecTimeOriginal`.
pub(crate) fn date_exif(wall_clock: NaiveDateTime, offset_minutes: Option<i32>) -> Vec<u8> {
    let mut dates: Vec<(u16, Vec<u8>)> = vec![(
        DATE_TIME_ORIGINAL,
        format!("{}\0", wall_clock.format(EXIF_TEXT)).into_bytes(),
    )];
    if let Some(minutes) = offset_minutes {
        let sign = if minutes < 0 { '-' } else { '+' };
        let minutes = minutes.unsigned_abs();
        dates.push((
            OFFSET_TIME_ORIGINAL,
            format!("{sign}{:02}:{:02}\0", minutes / 60, minutes % 60).into_bytes(),
        ));
    }
    dates.push((
        SUB_SEC_TIME_ORIGINAL,
        format!("{:03}\0", wall_clock.nanosecond() / 1_000_000).into_bytes(),
    ));

    let first_ifd = 8u32;
    let exif_ifd = first_ifd + 2 + 2 * 12 + 4;
    let mut data_at = exif_ifd + 2 + u32::try_from(dates.len()).unwrap_or(0) * 12 + 4;

    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\0");
    tiff.extend_from_slice(&first_ifd.to_le_bytes());
    let entry = |tiff: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: [u8; 4]| {
        tiff.extend_from_slice(&tag.to_le_bytes());
        tiff.extend_from_slice(&kind.to_le_bytes());
        tiff.extend_from_slice(&count.to_le_bytes());
        tiff.extend_from_slice(&value);
    };
    tiff.extend_from_slice(&2u16.to_le_bytes());
    entry(&mut tiff, ORIENTATION, SHORT, 1, [1, 0, 0, 0]);
    entry(&mut tiff, EXIF_IFD, LONG, 1, exif_ifd.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());

    tiff.extend_from_slice(&u16::try_from(dates.len()).unwrap_or(0).to_le_bytes());
    let mut data = Vec::new();
    for (tag, text) in &dates {
        let count = u32::try_from(text.len()).unwrap_or(0);
        if text.len() <= 4 {
            let mut value = [0; 4];
            value[..text.len()].copy_from_slice(text);
            entry(&mut tiff, *tag, ASCII, count, value);
        } else {
            entry(&mut tiff, *tag, ASCII, count, data_at.to_le_bytes());
            data.extend_from_slice(text);
            data_at += count;
        }
    }
    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.extend_from_slice(&data);
    tiff
}

/// An APP1 segment of EXIF around TIFF data.
pub(crate) fn jpeg_segment(tiff: &[u8]) -> Option<Vec<u8>> {
    let length = u16::try_from(2 + 6 + tiff.len()).ok()?;
    let mut segment = vec![0xFF, 0xE1];
    segment.extend_from_slice(&length.to_be_bytes());
    segment.extend_from_slice(b"Exif\0\0");
    segment.extend_from_slice(tiff);
    Some(segment)
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut chunk = u32::try_from(data.len()).unwrap_or(0).to_be_bytes().to_vec();
    chunk.extend_from_slice(kind);
    chunk.extend_from_slice(data);
    let sum = crc32(&chunk[4..]);
    chunk.extend_from_slice(&sum.to_be_bytes());
    chunk
}

/// Sums each PNG chunk that holds EXIF again, after its dates moved.
fn sum_png_chunks(bytes: &mut [u8], blocks: &[Block]) {
    for block in blocks {
        if let Some(at) = block.png_chunk {
            let end = block.holder.end - 4;
            let sum = crc32(&bytes[at + 4..end]);
            bytes[end..end + 4].copy_from_slice(&sum.to_be_bytes());
        }
    }
}

/// PNG's CRC-32 (ISO 3309), a bit at a time: a chunk of EXIF is short.
fn crc32(data: &[u8]) -> u32 {
    let mut sum = 0xFFFF_FFFFu32;
    for byte in data {
        sum ^= u32::from(*byte);
        for _ in 0..8 {
            sum = if sum & 1 == 0 {
                sum >> 1
            } else {
                (sum >> 1) ^ 0xEDB8_8320
            };
        }
    }
    !sum
}

// Videos.

/// What changes in a video, as bytes to write at their places: its own boxes are read, never the media.
type Patches = Vec<(u64, Vec<u8>)>;

fn edit_video(file: &mut (impl Read + Seek), op: Op<'_>) -> io::Result<Option<(Written, Patches)>> {
    let end = file.seek(SeekFrom::End(0))?;
    let Some(moov) = bmff::places(file, 0, end)?
        .into_iter()
        .find(|place| &place.kind == b"moov")
    else {
        return Ok(None);
    };
    let children = bmff::places(file, moov.body_offset, moov.body_offset + moov.body_length)?;

    // The `mvhd` creation time: where it is, how wide, what it holds.
    let mut movie_header = None;
    if let Some(mvhd) = children.iter().find(|place| &place.kind == b"mvhd") {
        let mut head = [0; 12];
        file.seek(SeekFrom::Start(mvhd.body_offset))?;
        if mvhd.body_length >= 12 && file.read_exact(&mut head).is_ok() {
            let width = if head[0] == 1 { 8 } else { 4 };
            let raw = be_uint(&head, 4, width).unwrap_or(0);
            movie_header = Some((mvhd.body_offset + 4, width, raw));
        }
    }

    // QuickTime's creation dates, in `moov/meta` or `moov/udta/meta`.
    let mut metas: Vec<bmff::Place> = Vec::new();
    for place in children {
        match &place.kind {
            b"meta" => metas.push(place),
            b"udta" => metas.extend(
                bmff::places(file, place.body_offset, place.body_offset + place.body_length)?
                    .into_iter()
                    .filter(|inner| &inner.kind == b"meta"),
            ),
            _ => {}
        }
    }
    let mut creation_dates = Vec::new();
    for meta in metas {
        if meta.body_length > bmff::MAX_BOX_READ {
            continue;
        }
        let body = bmff::read_body(file, &meta)?;
        for at in creation_date_fields(&body) {
            creation_dates.push((meta.body_offset + at as u64, body[at..at + TEXT_LENGTH].to_vec()));
        }
    }

    let movie_header_patch = |raw: u64, width: usize| -> Option<Vec<u8>> {
        if width == 4 {
            Some(u32::try_from(raw).ok()?.to_be_bytes().to_vec())
        } else {
            Some(raw.to_be_bytes().to_vec())
        }
    };
    let mut patches = Vec::new();
    match op {
        Op::Shift {
            wall_seconds,
            instant_seconds,
            otherwise,
        } => {
            for (at, text) in &creation_dates {
                if let Some(shifted) = shifted_text(text, QUICKTIME_TEXT, wall_seconds) {
                    patches.push((*at, shifted));
                }
            }
            if let Some((at, width, raw)) = movie_header
                && bmff::mac_time(raw).is_some()
                && instant_seconds != 0
            {
                let moved = i64::try_from(raw).ok().and_then(|raw| raw.checked_add(instant_seconds));
                if let Some(patch) = moved
                    .and_then(|moved| u64::try_from(moved).ok())
                    .filter(|moved| bmff::mac_time(*moved).is_some())
                    .and_then(|moved| movie_header_patch(moved, width))
                {
                    patches.push((at, patch));
                }
            }
            if !patches.is_empty() {
                return Ok(Some((
                    Written::Shifted {
                        wall_seconds,
                        instant_seconds,
                    },
                    patches,
                )));
            }
            let (Some(target), Some((at, width, raw))) = (otherwise, movie_header) else {
                return Ok(None);
            };
            let seconds = target.utc_ms.div_euclid(1000) + bmff::MAC_EPOCH_OFFSET;
            let Some(patch) = u64::try_from(seconds)
                .ok()
                .and_then(|seconds| movie_header_patch(seconds, width))
            else {
                return Ok(None);
            };
            Ok(Some((Written::MovieHeader { raw }, vec![(at, patch)])))
        }
        Op::SetMovieHeader(raw) => {
            let Some((at, width, now)) = movie_header else {
                return Ok(None);
            };
            let Some(patch) = movie_header_patch(raw, width) else {
                return Ok(None);
            };
            Ok(Some((Written::MovieHeader { raw: now }, vec![(at, patch)])))
        }
        Op::RemoveAdded => Ok(None),
    }
}

/// Where the values of `com.apple.quicktime.creationdate` are in a `meta` box's body that holds a date.
fn creation_date_fields(meta: &[u8]) -> Vec<usize> {
    // QuickTime's `meta` is no full box; MP4's is, and has four bytes of version and flags first.
    let start = match meta.get(4..8) {
        Some(kind) if [b"hdlr", b"keys", b"ilst"].iter().any(|known| kind == *known) => 0,
        _ => 4,
    };
    let inner = boxes_in(meta, start..meta.len());
    let (Some(keys), Some(ilst)) = (child(&inner, b"keys"), child(&inner, b"ilst")) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut at = keys.start + 8;
    for _ in 0..be_u32(meta, keys.start + 4).unwrap_or(0).min(4096) {
        let Some(size) = be_u32(meta, at).filter(|size| *size >= 8 && at + size <= keys.end) else {
            break;
        };
        names.push(&meta[at + 8..at + size]);
        at += size;
    }
    boxes_in(meta, ilst)
        .into_iter()
        .filter(|(index, _)| {
            let index = u32::from_be_bytes(*index) as usize;
            index
                .checked_sub(1)
                .and_then(|position| names.get(position))
                .is_some_and(|name| *name == b"com.apple.quicktime.creationdate")
        })
        .filter_map(|(_, entry)| child(&boxes_in(meta, entry), b"data"))
        .filter(|data| be_u32(meta, data.start).is_some_and(|kind| kind & 0x00FF_FFFF == 1))
        .map(|data| data.start + 8)
        .filter(|at| read_text(meta.get(*at..).unwrap_or_default(), QUICKTIME_TEXT).is_some())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use chrono::NaiveDate;

    use super::*;
    use crate::model::{ItemKind, TakenSource};
    use crate::taken;

    fn at(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f").unwrap()
    }

    fn target(wall_seconds: i64, wall_clock: &str) -> Target {
        let wall_clock = at(wall_clock);
        Target {
            wall_seconds,
            instant_seconds: wall_seconds,
            wall_clock,
            offset_minutes: None,
            utc_ms: crate::time::instant_of_local(wall_clock),
        }
    }

    fn change_op(target: &Target) -> Op<'_> {
        Op::Shift {
            wall_seconds: target.wall_seconds,
            instant_seconds: target.instant_seconds,
            otherwise: Some(target),
        }
    }

    /// What Shoebox reads of a file: its date taken by the rules.
    fn read_back(dir: &Path, name: &str, bytes: &[u8], kind: ItemKind) -> taken::Taken {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        let metadata = crate::metadata::read(&path, kind).unwrap();
        taken::decide(&metadata.found, name, 0)
    }

    fn picture(format: image::ImageFormat) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::RgbImage::from_pixel(8, 6, image::Rgb([200, 30, 30]))
            .write_to(&mut out, format)
            .unwrap();
        out.into_inner()
    }

    /// A JPEG with an EXIF block of `DateTimeOriginal` and `DateTimeDigitized` and a camera, big-endian.
    fn jpeg_with_dates(original: &str, digitized: &str) -> Vec<u8> {
        let ascii = |text: &str| format!("{text}\0").into_bytes();
        let make = ascii("Canon");
        let (original, digitized) = (ascii(original), ascii(digitized));
        let mut tiff = b"MM\0*".to_vec();
        tiff.extend_from_slice(&8u32.to_be_bytes());
        let ifd0_size = 2 + 2 * 12 + 4;
        let exif_at = 8 + ifd0_size;
        let exif_size = 2 + 2 * 12 + 4;
        let data_at = exif_at + exif_size;
        let entry = |tiff: &mut Vec<u8>, tag: u16, kind: u16, count: usize, value: u32| {
            tiff.extend_from_slice(&tag.to_be_bytes());
            tiff.extend_from_slice(&kind.to_be_bytes());
            tiff.extend_from_slice(&(count as u32).to_be_bytes());
            tiff.extend_from_slice(&value.to_be_bytes());
        };
        tiff.extend_from_slice(&2u16.to_be_bytes());
        entry(&mut tiff, 0x010F, ASCII, make.len(), data_at as u32);
        entry(&mut tiff, EXIF_IFD, LONG, 1, exif_at as u32);
        tiff.extend_from_slice(&0u32.to_be_bytes());
        tiff.extend_from_slice(&2u16.to_be_bytes());
        let original_at = data_at + make.len();
        entry(&mut tiff, DATE_TIME_ORIGINAL, ASCII, original.len(), original_at as u32);
        entry(
            &mut tiff,
            DATE_TIME_DIGITIZED,
            ASCII,
            digitized.len(),
            (original_at + original.len()) as u32,
        );
        tiff.extend_from_slice(&0u32.to_be_bytes());
        tiff.extend_from_slice(&make);
        tiff.extend_from_slice(&original);
        tiff.extend_from_slice(&digitized);
        let encoded = picture(image::ImageFormat::Jpeg);
        [&encoded[..2], &jpeg_segment(&tiff).unwrap(), &encoded[2..]].concat()
    }

    #[test]
    fn moves_both_exif_dates_of_a_jpeg_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let before = jpeg_with_dates("2024:05:21 14:30:12", "2024:05:21 14:30:13");
        let mut bytes = before.clone();
        let change = target(86_400 * 3 + 60, "2024-05-24T14:31:12");
        let written = edit_image(&mut bytes, "JPEG", change_op(&change));
        assert_eq!(
            written,
            Some(Written::Shifted {
                wall_seconds: 259_260,
                instant_seconds: 259_260
            })
        );
        assert_eq!(bytes.len(), before.len());
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("2024:05:24 14:31:12\0"));
        assert!(text.contains("2024:05:24 14:31:13\0"));
        assert!(text.contains("Canon"));
        let taken = read_back(dir.path(), "IMG_1234.jpg", &bytes, ItemKind::Photo);
        assert_eq!(taken.source, TakenSource::ExifOriginal);
        assert_eq!(taken.local_text(), "2024-05-24T14:31:12");
        image::load_from_memory(&bytes).unwrap();

        let undo = Op::Shift {
            wall_seconds: -change.wall_seconds,
            instant_seconds: -change.instant_seconds,
            otherwise: None,
        };
        assert!(edit_image(&mut bytes, "JPEG", undo).is_some());
        assert_eq!(bytes, before);
    }

    #[test]
    fn gives_a_jpeg_without_exif_one_and_takes_it_away_again() {
        let dir = tempfile::tempdir().unwrap();
        let before = picture(image::ImageFormat::Jpeg);
        assert!(jpeg(&before).blocks.is_empty());
        let mut bytes = before.clone();
        let mut change = target(0, "2026-11-28T16:42:07");
        change.offset_minutes = Some(60);
        assert_eq!(edit_image(&mut bytes, "JPEG", change_op(&change)), Some(Written::Added));
        let taken = read_back(dir.path(), "photo.jpg", &bytes, ItemKind::Photo);
        assert_eq!(taken.source, TakenSource::ExifOriginal);
        assert_eq!(taken.local_text(), "2026-11-28T16:42:07");
        assert_eq!(taken.offset_minutes, Some(60));
        image::load_from_memory(&bytes).unwrap();

        assert_eq!(edit_image(&mut bytes, "JPEG", Op::RemoveAdded), Some(Written::Added));
        assert_eq!(bytes, before);
        // An EXIF block of a camera's is never taken away.
        let mut camera = jpeg_with_dates("2024:05:21 14:30:12", "2024:05:21 14:30:12");
        assert_eq!(edit_image(&mut camera, "JPEG", Op::RemoveAdded), None);
    }

    #[test]
    fn a_jpeg_whose_exif_has_no_date_keeps_its_date_in_shoebox() {
        let tiff = {
            let mut tiff = date_exif(at("2024-05-21T14:30:12"), None);
            // DateTimeOriginal becomes a tag Shoebox does not read.
            let entry = 8 + 2 + 2 * 12 + 4 + 2;
            tiff[entry..entry + 2].copy_from_slice(&0x9000u16.to_le_bytes());
            tiff
        };
        let encoded = picture(image::ImageFormat::Jpeg);
        let mut bytes = [&encoded[..2], &jpeg_segment(&tiff).unwrap(), &encoded[2..]].concat();
        let change = target(60, "2024-05-21T14:31:12");
        assert_eq!(edit_image(&mut bytes, "JPEG", change_op(&change)), None);
    }

    #[test]
    fn puts_an_exif_chunk_into_a_png_and_sums_it() {
        let dir = tempfile::tempdir().unwrap();
        let before = picture(image::ImageFormat::Png);
        let mut bytes = before.clone();
        let change = target(0, "2025-02-03T04:05:06");
        assert_eq!(edit_image(&mut bytes, "PNG", change_op(&change)), Some(Written::Added));
        let taken = read_back(dir.path(), "holiday.png", &bytes, ItemKind::Photo);
        assert_eq!(taken.source, TakenSource::ExifOriginal);
        assert_eq!(taken.local_text(), "2025-02-03T04:05:06");
        image::load_from_memory(&bytes).unwrap();

        // Moved again, in place, and summed again: a decoder that checks the sums still reads it.
        let mut again = bytes.clone();
        let shift = target(-3600, "2025-02-03T03:05:06");
        assert!(edit_image(&mut again, "PNG", change_op(&shift)).is_some());
        assert_eq!(again.len(), bytes.len());
        let chunk = png(&again).blocks[0].clone();
        let end = chunk.holder.end - 4;
        assert_eq!(
            crc32(&again[chunk.holder.start + 4..end]).to_be_bytes(),
            again[end..end + 4]
        );
        assert_eq!(
            read_back(dir.path(), "holiday.png", &again, ItemKind::Photo).local_text(),
            "2025-02-03T03:05:06"
        );
        assert_eq!(edit_image(&mut bytes, "PNG", Op::RemoveAdded), Some(Written::Added));
        assert_eq!(bytes, before);
    }

    #[test]
    fn moves_the_exif_of_a_webp_and_leaves_one_without_alone() {
        let dir = tempfile::tempdir().unwrap();
        let plain = picture(image::ImageFormat::WebP);
        let change = target(120, "2024-05-21T14:32:12");
        assert_eq!(edit_image(&mut plain.clone(), "WebP", change_op(&change)), None);

        // An EXIF chunk after the picture's, and the RIFF size counting it.
        let exif = [b"Exif\0\0".as_slice(), &date_exif(at("2024-05-21T14:30:12"), None)].concat();
        let mut bytes = plain.clone();
        bytes.extend_from_slice(b"EXIF");
        bytes.extend_from_slice(&(exif.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&exif);
        if exif.len() % 2 == 1 {
            bytes.push(0);
        }
        let riff = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&riff.to_le_bytes());
        assert!(edit_image(&mut bytes, "WebP", change_op(&change)).is_some());
        let taken = read_back(dir.path(), "a.webp", &bytes, ItemKind::Photo);
        assert_eq!(taken.source, TakenSource::ExifOriginal);
        assert_eq!(taken.local_text(), "2024-05-21T14:32:12");
    }

    #[test]
    fn moves_the_dates_of_a_tiff() {
        let mut bytes = date_exif(at("2024-05-21T14:30:12"), Some(120));
        let change = target(-86_400, "2024-05-20T14:30:12");
        assert!(edit_image(&mut bytes, "TIFF", change_op(&change)).is_some());
        assert!(String::from_utf8_lossy(&bytes).contains("2024:05:20 14:30:12\0"));
        assert!(String::from_utf8_lossy(&bytes).contains("+02:00\0"));
    }

    /// A HEIC of its boxes alone, with an `Exif` item in the file after `meta`.
    fn heic(tiff: &[u8], iloc_version: u8) -> Vec<u8> {
        let bx = crate::bmff::tests::bx;
        let mut infe = vec![2, 0, 0, 0];
        infe.extend_from_slice(&1u16.to_be_bytes());
        infe.extend_from_slice(&[0, 0]);
        infe.extend_from_slice(b"hvc1\0");
        let mut infe_exif = vec![2, 0, 0, 0];
        infe_exif.extend_from_slice(&2u16.to_be_bytes());
        infe_exif.extend_from_slice(&[0, 0]);
        infe_exif.extend_from_slice(b"Exif\0");
        let mut iinf = vec![0, 0, 0, 0];
        iinf.extend_from_slice(&2u16.to_be_bytes());
        iinf.extend_from_slice(&[bx(b"infe", &infe), bx(b"infe", &infe_exif)].concat());
        let mut pitm = vec![0; 4];
        pitm.extend_from_slice(&1u16.to_be_bytes());
        let ftyp = bx(b"ftyp", b"heic\0\0\0\0mif1heic");
        let data = [&6u32.to_be_bytes()[..], b"Exif\0\0", tiff].concat();
        let iloc = |offset: u32| {
            let mut iloc = vec![iloc_version, 0, 0, 0, 0x44, 0x00];
            iloc.extend_from_slice(&1u16.to_be_bytes());
            iloc.extend_from_slice(&2u16.to_be_bytes());
            if iloc_version == 1 {
                iloc.extend_from_slice(&0u16.to_be_bytes());
            }
            iloc.extend_from_slice(&0u16.to_be_bytes());
            iloc.extend_from_slice(&1u16.to_be_bytes());
            iloc.extend_from_slice(&offset.to_be_bytes());
            iloc.extend_from_slice(&(data.len() as u32).to_be_bytes());
            iloc
        };
        let meta = |offset: u32| {
            let mut meta = vec![0; 4];
            let mut hdlr = vec![0; 8];
            hdlr.extend_from_slice(b"pict");
            hdlr.extend_from_slice(&[0; 13]);
            meta.extend_from_slice(
                &[
                    bx(b"hdlr", &hdlr),
                    bx(b"pitm", &pitm),
                    bx(b"iinf", &iinf),
                    bx(b"iloc", &iloc(offset)),
                ]
                .concat(),
            );
            bx(b"meta", &meta)
        };
        let offset = (ftyp.len() + meta(0).len() + 8) as u32;
        [ftyp, meta(offset), bx(b"mdat", &data)].concat()
    }

    #[test]
    fn finds_the_exif_item_of_a_heic() {
        for version in [0, 1] {
            let tiff = date_exif(at("2024-05-21T14:30:12"), None);
            let mut bytes = heic(&tiff, version);
            let block = heif(&bytes).unwrap();
            assert_eq!(&bytes[block.tiff.clone()], tiff.as_slice());
            let change = target(3600, "2024-05-21T15:30:12");
            assert!(edit_image(&mut bytes, "HEIC", change_op(&change)).is_some());
            assert!(String::from_utf8_lossy(&bytes).contains("2024:05:21 15:30:12\0"));
        }
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = heic(&date_exif(at("2024-05-21T14:30:12"), None), 0);
        assert!(edit_image(&mut bytes, "HEIC", change_op(&target(60, "2024-05-21T14:31:12"))).is_some());
        let taken = read_back(dir.path(), "IMG_0001.HEIC", &bytes, ItemKind::Photo);
        assert_eq!(taken.local_text(), "2024-05-21T14:31:12");
    }

    fn video(creation: u32, creation_date: Option<&str>) -> Vec<u8> {
        let bx = crate::bmff::tests::bx;
        let mut mvhd = vec![0; 4];
        mvhd.extend_from_slice(&creation.to_be_bytes());
        mvhd.extend_from_slice(&creation.to_be_bytes());
        mvhd.extend_from_slice(&1000u32.to_be_bytes());
        mvhd.extend_from_slice(&5000u32.to_be_bytes());
        mvhd.extend_from_slice(&[0; 80]);
        let mut moov = bx(b"mvhd", &mvhd);
        if let Some(date) = creation_date {
            let key = "com.apple.quicktime.creationdate";
            let mut keys = vec![0, 0, 0, 0, 0, 0, 0, 1];
            keys.extend_from_slice(&((key.len() + 8) as u32).to_be_bytes());
            keys.extend_from_slice(b"mdta");
            keys.extend_from_slice(key.as_bytes());
            let mut data = vec![0, 0, 0, 1, 0, 0, 0, 0];
            data.extend_from_slice(date.as_bytes());
            let ilst = bx(&1u32.to_be_bytes(), &bx(b"data", &data));
            let mut hdlr = vec![0; 8];
            hdlr.extend_from_slice(b"mdta");
            hdlr.extend_from_slice(&[0; 12]);
            moov.extend_from_slice(&bx(
                b"meta",
                &[bx(b"hdlr", &hdlr), bx(b"keys", &keys), bx(b"ilst", &ilst)].concat(),
            ));
        }
        [
            bx(b"ftyp", b"qt  \0\0\0\0qt  "),
            bx(b"mdat", &[7; 64]),
            bx(b"moov", &moov),
        ]
        .concat()
    }

    fn patched(mut bytes: Vec<u8>, patches: &Patches) -> Vec<u8> {
        for (at, patch) in patches {
            let at = *at as usize;
            bytes[at..at + patch.len()].copy_from_slice(patch);
        }
        bytes
    }

    const MAC: i64 = bmff::MAC_EPOCH_OFFSET;

    #[test]
    fn moves_a_videos_creation_date_and_movie_header() {
        let dir = tempfile::tempdir().unwrap();
        // 2024-05-21T12:30:12Z.
        let unix = 1_716_294_612;
        let before = video((unix + MAC) as u32, Some("2024-05-21T14:30:12+0200"));
        let change = Target {
            wall_seconds: 86_400,
            instant_seconds: 86_400,
            wall_clock: at("2024-05-22T14:30:12"),
            offset_minutes: Some(120),
            utc_ms: (unix + 86_400) * 1000,
        };
        let (written, patches) = edit_video(&mut Cursor::new(&before), change_op(&change))
            .unwrap()
            .unwrap();
        assert_eq!(patches.len(), 2);
        let bytes = patched(before.clone(), &patches);
        assert!(String::from_utf8_lossy(&bytes).contains("2024-05-22T14:30:12+0200"));
        let taken = read_back(dir.path(), "IMG_0001.MOV", &bytes, ItemKind::Video);
        assert_eq!(taken.source, TakenSource::QuickTimeCreationDate);
        assert_eq!(taken.local_text(), "2024-05-22T14:30:12");
        let info = crate::bmff::read_video(&mut Cursor::new(&bytes)).unwrap().unwrap();
        assert_eq!(info.movie_header_time.unwrap().timestamp(), unix + 86_400);

        let Written::Shifted {
            wall_seconds,
            instant_seconds,
        } = written
        else {
            panic!("{written:?}");
        };
        let undo = Op::Shift {
            wall_seconds: -wall_seconds,
            instant_seconds: -instant_seconds,
            otherwise: None,
        };
        let (_, patches) = edit_video(&mut Cursor::new(&bytes), undo).unwrap().unwrap();
        assert_eq!(patched(bytes, &patches), before);
    }

    #[test]
    fn gives_a_video_without_a_date_its_movie_header() {
        let dir = tempfile::tempdir().unwrap();
        let before = video(0, None);
        let wall_clock = NaiveDate::from_ymd_opt(2023, 8, 1)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        let change = Target {
            wall_seconds: 1000,
            instant_seconds: 1000,
            wall_clock,
            offset_minutes: None,
            utc_ms: crate::time::instant_of_local(wall_clock),
        };
        let (written, patches) = edit_video(&mut Cursor::new(&before), change_op(&change))
            .unwrap()
            .unwrap();
        assert_eq!(written, Written::MovieHeader { raw: 0 });
        let bytes = patched(before.clone(), &patches);
        let taken = read_back(dir.path(), "clip.mp4", &bytes, ItemKind::Video);
        assert_eq!(taken.source, TakenSource::QuickTimeMovieHeader);
        assert_eq!(taken.local_text(), "2023-08-01T09:00:00");

        let (_, patches) = edit_video(&mut Cursor::new(&bytes), Op::SetMovieHeader(0))
            .unwrap()
            .unwrap();
        assert_eq!(patched(bytes, &patches), before);
    }

    #[test]
    fn writes_beside_the_file_and_then_in_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("IMG_1234.jpg");
        let before = jpeg_with_dates("2024:05:21 14:30:12", "2024:05:21 14:30:12");
        fs::write(&path, &before).unwrap();
        let one_minute = target(60, "2024-05-21T14:31:12");
        assert!(change(&path, "JPEG", &one_minute).unwrap().is_some());
        assert!(String::from_utf8_lossy(&fs::read(&path).unwrap()).contains("2024:05:21 14:31:12"));
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["IMG_1234.jpg"]);
        assert!(
            undo(
                &path,
                "JPEG",
                Written::Shifted {
                    wall_seconds: 60,
                    instant_seconds: 60
                }
            )
            .unwrap()
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        // A GIF is never written.
        assert_eq!(writes("GIF"), Writes::No);
        assert_eq!(writes("NEF"), Writes::Raw);
        assert_eq!(writes("CR3"), Writes::Raw);
        assert_eq!(writes("MOV"), Writes::Yes);
    }
}
