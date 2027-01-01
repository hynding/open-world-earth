use super::*;
use earth_models_gltf::{GltfModels, Picture, write_model};
use flate2::Compression;
use flate2::write::GzEncoder;
use ow_conformance::check_import;
use ow_geo::Geodetic;
use ow_math::{DVec3, Transform, Vec3};
use ow_null::{MemorySource, NullCodec};
use ow_port_import::{Around, ImportAsk, ImportPort, Imported};
use ow_port_models::{ModelData, ModelLimits, ModelNode, ModelPrimitive};
use ow_port_render::MeshData;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::sync::Arc;

type Files = BTreeMap<String, Vec<u8>>;

fn files<const N: usize>(all: [(&str, Vec<u8>); N]) -> Files {
    all.map(|(name, bytes)| (name.to_owned(), bytes)).into()
}

fn whole() -> ImportAsk {
    ImportAsk {
        limits: ModelLimits {
            max_vertices: 100_000,
            max_texture_size: 256,
            max_textures: 8,
            max_materials: 16,
            max_nodes: 64,
            blocks: None,
        },
        ..ImportAsk::default()
    }
}

fn import(port: &dyn ImportPort, files: &Files, name: &str, ask: &ImportAsk) -> Imported {
    port.import(&MemorySource(files.clone()), name, ask)
        .unwrap()
}

/// Where corners are, lowest and highest, in the whole model.
fn ends(model: &ModelData) -> (DVec3, DVec3) {
    let placed = model.nodes.iter().enumerate().flat_map(|(at, node)| {
        let mut moved = node.local_transform.translation;
        let mut on = node.parent;
        while let Some(parent) = on {
            assert!(parent < at);
            moved += model.nodes[parent].local_transform.translation;
            on = model.nodes[parent].parent;
        }
        let meshes = node.primitives.iter().map(|it| &it.mesh);
        meshes
            .flat_map(|mesh| &mesh.positions)
            .map(move |it| moved + Vec3::from_array(*it).as_dvec3())
    });
    let many = DVec3::splat(f64::INFINITY);
    placed.fold((many, -many), |(low, high), at| (low.min(at), high.max(at)))
}

/// The volume inside all faces, which is that of a solid only if all of them
/// look out of it.
fn volume(model: &ModelData) -> f64 {
    let mut volume = 0.0;
    let all = model.nodes.iter();
    let all = all.flat_map(|node| node.primitives.iter().map(move |it| (node, &it.mesh)));
    for (node, mesh) in all {
        // From the ground, on which the floors lie that are left out.
        let foot = DVec3::new(0.0, node.local_transform.translation.y, 0.0);
        let at = |it: u32| foot + Vec3::from_array(mesh.positions[it as usize]).as_dvec3();
        for triangle in mesh.indices.chunks(3) {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(at);
            volume += a.dot(b.cross(c)) / 6.0;
            let way = (b - a).cross(c - a);
            let normal = Vec3::from_array(mesh.normals[triangle[0] as usize]).as_dvec3();
            assert!(way.dot(normal) >= 0.0, "a normal points into the solid");
        }
    }
    volume
}

fn near(a: DVec3, b: DVec3, by: f64) {
    assert!((a - b).length() < by, "{a:?} is not {b:?}");
}

/// The faces of a house of 10 by 8 by 6 m: its walls, its roof and its floor.
const HOUSE: [(&str, [[f64; 3]; 4]); 6] = [
    (
        "GroundSurface",
        [[0., 0., 0.], [0., 8., 0.], [10., 8., 0.], [10., 0., 0.]],
    ),
    (
        "RoofSurface",
        [[0., 0., 6.], [10., 0., 6.], [10., 8., 6.], [0., 8., 6.]],
    ),
    (
        "WallSurface",
        [[0., 0., 0.], [10., 0., 0.], [10., 0., 6.], [0., 0., 6.]],
    ),
    (
        "WallSurface",
        [[10., 0., 0.], [10., 8., 0.], [10., 8., 6.], [10., 0., 6.]],
    ),
    (
        "WallSurface",
        [[10., 8., 0.], [0., 8., 0.], [0., 8., 6.], [10., 8., 6.]],
    ),
    (
        "WallSurface",
        [[0., 8., 0.], [0., 0., 0.], [0., 0., 6.], [0., 8., 6.]],
    ),
];
/// Where it stands: in Berlin, in zone 33 of ETRS89.
const EAST: f64 = 390_000.0;
const NORTH: f64 = 5_820_000.0;

fn city_gml() -> Vec<u8> {
    let mut faces = String::new();
    for (kind, ring) in HOUSE {
        let corners = ring.iter().chain(&ring[..1]);
        let corners = corners.map(|[x, y, z]| format!("{} {} {}", EAST + x, NORTH + y, 35.0 + z));
        let corners: Vec<String> = corners.collect();
        faces += &format!(
            "<bldg:boundedBy><bldg:{kind}><bldg:lod2MultiSurface><gml:MultiSurface>\
             <gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>{}\
             </gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember>\
             </gml:MultiSurface></bldg:lod2MultiSurface></bldg:{kind}></bldg:boundedBy>\n",
            corners.join(" ")
        );
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <core:CityModel xmlns:core=\"c\" xmlns:gml=\"g\" xmlns:bldg=\"b\" xmlns:veg=\"v\">\
         <gml:boundedBy><gml:Envelope srsName=\"urn:ogc:def:crs:EPSG::25833\" srsDimension=\"3\">\
         </gml:Envelope></gml:boundedBy>\n\
         <core:cityObjectMember><bldg:Building gml:id=\"house-1\">\
         <gml:name>Town hall</gml:name>\n{faces}</bldg:Building></core:cityObjectMember>\
         <core:cityObjectMember><veg:PlantCover/></core:cityObjectMember>\
         <core:cityObjectMember><veg:SolitaryVegetationObject><x/>\
         </veg:SolitaryVegetationObject></core:cityObjectMember></core:CityModel>"
    )
    .into_bytes()
}

fn city_json() -> Vec<u8> {
    let mut vertices = Vec::new();
    let mut shell = Vec::new();
    for (_, ring) in HOUSE {
        let first = vertices.len();
        vertices.extend(ring.map(|[x, y, z]| format!("[{},{},{}]", x * 1e3, y * 1e3, z * 1e3)));
        shell.push(format!(
            "[[{},{},{},{}]]",
            first,
            first + 1,
            first + 2,
            first + 3
        ));
    }
    format!(
        "{{\"type\":\"CityJSON\",\"version\":\"2.0\",\
         \"transform\":{{\"scale\":[0.001,0.001,0.001],\"translate\":[{EAST},{NORTH},35]}},\
         \"metadata\":{{\"referenceSystem\":\"https://www.opengis.net/def/crs/EPSG/0/25833\",\
         \"title\":\"A small town\"}},\
         \"CityObjects\":{{\"house\":{{\"type\":\"Building\",\"children\":[\"part\"]}},\
         \"part\":{{\"type\":\"BuildingPart\",\"parents\":[\"house\"],\"geometry\":[\
         {{\"type\":\"Solid\",\"lod\":\"2.2\",\"boundaries\":[[{}]],\"semantics\":{{\
         \"surfaces\":[{{\"type\":\"GroundSurface\"}},{{\"type\":\"RoofSurface\"}},\
         {{\"type\":\"WallSurface\"}}],\"values\":[[0,1,2,2,2,2]]}}}}]}},\
         \"tree\":{{\"type\":\"SolitaryVegetationObject\"}}}},\
         \"vertices\":[{}]}}",
        shell.join(","),
        vertices.join(",")
    )
    .into_bytes()
}

#[test]
fn a_house_out_of_a_city_register_stands_where_it_is() {
    for (name, bytes) in [("town.gml", city_gml()), ("town.city.json", city_json())] {
        let files = files([(name, bytes)]);
        let made = import(&CityModels, &files, name, &whole());
        let at = made.origin.unwrap();
        // By the formulas for the projection: 52.5199 N, 13.3790 E or so.
        assert!((at.latitude_deg - 52.52).abs() < 0.01, "{name}: {at:?}");
        assert!((at.longitude_deg - 13.38).abs() < 0.01, "{name}: {at:?}");
        let (low, high) = ends(&made.model);
        // The grid's north is turned against the real one by 1.3 degrees here.
        near(high - low, DVec3::new(10.2, 6.0, 8.25), 0.15);
        assert!(low.y.abs() < 0.01, "{name}: it floats at {}", low.y);
        // All its walls and its roof look outwards. The floor may be left out.
        assert!(
            volume(&made.model) > 150.0,
            "{name}: {}",
            volume(&made.model)
        );
        assert!(
            made.notes
                .iter()
                .any(|it| it.contains("SolitaryVegetationObject"))
        );
        let meshes = made.model.nodes.iter().flat_map(|it| &it.primitives);
        let colors = meshes.flat_map(|it| &it.mesh.colors);
        let colors: BTreeSet<_> = colors.map(|it| it.map(f32::to_bits)).collect();
        assert!(colors.len() >= 2, "{name}: roof and walls are one");

        // Farther away than that there is nothing.
        let mut ask = whole();
        ask.around = Some(Around {
            latitude_deg: at.latitude_deg + 0.01,
            longitude_deg: at.longitude_deg,
            within_m: 500.0,
        });
        let none = import(&CityModels, &files, name, &ask);
        assert!(none.model.nodes.iter().all(|it| it.primitives.is_empty()));
        ask.around = ask.around.map(|it| Around {
            within_m: 2_000.0,
            ..it
        });
        let south = ends(&import(&CityModels, &files, name, &ask).model);
        assert!((south.0.z - 1_113.0).abs() < 10.0, "{:?}", south.0);

        check_import(&CityModels, name, &files)
            .into_result()
            .unwrap();
    }
}

#[test]
fn a_city_in_an_unknown_system_has_no_place_of_its_own() {
    let text = String::from_utf8(city_gml()).unwrap();
    let text = text.replace("EPSG::25833", "EPSG::1999999");
    let files = files([("town.gml", text.into_bytes())]);
    let made = import(&CityModels, &files, "town.gml", &whole());
    assert!(made.origin.is_none());
    let (low, high) = ends(&made.model);
    near(high - low, DVec3::new(10.0, 6.0, 8.0), 1e-3);
    assert!(made.notes.iter().any(|it| it.contains("1999999")));
}

/// A glTF of a box of 4 by 2 by 6 m that stands on the ground, Y up.
fn a_box() -> Vec<u8> {
    let mut mesh = MeshData::default();
    for (normal, right, up) in [
        (Vec3::X, -Vec3::Z, Vec3::Y),
        (-Vec3::X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, -Vec3::Z),
        (-Vec3::Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (-Vec3::Z, -Vec3::X, Vec3::Y),
    ] {
        let first = mesh.positions.len() as u32;
        for (r, u) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let at = normal + right * r + up * u;
            mesh.positions.push([at.x * 2.0, at.y + 1.0, at.z * 3.0]);
            mesh.normals.push(normal.to_array());
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|it| first + it));
    }
    let model = ModelData {
        nodes: vec![ModelNode {
            name: "box".to_owned(),
            local_transform: Transform::IDENTITY,
            primitives: vec![ModelPrimitive {
                mesh,
                ..ModelPrimitive::default()
            }],
            ..ModelNode::default()
        }],
        ..ModelData::default()
    };
    let no_pictures = |_: &_| -> Result<Picture, String> { Err("none".to_owned()) };
    write_model(&model, &no_pictures).unwrap()
}

/// A tile of 3D Tiles 1.0 round a glTF.
fn b3dm(model: &[u8]) -> Vec<u8> {
    let mut table = b"{\"BATCH_LENGTH\":0}".to_vec();
    while !(28 + table.len()).is_multiple_of(8) {
        table.push(b' ');
    }
    let mut tile = b"b3dm".to_vec();
    for number in [1, 28 + table.len() + model.len(), table.len(), 0, 0, 0] {
        tile.extend((number as u32).to_le_bytes());
    }
    tile.extend(table);
    tile.extend(model);
    tile
}

/// A tileset at a place in Santa Monica: a coarse tile of both halves, and a
/// fine one for each, 100 m apart.
fn tileset() -> (Files, Geodetic) {
    let place = Geodetic::from_degrees(34.0, -118.5, 20.0);
    let (sin_lat, cos_lat) = 34.0_f64.to_radians().sin_cos();
    let (sin_lon, cos_lon) = (-118.5_f64).to_radians().sin_cos();
    let at = place.to_ecef();
    let matrix = [
        [-sin_lon, cos_lon, 0.0, 0.0],
        [-sin_lat * cos_lon, -sin_lat * sin_lon, cos_lat, 0.0],
        [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat, 0.0],
        [at.x, at.y, at.z, 1.0],
    ];
    let fine = |file: &str, east: f64| {
        format!(
            "{{\"boundingVolume\":{{\"sphere\":[0,0,0,5]}},\"geometricError\":0,\
             \"transform\":[1,0,0,0,0,1,0,0,0,0,1,0,{east},0,0,1],\
             \"content\":{{\"uri\":\"{file}\"}}}}"
        )
    };
    let set = format!(
        "{{\"asset\":{{\"version\":\"1.0\",\"copyright\":\"A survey\"}},\"geometricError\":100,\
         \"root\":{{\"refine\":\"REPLACE\",\"geometricError\":50,\"transform\":{:?},\
         \"boundingVolume\":{{\"box\":[50,0,0,60,0,0,0,10,0,0,0,5]}},\
         \"content\":{{\"uri\":\"tiles/coarse.b3dm\"}},\"children\":[{},{}]}}}}",
        matrix.concat(),
        fine("tiles/west.b3dm", 0.0),
        fine("more/east.json", 100.0)
    );
    let more = "{\"asset\":{\"version\":\"1.1\"},\"geometricError\":1,\"root\":{\
                \"boundingVolume\":{\"sphere\":[0,0,0,5]},\"geometricError\":0,\
                \"content\":{\"uri\":\"../tiles/east.glb\"}}}";
    let files = files([
        ("tileset.json", set.into_bytes()),
        ("more/east.json", more.as_bytes().to_vec()),
        ("tiles/coarse.b3dm", b3dm(&a_box())),
        ("tiles/west.b3dm", b3dm(&a_box())),
        ("tiles/east.glb", a_box()),
    ]);
    (files, place)
}

#[test]
fn tiles_stand_where_the_tileset_says() {
    let port = TileSets::new(Arc::new(GltfModels::new(Arc::new(NullCodec))));
    let (files, place) = tileset();
    let made = import(&port, &files, "tileset.json", &whole());
    assert_eq!(made.credits, ["A survey"]);
    let at = made.origin.unwrap();
    assert!((at.latitude_deg - place.latitude_deg()).abs() < 1e-6);
    let (low, high) = ends(&made.model);
    // Two boxes 100 m apart, upright, 4 m wide to the east and 6 m to the north.
    near(high - low, DVec3::new(104.0, 2.0, 6.0), 0.01);
    assert!((volume(&made.model) - 96.0).abs() < 0.1);

    // Coarse enough, one tile stands for both.
    let coarse = ImportAsk {
        detail_m: 60.0,
        ..whole()
    };
    let made = import(&port, &files, "tileset.json", &coarse);
    let (low, high) = ends(&made.model);
    near(high - low, DVec3::new(4.0, 2.0, 6.0), 0.01);

    // Of the part round the east one only that is there.
    let east = ImportAsk {
        around: Some(Around {
            latitude_deg: 34.0,
            longitude_deg: -118.5 + 100.0 / 92_385.0,
            within_m: 30.0,
        }),
        ..whole()
    };
    let (low, high) = ends(&import(&port, &files, "tileset.json", &east).model);
    near((low + high) * 0.5, DVec3::new(0.0, low.y + 1.0, 0.0), 0.5);
    near(high - low, DVec3::new(4.0, 2.0, 6.0), 0.01);

    check_import(&port, "tileset.json", &files)
        .into_result()
        .unwrap();
}

#[test]
fn tilesets_lead_nowhere_else() {
    let port = TileSets::new(Arc::new(GltfModels::new(Arc::new(NullCodec))));
    for address in [
        "../secret.glb",
        "https://example.com/a.glb",
        "/etc/passwd",
        "tileset.json",
    ] {
        let set = format!(
            "{{\"asset\":{{\"version\":\"1.0\"}},\"root\":{{\"geometricError\":0,\
             \"content\":{{\"uri\":\"{address}\"}}}}}}"
        );
        let files = files([("tileset.json", set.into_bytes()), ("secret.glb", a_box())]);
        let files = MemorySource(files);
        assert!(
            port.import(&files, "tileset.json", &whole()).is_err(),
            "{address}"
        );
    }
}

#[test]
fn models_that_are_gltf_come_as_they_are() {
    let port = GltfFiles::new(Arc::new(GltfModels::new(Arc::new(NullCodec))));
    let files = files([("box.glb", a_box())]);
    let made = import(&port, &files, "box.glb", &whole());
    let (low, high) = ends(&made.model);
    near(high - low, DVec3::new(4.0, 2.0, 6.0), 0.01);
    assert_eq!(
        made.model
            .nodes
            .iter()
            .filter(|it| it.parent.is_none())
            .count(),
        1
    );
    check_import(&port, "box.glb", &files)
        .into_result()
        .unwrap();
}

fn number(mut it: u64, out: &mut Vec<u8>) {
    while it > 0x7f {
        out.push(it as u8 | 0x80);
        it >>= 7;
    }
    out.push(it as u8);
}

fn field(name: u64, bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    number(name << 3 | 2, &mut out);
    number(bytes.len() as u64, &mut out);
    out.extend(bytes);
    out
}

/// A vector tile with one building: a square of 400 steps with a yard of 200.
fn map_tile() -> Vec<u8> {
    let mut shape = Vec::new();
    let turn = |it: i64| (it << 1 ^ it >> 63) as u64;
    for it in [
        9,
        turn(1_000),
        turn(1_000),
        26,
        turn(400),
        0,
        0,
        turn(400),
        turn(-400),
        0,
        15,
        // From the last corner, and the other way round.
        9,
        turn(100),
        turn(-300),
        26,
        0,
        turn(200),
        turn(200),
        0,
        0,
        turn(-200),
        15,
    ] {
        number(it, &mut shape);
    }
    let mut feature = field(2, &[0, 0, 1, 1]);
    feature.extend([3 << 3, 3]);
    feature.extend(field(4, &shape));
    let mut height = vec![3 << 3 | 1];
    height.extend(25.5_f64.to_le_bytes());
    let mut layer = vec![15 << 3, 2];
    layer.extend(field(1, b"buildings"));
    layer.extend(field(2, &feature));
    layer.extend([field(3, b"height"), field(3, b"name")].concat());
    layer.extend([field(4, &height), field(4, &field(1, b"Library"))].concat());
    layer.extend([5 << 3, 0x80, 0x20]);
    field(3, &layer)
}

fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut packer = GzEncoder::new(Vec::new(), Compression::fast());
    packer.write_all(bytes).unwrap();
    packer.finish().unwrap()
}

/// A map with one tile, 16/11196/26176 in Santa Monica.
fn map(tile: &[u8]) -> Files {
    let tile = packed(tile);
    let place = crate::pmtiles::Tile {
        level: 16,
        x: 11_196,
        y: 26_176,
    };
    let mut list = vec![1];
    number(place.number(), &mut list);
    list.push(1);
    number(tile.len() as u64, &mut list);
    list.push(1);
    let list = packed(&list);
    let about = packed(b"{\"attribution\":\"<a href='x'>\xc2\xa9 Map makers</a>\"}");
    let mut file = b"PMTiles\x03".to_vec();
    let root = 127_u64;
    let about_at = root + list.len() as u64;
    let tiles = about_at + about.len() as u64;
    for it in [
        root,
        list.len() as u64,
        about_at,
        about.len() as u64,
        tiles,
        0,
        tiles,
    ] {
        file.extend(it.to_le_bytes());
    }
    for it in [tile.len() as u64, 1, 1, 1] {
        file.extend(it.to_le_bytes());
    }
    file.extend([1, 2, 2, 1, 16, 16]);
    for degrees in [-118.499, 34.015, -118.492, 34.019] {
        file.extend(((degrees * 1e7) as i32).to_le_bytes());
    }
    file.resize(127, 0);
    for part in [list, about, tile] {
        file.extend(part);
    }
    files([("map.pmtiles", file)])
}

#[test]
fn buildings_of_a_web_map_stand_up() {
    let files = map(&map_tile());
    let made = import(&MapTiles, &files, "map.pmtiles", &whole());
    assert_eq!(made.credits, ["© Map makers"]);
    // A tile of level 16 is 611.5 m wide at the equator and 507 here.
    let (low, high) = ends(&made.model);
    let side = 400.0 / 4_096.0 * 611.5 * 34.017_f64.to_radians().cos();
    near(high - low, DVec3::new(side, 25.5, side), 0.3);
    let solid = side * side * 25.5 * 0.75;
    let found = volume(&made.model);
    // There is no floor to it, which adds nothing where the origin is on it.
    assert!(
        (found / solid - 1.0).abs() < 0.02,
        "{found} instead of {solid}"
    );

    let far = ImportAsk {
        around: Some(Around {
            latitude_deg: 48.0,
            longitude_deg: 11.0,
            within_m: 200.0,
        }),
        ..whole()
    };
    let source = MemorySource(files.clone());
    assert!(MapTiles.import(&source, "map.pmtiles", &far).is_err());
    check_import(&MapTiles, "map.pmtiles", &files)
        .into_result()
        .unwrap();
}

#[test]
fn tiles_that_lie_are_refused() {
    // What unpacks to far more than it is.
    let bomb = vec![0; 80 * 1024 * 1024];
    let source = MemorySource(map(&bomb));
    assert!(MapTiles.import(&source, "map.pmtiles", &whole()).is_err());
    // Spoiled inside, where the packing would catch it from outside.
    let good = map_tile();
    for at in 0..good.len() {
        for value in [0, 0x7f, 0x80, 0xff] {
            let mut tile = good.clone();
            tile[at] = value;
            let source = MemorySource(map(&tile));
            if let Ok(made) = MapTiles.import(&source, "map.pmtiles", &whole()) {
                let meshes = made.model.nodes.iter().flat_map(|it| &it.primitives);
                assert!(meshes.into_iter().all(|it| it.mesh.validate().is_ok()));
            }
        }
    }
}
