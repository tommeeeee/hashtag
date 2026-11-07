//! Transform pipeline for uploaded photos: orientation, size ladder, metadata removal.
//!
//! Re-encoding is not just cosmetic. It drops the EXIF/GPS block that phone cameras embed —
//! the exact data a dating app must never publish — so the pipeline reads the original once,
//! writes downsampled JPEG variants, and the original is deleted afterwards.

use crate::application::ports::MediaTransform;
use crate::domain::{
    error::DomainError,
    media::{InputFormat, RenderedImage, RenderedVariant, VARIANTS},
};
use async_trait::async_trait;

/// Refuses header claims of absurd dimensions before the decoder allocates for them.
pub const MAX_SOURCE_PIXELS: u64 = 50_000_000;
const MIN_SOURCE_EDGE: u32 = 64;
const JPEG_QUALITY: u8 = 82;

/// Adapter for the [`MediaTransform`] port. Decoding a 12 MB photo is CPU and memory work,
/// so it runs on the blocking pool instead of the request runtime.
pub struct ImageTransformAdapter;

#[async_trait]
impl MediaTransform for ImageTransformAdapter {
    async fn render(
        &self,
        bytes: &[u8],
        declared: InputFormat,
    ) -> Result<RenderedImage, DomainError> {
        let owned = bytes.to_vec();
        tokio::task::spawn_blocking(move || render(&owned, declared))
            .await
            .map_err(|_| DomainError::Internal("photo processing was interrupted".into()))?
            .map_err(DomainError::Invalid)
    }
}

/// Cheap header read, used to reject absurd dimensions before decoding.
pub fn read_dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("unrecognised image data: {e}"))?;
    reader
        .into_dimensions()
        .map_err(|e| format!("unreadable image header: {e}"))
}

/// Decodes, normalises orientation, and renders the public size ladder.
/// Runs inside `spawn_blocking`: decoding a 12 MB photo is CPU and memory work.
pub fn render(bytes: &[u8], declared: InputFormat) -> Result<RenderedImage, String> {
    let (width, height) = read_dimensions(bytes)?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_SOURCE_PIXELS {
        return Err(format!(
            "image is {width}x{height}, exceeding the {MAX_SOURCE_PIXELS} pixel limit"
        ));
    }
    if width < MIN_SOURCE_EDGE || height < MIN_SOURCE_EDGE {
        return Err(format!(
            "image is too small ({width}x{height}); use at least {MIN_SOURCE_EDGE}px on each edge"
        ));
    }

    let image = image::load_from_memory_with_format(bytes, decoder_format(declared))
        .map_err(|e| format!("decode failed: {e}"))?;
    let orientation = if declared == InputFormat::Jpeg {
        jpeg_orientation(bytes)
    } else {
        None
    };
    let image = apply_orientation(image, orientation);
    let (source_width, source_height) = (image.width(), image.height());

    let mut variants = Vec::with_capacity(VARIANTS.len());
    for spec in VARIANTS.iter() {
        let (target_width, target_height) = fit_within(source_width, source_height, spec.max_edge);
        let resized = if (target_width, target_height) == (source_width, source_height) {
            image.clone()
        } else {
            image.resize_exact(
                target_width,
                target_height,
                image::imageops::FilterType::Lanczos3,
            )
        };
        // Composite transparency on white before JPEG; no source metadata is copied.
        let rgba = resized.to_rgba8();
        let buffer = image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
            let p = rgba.get_pixel(x, y).0;
            let a = u32::from(p[3]);
            image::Rgb(
                [0, 1, 2].map(|c| ((u32::from(p[c]) * a + 255 * (255 - a) + 127) / 255) as u8),
            )
        });
        let mut encoded = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, JPEG_QUALITY)
            .encode(
                buffer.as_raw(),
                buffer.width(),
                buffer.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| format!("encode failed: {e}"))?;
        variants.push(RenderedVariant {
            size: spec.name.to_owned(),
            width: buffer.width(),
            height: buffer.height(),
            bytes: encoded,
        });
    }

    Ok(RenderedImage {
        width: source_width,
        height: source_height,
        format: declared,
        variants,
    })
}

fn decoder_format(declared: InputFormat) -> image::ImageFormat {
    match declared {
        InputFormat::Jpeg => image::ImageFormat::Jpeg,
        InputFormat::Png => image::ImageFormat::Png,
        InputFormat::WebP => image::ImageFormat::WebP,
    }
}

/// Scales down to `max_edge` while preserving aspect ratio; never upscales.
pub fn fit_within(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= max_edge || longest == 0 {
        return (width, height);
    }
    let scale = max_edge as f64 / longest as f64;
    let mut scaled_w = ((width as f64) * scale).round() as u32;
    let mut scaled_h = ((height as f64) * scale).round() as u32;
    scaled_w = scaled_w.max(1);
    scaled_h = scaled_h.max(1);
    (scaled_w, scaled_h)
}

/// EXIF tag 0x0112 from the first JPEG APP1 segment. Defaults to 1 (normal) when absent.
pub fn jpeg_orientation(bytes: &[u8]) -> Option<u16> {
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut index = 2usize;
    while index + 4 <= bytes.len() {
        if bytes[index] != 0xFF {
            // Resynchronise: markers are always preceded by 0xFF.
            index += 1;
            continue;
        }
        let marker = bytes[index + 1];
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            index += 2;
            continue;
        }
        let segment_length = u16::from_be_bytes([bytes[index + 2], bytes[index + 3]]) as usize;
        if segment_length < 2 {
            return None;
        }
        let payload_start = index + 4;
        let payload_end = payload_start + segment_length - 2;
        if payload_end > bytes.len() {
            return None;
        }
        // SOS ends the metadata region.
        if marker == 0xDA {
            return None;
        }
        if marker == 0xE1 {
            let segment = &bytes[payload_start..payload_end];
            if let Some(orientation) = exif_orientation(segment) {
                return Some(orientation);
            }
        }
        index = payload_end;
    }
    None
}

/// `Exif\0\0` + TIFF header + IFD0 entry scan.
fn exif_orientation(segment: &[u8]) -> Option<u16> {
    let header = b"Exif\0\0";
    if segment.len() <= header.len() + 8 || &segment[..header.len()] != header {
        return None;
    }
    let tiff = &segment[header.len()..];
    let little = match &tiff[..4] {
        b"II\x2a\x00" => true,
        b"MM\0\x2a" => false,
        _ => return None,
    };
    let read_u16 = |offset: usize| -> Option<u16> {
        let raw = tiff.get(offset..offset + 2)?;
        Some(if little {
            u16::from_le_bytes([raw[0], raw[1]])
        } else {
            u16::from_be_bytes([raw[0], raw[1]])
        })
    };
    let read_u32 = |offset: usize| -> Option<u32> {
        let raw = tiff.get(offset..offset + 4)?;
        Some(if little {
            u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]])
        } else {
            u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]])
        })
    };
    let ifd0 = read_u32(4)? as usize;
    let count_offset = ifd0;
    let entries = read_u16(count_offset)? as usize;
    let first_entry = count_offset + 2;
    for entry in 0..entries {
        let offset = first_entry + entry * 12;
        if offset + 12 > tiff.len() {
            return None;
        }
        if read_u16(offset)? == 0x0112 {
            // SHORT value lives inline in the 4-byte value field.
            return read_u16(offset + 8);
        }
    }
    None
}

/// Maps EXIF orientation 1..=8 onto pixel operations.
fn apply_orientation(image: image::DynamicImage, orientation: Option<u16>) -> image::DynamicImage {
    match orientation.unwrap_or(1) {
        2 => image.fliph(),
        3 => image.rotate180(),
        4 => image.flipv(),
        5 => image.rotate90().fliph(),
        6 => image.rotate90(),
        7 => image.rotate270().fliph(),
        8 => image.rotate270(),
        _ => image,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, RgbImage};

    fn jpeg_bytes(width: u32, height: u32) -> Vec<u8> {
        let mut image = RgbImage::new(width, height);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            pixel.0 = [
                (x * 7 % 255) as u8,
                (y * 5 % 255) as u8,
                ((x + y) % 255) as u8,
            ];
        }
        let mut out = Vec::new();
        image::DynamicImage::ImageRgb8(image)
            .write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Jpeg)
            .unwrap();
        out
    }

    #[test]
    fn published_variants_strip_source_metadata_and_keep_orientation() {
        let source = jpeg_bytes(200, 100);
        let mut exif = b"Exif\0\0II*\0".to_vec();
        exif.extend_from_slice(&8u32.to_le_bytes());
        exif.extend_from_slice(&1u16.to_le_bytes());
        exif.extend_from_slice(&0x0112u16.to_le_bytes());
        exif.extend_from_slice(&3u16.to_le_bytes());
        exif.extend_from_slice(&1u32.to_le_bytes());
        exif.extend_from_slice(&[6, 0, 0, 0]);
        exif.extend_from_slice(&0u32.to_le_bytes());
        exif.extend_from_slice(b"GPS private location");
        let mut original = source[..2].to_vec();
        original.extend_from_slice(&[0xff, 0xe1]);
        original.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        original.extend_from_slice(&exif);
        original.extend_from_slice(&source[2..]);
        let rendered = render(&original, InputFormat::Jpeg).unwrap();
        assert_eq!((rendered.width, rendered.height), (100, 200));
        for variant in rendered.variants {
            assert!(!variant.bytes.windows(4).any(|w| w == b"Exif"));
            assert!(!variant.bytes.windows(3).any(|w| w == b"GPS"));
            assert_eq!(read_dimensions(&variant.bytes).unwrap(), (100, 200));
        }
    }

    #[test]
    fn fit_within_only_downsamples() {
        assert_eq!(fit_within(800, 600, 1080), (800, 600));
        assert_eq!(fit_within(4000, 3000, 1080), (1080, 810));
        assert_eq!(fit_within(3000, 4000, 1080), (810, 1080));
        assert_eq!(fit_within(400, 400, 400), (400, 400));
        assert_eq!(fit_within(10_000, 10, 400), (400, 1));
    }

    #[test]
    fn renders_three_jpeg_variants_without_upscaling() {
        let source = jpeg_bytes(1600, 900);
        let rendered = render(&source, InputFormat::Jpeg).unwrap();
        assert_eq!(rendered.width, 1600);
        assert_eq!(rendered.height, 900);
        assert_eq!(rendered.variants.len(), 3);
        assert_eq!(rendered.variants[0].size, "thumb");
        assert_eq!(
            (rendered.variants[0].width, rendered.variants[0].height),
            (400, 225)
        );
        assert_eq!(
            (rendered.variants[1].width, rendered.variants[1].height),
            (1080, 608)
        );
        assert_eq!(
            (rendered.variants[2].width, rendered.variants[2].height),
            (1600, 900)
        );
        for variant in &rendered.variants {
            assert!(variant.bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        }
        assert!(rendered.variants[0].bytes.len() < source.len());
    }

    #[test]
    fn renders_small_source_at_native_size() {
        let source = jpeg_bytes(300, 200);
        let rendered = render(&source, InputFormat::Jpeg).unwrap();
        assert!(rendered
            .variants
            .iter()
            .all(|v| (v.width, v.height) == (300, 200)));
    }

    #[test]
    fn rejects_undersized_and_non_image_payloads() {
        assert!(render(&jpeg_bytes(32, 32), InputFormat::Jpeg)
            .unwrap_err()
            .contains("too small"));
        assert!(render(
            b"not an image at all, longer than 12 bytes",
            InputFormat::Jpeg
        )
        .is_err());
        assert!(render(b"", InputFormat::Png).is_err());
    }

    #[test]
    fn rejects_mismatched_declared_format() {
        let png_source = {
            let mut out = Vec::new();
            image::DynamicImage::ImageRgb8(RgbImage::new(200, 200))
                .write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Png)
                .unwrap();
            out
        };
        // Declared JPEG, actual PNG: the decoder refuses, which is the point of trusting magic bytes.
        assert!(render(&png_source, InputFormat::Jpeg).is_err());
        assert_eq!(read_dimensions(&png_source).unwrap(), (200, 200));
    }

    #[test]
    fn parses_orientation_from_a_synthetic_exif_block() {
        // Minimal JPEG: SOI + APP1(Exif, IFD0 with orientation=6) + SOS terminator.
        let mut exif = Vec::new();
        exif.extend_from_slice(b"Exif\0\0");
        exif.extend_from_slice(b"II*\0"); // little endian
        exif.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset
        exif.extend_from_slice(&1u16.to_le_bytes()); // one entry
        exif.extend_from_slice(&0x0112u16.to_le_bytes()); // orientation tag
        exif.extend_from_slice(&3u16.to_le_bytes()); // SHORT
        exif.extend_from_slice(&1u32.to_le_bytes()); // count
        exif.extend_from_slice(&[6, 0, 0, 0]); // value = rotate 90 CW
        exif.extend_from_slice(&0u32.to_le_bytes()); // next IFD
        let mut segment = Vec::new();
        segment.extend_from_slice(&(exif.len() as u16 + 2).to_be_bytes());
        segment.extend_from_slice(&exif);

        let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE1];
        bytes.extend_from_slice(&segment);
        bytes.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02]);
        assert_eq!(jpeg_orientation(&bytes), Some(6));
        assert_eq!(jpeg_orientation(&[0xFF, 0xD8, 0xFF, 0xDA]), None);
        assert_eq!(jpeg_orientation(b"not jpeg"), None);
    }

    #[test]
    fn orientation_transforms_are_applied() {
        let source = RgbImage::from_fn(120, 60, |x, y| {
            if x < 10 && y < 10 {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 0])
            }
        });
        let image = image::DynamicImage::ImageRgb8(source);
        assert_eq!(apply_orientation(image.clone(), None).width(), 120);
        let rotated = apply_orientation(image.clone(), Some(6));
        assert_eq!((rotated.width(), rotated.height()), (60, 120));
        assert_eq!(apply_orientation(image.clone(), Some(3)).width(), 120);
        assert_eq!(apply_orientation(image, Some(1)).height(), 60);
    }
}
