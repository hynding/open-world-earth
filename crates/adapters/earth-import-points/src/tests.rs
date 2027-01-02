use super::*;
use las::point::{Classification, Format};
use las::{Builder, Color, Point, Transform, Vector, Writer};
use ow_conformance::check_import;
use ow_null::MemorySource;
use ow_port_import::Around;
use ow_port_models::{ModelData, ModelLimits};
use std::collections::BTreeMap;

/// Where the town stands: in Santa Monica, in zone 11 of UTM.
const EAST: f64 = 361_000.0;
const NORTH: f64 = 3_764_000.0;
const WORDS: &str = "COMPD_CS[\"NAD83 / UTM zone 11N + NAVD88\",PROJCS[\"NAD83 / UTM zone 11N\",\
    GEOGCS[\"NAD83\",AUTHORITY[\"EPSG\",\"4269\"]],UNIT[\"metre\",1],\
    AUTHORITY[\"EPSG\",\"26911\"]],VERT_CS[\"NAVD88\",AUTHORITY[\"EPSG\",\"5703\"]]]";

/// A cloud: a house of 12 by 8 m and 6 m high on ground at 30 m, a tree beside
/// it and a bird. Whether it is packed, and whether it says what is what.
fn town(is_packed: bool, says: bool) -> Vec<u8> {
    let mut builder = Builder::from((1, 4));
    builder.point_format = Format::new(7).unwrap();
    builder.point_format.is_compressed = is_packed;
    let steps = |offset: f64| Transform {
        scale: 0.01,
        offset,
    };
    builder.transforms = Vector {
        x: steps(EAST),
        y: steps(NORTH),
        z: steps(0.0),
    };
    let mut header = builder.into_header().unwrap();
    header.set_wkt_crs(WORDS.as_bytes().to_vec()).unwrap();
    let mut writer = Writer::new(Cursor::new(Vec::new()), header).unwrap();
    let mut add = |x: f64, y: f64, z: f64, kind: u8, color: [u16; 3]| {
        let kind = Classification::new(if says { kind } else { 1 }).unwrap();
        let point = Point {
            x: EAST + x,
            y: NORTH + y,
            z,
            classification: kind,
            color: Some(Color::new(color[0], color[1], color[2])),
            gps_time: Some(0.0),
            return_number: 1,
            number_of_returns: 1,
            ..Point::default()
        };
        writer.write_point(point).unwrap();
    };
    for column in 0..80 {
        for row in 0..60 {
            let (x, y) = (f64::from(column) * 0.5 + 0.25, f64::from(row) * 0.5 + 0.25);
            let is_house = (10.0..22.0).contains(&x) && (10.0..18.0).contains(&y);
            if is_house {
                add(x, y, 36.0, 6, [200, 60, 40]);
            } else {
                add(x, y, 30.0, 2, [90, 90, 90]);
            }
        }
    }
    add(30.25, 20.25, 38.0, 5, [20, 120, 20]);
    add(5.25, 5.25, 31.0, 6, [90, 90, 90]);
    if says {
        add(15.25, 15.25, 300.0, 18, [0, 0, 0]);
    }
    writer.close().unwrap();
    writer.into_inner().unwrap().into_inner()
}

fn ask() -> ImportAsk {
    ImportAsk {
        limits: ModelLimits {
            max_vertices: 100_000,
            max_texture_size: 64,
            max_textures: 1,
            max_materials: 4,
            max_nodes: 64,
            blocks: None,
        },
        ..ImportAsk::default()
    }
}

fn import(bytes: Vec<u8>, ask: &ImportAsk) -> Result<Imported, ModelError> {
    PointClouds.import(&MemorySource::one("town.laz", &bytes), "town.laz", ask)
}

/// Where corners are, lowest and highest.
fn ends(model: &ModelData) -> (DVec3, DVec3) {
    let many = DVec3::splat(f64::INFINITY);
    let corners = model.nodes.iter().flat_map(|node| {
        let at = node.local_transform.translation;
        let meshes = node.primitives.iter().flat_map(|it| &it.mesh.positions);
        meshes.map(move |it| at + ow_math::Vec3::from_array(*it).as_dvec3())
    });
    corners.fold((many, -many), |(low, high), at| (low.min(at), high.max(at)))
}

#[test]
fn a_house_comes_out_of_what_a_laser_saw() {
    for is_packed in [false, true] {
        let made = import(town(is_packed, true), &ask()).unwrap();
        // Zone 11 is round 117 degrees west, and this 139 km west of that.
        let at = made.origin.unwrap();
        assert!((at.latitude_deg - 34.008).abs() < 0.01, "{at:?}");
        assert!((at.longitude_deg + 118.505).abs() < 0.01, "{at:?}");
        // One house, without the tree, the bird and what is too small.
        assert_eq!(made.model.nodes.len(), 1);
        let (low, high) = ends(&made.model);
        let size = high - low;
        assert!((size.x - 12.0).abs() < 1.5, "{size:?}");
        assert!((size.z - 8.0).abs() < 1.5, "{size:?}");
        assert!((size.y - 6.0).abs() < 0.3, "{size:?}");
        assert!(low.y.abs() < 0.3, "it stands at {}", low.y);
        let colors = &made.model.nodes[0].primitives[0].mesh.colors;
        assert!(colors.iter().all(|it| it[0] > it[1] * 3.0), "it is not red");
        // Faces look the way their normals do.
        let mesh = &made.model.nodes[0].primitives[0].mesh;
        for triangle in mesh.indices.chunks(3) {
            let at = |it: usize| ow_math::Vec3::from_array(mesh.positions[triangle[it] as usize]);
            let way = (at(1) - at(0)).cross(at(2) - at(0));
            let normal = ow_math::Vec3::from_array(mesh.normals[triangle[0] as usize]);
            assert!(way.dot(normal) > 0.0);
        }
    }
}

#[test]
fn points_that_say_nothing_are_one_surface() {
    let made = import(town(true, false), &ask()).unwrap();
    assert_eq!(made.model.nodes.len(), 1);
    let (low, high) = ends(&made.model);
    let size = high - low;
    assert!(
        (size.x - 40.0).abs() < 2.5 && (size.y - 8.0).abs() < 0.3,
        "{size:?}"
    );
    assert!(made.notes.iter().any(|it| it.contains("one surface")));
    // Only what is round the house.
    let at = made.origin.unwrap();
    let near = ImportAsk {
        around: Some(Around {
            latitude_deg: at.latitude_deg,
            longitude_deg: at.longitude_deg,
            within_m: 5.0,
        }),
        ..ask()
    };
    let (low, high) = ends(&import(town(true, false), &near).unwrap().model);
    assert!((high - low).x <= 12.0);
}

#[test]
fn spoiled_clouds_do_no_harm() {
    for (name, is_packed) in [("town.las", false), ("town.laz", true)] {
        let files = BTreeMap::from([(name.to_owned(), town(is_packed, true))]);
        check_import(&PointClouds, name, &files)
            .into_result()
            .unwrap();
    }
    // The head says the most, so every part of it is spoiled.
    let good = town(true, true);
    for at in 0..375.min(good.len()) {
        for value in [0, 0x7f, 0xff] {
            let mut bytes = good.clone();
            bytes[at] = value;
            let _ = import(bytes, &ask());
        }
    }
}

#[test]
fn each_point_is_given_with_what_the_laser_said_of_it() {
    for is_packed in [false, true] {
        let mut found = Vec::new();
        each_return(town(is_packed, true), &mut |it| found.push(it)).unwrap();
        assert_eq!(found.len(), 80 * 60 + 3);
        let first = found[0];
        assert!((first.x - EAST - 0.25).abs() < 0.01 && (first.y - NORTH - 0.25).abs() < 0.01);
        assert!((first.z - 30.0).abs() < 0.01);
        assert_eq!((first.kind, first.echoes, first.seconds), (2, 1, 0.0));
        assert!(found.iter().any(|it| it.kind == 18 && it.z > 299.0));
    }
}

#[test]
fn a_spoiled_cloud_is_refused_or_ends_early() {
    let good = town(true, true);
    assert!(each_return(good[..200].to_vec(), &mut |_| {}).is_err());
    assert!(each_return(b"not a cloud".to_vec(), &mut |_| {}).is_err());
    for at in 0..375 {
        let mut bytes = good.clone();
        bytes[at] = 0xff;
        let mut many = 0;
        // Whatever it says, nothing falls over.
        let _ = each_return(bytes, &mut |_| many += 1);
        assert!(many <= 80 * 60 + 3, "{at}");
    }
}
