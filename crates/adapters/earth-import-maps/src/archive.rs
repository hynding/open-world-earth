//! Files inside zip archives, in which map makers hand out their data.

use crate::{malformed, too_large};
use flate2::read::DeflateDecoder;
use ow_port_models::ModelError;
use std::io::Read;

/// The marks before the end of the list of files, before each line of it and before each file.
const END: [u8; 4] = *b"PK\x05\x06";
const LINE: [u8; 4] = *b"PK\x01\x02";
const FILE: [u8; 4] = *b"PK\x03\x04";
/// How many bytes each of them has before its words.
const END_BYTES: usize = 22;
const LINE_BYTES: usize = 46;
const FILE_BYTES: usize = 30;
/// The longest remark that may follow the end of the list, in bytes.
const MOST_REMARK: usize = 65_535;
/// The ways of packing that are read: none at all, and deflate.
const STORED: usize = 0;
const DEFLATED: usize = 8;

/// The number of so many bytes at a place, the lowest first.
fn number(bytes: &[u8], at: usize, long: usize) -> Option<usize> {
    let part = bytes.get(at..at.checked_add(long)?)?;
    Some(
        part.iter()
            .rev()
            .fold(0, |sum, byte| sum << 8 | usize::from(*byte)),
    )
}

/// The first file of a zip archive whose name ends as asked, unpacked. One that is more than
/// `most` bytes long is refused.
pub fn file_in_zip(archive: &[u8], ending: &str, most: usize) -> Result<Vec<u8>, ModelError> {
    let cut_short = || malformed("the archive is cut short");
    let from = archive.len().saturating_sub(END_BYTES + MOST_REMARK);
    let tail = archive.get(from..).unwrap_or_default();
    let end = (tail.windows(END.len()).rposition(|mark| *mark == END))
        .ok_or_else(|| malformed("no zip archive"))?;
    let count = number(tail, end + 10, 2).ok_or_else(cut_short)?;
    let mut line = number(tail, end + 16, 4).ok_or_else(cut_short)?;
    for _ in 0..count {
        let of = |at: usize, long: usize| number(archive, line + at, long).ok_or_else(cut_short);
        if archive.get(line..line + LINE.len()) != Some(LINE.as_slice()) {
            return Err(malformed("the archive's list of files is spoiled"));
        }
        let (way, packed, unpacked) = (of(10, 2)?, of(20, 4)?, of(24, 4)?);
        let (name, extra, remark) = (of(28, 2)?, of(30, 2)?, of(32, 2)?);
        let begins = of(42, 4)?;
        let words =
            (archive.get(line + LINE_BYTES..line + LINE_BYTES + name)).ok_or_else(cut_short)?;
        line += LINE_BYTES + name + extra + remark;
        if !words.ends_with(ending.as_bytes()) {
            continue;
        }
        if unpacked > most {
            return Err(too_large(format!("a file of {unpacked} bytes")));
        }
        if archive.get(begins..begins + FILE.len()) != Some(FILE.as_slice()) {
            return Err(malformed("a file of the archive is not where it should be"));
        }
        let before = |at| number(archive, begins + at, 2).ok_or_else(cut_short);
        let data = begins + FILE_BYTES + before(26)? + before(28)?;
        let data = archive.get(data..data + packed).ok_or_else(cut_short)?;
        let file = match way {
            STORED => data.to_vec(),
            DEFLATED => {
                let mut file = Vec::with_capacity(unpacked);
                DeflateDecoder::new(data)
                    .take(unpacked as u64 + 1)
                    .read_to_end(&mut file)
                    .map_err(|error| malformed(format!("it does not unpack: {error}")))?;
                file
            }
            other => {
                let why = format!("zip archives packed in way {other}");
                return Err(ModelError::Unsupported(why));
            }
        };
        if file.len() != unpacked {
            return Err(malformed("a file unpacks to another length than it should"));
        }
        return Ok(file);
    }
    Err(malformed(format!("the archive has no file {ending}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use std::io::Write;

    /// An archive of files, each packed or not.
    fn zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let (mut bytes, mut list) = (Vec::new(), Vec::new());
        for (name, data, is_packed) in files {
            let packed = if *is_packed {
                let mut packer = DeflateEncoder::new(Vec::new(), Compression::fast());
                packer.write_all(data).unwrap();
                packer.finish().unwrap()
            } else {
                data.to_vec()
            };
            let begins = bytes.len() as u32;
            let mut facts = vec![if *is_packed { 8 } else { 0 }, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            facts.extend((packed.len() as u32).to_le_bytes());
            facts.extend((data.len() as u32).to_le_bytes());
            facts.extend((name.len() as u16).to_le_bytes());
            facts.extend([0, 0]);
            bytes.extend(FILE);
            bytes.extend([20, 0, 0, 0]);
            bytes.extend(&facts);
            bytes.extend(name.as_bytes());
            bytes.extend(&packed);
            list.extend(LINE);
            list.extend([20, 0, 20, 0, 0, 0]);
            list.extend(&facts);
            list.extend([0; 10]);
            list.extend(begins.to_le_bytes());
            list.extend(name.as_bytes());
        }
        let begins = bytes.len() as u32;
        bytes.extend(&list);
        bytes.extend(END);
        bytes.extend([0; 4]);
        bytes.extend([(files.len() as u16).to_le_bytes(); 2].concat());
        bytes.extend((list.len() as u32).to_le_bytes());
        bytes.extend(begins.to_le_bytes());
        bytes.extend(b"\x05\0a map");
        bytes
    }

    #[test]
    fn files_are_found_by_how_their_names_end() {
        let long = b"rock over rock ".repeat(99);
        let archive = zip(&[("read.me", b"words", false), ("maps/doc.kml", &long, true)]);
        assert_eq!(file_in_zip(&archive, ".me", 99).unwrap(), b"words");
        assert_eq!(file_in_zip(&archive, "doc.kml", 9_999).unwrap(), long);
        assert!(file_in_zip(&archive, ".kmz", 99).is_err());
        assert!(matches!(
            file_in_zip(&archive, ".kml", 99),
            Err(ModelError::TooLarge(_))
        ));
    }

    #[test]
    fn a_spoiled_archive_is_refused_without_panicking() {
        let archive = zip(&[("a.kml", b"some words that are here", true)]);
        for cut in 0..archive.len() - 7 {
            assert!(file_in_zip(&archive[..cut], ".kml", 999).is_err());
        }
        for at in 0..archive.len() {
            let mut spoiled = archive.clone();
            spoiled[at] ^= 0xFF;
            let _ = file_in_zip(&spoiled, ".kml", 999);
        }
    }
}
