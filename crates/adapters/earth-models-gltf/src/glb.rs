//! The container of a binary glTF file: its text and its numbers.

use crate::malformed;
use ow_port_models::ModelError;

/// What the part of a file with its text goes by.
const TEXT: [u8; 4] = *b"JSON";
/// What the part with its numbers goes by.
const NUMBERS: [u8; 4] = *b"BIN\0";

/// How long the head of a file is, in bytes, and that of a part of it.
const HEAD_BYTES: usize = 12;
const PART_HEAD_BYTES: usize = 8;

fn length(bytes: &[u8], at: usize) -> Option<usize> {
    let number = bytes.get(at..at.checked_add(4)?)?.try_into().ok()?;
    usize::try_from(u32::from_le_bytes(number)).ok()
}

/// The text and the numbers of a file.
pub(crate) fn split(bytes: &[u8]) -> Result<(&[u8], &[u8]), ModelError> {
    if !bytes.starts_with(b"glTF") {
        return Err(malformed("it is not binary glTF"));
    }
    if length(bytes, 4) != Some(2) {
        return Err(ModelError::Unsupported(
            "versions of glTF other than 2".to_owned(),
        ));
    }
    let cut_short = || malformed("the file is cut short");
    let all = length(bytes, 8).ok_or_else(cut_short)?;
    let mut rest = bytes.get(HEAD_BYTES..all).ok_or_else(cut_short)?;
    let (mut text, mut numbers) = (None, None);
    while !rest.is_empty() {
        let long = length(rest, 0).ok_or_else(cut_short)?;
        let kind = rest.get(4..PART_HEAD_BYTES).ok_or_else(cut_short)?;
        let end = long.checked_add(PART_HEAD_BYTES).ok_or_else(cut_short)?;
        let part = rest.get(PART_HEAD_BYTES..end).ok_or_else(cut_short)?;
        if kind == TEXT {
            text = text.or(Some(part));
        } else if kind == NUMBERS {
            numbers = numbers.or(Some(part));
        }
        rest = rest.get(end..).unwrap_or_default();
    }
    let text = text.ok_or_else(|| malformed("there is no text in it"))?;
    Ok((text, numbers.unwrap_or_default()))
}

/// Puts a text and numbers together into a file.
pub(crate) fn join(text: &str, numbers: &[u8]) -> Result<Vec<u8>, ModelError> {
    let padded = |long: usize| long.next_multiple_of(4);
    let (text_long, numbers_long) = (padded(text.len()), padded(numbers.len()));
    let all = HEAD_BYTES + 2 * PART_HEAD_BYTES + text_long + numbers_long;
    let written = |long: usize| {
        u32::try_from(long)
            .map(u32::to_le_bytes)
            .map_err(|_| ModelError::TooLarge("more than 4 GB".to_owned()))
    };
    let mut bytes = Vec::with_capacity(all);
    bytes.extend(b"glTF");
    bytes.extend(2_u32.to_le_bytes());
    bytes.extend(written(all)?);
    bytes.extend(written(text_long)?);
    bytes.extend(TEXT);
    bytes.extend(text.as_bytes());
    bytes.resize(HEAD_BYTES + PART_HEAD_BYTES + text_long, b' ');
    bytes.extend(written(numbers_long)?);
    bytes.extend(NUMBERS);
    bytes.extend(numbers);
    bytes.resize(all, 0);
    Ok(bytes)
}
