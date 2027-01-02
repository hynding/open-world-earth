//! Reading shapes stored as well-known binary.

/// A position as longitude then latitude, in degrees.
pub type Position = (f64, f64);

/// A shape from a map table.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// One position.
    Point(Position),
    /// Lines, each a run of positions. A single line is a list of one.
    Lines(Vec<Vec<Position>>),
    /// Areas, each a list of rings: the outline first, then any holes.
    Areas(Vec<Vec<Vec<Position>>>),
}

/// The most positions, rings or parts one shape may claim, which bounds
/// what damaged bytes can make the reader hold.
const MAX_COUNT: u32 = 4_000_000;
/// How deeply collections may nest.
const MAX_DEPTH: u8 = 4;

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let slice = self.bytes.get(self.at..self.at.checked_add(N)?)?;
        self.at += N;
        slice.try_into().ok()
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|[byte]| byte)
    }

    fn u32(&mut self, little: bool) -> Option<u32> {
        self.take::<4>().map(|bytes| {
            if little {
                u32::from_le_bytes(bytes)
            } else {
                u32::from_be_bytes(bytes)
            }
        })
    }

    fn f64(&mut self, little: bool) -> Option<f64> {
        self.take::<8>().map(|bytes| {
            if little {
                f64::from_le_bytes(bytes)
            } else {
                f64::from_be_bytes(bytes)
            }
        })
    }

    fn count(&mut self, little: bool) -> Option<usize> {
        let count = self.u32(little)?;
        (count <= MAX_COUNT).then_some(count as usize)
    }

    fn position(&mut self, little: bool, extra: usize) -> Option<Position> {
        let x = self.f64(little)?;
        let y = self.f64(little)?;
        for _ in 0..extra {
            self.f64(little)?;
        }
        Some((x, y))
    }

    fn positions(&mut self, little: bool, extra: usize) -> Option<Vec<Position>> {
        let count = self.count(little)?;
        // Each position takes at least 16 bytes, so a count the bytes
        // cannot hold is refused before anything is reserved.
        if count > self.bytes.len().saturating_sub(self.at) / 16 {
            return None;
        }
        (0..count).map(|_| self.position(little, extra)).collect()
    }

    fn rings(&mut self, little: bool, extra: usize) -> Option<Vec<Vec<Position>>> {
        let count = self.count(little)?;
        if count > self.bytes.len().saturating_sub(self.at) / 4 {
            return None;
        }
        (0..count).map(|_| self.positions(little, extra)).collect()
    }

    fn shape(&mut self, depth: u8) -> Option<Shape> {
        if depth > MAX_DEPTH {
            return None;
        }
        let little = match self.u8()? {
            0 => false,
            1 => true,
            _ => return None,
        };
        let code = self.u32(little)?;
        // Heights and measures are stored either as thousands in the type
        // code or as flag bits; both are skipped.
        let flags = code >> 29;
        let extra_from_flags = (flags & 0b100 != 0) as usize + (flags & 0b010 != 0) as usize;
        if flags & 0b001 != 0 {
            self.u32(little)?;
        }
        let code = code & 0x1FFF_FFFF;
        let extra = extra_from_flags
            + match code / 1000 {
                1 | 2 => 1,
                3 => 2,
                _ => 0,
            };
        match code % 1000 {
            1 => self.position(little, extra).map(Shape::Point),
            2 => Some(Shape::Lines(vec![self.positions(little, extra)?])),
            3 => Some(Shape::Areas(vec![self.rings(little, extra)?])),
            4..=7 => {
                let count = self.count(little)?;
                let (mut lines, mut areas, mut point) = (Vec::new(), Vec::new(), None);
                for _ in 0..count {
                    match self.shape(depth + 1)? {
                        Shape::Point(position) => point = point.or(Some(position)),
                        Shape::Lines(more) => lines.extend(more),
                        Shape::Areas(more) => areas.extend(more),
                    }
                }
                if !areas.is_empty() {
                    Some(Shape::Areas(areas))
                } else if !lines.is_empty() {
                    Some(Shape::Lines(lines))
                } else {
                    point.map(Shape::Point)
                }
            }
            _ => None,
        }
    }
}

/// Reads a shape. `None` when the bytes are not a shape this reader knows.
/// A collection of mixed kinds keeps its areas, or else its lines, or else
/// its first point.
pub fn read(bytes: &[u8]) -> Option<Shape> {
    Reader { bytes, at: 0 }.shape(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(little: bool, x: f64, y: f64) -> Vec<u8> {
        let mut bytes = vec![u8::from(little)];
        if little {
            bytes.extend(1_u32.to_le_bytes());
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
        } else {
            bytes.extend(1_u32.to_be_bytes());
            bytes.extend(x.to_be_bytes());
            bytes.extend(y.to_be_bytes());
        }
        bytes
    }

    #[test]
    fn points_read_in_either_byte_order() {
        assert_eq!(
            read(&point(true, -118.5, 34.0)),
            Some(Shape::Point((-118.5, 34.0)))
        );
        assert_eq!(
            read(&point(false, -118.5, 34.0)),
            Some(Shape::Point((-118.5, 34.0)))
        );
    }

    #[test]
    fn an_area_keeps_its_rings_and_many_areas_are_gathered() {
        let mut area = vec![1];
        area.extend(3_u32.to_le_bytes());
        area.extend(1_u32.to_le_bytes());
        area.extend(4_u32.to_le_bytes());
        for (x, y) in [(0.0_f64, 0.0_f64), (1.0, 0.0), (1.0, 1.0), (0.0, 0.0)] {
            area.extend(x.to_le_bytes());
            area.extend(y.to_le_bytes());
        }
        let Some(Shape::Areas(areas)) = read(&area) else {
            panic!("not an area");
        };
        assert_eq!(areas[0][0].len(), 4);

        let mut many = vec![1];
        many.extend(6_u32.to_le_bytes());
        many.extend(2_u32.to_le_bytes());
        many.extend(&area);
        many.extend(&area);
        let Some(Shape::Areas(areas)) = read(&many) else {
            panic!("not areas");
        };
        assert_eq!(areas.len(), 2);
    }

    #[test]
    fn damaged_bytes_are_refused() {
        let good = point(true, 1.0, 2.0);
        for cut in 0..good.len() {
            assert_eq!(read(&good[..cut]), None, "cut at {cut}");
        }
        let mut huge = vec![1];
        huge.extend(2_u32.to_le_bytes());
        huge.extend(3_000_000_u32.to_le_bytes());
        assert_eq!(read(&huge), None);
        assert_eq!(read(&[7, 0, 0, 0, 0]), None);
    }
}
