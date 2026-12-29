//! A photo's rotation written into its file: the orientation of its EXIF, 1 to 8, for JPEG, PNG, WebP and TIFF, whose
//! picture stays as it is, byte for byte; HEIC, HEIF and AVIF turn by a property of their own (`heif.rs`). Every other
//! format keeps its rotation in Shoebox alone.

use super::heif;
use crate::{exif, files};

/// EXIF's orientation after `turns` more quarter turns clockwise.
pub(crate) fn turned(orientation: u8, turns: u8) -> u8 {
    // The orientations in the order a quarter turn clockwise goes through them, as they are and mirrored.
    const PLAIN: [u8; 4] = [1, 6, 3, 8];
    const MIRRORED: [u8; 4] = [2, 7, 4, 5];
    for cycle in [PLAIN, MIRRORED] {
        if let Some(at) = cycle.iter().position(|each| *each == orientation) {
            return cycle[(at + usize::from(turns)) % 4];
        }
    }
    PLAIN[usize::from(turns % 4)]
}

/// Turns the photo in its file's bytes by quarter turns clockwise and returns the EXIF orientation the core is to
/// apply to it now (1 for HEIF, which turns itself); `None`, the bytes as they were, where the file cannot hold it.
pub(super) fn turn(bytes: &mut Vec<u8>, format: &str, turns: u8) -> Option<u8> {
    if files::is_heif(format) {
        heif::turn(bytes, turns)?;
        return Some(1);
    }
    let photo = exif::find(bytes, format)?;
    let block = photo.blocks.first().map(|block| &bytes[block.tiff.clone()]);
    let orientation = turned(block.map_or(1, exif::orientation), turns);
    let tiff = match block {
        Some(tiff) => exif::with_orientation(tiff, orientation)?,
        None => exif::orientation_exif(orientation),
    };
    exif::put(bytes, format, &photo, &tiff)?;
    Some(orientation)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Cursor;

    use image::metadata::Orientation;
    use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

    use super::*;
    use crate::metadata;
    use crate::model::ItemKind;

    /// 24 × 16, its left half red and its right half blue.
    fn picture(format: ImageFormat) -> Vec<u8> {
        let image = RgbImage::from_fn(
            24,
            16,
            |x, _| if x < 12 { Rgb([200, 30, 30]) } else { Rgb([30, 30, 200]) },
        );
        let mut out = Cursor::new(Vec::new());
        image.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    /// What Shoebox reads of the bytes: the size as displayed and the orientation.
    fn read_back(name: &str, bytes: &[u8]) -> (Option<u32>, Option<u32>, u8) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        fs::write(&path, bytes).unwrap();
        let metadata = metadata::read(&path, ItemKind::Photo).unwrap();
        (metadata.width, metadata.height, metadata.orientation)
    }

    #[test]
    fn a_quarter_turn_on_every_orientation_turns_the_picture() {
        let picture = DynamicImage::ImageRgb8(RgbImage::from_fn(3, 2, |x, y| Rgb([x as u8, y as u8, 0])));
        for orientation in 1..=8 {
            let mut shown = picture.clone();
            shown.apply_orientation(Orientation::from_exif(orientation).unwrap());
            for turns in 0..4 {
                let mut then = picture.clone();
                then.apply_orientation(Orientation::from_exif(turned(orientation, turns)).unwrap());
                assert_eq!(then, shown, "{orientation} and {turns} quarter turns");
                shown = shown.rotate90();
            }
        }
        assert_eq!(turned(0, 1), 6);
    }

    #[test]
    fn a_photo_without_exif_gets_its_orientation_and_the_picture_stays() {
        for (name, format, image_format) in [
            ("a.jpg", "JPEG", ImageFormat::Jpeg),
            ("a.png", "PNG", ImageFormat::Png),
            ("a.webp", "WebP", ImageFormat::WebP),
            ("a.tif", "TIFF", ImageFormat::Tiff),
        ] {
            let before = picture(image_format);
            let mut bytes = before.clone();
            assert_eq!(turn(&mut bytes, format, 1), Some(6), "{name}");
            assert_eq!(read_back(name, &bytes), (Some(16), Some(24), 6), "{name}");
            assert_eq!(turn(&mut bytes, format, 1), Some(3), "{name}");
            assert_eq!(read_back(name, &bytes), (Some(24), Some(16), 3), "{name}");
            let pixels = |bytes: &[u8]| image::load_from_memory(bytes).unwrap().to_rgb8();
            assert_eq!(pixels(&bytes), pixels(&before), "{name}");
        }
    }

    #[test]
    fn an_orientation_there_is_written_over_in_place() {
        // Big-endian: the camera, the orientation, a picture's resolution unit.
        let mut tiff = b"MM\0*\0\0\0\x08\0\x03".to_vec();
        tiff.extend_from_slice(b"\x01\x0F\0\x02\0\0\0\x06\0\0\0\x32");
        tiff.extend_from_slice(b"\x01\x12\0\x03\0\0\0\x01\0\x08\0\0");
        tiff.extend_from_slice(b"\x01\x28\0\x03\0\0\0\x01\0\x02\0\0");
        tiff.extend_from_slice(b"\0\0\0\0Canon\0");
        let jpeg = picture(ImageFormat::Jpeg);
        let before = [&jpeg[..2], &exif::jpeg_segment(&tiff).unwrap(), &jpeg[2..]].concat();
        let mut bytes = before.clone();
        assert_eq!(turn(&mut bytes, "JPEG", 1), Some(1));
        assert_eq!(bytes.len(), before.len());
        assert_eq!(bytes.iter().zip(&before).filter(|(now, then)| now != then).count(), 1);
        assert_eq!(turn(&mut bytes, "JPEG", 3), Some(8));
        assert_eq!(bytes, before);
    }

    #[test]
    fn an_exif_without_an_orientation_keeps_all_it_holds() {
        // Little-endian and of an odd length: the camera, a resolution unit, and a second IFD.
        let mut tiff = b"II*\0\x08\0\0\0\x02\0".to_vec();
        tiff.extend_from_slice(b"\x0F\x01\x02\0\x06\0\0\0\x26\0\0\0");
        tiff.extend_from_slice(b"\x28\x01\x03\0\x01\0\0\0\x02\0\0\0");
        tiff.extend_from_slice(b"\x2C\0\0\0Canon\0\0\0\0\0\0\0\0");
        let grown = exif::with_orientation(&tiff, 6).unwrap();
        assert_eq!(exif::orientation(&tiff), 1);
        assert_eq!(exif::orientation(&grown), 6);
        assert_eq!(&grown[8..tiff.len()], &tiff[8..]);
        let reader = exif::Tiff::new(&grown).unwrap();
        let first = reader.u32(4).unwrap();
        assert_eq!(first % 2, 0);
        let tags: Vec<u16> = reader.entries(first).iter().map(|entry| entry.0).collect();
        assert_eq!(tags, [0x010F, exif::ORIENTATION, 0x0128]);
        assert_eq!(reader.u32(first + 2 + 3 * 12), Some(0x2C));
        let jpeg = picture(ImageFormat::Jpeg);
        let mut bytes = [&jpeg[..2], &exif::jpeg_segment(&tiff).unwrap(), &jpeg[2..]].concat();
        assert_eq!(turn(&mut bytes, "JPEG", 3), Some(8));
        assert_eq!(read_back("a.jpg", &bytes), (Some(16), Some(24), 8));
        assert!(bytes.windows(5).any(|window| window == b"Canon"));
    }

    #[test]
    fn an_exif_as_long_as_a_segment_takes_no_more() {
        let mut tiff = b"II*\0\x08\0\0\0\0\0\0\0\0\0".to_vec();
        tiff.resize(65_520, 0);
        let jpeg = picture(ImageFormat::Jpeg);
        let before = [&jpeg[..2], &exif::jpeg_segment(&tiff).unwrap(), &jpeg[2..]].concat();
        let mut bytes = before.clone();
        assert_eq!(turn(&mut bytes, "JPEG", 1), None);
        assert_eq!(bytes, before);
    }

    #[test]
    fn a_png_has_its_orientation_before_its_picture() {
        // Chromium passes over an `eXIf` chunk after the picture; one there goes before it.
        let mut bytes = picture(ImageFormat::Png);
        turn(&mut bytes, "PNG", 1).unwrap();
        let at = |bytes: &[u8], kind: &[u8]| bytes.windows(4).position(|window| window == kind).unwrap();
        let start = at(&bytes, b"eXIf") - 4;
        let chunk: Vec<u8> = bytes
            .drain(start..start + 12 + exif::orientation_exif(6).len())
            .collect();
        let end = bytes.len() - 12;
        bytes.splice(end..end, chunk);
        assert!(at(&bytes, b"eXIf") > at(&bytes, b"IDAT"));
        assert_eq!(turn(&mut bytes, "PNG", 1), Some(3));
        assert!(at(&bytes, b"eXIf") < at(&bytes, b"IDAT"));
        assert_eq!(read_back("a.png", &bytes), (Some(24), Some(16), 3));
    }

    #[test]
    fn a_webp_stays_transparent_and_says_it_has_exif() {
        let image = RgbaImage::from_pixel(5, 3, Rgba([10, 20, 30, 128]));
        let mut out = Cursor::new(Vec::new());
        image.write_to(&mut out, ImageFormat::WebP).unwrap();
        let mut bytes = out.into_inner();
        assert_eq!(turn(&mut bytes, "WebP", 3), Some(8));
        assert_eq!(&bytes[12..16], b"VP8X");
        assert_eq!(bytes[20], 0x18);
        assert_eq!(&bytes[24..30], [4, 0, 0, 2, 0, 0]);
        assert_eq!(
            u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize,
            bytes.len() - 8
        );
        assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8(), image);
        let length = bytes.len();
        assert_eq!(turn(&mut bytes, "WebP", 1), Some(1));
        assert_eq!(bytes.len(), length);
    }

    #[test]
    fn what_holds_no_orientation_is_left_as_it_is() {
        for (format, before) in [
            ("GIF", picture(ImageFormat::Gif)),
            ("BMP", picture(ImageFormat::Bmp)),
            ("NEF", picture(ImageFormat::Tiff)),
            ("JPEG", b"no JPEG".to_vec()),
            ("WebP", b"RIFF\xFF\0\0\0WEBPVP8 ".to_vec()),
            ("HEIC", b"\0\0\0\x08free".to_vec()),
        ] {
            let mut bytes = before.clone();
            assert_eq!(turn(&mut bytes, format, 1), None, "{format}");
            assert_eq!(bytes, before, "{format}");
        }
    }
}
