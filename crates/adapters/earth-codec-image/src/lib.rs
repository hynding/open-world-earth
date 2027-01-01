//! Image decoding and encoding behind the `image` and `basisu` libraries.
//!
//! [`ImageCodec`] is a codec port adapter: it decodes PNG, JPEG and KTX2
//! pictures into textures, and handles structured data the same way the null
//! codec does. The free functions encode pictures, which only the data pipeline
//! needs. No type from either library appears in this crate's interface.

mod basis;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageReader, Limits};
use ow_null::NullCodec;
use ow_port_codec::{CodecError, CodecPort, DataFormat, PictureAsk, Value};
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
        if basis::is_one(bytes) {
            let blocks = None;
            return basis::decode(bytes, PictureAsk { max_size, blocks });
        }
        let picture = decode(bytes, max_size)?.into_rgba8();
        Ok(TextureData {
            width: picture.width(),
            height: picture.height(),
            format: TextureFormat::Rgba8Srgb,
            pixels: picture.into_raw(),
            repeat: false,
        })
    }

    fn decode_picture(&self, bytes: &[u8], ask: PictureAsk) -> Result<TextureData, CodecError> {
        if basis::is_one(bytes) {
            return basis::decode(bytes, ask);
        }
        self.decode_image(bytes, ask.max_size)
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

/// The least that a picture without holes is long for it to become a JPEG, in
/// pixels: a smaller one loses more by it than it wins.
const LEAST_FOR_JPEG: usize = 64 * 64;
/// How good such a JPEG is, 1 to 100.
const TEXTURE_QUALITY: u8 = 88;

/// A picture for a model, no wider or taller than `max_size` pixels: each
/// halving takes the middle of four pixels. Gives the bytes of a file, and what
/// kind it is. `is_exact` says that every pixel is to stay what it is.
pub fn encode_texture(
    picture: &TextureData,
    max_size: u32,
    is_exact: bool,
) -> Result<(Vec<u8>, &'static str), CodecError> {
    let is_plain = matches!(
        picture.format,
        TextureFormat::Rgba8Srgb | TextureFormat::Rgba8Linear
    );
    picture.validate().map_err(|error| CodecError::Malformed {
        line: 0,
        message: error.to_string(),
    })?;
    if !is_plain {
        return Err(CodecError::UnsupportedFormat(
            "pictures in blocks, to be written anew".to_owned(),
        ));
    }
    let (mut width, mut height) = (picture.width as usize, picture.height as usize);
    let mut pixels = picture.pixels.clone();
    while width.max(height) > max_size.max(1) as usize {
        let (half_width, half_height) = ((width / 2).max(1), (height / 2).max(1));
        let mut smaller = Vec::with_capacity(half_width * half_height * 4);
        for y in 0..half_height {
            for x in 0..half_width {
                let across = [x * 2, (x * 2 + 1).min(width - 1)];
                let down = [y * 2, (y * 2 + 1).min(height - 1)];
                let four = down.map(|y| across.map(|x| (y * width + x) * 4));
                let pixel =
                    |at: usize, part: usize| u32::from(pixels.get(at + part).copied().unwrap_or(0));
                let four = [four[0][0], four[0][1], four[1][0], four[1][1]];
                let solid: u32 = four.iter().map(|at| pixel(*at, 3)).sum();
                for part in 0..3 {
                    // What is not seen lends no colour to what is beside it.
                    let sum: u32 = if solid == 0 {
                        four.iter().map(|at| pixel(*at, part) * 255).sum()
                    } else {
                        (four.iter())
                            .map(|at| pixel(*at, part) * pixel(*at, 3))
                            .sum()
                    };
                    let whole = if solid == 0 { 4 * 255 } else { solid };
                    smaller.push(((sum + whole / 2) / whole) as u8);
                }
                smaller.push(((solid + 2) / 4) as u8);
            }
        }
        (width, height, pixels) = (half_width, half_height, smaller);
    }
    let (columns, rows) = (width as u32, height as u32);
    let (fours, _) = pixels.as_chunks::<4>();
    let mut bytes = Vec::new();
    if fours.iter().any(|[.., solid]| *solid < u8::MAX) {
        PngEncoder::new(&mut bytes)
            .write_image(&pixels, columns, rows, ExtendedColorType::Rgba8)
            .map_err(failed)?;
        return Ok((bytes, "image/png"));
    }
    let picture = RgbImage {
        width: columns,
        height: rows,
        pixels: fours.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]).collect(),
    };
    if is_exact || width * height < LEAST_FOR_JPEG {
        return Ok((encode_png(&picture)?, "image/png"));
    }
    Ok((encode_jpeg(&picture, TEXTURE_QUALITY)?, "image/jpeg"))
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
    use ow_port_render::BlockFormat;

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
    fn textures_become_smaller_without_taking_on_what_is_not_seen() {
        // Red beside what is not seen and green, which must not show.
        let red_and_holes = TextureData {
            width: 4,
            height: 2,
            format: TextureFormat::Rgba8Srgb,
            pixels: [[200, 0, 0, 255], [0, 255, 0, 0]].repeat(4).concat(),
            repeat: false,
        };
        let (bytes, kind) = encode_texture(&red_and_holes, 2, false).unwrap();
        assert_eq!(kind, "image/png");
        let small = ImageCodec.decode_image(&bytes, 16).unwrap();
        assert_eq!((small.width, small.height), (2, 1));
        assert_eq!(small.pixels, [200, 0, 0, 128, 200, 0, 0, 128]);

        let large = TextureData {
            width: 300,
            height: 200,
            format: TextureFormat::Rgba8Srgb,
            pixels: [120, 130, 140, 255].repeat(300 * 200),
            repeat: true,
        };
        let (bytes, kind) = encode_texture(&large, 256, false).unwrap();
        assert_eq!(kind, "image/jpeg");
        let small = ImageCodec.decode_image(&bytes, 256).unwrap();
        assert_eq!((small.width, small.height), (150, 100));
        assert_eq!(encode_texture(&large, 256, true).unwrap().1, "image/png");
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

    const KTX2: [(&str, &[u8]); 4] = [
        ("etc1s", include_bytes!("files/etc1s.ktx2")),
        ("uastc", include_bytes!("files/uastc.ktx2")),
        ("alpha", include_bytes!("files/alpha.ktx2")),
        ("alone", include_bytes!("files/alone.ktx2")),
    ];

    #[test]
    fn ktx2_pictures_come_out_as_pixels() {
        for (name, file) in KTX2 {
            let picture = ImageCodec.decode_image(file, 64).unwrap();
            picture.validate().unwrap();
            assert_eq!(picture.format, TextureFormat::Rgba8Srgb);
            let (width, height) = (picture.width as usize, picture.height as usize);
            for (number, pixel) in picture.pixels.chunks(4).enumerate() {
                let (x, y) = (number % width, number / width);
                let red = (x * 255 / (width - 1)) as u8;
                let green = (y * 255 / (height - 1)) as u8;
                let is_gone = name == "alpha" && x < width / 2;
                assert!(
                    pixel[0].abs_diff(red) < 40 && pixel[1].abs_diff(green) < 40,
                    "{name} at {x}, {y}: {pixel:?}"
                );
                assert_eq!(pixel[3] < 128, is_gone, "{name} at {x}, {y}");
            }
        }
    }

    #[test]
    fn ktx2_pictures_come_in_blocks_where_they_can() {
        for blocks in [BlockFormat::Bc1, BlockFormat::Etc2] {
            for (name, file) in KTX2 {
                let ask = PictureAsk {
                    max_size: 64,
                    blocks: Some(blocks),
                };
                let picture = ImageCodec.decode_picture(file, ask).unwrap();
                picture.validate().unwrap();
                // Neither what one sees through nor what has no smaller copies.
                let expected = match name {
                    "etc1s" | "uastc" => TextureFormat::Blocks(blocks),
                    _ => TextureFormat::Rgba8Srgb,
                };
                assert_eq!(picture.format, expected, "{name}");
            }
        }
    }

    #[test]
    fn hostile_ktx2_pictures_are_refused() {
        let (_, uastc) = KTX2[1];
        assert!(matches!(
            ImageCodec.decode_image(uastc, 16),
            Err(CodecError::LimitExceeded(_))
        ));
        // One that says it unpacks to two thousand million bytes.
        let mut swollen = uastc.to_vec();
        swollen[96..104].copy_from_slice(&2_000_000_000_u64.to_le_bytes());
        assert!(matches!(
            ImageCodec.decode_image(&swollen, 64),
            Err(CodecError::LimitExceeded(_))
        ));
        let mut random = 0x1234_5678_u32;
        let mut next = move || {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            random as usize
        };
        for (_, file) in KTX2 {
            for long in 0..file.len() {
                assert!(ImageCodec.decode_image(&file[..long], 64).is_err() || long > 80);
            }
            for _ in 0..3_000 {
                let mut bad = file.to_vec();
                for _ in 0..1 + next() % 3 {
                    let at = next() % bad.len();
                    bad[at] = next() as u8;
                }
                let ask = PictureAsk {
                    max_size: 64,
                    blocks: Some(BlockFormat::Bc1),
                };
                if let Ok(picture) = ImageCodec.decode_picture(&bad, ask) {
                    picture.validate().unwrap();
                }
            }
        }
    }

    #[test]
    fn the_codec_port_conforms() {
        ow_conformance::check_codec(&ImageCodec)
            .into_result()
            .unwrap();
    }
}
