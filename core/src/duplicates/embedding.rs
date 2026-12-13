//! What a photo or a video looks like, to the image embedder Shoebox.exe holds: Google's MediaPipe Image Embedder,
//! MobileNet-V3 small, under the Apache License 2.0 (`core/models/README.md`), run by tract on the CPU, without a
//! runtime to install or a file to download. It looks at the grid thumbnail, which the library has for every photo and
//! video the system can draw (HEIC, RAW and a frame of each video too), squeezed to 224 × 224, and gives 1024 numbers;
//! two photos whose numbers point the same way look alike. They are kept as signed bytes, scaled to the largest, which
//! leaves their cosine as it was to some 1/10,000.

use std::sync::OnceLock;

use tract_tflite::prelude::*;

use crate::error::{Error, Result};

/// The embedder's number: a new model is a new number, and what the old one found is computed again.
pub(crate) const MODEL: i64 = 1;
/// How many numbers an item is to the embedder.
pub(crate) const DIMENSIONS: usize = 1024;
const SIDE: usize = 224;
const MODEL_BYTES: &[u8] = include_bytes!("../../models/image-embedder.tflite");

type Plan = std::sync::Arc<TypedSimplePlan>;

/// The model, loaded and optimized once; tract runs it on several threads at once.
fn plan() -> Result<&'static Plan> {
    static PLAN: OnceLock<std::result::Result<Plan, String>> = OnceLock::new();
    PLAN.get_or_init(|| {
        let load = || -> TractResult<Plan> {
            tract_tflite::tflite()
                .model_for_read(&mut std::io::Cursor::new(MODEL_BYTES))?
                .into_optimized()?
                .into_runnable()
        };
        load().map_err(|error| format!("the image embedder: {error:#}"))
    })
    .as_ref()
    .map_err(|error| Error::Other(error.clone()))
}

/// The item's vector from its thumbnail's bytes (JPEG or PNG); `None` where they cannot be decoded.
pub(crate) fn embed(thumbnail: &[u8]) -> Result<Option<Vec<i8>>> {
    let Ok(image) = image::load_from_memory(thumbnail) else {
        return Ok(None);
    };
    let rgb = image::imageops::resize(
        &image.to_rgb8(),
        SIDE as u32,
        SIDE as u32,
        image::imageops::FilterType::Triangle,
    );
    embed_rgb(rgb.as_raw()).map(Some)
}

/// The vector of 224 × 224 RGB pixels.
pub(crate) fn embed_rgb(pixels: &[u8]) -> Result<Vec<i8>> {
    if pixels.len() != SIDE * SIDE * 3 {
        return Err(Error::Invalid(format!(
            "{} bytes are no 224 x 224 RGB image",
            pixels.len()
        )));
    }
    let input: Tensor = tract_ndarray::Array4::from_shape_fn((1, SIDE, SIDE, 3), |(_, y, x, channel)| {
        f32::from(pixels[(y * SIDE + x) * 3 + channel]) / 255.0
    })
    .into();
    let output = plan()?
        .run(tvec!(input.into()))
        .map_err(|error| Error::Other(format!("the image embedder: {error:#}")))?;
    let values = output[0]
        .to_plain_array_view::<f32>()
        .map_err(|error| Error::Other(format!("the image embedder: {error:#}")))?;
    let values: Vec<f32> = values.iter().copied().collect();
    if values.len() != DIMENSIONS {
        return Err(Error::Other(format!(
            "the image embedder gave {} numbers",
            values.len()
        )));
    }
    Ok(quantize(&values))
}

/// Signed bytes, the largest magnitude 127.
pub(crate) fn quantize(values: &[f32]) -> Vec<i8> {
    let largest = values.iter().fold(0f32, |largest, value| largest.max(value.abs()));
    if largest == 0.0 || !largest.is_finite() {
        return vec![0; values.len()];
    }
    values
        .iter()
        .map(|value| (value / largest * 127.0).round().clamp(-127.0, 127.0) as i8)
        .collect()
}

/// The sum of the products, which the compiler turns into the processor's vector instructions: AVX2's where the
/// processor has them, two and a half times as fast as SSE2's, which every x64 processor has.
pub(crate) fn dot(a: &[i8], b: &[i8]) -> i32 {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("avx2") {
        // SAFETY: the processor has AVX2, just asked.
        return unsafe { dot_avx2(a, b) };
    }
    dot_plain(a, b)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
fn dot_avx2(a: &[i8], b: &[i8]) -> i32 {
    dot_plain(a, b)
}

#[inline(always)]
fn dot_plain(a: &[i8], b: &[i8]) -> i32 {
    a.iter().zip(b).map(|(&x, &y)| i32::from(x) * i32::from(y)).sum()
}

pub(crate) fn norm(a: &[i8]) -> f32 {
    (dot(a, a) as f32).sqrt()
}

/// 1 minus the cosine: 0 for vectors that point the same way, 1 for those at a right angle.
#[cfg(test)]
pub(crate) fn distance(a: &[i8], b: &[i8]) -> f32 {
    let norms = norm(a) * norm(b);
    if norms == 0.0 {
        return 1.0;
    }
    1.0 - dot(a, b) as f32 / norms
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture drawn from a seed: soft shapes of colour, as a photo has them.
    fn picture(seed: u32, width: u32, height: u32) -> image::RgbImage {
        let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        let shapes: Vec<(f32, f32, f32, [f32; 3])> = (0..12)
            .map(|_| {
                (
                    (next() % 1000) as f32 / 1000.0,
                    (next() % 1000) as f32 / 1000.0,
                    0.05 + (next() % 300) as f32 / 1000.0,
                    [(next() % 256) as f32, (next() % 256) as f32, (next() % 256) as f32],
                )
            })
            .collect();
        image::RgbImage::from_fn(width, height, |x, y| {
            let (u, v) = (x as f32 / width as f32, y as f32 / height as f32);
            let mut colour = [u * 200.0, v * 200.0, 120.0];
            for &(cx, cy, radius, shape) in &shapes {
                if (u - cx).powi(2) + (v - cy).powi(2) < radius * radius {
                    colour = shape;
                }
            }
            image::Rgb(colour.map(|channel| channel as u8))
        })
    }

    fn jpeg(image: &image::RgbImage, quality: u8) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality)
            .encode_image(image)
            .unwrap();
        bytes
    }

    #[test]
    fn a_smaller_copy_looks_alike_and_another_picture_does_not() {
        let original = picture(1, 540, 360);
        let copy = image::imageops::resize(&original, 270, 180, image::imageops::FilterType::Lanczos3);
        let other = picture(2, 540, 360);
        let first = embed(&jpeg(&original, 90)).unwrap().unwrap();
        let second = embed(&jpeg(&copy, 50)).unwrap().unwrap();
        let third = embed(&jpeg(&other, 90)).unwrap().unwrap();
        assert_eq!(first.len(), DIMENSIONS);
        let alike = distance(&first, &second);
        let apart = distance(&first, &third);
        assert!(alike < 0.06, "a smaller copy is {alike} apart");
        assert!(apart > 0.15, "another picture is {apart} apart");
        assert!(distance(&first, &first).abs() < 1e-6);
    }

    #[test]
    fn every_way_of_multiplying_agrees() {
        let a: Vec<i8> = (0..DIMENSIONS)
            .map(|index| ((index * 7919) % 255) as i32 as i8)
            .collect();
        let b: Vec<i8> = (0..DIMENSIONS)
            .map(|index| ((index * 104_729) % 251) as i32 as i8)
            .collect();
        assert_eq!(dot(&a, &b), dot_plain(&a, &b));
        assert_eq!(dot(&[-127; 4096], &[-127; 4096]), 4096 * 127 * 127);
    }

    #[test]
    fn what_is_no_picture_has_no_vector() {
        assert_eq!(embed(b"no picture").unwrap(), None);
        assert!(embed_rgb(&[0; 12]).is_err());
    }

    #[test]
    fn signed_bytes_keep_the_cosine() {
        let a: Vec<f32> = (0..DIMENSIONS)
            .map(|index| ((index * 7919) % 101) as f32 / 50.0 - 1.0)
            .collect();
        let b: Vec<f32> = a
            .iter()
            .enumerate()
            .map(|(index, value)| value + ((index % 13) as f32 - 6.0) / 200.0)
            .collect();
        let cosine = |a: &[f32], b: &[f32]| {
            let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
            let norm = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
            dot / norm(a) / norm(b)
        };
        let exact = 1.0 - cosine(&a, &b);
        let kept = distance(&quantize(&a), &quantize(&b));
        assert!((exact - kept).abs() < 0.001, "{exact} became {kept}");
        assert_eq!(quantize(&[0.0, 0.0]), vec![0, 0]);
        assert_eq!(distance(&[0, 0], &[1, 1]), 1.0);
    }
}
