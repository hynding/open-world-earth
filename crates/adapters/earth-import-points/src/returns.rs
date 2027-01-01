//! The points of a cloud one by one, with what the laser said of each.

use crate::{AT_ONCE, refused};
use las::Reader;
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// One echo of the laser.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Return {
    /// How far east it is, in the units of the file's coordinate system.
    pub x: f64,
    /// How far north.
    pub y: f64,
    /// How high, in the units of its heights.
    pub z: f64,
    /// What it is, by the numbers of the format: 2 ground, 7 and 18 noise, 9 water, 17 the
    /// deck of a bridge.
    pub kind: u8,
    /// How many echoes the same flash had. Leaves give several, a roof gives one.
    pub echoes: u8,
    /// When it was measured, in seconds as the file counts them; 0 where it does not say.
    pub seconds: f64,
}

/// Calls `take` with each point of a LAS or LAZ file, in the order they are in it. Points at no
/// place are left out.
pub fn each_return(bytes: Vec<u8>, take: &mut dyn FnMut(Return)) -> Result<(), String> {
    catch_unwind(AssertUnwindSafe(|| read(bytes, take)))
        .unwrap_or_else(|_| Err("the library gave up over it".to_owned()))
}

fn read(bytes: Vec<u8>, take: &mut dyn FnMut(Return)) -> Result<(), String> {
    let refused = |error| format!("{:?}", refused(error));
    let mut reader = Reader::new(Cursor::new(bytes)).map_err(refused)?;
    let mut points = reader.read_points(0).map_err(refused)?;
    loop {
        if reader.fill_points(AT_ONCE, &mut points).map_err(refused)? == 0 {
            return Ok(());
        }
        let mut times = points.gps_time();
        let places = points.x().zip(points.y()).zip(points.z());
        let said = points.classification().zip(points.number_of_returns());
        for (((x, y), z), (kind, echoes)) in places.zip(said) {
            let seconds = times.as_mut().and_then(Iterator::next).unwrap_or(0.0);
            if [x, y, z].iter().all(|it| it.is_finite()) {
                take(Return {
                    x,
                    y,
                    z,
                    kind,
                    echoes,
                    seconds,
                });
            }
        }
    }
}
