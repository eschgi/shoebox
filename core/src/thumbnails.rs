//! Thumbnails (`docs/architecture.md`, *Thumbnails*): the grid's, the short edge 360 px, and the viewer's preview of
//! what the WebView cannot show itself, the long edge 2560 px; JPEG at quality 80, PNG where the image is
//! transparent. The `image` crate decodes JPEG (at a reduced scale through `jpeg-decoder` where it can), PNG, GIF,
//! WebP, BMP and TIFF and applies the EXIF orientation; the system makes the rest (`platform::system_thumbnail`).
//! They are kept in `thumbnails.sqlite`, with the item's stamp they were made from; an empty one says that no decoder
//! could read the file, until the thumbnails are deleted.

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::Path;
use std::sync::{Condvar, Mutex};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::metadata::Orientation;
use image::{DynamicImage, GrayImage, ImageEncoder, ImageReader, RgbImage};
use rusqlite::{Connection, OptionalExtension, params};

use crate::ThumbnailSize;
use crate::error::Result;
use crate::platform;

const GRID_SHORT_EDGE: u32 = 360;
/// A panorama's grid thumbnail is no longer than this.
const GRID_LONG_EDGE_MAX: u32 = 1440;
const PREVIEW_LONG_EDGE: u32 = 2560;
const JPEG_QUALITY: u8 = 80;

pub(crate) fn size_code(size: ThumbnailSize) -> i64 {
    match size {
        ThumbnailSize::Grid => 0,
        ThumbnailSize::Preview => 1,
    }
}

/// What a thumbnail is made from.
#[derive(Debug, Clone)]
pub(crate) struct Source<'a> {
    pub path: &'a Path,
    pub format: &'a str,
    pub orientation: u8,
    /// The rotation Shoebox keeps for the file (`rotation`), in quarter turns clockwise, on top of its own.
    pub kept_rotation: u8,
    /// As displayed, where known.
    pub size: Option<(u32, u32)>,
}

/// A thumbnail made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Made {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Makes a thumbnail; `None` when no decoder can read the file.
pub(crate) fn make(source: &Source<'_>, size: ThumbnailSize) -> Option<Made> {
    let decoded = match source.format {
        "JPEG" => decode_jpeg(source.path, size).or_else(|| decode_with_image(source.path)),
        "PNG" | "GIF" | "WebP" | "BMP" | "TIFF" => decode_with_image(source.path),
        _ => None,
    };
    let image = match decoded {
        Some(mut image) => {
            let (width, height) = target(image.width(), image.height(), size);
            if (width, height) != (image.width(), image.height()) {
                image = image.thumbnail_exact(width, height);
            }
            if let Some(orientation) = Orientation::from_exif(source.orientation) {
                image.apply_orientation(orientation);
            }
            image
        }
        // The system's thumbnails come turned as displayed.
        None => {
            let max_edge = match source.size {
                Some((width, height)) => {
                    let (width, height) = target(width, height, size);
                    width.max(height)
                }
                None => match size {
                    ThumbnailSize::Grid => 2 * GRID_SHORT_EDGE,
                    ThumbnailSize::Preview => PREVIEW_LONG_EDGE,
                },
            };
            let image = DynamicImage::ImageRgba8(platform::system_thumbnail(source.path, max_edge)?);
            let (width, height) = target(image.width(), image.height(), size);
            if (width, height) == (image.width(), image.height()) {
                image
            } else {
                image.thumbnail_exact(width, height)
            }
        }
    };
    let image = match source.kept_rotation {
        1 => image.rotate90(),
        2 => image.rotate180(),
        3 => image.rotate270(),
        _ => image,
    };
    encode(&image).map(|bytes| Made {
        bytes,
        width: image.width(),
        height: image.height(),
    })
}

/// The size to scale an image to: the grid's short edge 360 px (its long edge at most 1440), the preview's long edge
/// 2560 px; never larger than it is.
fn target(width: u32, height: u32, size: ThumbnailSize) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (width.max(1), height.max(1));
    }
    let short = width.min(height);
    let long = width.max(height);
    let scale = match size {
        ThumbnailSize::Grid => {
            let scale = f64::from(GRID_SHORT_EDGE) / f64::from(short);
            scale.min(f64::from(GRID_LONG_EDGE_MAX) / f64::from(long))
        }
        ThumbnailSize::Preview => f64::from(PREVIEW_LONG_EDGE) / f64::from(long),
    };
    if scale >= 1.0 {
        return (width, height);
    }
    let scaled = |edge: u32| ((f64::from(edge) * scale).round() as u32).max(1);
    (scaled(width), scaled(height))
}

/// A JPEG decoded at the smallest of the scales 1/8, 1/4, 1/2 and 1 that is still at least the thumbnail's size.
fn decode_jpeg(path: &Path, size: ThumbnailSize) -> Option<DynamicImage> {
    let file = File::open(path).ok()?;
    let mut decoder = jpeg_decoder::Decoder::new(BufReader::new(file));
    decoder.read_info().ok()?;
    let info = decoder.info()?;
    if !matches!(
        info.pixel_format,
        jpeg_decoder::PixelFormat::RGB24 | jpeg_decoder::PixelFormat::L8
    ) {
        // CMYK and 12-bit JPEGs go to the `image` crate, which converts them.
        return None;
    }
    let (width, height) = target(u32::from(info.width), u32::from(info.height), size);
    decoder
        .scale(u16::try_from(width).ok()?, u16::try_from(height).ok()?)
        .ok()?;
    let pixels = decoder.decode().ok()?;
    let info = decoder.info()?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8),
        jpeg_decoder::PixelFormat::L8 => GrayImage::from_raw(width, height, pixels).map(DynamicImage::ImageLuma8),
        _ => None,
    }
}

fn decode_with_image(path: &Path) -> Option<DynamicImage> {
    let reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    reader.decode().ok()
}

/// JPEG, or PNG when some pixel is not opaque.
fn encode(image: &DynamicImage) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let transparent = image.color().has_alpha() && image.to_rgba8().pixels().any(|pixel| pixel.0[3] < 255);
    if transparent {
        let rgba = image.to_rgba8();
        PngEncoder::new_with_quality(&mut bytes, CompressionType::Fast, PngFilter::Adaptive)
            .write_image(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                image::ExtendedColorType::Rgba8,
            )
            .ok()?;
    } else if image.color().has_color() {
        let rgb = image.to_rgb8();
        JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
            .write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
            .ok()?;
    } else {
        let gray = image.to_luma8();
        JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
            .write_image(gray.as_raw(), gray.width(), gray.height(), image::ExtendedColorType::L8)
            .ok()?;
    }
    Some(bytes)
}

/// The media type of a thumbnail's bytes.
pub(crate) fn mime_type(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else {
        "image/jpeg"
    }
}

/// A thumbnail's size, read from its header.
pub(crate) fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

/// A thumbnail kept: its bytes, empty when the file could not be decoded.
pub(crate) fn stored(
    connection: &Connection,
    item_id: i64,
    size: ThumbnailSize,
    stamp: i64,
) -> Result<Option<Vec<u8>>> {
    let bytes = connection
        .prepare_cached("select bytes from thumbnail where item_id = ?1 and size = ?2 and stamp = ?3")?
        .query_row(params![item_id, size_code(size), stamp], |row| row.get(0))
        .optional()?;
    Ok(bytes)
}

pub(crate) fn store(
    connection: &Connection,
    item_id: i64,
    size: ThumbnailSize,
    stamp: i64,
    bytes: &[u8],
) -> Result<()> {
    connection
        .prepare_cached(
            "insert into thumbnail (item_id, size, stamp, bytes, made_at) values (?1, ?2, ?3, ?4, ?5)
             on conflict (item_id, size) do update set stamp = excluded.stamp, bytes = excluded.bytes,
                 made_at = excluded.made_at",
        )?
        .execute(params![item_id, size_code(size), stamp, bytes, crate::time::now_ms()])?;
    Ok(())
}

/// Deletes the thumbnails of items that left the library.
pub(crate) fn delete_items(connection: &Connection, item_ids: &[i64]) -> Result<()> {
    if item_ids.is_empty() {
        return Ok(());
    }
    let transaction = connection.unchecked_transaction()?;
    {
        let mut statement = transaction.prepare_cached("delete from thumbnail where item_id = ?1")?;
        for id in item_ids {
            statement.execute([id])?;
        }
    }
    transaction.commit()?;
    Ok(())
}

/// The thumbnails being made now, so that one asked for twice at once is made once.
#[derive(Default)]
pub(crate) struct InFlight {
    working: Mutex<HashSet<(i64, i64)>>,
    done: Condvar,
}

/// The right to make a thumbnail; dropping it lets those waiting for it go on.
pub(crate) struct Flight<'a> {
    in_flight: &'a InFlight,
    key: (i64, i64),
}

impl InFlight {
    /// The right to make this thumbnail, or `None` after waiting for another thread that was making it.
    pub(crate) fn begin(&self, item_id: i64, size: ThumbnailSize) -> Option<Flight<'_>> {
        let key = (item_id, size_code(size));
        let mut working = self.working.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if working.contains(&key) {
            while working.contains(&key) {
                working = self.done.wait(working).unwrap_or_else(|poisoned| poisoned.into_inner());
            }
            return None;
        }
        working.insert(key);
        Some(Flight { in_flight: self, key })
    }
}

impl Drop for Flight<'_> {
    fn drop(&mut self) {
        let mut working = self
            .in_flight
            .working
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        working.remove(&self.key);
        self.in_flight.done.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn scales_to_the_short_edge_or_the_long_edge() {
        assert_eq!(target(4032, 3024, ThumbnailSize::Grid), (480, 360));
        assert_eq!(target(3024, 4032, ThumbnailSize::Grid), (360, 480));
        assert_eq!(target(300, 200, ThumbnailSize::Grid), (300, 200));
        assert_eq!(target(12000, 1000, ThumbnailSize::Grid), (1440, 120));
        assert_eq!(target(4032, 3024, ThumbnailSize::Preview), (2560, 1920));
        assert_eq!(target(2000, 1000, ThumbnailSize::Preview), (2000, 1000));
    }

    fn write_jpeg(path: &Path, width: u32, height: u32) {
        let image = RgbImage::from_fn(width, height, |x, _| {
            if x < width / 2 {
                Rgb([200, 30, 30])
            } else {
                Rgb([30, 30, 200])
            }
        });
        image.save(path).unwrap();
    }

    #[test]
    fn makes_a_grid_thumbnail_of_a_jpeg_turned_by_its_orientation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        write_jpeg(&path, 1600, 1200);
        let source = Source {
            path: &path,
            format: "JPEG",
            orientation: 6,
            kept_rotation: 0,
            size: Some((1200, 1600)),
        };
        let made = make(&source, ThumbnailSize::Grid).unwrap();
        assert_eq!((made.width, made.height), (360, 480));
        assert_eq!(mime_type(&made.bytes), "image/jpeg");
        assert_eq!(dimensions(&made.bytes), Some((360, 480)));
        // Turned a quarter clockwise, the red left half is on top.
        let decoded = image::load_from_memory(&made.bytes).unwrap().to_rgb8();
        let top = decoded.get_pixel(180, 20);
        let bottom = decoded.get_pixel(180, 460);
        assert!(top.0[0] > 150 && top.0[2] < 100, "{top:?}");
        assert!(bottom.0[2] > 150 && bottom.0[0] < 100, "{bottom:?}");
    }

    #[test]
    fn a_transparent_png_stays_a_png() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.png");
        image::RgbaImage::from_fn(800, 400, |x, _| image::Rgba([0, 0, 0, if x < 400 { 0 } else { 255 }]))
            .save(&path)
            .unwrap();
        let made = make(
            &Source {
                path: &path,
                format: "PNG",
                orientation: 1,
                kept_rotation: 0,
                size: None,
            },
            ThumbnailSize::Grid,
        )
        .unwrap();
        assert_eq!(mime_type(&made.bytes), "image/png");
        assert_eq!((made.width, made.height), (720, 360));
    }

    #[test]
    fn nothing_decodes_what_is_not_an_image() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jpg");
        std::fs::write(&path, b"not a jpeg").unwrap();
        assert_eq!(
            make(
                &Source {
                    path: &path,
                    format: "JPEG",
                    orientation: 1,
                    kept_rotation: 0,
                    size: None
                },
                ThumbnailSize::Grid
            ),
            None
        );
    }
}
