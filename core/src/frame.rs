//! A video's frame saved as a photo beside it (`Library::save_video_frame`): a new JPEG in the video's folder, named
//! after the video and the moment in it (`IMG_0931_00m12s.jpg`), numbered where that name is taken and never written
//! over a file, with the moment as its date taken in its EXIF, so that it lands on the video's day in the timeline.
//! The video itself is only read.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;

/// The photo's name: the video's own and the moment in it, `IMG_0931_00m12s.jpg`, `Holiday_1h02m03s.jpg`.
pub(crate) fn name(video_file_name: &str, position_ms: u64) -> String {
    let stem = match video_file_name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => video_file_name,
    };
    let seconds = position_ms / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{stem}_{hours}h{minutes:02}m{seconds:02}s.jpg")
    } else {
        format!("{stem}_{minutes:02}m{seconds:02}s.jpg")
    }
}

/// The JPEG with an EXIF segment of its date taken right after its start, where EXIF belongs: a JFIF segment there
/// makes way for it. `None` when the bytes are no JPEG.
pub(crate) fn with_date_taken(jpeg: &[u8], taken: NaiveDateTime, offset_minutes: Option<i32>) -> Option<Vec<u8>> {
    let mut rest = jpeg.strip_prefix(&[0xFF, 0xD8])?;
    if let [0xFF, 0xE0, high, low, ..] = rest {
        let length = usize::from(u16::from_be_bytes([*high, *low]));
        if let Some(after) = rest.get(2 + length..) {
            rest = after;
        }
    }
    if rest.first() != Some(&0xFF) {
        return None;
    }
    let exif = exif_segment(taken, offset_minutes);
    let mut out = Vec::with_capacity(jpeg.len() + exif.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    out.extend_from_slice(&exif);
    out.extend_from_slice(rest);
    Some(out)
}

/// An APP1 segment of EXIF of the date taken alone (`taken::write::date_exif`).
fn exif_segment(taken: NaiveDateTime, offset_minutes: Option<i32>) -> Vec<u8> {
    crate::taken::write::jpeg_segment(&crate::taken::write::date_exif(taken, offset_minutes)).unwrap_or_default()
}

/// Writes the photo into the folder under the first of its names that is free, never over a file, and to the disk
/// before it returns.
pub(crate) fn save(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    for candidate in crate::operations::names(name) {
        let path = folder.join(candidate);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
                    drop(file);
                    let _ = fs::remove_file(&path);
                    return Err(error);
                }
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name"))
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    #[test]
    fn names_the_photo_after_the_video_and_the_moment() {
        assert_eq!(name("IMG_0931.MOV", 12_480), "IMG_0931_00m12s.jpg");
        assert_eq!(name("Holiday.mp4", 3_723_000), "Holiday_1h02m03s.jpg");
        assert_eq!(name("clip", 61_000), "clip_01m01s.jpg");
    }

    #[test]
    fn puts_the_date_taken_in_place_of_a_jfif_segment() {
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        jpeg.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
        jpeg.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x02, 0xFF, 0xD9]);
        let taken = NaiveDate::from_ymd_opt(2026, 11, 28)
            .unwrap()
            .and_hms_milli_opt(16, 50, 24, 480)
            .unwrap();
        let out = with_date_taken(&jpeg, taken, Some(60)).unwrap();
        assert_eq!(&out[..4], &[0xFF, 0xD8, 0xFF, 0xE1]);
        assert!(!out.windows(4).any(|window| window == b"JFIF"));
        assert!(out.ends_with(&[0xFF, 0xDB, 0x00, 0x02, 0xFF, 0xD9]));
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("2026:11:28 16:50:24\0"));
        assert!(text.contains("+01:00\0"));
        assert!(text.contains("480\0"));
        assert_eq!(with_date_taken(b"not a jpeg", taken, None), None);
    }

    #[test]
    fn saves_without_replacing_a_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a_00m01s.jpg"), b"taken").unwrap();
        let saved = save(dir.path(), "a_00m01s.jpg", b"frame").unwrap();
        assert_eq!(saved.file_name().unwrap(), "a_00m01s (2).jpg");
        assert_eq!(fs::read(dir.path().join("a_00m01s.jpg")).unwrap(), b"taken");
        assert_eq!(fs::read(saved).unwrap(), b"frame");
    }
}
