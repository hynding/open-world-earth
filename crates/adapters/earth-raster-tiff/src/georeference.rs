//! Where a raster's pixels are on the Earth.

/// The TIFF tag holding the size of a pixel in map units.
pub(crate) const TAG_PIXEL_SCALE: u16 = 33550;
/// The TIFF tag tying one pixel position to one map position.
pub(crate) const TAG_TIEPOINT: u16 = 33922;
/// The TIFF tag holding the directory of GeoTIFF keys.
pub(crate) const TAG_GEO_KEYS: u16 = 34735;
/// The TIFF tag GDAL uses for the value that marks missing data.
pub(crate) const TAG_NO_DATA: u16 = 42113;

/// The GeoTIFF key saying whether a pixel is an area or a point.
const KEY_RASTER_TYPE: u16 = 1025;
/// The GeoTIFF key naming a geographic coordinate system by EPSG code.
const KEY_GEOGRAPHIC_TYPE: u16 = 2048;
/// The GeoTIFF key naming a projected coordinate system by EPSG code.
const KEY_PROJECTED_TYPE: u16 = 3072;
/// The raster type value meaning each pixel's position is its centre.
const RASTER_PIXEL_IS_POINT: u16 = 2;

/// The placement of a raster: an affine map from pixels to map coordinates
/// with no rotation, which is how survey and satellite rasters are delivered.
///
/// Map units are degrees for a geographic system and metres for a projected
/// one. Positions refer to the outer corner of the top-left pixel, whichever
/// way the file itself recorded them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Georeference {
    /// The map x of the left edge of the first column.
    pub left: f64,
    /// The map y of the top edge of the first row.
    pub top: f64,
    /// The width of a pixel, in map units.
    pub pixel_width: f64,
    /// The height of a pixel, in map units. Rows run downwards, so the map y
    /// of row `r` is `top - r * pixel_height`.
    pub pixel_height: f64,
    /// The EPSG code of the coordinate system, when the file names one.
    pub epsg: Option<u32>,
}

impl Georeference {
    /// Builds the placement from the raw tag values.
    pub(crate) fn from_tags(scale: &[f64], tiepoint: &[f64], geo_keys: &[u16]) -> Option<Self> {
        let (pixel_width, pixel_height) = (*scale.first()?, *scale.get(1)?);
        let (column, row, x, y) = (
            *tiepoint.first()?,
            *tiepoint.get(1)?,
            *tiepoint.get(3)?,
            *tiepoint.get(4)?,
        );
        if !(pixel_width > 0.0 && pixel_height > 0.0) {
            return None;
        }
        let mut epsg = None;
        let mut pixel_is_point = false;
        // The directory is a four-number header, then four numbers per key:
        // the key, where its value lives (0 means "right here"), a count and
        // the value.
        for &[id, location, _count, value] in geo_keys.get(4..).unwrap_or(&[]).as_chunks::<4>().0 {
            if location != 0 {
                continue;
            }
            match id {
                KEY_RASTER_TYPE => pixel_is_point = value == RASTER_PIXEL_IS_POINT,
                // The projected system, when present, is the one the pixels
                // are laid out in, so it wins over the geographic one.
                KEY_PROJECTED_TYPE => epsg = Some(u32::from(value)),
                KEY_GEOGRAPHIC_TYPE if epsg.is_none() => epsg = Some(u32::from(value)),
                _ => {}
            }
        }
        // A point raster ties the centre of a pixel; move to its corner.
        let half = if pixel_is_point { 0.5 } else { 0.0 };
        Some(Self {
            left: x - (column + half) * pixel_width,
            top: y + (row + half) * pixel_height,
            pixel_width,
            pixel_height,
            epsg,
        })
    }

    /// The continuous pixel position of a map position: whole numbers fall on
    /// pixel corners, so the centre of the first pixel is (0.5, 0.5).
    pub fn pixel_of(&self, x: f64, y: f64) -> (f64, f64) {
        (
            (x - self.left) / self.pixel_width,
            (self.top - y) / self.pixel_height,
        )
    }

    /// The map position of a continuous pixel position.
    pub fn map_of(&self, column: f64, row: f64) -> (f64, f64) {
        (
            self.left + column * self.pixel_width,
            self.top - row * self.pixel_height,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_rasters_tie_the_corner() {
        let keys = [
            1,
            1,
            0,
            2,
            KEY_RASTER_TYPE,
            0,
            1,
            1,
            KEY_PROJECTED_TYPE,
            0,
            1,
            32611,
        ];
        let placed = Georeference::from_tags(
            &[10.0, 10.0, 0.0],
            &[0.0, 0.0, 0.0, 300_000.0, 3_800_040.0, 0.0],
            &keys,
        )
        .unwrap();
        assert_eq!((placed.left, placed.top), (300_000.0, 3_800_040.0));
        assert_eq!(placed.epsg, Some(32611));
        assert_eq!(placed.pixel_of(300_005.0, 3_800_035.0), (0.5, 0.5));
        assert_eq!(placed.map_of(2.0, 1.0), (300_020.0, 3_800_030.0));
    }

    #[test]
    fn point_rasters_are_shifted_to_the_corner() {
        let keys = [
            1,
            1,
            0,
            2,
            KEY_RASTER_TYPE,
            0,
            1,
            2,
            KEY_GEOGRAPHIC_TYPE,
            0,
            1,
            4269,
        ];
        let placed = Georeference::from_tags(
            &[0.5, 0.25, 0.0],
            &[0.0, 0.0, 0.0, -119.0, 35.0, 0.0],
            &keys,
        )
        .unwrap();
        assert_eq!((placed.left, placed.top), (-119.25, 35.125));
        assert_eq!(placed.epsg, Some(4269));
    }

    #[test]
    fn missing_or_nonsense_tags_give_nothing() {
        assert!(Georeference::from_tags(&[], &[0.0; 6], &[]).is_none());
        assert!(Georeference::from_tags(&[0.0, 1.0], &[0.0; 6], &[]).is_none());
        assert!(Georeference::from_tags(&[1.0, 1.0], &[0.0; 3], &[]).is_none());
    }
}
