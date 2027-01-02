//! Opening a raster and reading rectangles of it.

use crate::Georeference;
use crate::georeference::{TAG_GEO_KEYS, TAG_NO_DATA, TAG_PIXEL_SCALE, TAG_TIEPOINT};
use std::fmt;
use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;
use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;

/// Why a raster could not be opened or read.
#[derive(Debug)]
pub enum RasterError {
    /// The file could not be opened; the text says why.
    Io(String),
    /// The file is not a TIFF this crate can read; the text says why.
    Format(String),
    /// The file has no usable placement on the Earth.
    NotGeoreferenced,
    /// The rectangle asked for is not inside the raster.
    OutOfBounds,
}

impl fmt::Display for RasterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(why) => write!(f, "raster file could not be opened: {why}"),
            Self::Format(why) => write!(f, "raster file could not be read: {why}"),
            Self::NotGeoreferenced => {
                write!(f, "raster file does not say where it is on the Earth")
            }
            Self::OutOfBounds => write!(f, "the rectangle is outside the raster"),
        }
    }
}

impl std::error::Error for RasterError {}

impl From<tiff::TiffError> for RasterError {
    fn from(error: tiff::TiffError) -> Self {
        Self::Format(error.to_string())
    }
}

/// How much wider than asked for the pixels of a copy may be, as a share: a picture is halved to
/// whole pixels.
const COPY_SLACK: f64 = 0.01;

/// A rectangle of pixel values.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    /// The number of columns.
    pub width: u32,
    /// The number of rows.
    pub height: u32,
    /// The number of values per pixel.
    pub bands: u32,
    /// The values, row by row from the top, the bands of a pixel together.
    pub values: Vec<f32>,
}

impl Grid {
    /// The value of one band of one pixel, or `None` outside the grid.
    pub fn get(&self, column: u32, row: u32, band: u32) -> Option<f32> {
        if column >= self.width || row >= self.height || band >= self.bands {
            return None;
        }
        let index = (row as usize * self.width as usize + column as usize) * self.bands as usize
            + band as usize;
        self.values.get(index).copied()
    }
}

/// What a raster is read from: a file, or anything else that can be read at any place in it.
pub trait Source: Read + Seek {}
impl<T: Read + Seek> Source for T {}

/// An open georeferenced TIFF.
pub struct GeoRaster {
    decoder: Decoder<Box<dyn Source>>,
    width: u32,
    height: u32,
    bands: u32,
    georeference: Georeference,
    no_data: Option<f32>,
}

impl fmt::Debug for GeoRaster {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeoRaster")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bands", &self.bands)
            .field("georeference", &self.georeference)
            .field("no_data", &self.no_data)
            .finish_non_exhaustive()
    }
}

/// Converts one decoded chunk to 32-bit floats.
fn to_f32(chunk: DecodingResult) -> Result<Vec<f32>, RasterError> {
    Ok(match chunk {
        DecodingResult::U8(values) => values.into_iter().map(f32::from).collect(),
        DecodingResult::U16(values) => values.into_iter().map(f32::from).collect(),
        DecodingResult::I8(values) => values.into_iter().map(f32::from).collect(),
        DecodingResult::I16(values) => values.into_iter().map(f32::from).collect(),
        DecodingResult::U32(values) => values.into_iter().map(|value| value as f32).collect(),
        DecodingResult::I32(values) => values.into_iter().map(|value| value as f32).collect(),
        DecodingResult::F32(values) => values,
        DecodingResult::F64(values) => values.into_iter().map(|value| value as f32).collect(),
        _ => {
            return Err(RasterError::Format(
                "the sample type is not supported".to_owned(),
            ));
        }
    })
}

impl GeoRaster {
    /// Opens a raster and reads its size and placement. Pixel data is read
    /// only when asked for.
    pub fn open(path: &Path) -> Result<Self, RasterError> {
        let file = File::open(path)
            .map_err(|error| RasterError::Io(format!("{}: {error}", path.display())))?;
        Self::of(Box::new(BufReader::new(file)))
    }

    /// Opens a raster that is not a file on this machine.
    pub fn of(source: Box<dyn Source>) -> Result<Self, RasterError> {
        let mut decoder = Decoder::new(source)?.with_limits(Limits::unlimited());
        let (width, height) = decoder.dimensions()?;
        let bands = decoder
            .find_tag_unsigned::<u32>(Tag::SamplesPerPixel)?
            .unwrap_or(1);
        if decoder
            .find_tag_unsigned::<u32>(Tag::PlanarConfiguration)?
            .unwrap_or(1)
            != 1
        {
            return Err(RasterError::Format(
                "bands stored in separate planes are not supported".to_owned(),
            ));
        }
        let scale = decoder
            .get_tag_f64_vec(Tag::Unknown(TAG_PIXEL_SCALE))
            .map_err(|_| RasterError::NotGeoreferenced)?;
        let tiepoint = decoder
            .get_tag_f64_vec(Tag::Unknown(TAG_TIEPOINT))
            .map_err(|_| RasterError::NotGeoreferenced)?;
        let geo_keys = decoder
            .get_tag_u16_vec(Tag::Unknown(TAG_GEO_KEYS))
            .unwrap_or_default();
        let georeference = Georeference::from_tags(&scale, &tiepoint, &geo_keys)
            .ok_or(RasterError::NotGeoreferenced)?;
        let no_data = decoder
            .get_tag_ascii_string(Tag::Unknown(TAG_NO_DATA))
            .ok()
            .and_then(|text| text.trim().trim_end_matches('\0').parse::<f32>().ok());
        Ok(Self {
            decoder,
            width,
            height,
            bands,
            georeference,
            no_data,
        })
    }

    /// Goes over to the smallest of the copies that the file has of itself whose pixels are no
    /// wider than `pixel` map units, if it has one. Files for reading over a network have them.
    pub fn coarsen_to(&mut self, pixel: f64) -> Result<(), RasterError> {
        let full = (self.width, self.height, self.georeference);
        let mut best = (0, self.width, self.height);
        let mut index = 0;
        while self.decoder.more_images() {
            index += 1;
            self.decoder.seek_to_image(index)?;
            let (width, height) = self.decoder.dimensions()?;
            let wide = full.2.pixel_width * f64::from(full.0) / f64::from(width.max(1));
            // A file may have other pictures in it too, such as a mask.
            let is_copy = full.0.div_ceil(width.max(1)) == full.1.div_ceil(height.max(1));
            if is_copy && width < best.1 && wide <= pixel * (1.0 + COPY_SLACK) {
                best = (index, width, height);
            }
        }
        self.decoder.seek_to_image(best.0)?;
        (self.width, self.height) = (best.1, best.2);
        self.georeference.pixel_width =
            full.2.pixel_width * f64::from(full.0) / f64::from(self.width);
        self.georeference.pixel_height =
            full.2.pixel_height * f64::from(full.1) / f64::from(self.height);
        Ok(())
    }

    /// The number of columns.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The number of rows.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The number of values per pixel.
    pub fn bands(&self) -> u32 {
        self.bands
    }

    /// Where the raster is on the Earth.
    pub fn georeference(&self) -> Georeference {
        self.georeference
    }

    /// The value that marks a pixel with no data, when the file names one.
    pub fn no_data(&self) -> Option<f32> {
        self.no_data
    }

    /// Reads a rectangle of pixels: `width` columns starting at `column`,
    /// `height` rows starting at `row`.
    pub fn read_window(
        &mut self,
        column: u32,
        row: u32,
        width: u32,
        height: u32,
    ) -> Result<Grid, RasterError> {
        let right = column
            .checked_add(width)
            .filter(|right| *right <= self.width)
            .ok_or(RasterError::OutOfBounds)?;
        let bottom = row
            .checked_add(height)
            .filter(|bottom| *bottom <= self.height)
            .ok_or(RasterError::OutOfBounds)?;
        if width == 0 || height == 0 {
            return Err(RasterError::OutOfBounds);
        }
        let bands = self.bands as usize;
        let mut values = vec![0.0_f32; width as usize * height as usize * bands];
        let (chunk_width, chunk_height) = self.decoder.chunk_dimensions();
        if chunk_width == 0 || chunk_height == 0 {
            return Err(RasterError::Format(
                "the file reports empty chunks".to_owned(),
            ));
        }
        let chunks_across = self.width.div_ceil(chunk_width);
        for chunk_row in row / chunk_height..=(bottom - 1) / chunk_height {
            for chunk_column in column / chunk_width..=(right - 1) / chunk_width {
                let index = chunk_row * chunks_across + chunk_column;
                let (data_width, data_height) = self.decoder.chunk_data_dimensions(index);
                let chunk = to_f32(self.decoder.read_chunk(index)?)?;
                let (chunk_left, chunk_top) =
                    (chunk_column * chunk_width, chunk_row * chunk_height);
                // The part of this chunk that lies inside the rectangle.
                let from_column = column.max(chunk_left);
                let to_column = right.min(chunk_left + data_width);
                let from_row = row.max(chunk_top);
                let to_row = bottom.min(chunk_top + data_height);
                if from_column >= to_column {
                    continue;
                }
                let run = (to_column - from_column) as usize * bands;
                for source_row in from_row..to_row {
                    let source = ((source_row - chunk_top) as usize * data_width as usize
                        + (from_column - chunk_left) as usize)
                        * bands;
                    let target = ((source_row - row) as usize * width as usize
                        + (from_column - column) as usize)
                        * bands;
                    let (Some(from), Some(to)) = (
                        chunk.get(source..source + run),
                        values.get_mut(target..target + run),
                    ) else {
                        return Err(RasterError::Format(
                            "a chunk is smaller than the file says".to_owned(),
                        ));
                    };
                    to.copy_from_slice(from);
                }
            }
        }
        Ok(Grid {
            width,
            height,
            bands: self.bands,
            values,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tiff::encoder::TiffEncoder;
    use tiff::encoder::colortype::Gray32Float;

    /// A file of 8 by 4 pixels of 2 m, with copies of 4 by 2 and of 2 by 1 pixels and a mask.
    fn with_copies() -> Box<dyn Source> {
        let mut file = Cursor::new(Vec::new());
        let mut encoder = TiffEncoder::new(&mut file).unwrap();
        for (width, height, value) in [(8, 4, 1.0), (4, 2, 2.0), (4, 4, 9.0), (2, 1, 3.0)] {
            let mut image = encoder.new_image::<Gray32Float>(width, height).unwrap();
            if value == 1.0 {
                let tags = image.encoder();
                tags.write_tag(Tag::Unknown(TAG_PIXEL_SCALE), &[2.0_f64, 2.0, 0.0][..])
                    .unwrap();
                let tie = [0.0_f64, 0.0, 0.0, 100.0, 500.0, 0.0];
                tags.write_tag(Tag::Unknown(TAG_TIEPOINT), &tie[..])
                    .unwrap();
            }
            image
                .write_data(&vec![value; (width * height) as usize])
                .unwrap();
        }
        file.set_position(0);
        Box::new(file)
    }

    #[test]
    fn a_smaller_copy_of_a_raster_lies_where_the_raster_does() {
        for (pixel, width, value) in [(1.0, 8, 1.0), (4.0, 4, 2.0), (7.0, 4, 2.0), (8.0, 2, 3.0)] {
            let mut raster = GeoRaster::of(with_copies()).unwrap();
            raster.coarsen_to(pixel).unwrap();
            assert_eq!(
                (raster.width(), raster.height()),
                (width, width / 2),
                "{pixel}"
            );
            let placement = raster.georeference();
            assert_eq!((placement.left, placement.top), (100.0, 500.0));
            let end = placement.map_of(f64::from(width), f64::from(width / 2));
            assert_eq!(end, (116.0, 492.0));
            let grid = raster.read_window(0, 0, width, width / 2).unwrap();
            assert!(grid.values.iter().all(|it| *it == value), "{pixel}");
        }
    }
}
