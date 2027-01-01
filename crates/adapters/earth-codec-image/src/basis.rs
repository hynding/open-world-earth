//! KTX2 pictures in Basis Universal, which one file holds for every graphics
//! card: read into the blocks a card takes, or into plain pixels.

use basisu::{DecodeFlags, Error, SourceFormat, TargetFormat, Transcoder};
use ow_port_codec::{CodecError, PictureAsk};
use ow_port_render::{BlockFormat, TextureData, TextureFormat};

/// The bytes that every KTX2 file begins with.
const BEGINS: &[u8] = b"\xabKTX 20\xbb\r\n\x1a\n";
/// Where in the file the number of its smaller copies is, in bytes.
const LEVEL_COUNT_AT: usize = 40;
/// Where the places of them begin, in bytes.
const LEVELS_AT: usize = 80;
/// How long the place of one is: where it is, how long, and how long once
/// unpacked, in bytes.
const LEVEL_BYTES: usize = 24;
/// The most bytes that four by four pixels take in the file once unpacked.
const MOST_BLOCK_BYTES: u64 = 16;
/// The most smaller copies a file may say it has.
const MOST_LEVELS: u32 = 16;

/// Whether a file is a KTX2 picture.
pub(crate) fn is_one(bytes: &[u8]) -> bool {
    bytes.starts_with(BEGINS)
}

fn refused(error: Error) -> CodecError {
    match error {
        Error::ImageTooLarge => CodecError::LimitExceeded(format!("{error:?}")),
        other => CodecError::Malformed {
            line: 0,
            message: format!("{other:?}"),
        },
    }
}

fn number_at<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at.checked_add(N)?)?.try_into().ok()
}

/// Refuses a file that says some copy of the picture unpacks to more than a
/// picture of its size can take: a few bytes can be made to unpack to a great
/// many.
fn check_unpacked_sizes(bytes: &[u8], width: u32, height: u32) -> Result<(), CodecError> {
    let cut_short = || CodecError::Malformed {
        line: 0,
        message: "the file is cut short".to_owned(),
    };
    let levels = number_at(bytes, LEVEL_COUNT_AT).map_or(0, u32::from_le_bytes);
    for level in 0..levels.clamp(1, MOST_LEVELS) {
        let at = LEVELS_AT + level as usize * LEVEL_BYTES + 16;
        let unpacked = number_at(bytes, at)
            .map(u64::from_le_bytes)
            .ok_or_else(cut_short)?;
        let blocks = |side: u32| u64::from((side >> level).max(1).div_ceil(4));
        if unpacked > blocks(width) * blocks(height) * MOST_BLOCK_BYTES {
            return Err(CodecError::LimitExceeded(
                "the picture unpacks to more than it can take".to_owned(),
            ));
        }
    }
    Ok(())
}

/// Reads a KTX2 picture.
pub(crate) fn decode(bytes: &[u8], ask: PictureAsk) -> Result<TextureData, CodecError> {
    // Only the first lines of the file are read until the sizes are known.
    let side = |at| number_at(bytes, at).map_or(0, u32::from_le_bytes);
    let (width, height) = (side(20), side(24));
    if width == 0 || height == 0 {
        return Err(CodecError::UnsupportedFormat(
            "KTX2 files that are no flat picture".to_owned(),
        ));
    }
    if width > ask.max_size || height > ask.max_size {
        return Err(CodecError::LimitExceeded(format!(
            "the picture is {width}x{height} and {} is the most",
            ask.max_size
        )));
    }
    check_unpacked_sizes(bytes, width, height)?;
    let file = Transcoder::new(bytes).map_err(refused)?;
    if !matches!(
        file.source_format(),
        SourceFormat::Etc1s | SourceFormat::UastcLdr
    ) {
        return Err(CodecError::UnsupportedFormat(
            "KTX2 files in neither ETC1S nor UASTC".to_owned(),
        ));
    }
    if file.is_video() || file.layer_count() > 1 || file.face_count() > 1 {
        return Err(CodecError::UnsupportedFormat(
            "KTX2 files of several pictures".to_owned(),
        ));
    }
    let has_all_copies = file.level_count() == width.max(height).ilog2() + 1;
    if let Some(format) = ask.blocks
        && !file.has_alpha()
        && has_all_copies
        && width.is_multiple_of(4)
        && height.is_multiple_of(4)
    {
        let target = match format {
            BlockFormat::Bc1 => TargetFormat::Bc1Rgb,
            // What an older ETC1 holds is the same in ETC2.
            BlockFormat::Etc2 => TargetFormat::Etc1Rgb,
        };
        let mut pixels = Vec::new();
        for level in 0..file.level_count() {
            let copy = file.transcode(level, target, DecodeFlags::BC1_FORBID_THREE_COLOR_BLOCKS);
            pixels.extend(copy.map_err(refused)?);
        }
        return Ok(TextureData {
            width,
            height,
            format: TextureFormat::Blocks(format),
            pixels,
            repeat: false,
        });
    }
    let pixels = file
        .transcode(0, TargetFormat::Rgba32, DecodeFlags::NONE)
        .map_err(refused)?;
    Ok(TextureData {
        width,
        height,
        format: TextureFormat::Rgba8Srgb,
        pixels,
        repeat: false,
    })
}
