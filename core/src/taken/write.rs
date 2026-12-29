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
//! flushed, and then put in its place at once (`operations::rewrite`). What it was before is known by what was
//! done (`Written`), which undoes it. Every other format keeps its date in Shoebox alone.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::Path;

use chrono::{NaiveDateTime, Timelike};
use serde::{Deserialize, Serialize};

use crate::exif::{
    self, ASCII, EXIF_IFD, LONG, ORIENTATION, SHORT, Tiff, be_u32, be_uint, boxes_in, child, sum_png_chunks,
};
use crate::{bmff, files, operations};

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
        operations::rewrite(path, |copy| {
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
        operations::rewrite(path, |copy| {
            copy.set_len(0)?;
            copy.seek(SeekFrom::Start(0))?;
            copy.write_all(&bytes)
        })?;
        Ok(Some(written))
    }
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

fn edit_image(bytes: &mut Vec<u8>, format: &str, op: Op<'_>) -> Option<Written> {
    let photo = exif::find(bytes, format)?;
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
            photo.insert_at?;
            let orientation = match photo.blocks.as_slice() {
                [] => 1,
                // The one a rotation wrote (`rotation/write.rs`) makes way, its orientation kept.
                [block] if exif::is_orientation_alone(&bytes[block.tiff.clone()]) => {
                    exif::orientation(&bytes[block.tiff.clone()])
                }
                _ => return None,
            };
            let tiff = date_exif(target.wall_clock, target.offset_minutes, orientation);
            exif::put(bytes, format, &photo, &tiff)?;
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
            match exif::orientation(&bytes[block.tiff.clone()]) {
                1 => {
                    bytes.drain(block.holder.clone());
                }
                // Turned since: its rotation stays.
                orientation => exif::put(bytes, format, &photo, &exif::orientation_exif(orientation))?,
            }
            Some(Written::Added)
        }
    }
}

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

/// The TIFF data of an EXIF block of the date taken alone, little-endian: the first IFD with the orientation and the
/// pointer to the EXIF IFD, which holds `DateTimeOriginal`, `OffsetTimeOriginal` where the offset is known, and
/// `SubSecTimeOriginal`.
pub(crate) fn date_exif(wall_clock: NaiveDateTime, offset_minutes: Option<i32>, orientation: u8) -> Vec<u8> {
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
    entry(&mut tiff, ORIENTATION, SHORT, 1, [orientation, 0, 0, 0]);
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
    use crate::exif::{crc32, jpeg_segment};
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
        assert!(exif::find(&before, "JPEG").unwrap().blocks.is_empty());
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
    fn a_photo_turned_keeps_its_rotation_with_a_date_and_without_one_again() {
        let dir = tempfile::tempdir().unwrap();
        let change = target(0, "2026-11-28T16:42:07");
        for (format, image_format) in [("JPEG", image::ImageFormat::Jpeg), ("PNG", image::ImageFormat::Png)] {
            let orientation = |bytes: &[u8]| {
                let photo = exif::find(bytes, format).unwrap();
                exif::orientation(&bytes[photo.blocks[0].tiff.clone()])
            };
            // An EXIF of the orientation alone, as a rotation writes it, makes way for one with the date.
            let mut bytes = picture(image_format);
            let photo = exif::find(&bytes, format).unwrap();
            exif::put(&mut bytes, format, &photo, &exif::orientation_exif(6)).unwrap();
            let turned = bytes.clone();
            assert_eq!(edit_image(&mut bytes, format, change_op(&change)), Some(Written::Added));
            assert_eq!(orientation(&bytes), 6);
            let taken = read_back(dir.path(), "photo", &bytes, ItemKind::Photo);
            assert_eq!(taken.local_text(), "2026-11-28T16:42:07");
            assert_eq!(edit_image(&mut bytes, format, Op::RemoveAdded), Some(Written::Added));
            assert_eq!(bytes, turned);
        }
    }

    #[test]
    fn a_jpeg_whose_exif_has_no_date_keeps_its_date_in_shoebox() {
        let tiff = {
            let mut tiff = date_exif(at("2024-05-21T14:30:12"), None, 1);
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
        let chunk = exif::find(&again, "PNG").unwrap().blocks[0].clone();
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
        let exif = [b"Exif\0\0".as_slice(), &date_exif(at("2024-05-21T14:30:12"), None, 1)].concat();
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
        let mut bytes = date_exif(at("2024-05-21T14:30:12"), Some(120), 1);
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
            let tiff = date_exif(at("2024-05-21T14:30:12"), None, 1);
            let mut bytes = heic(&tiff, version);
            let block = exif::find(&bytes, "HEIC").unwrap().blocks[0].clone();
            assert_eq!(&bytes[block.tiff.clone()], tiff.as_slice());
            let change = target(3600, "2024-05-21T15:30:12");
            assert!(edit_image(&mut bytes, "HEIC", change_op(&change)).is_some());
            assert!(String::from_utf8_lossy(&bytes).contains("2024:05:21 15:30:12\0"));
        }
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = heic(&date_exif(at("2024-05-21T14:30:12"), None, 1), 0);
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
