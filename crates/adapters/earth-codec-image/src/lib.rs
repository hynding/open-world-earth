//! Image decoding and encoding behind the `image` library.
//!
//! [`ImageCodec`] is a codec port adapter: it decodes PNG and JPEG pictures
//! into textures, and handles structured data the same way the null codec
//! does. The free functions encode pictures, which only the data pipeline
//! needs. No type from the image library appears in this crate's interface.

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageReader, Limits};
use ow_null::NullCodec;
use ow_port_codec::{CodecError, CodecPort, DataFormat, Value};
use ow_port_render::{TextureData, TextureFormat};
use std::io::Cursor;

/// The most memory one decoded picture may take, in bytes, whatever size the
/// caller allows. It bounds what a hostile file can make the decoder allocate.
const MAX_DECODE_BYTES: u64 = 512 * 1024 * 1024;

/// A picture as plain red, green and blue bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The pixels, row by row from the top, three bytes each.
    pub pixels: Vec<u8>,
}

/// The codec port adapter for pictures.
#[derive(Debug, Default, Clone, Copy)]
pub struct ImageCodec;

fn failed(error: image::ImageError) -> CodecError {
    match error {
        image::ImageError::Unsupported(what) => CodecError::UnsupportedFormat(what.to_string()),
        image::ImageError::Limits(what) => CodecError::LimitExceeded(what.to_string()),
        other => CodecError::Malformed {
            line: 0,
            message: other.to_string(),
        },
    }
}

/// Decodes a PNG or JPEG, refusing anything wider or taller than `max_size`.
fn decode(bytes: &[u8], max_size: u32) -> Result<DynamicImage, CodecError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| CodecError::Malformed {
            line: 0,
            message: error.to_string(),
        })?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(max_size);
    limits.max_image_height = Some(max_size);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);
    reader.decode().map_err(failed)
}

impl CodecPort for ImageCodec {
    fn data_formats(&self) -> Vec<DataFormat> {
        NullCodec.data_formats()
    }

    fn decode_data(&self, format: DataFormat, bytes: &[u8]) -> Result<Value, CodecError> {
        NullCodec.decode_data(format, bytes)
    }

    fn encode_data(&self, format: DataFormat, value: &Value) -> Result<Vec<u8>, CodecError> {
        NullCodec.encode_data(format, value)
    }

    fn decode_image(&self, bytes: &[u8], max_size: u32) -> Result<TextureData, CodecError> {
        let picture = decode(bytes, max_size)?.into_rgba8();
        Ok(TextureData {
            width: picture.width(),
            height: picture.height(),
            format: TextureFormat::Rgba8Srgb,
            pixels: picture.into_raw(),
            repeat: false,
        })
    }
}

/// Decodes a PNG or JPEG to red, green and blue bytes, refusing anything
/// wider or taller than `max_size` pixels.
pub fn decode_rgb(bytes: &[u8], max_size: u32) -> Result<RgbImage, CodecError> {
    let picture = decode(bytes, max_size)?.into_rgb8();
    Ok(RgbImage {
        width: picture.width(),
        height: picture.height(),
        pixels: picture.into_raw(),
    })
}

fn check_size(picture: &RgbImage) -> Result<(), CodecError> {
    let expected = u64::from(picture.width) * u64::from(picture.height) * 3;
    if picture.width == 0 || picture.height == 0 || picture.pixels.len() as u64 != expected {
        return Err(CodecError::Malformed {
            line: 0,
            message: "the pixel buffer does not match the picture's size".to_owned(),
        });
    }
    Ok(())
}

/// Encodes a picture as a JPEG. `quality` runs from 1 (smallest) to 100 (best).
pub fn encode_jpeg(picture: &RgbImage, quality: u8) -> Result<Vec<u8>, CodecError> {
    check_size(picture)?;
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality.clamp(1, 100))
        .write_image(
            &picture.pixels,
            picture.width,
            picture.height,
            ExtendedColorType::Rgb8,
        )
        .map_err(failed)?;
    Ok(bytes)
}

/// Encodes a picture as a PNG, which keeps every pixel exactly.
pub fn encode_png(picture: &RgbImage) -> Result<Vec<u8>, CodecError> {
    check_size(picture)?;
    let mut bytes = Vec::new();
    PngEncoder::new(&mut bytes)
        .write_image(
            &picture.pixels,
            picture.width,
            picture.height,
            ExtendedColorType::Rgb8,
        )
        .map_err(failed)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(width: u32, height: u32) -> RgbImage {
        let pixels = (0..width * height)
            .flat_map(|index| {
                [
                    (index % width * 255 / width) as u8,
                    (index / width * 255 / height) as u8,
                    90,
                ]
            })
            .collect();
        RgbImage {
            width,
            height,
            pixels,
        }
    }

    #[test]
    fn png_keeps_every_pixel() {
        let picture = gradient(31, 17);
        let bytes = encode_png(&picture).unwrap();
        assert_eq!(decode_rgb(&bytes, 64).unwrap(), picture);
    }

    #[test]
    fn jpeg_keeps_the_picture_closely() {
        let picture = gradient(64, 64);
        let bytes = encode_jpeg(&picture, 90).unwrap();
        let back = decode_rgb(&bytes, 64).unwrap();
        assert_eq!((back.width, back.height), (64, 64));
        let worst = picture
            .pixels
            .iter()
            .zip(&back.pixels)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(worst < 16, "worst channel error {worst}");
        assert!(bytes.len() < picture.pixels.len());
    }

    #[test]
    fn pictures_decode_to_textures_with_four_bytes_a_pixel() {
        let bytes = encode_png(&gradient(8, 4)).unwrap();
        let texture = ImageCodec.decode_image(&bytes, 16).unwrap();
        assert_eq!((texture.width, texture.height), (8, 4));
        assert_eq!(texture.pixels.len(), 8 * 4 * 4);
        assert_eq!(texture.format, TextureFormat::Rgba8Srgb);
        assert!(texture.validate().is_ok());
        assert_eq!(texture.pixels[3], 255);
    }

    #[test]
    fn oversized_and_broken_pictures_are_refused() {
        let bytes = encode_png(&gradient(40, 8)).unwrap();
        assert!(matches!(
            ImageCodec.decode_image(&bytes, 32),
            Err(CodecError::LimitExceeded(_))
        ));
        assert!(ImageCodec.decode_image(b"not a picture", 64).is_err());
        assert!(
            ImageCodec
                .decode_image(&bytes[..bytes.len() / 2], 64)
                .is_err()
        );
        let wrong = RgbImage {
            width: 4,
            height: 4,
            pixels: vec![0; 5],
        };
        assert!(encode_jpeg(&wrong, 80).is_err());
        assert!(encode_png(&wrong).is_err());
    }

    #[test]
    fn the_codec_port_conforms() {
        ow_conformance::check_codec(&ImageCodec)
            .into_result()
            .unwrap();
    }
}
