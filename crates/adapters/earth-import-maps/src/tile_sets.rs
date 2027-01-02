//! Reading 3D Tiles 1.0 and 1.1 from a folder: a tree of tiles, each finer than
//! the one it is on, whose contents are glTF.

use crate::faces::{Ground, along_the_ground};
use crate::{malformed, too_large};
use ow_geo::Geodetic;
use ow_math::{DVec3, Transform, Vec3};
use ow_null::NullCodec;
use ow_port_codec::{CodecPort, DataFormat, Value};
use ow_port_import::{Around, ImportAsk, ImportFormat, ImportPort, Imported, SourceFiles};
use ow_port_models::{ModelData, ModelError, ModelLimits, ModelNode, ModelPort, ModelPrimitive};
use ow_port_render::MeshData;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The longest description of a tileset and the longest tile that is read, in
/// bytes.
const MOST_TEXT_BYTES: usize = 64 * 1024 * 1024;
const MOST_TILE_BYTES: usize = 128 * 1024 * 1024;
/// How deep tiles may be in each other, and how many there may be in all.
const DEEPEST: usize = 48;
const MOST_TILES: usize = 200_000;
/// How many tiles are read at most.
const MOST_CONTENTS: usize = 4_096;
/// How far the surface is from the middle of the Earth, in metres, to tell a place on it from
/// one nobody knows.
const EARTH_RADIUS_M: f64 = 6_371_000.0;
/// How deep tiles may be in a tile that is several.
const DEEPEST_IN_ONE: usize = 4;

/// The import adapter for 3D Tiles, whose tiles a model port reads.
pub struct TileSets {
    models: Arc<dyn ModelPort>,
}

impl TileSets {
    /// An adapter that has the contents of tiles read by `models`.
    pub fn new(models: Arc<dyn ModelPort>) -> Self {
        Self { models }
    }
}

/// What moves and turns a tile, as the columns of a matrix without its last
/// row.
#[derive(Debug, Clone, Copy)]
struct Moved {
    axes: [DVec3; 3],
    at: DVec3,
}

impl Moved {
    const NOT: Self = Self {
        axes: [DVec3::X, DVec3::Y, DVec3::Z],
        at: DVec3::ZERO,
    };

    /// The matrix of a tile, if it has one.
    fn of(tile: &Value) -> Result<Self, ModelError> {
        let Some(numbers) = tile.get("transform").and_then(Value::as_array) else {
            return Ok(Self::NOT);
        };
        let numbers: Option<Vec<f64>> = numbers.iter().map(Value::as_f64).collect();
        let numbers = numbers.unwrap_or_default();
        let column = |at: usize| match numbers.get(at..at + 3) {
            Some([x, y, z]) => Some(DVec3::new(*x, *y, *z)),
            _ => None,
        };
        let all = (|| {
            Some(Self {
                axes: [column(0)?, column(4)?, column(8)?],
                at: column(12)?,
            })
        })();
        all.ok_or_else(|| malformed("a tile is at no place"))
    }

    fn direction(&self, along: DVec3) -> DVec3 {
        let [x, y, z] = self.axes;
        x * along.x + y * along.y + z * along.z
    }

    fn point(&self, at: DVec3) -> DVec3 {
        self.at + self.direction(at)
    }

    /// What is moved by this after something has moved it already.
    fn after(&self, first: &Self) -> Self {
        Self {
            axes: first.axes.map(|axis| self.direction(axis)),
            at: self.point(first.at),
        }
    }

    /// Where a node is on something moved so.
    fn carried(&self, on: &Transform) -> Self {
        let axis = |axis: Vec3, long: f32| (on.rotation.rotate(axis) * long).as_dvec3();
        self.after(&Self {
            axes: [
                axis(Vec3::X, on.scale.x),
                axis(Vec3::Y, on.scale.y),
                axis(Vec3::Z, on.scale.z),
            ],
            at: on.translation,
        })
    }

    /// The largest that anything of one metre becomes.
    fn largest(&self) -> f64 {
        let long = self.axes.map(DVec3::length);
        long.into_iter().fold(0.0, f64::max)
    }

    fn is_mirrored(&self) -> bool {
        let [x, y, z] = self.axes;
        x.cross(y).dot(z) < 0.0
    }
}

/// A ball round all of a tile: its middle and how far it reaches, in metres.
#[derive(Debug, Clone, Copy)]
struct Ball {
    at: DVec3,
    reach: f64,
}

fn numbers<const N: usize>(from: &Value, name: &str) -> Option<[f64; N]> {
    let all = from.get(name)?.as_array()?;
    let mut numbers = [0.0; N];
    for (number, slot) in numbers.iter_mut().enumerate() {
        *slot = all.get(number)?.as_f64()?;
    }
    Some(numbers)
}

fn ball(tile: &Value, moved: &Moved) -> Option<Ball> {
    let volume = tile.get("boundingVolume")?;
    if let Some([west, south, east, north, low, high]) = numbers::<6>(volume, "region") {
        // This one is on the Earth whatever moves the tile.
        let at = |latitude: f64, longitude: f64, height: f64| {
            Geodetic::new(latitude, longitude, height).to_ecef()
        };
        let middle = at(
            (south + north) * 0.5,
            (west + east) * 0.5,
            (low + high) * 0.5,
        );
        let corners = [(south, west), (south, east), (north, west), (north, east)];
        let corners = corners.iter().flat_map(|(latitude, longitude)| {
            [low, high].map(|height| at(*latitude, *longitude, height))
        });
        let reach = corners.map(|it| (it - middle).length()).fold(0.0, f64::max);
        return Some(Ball { at: middle, reach });
    }
    let (at, reach) = if let Some([x, y, z, reach]) = numbers::<4>(volume, "sphere") {
        (DVec3::new(x, y, z), reach)
    } else {
        let all = numbers::<12>(volume, "box")?;
        let (halves, _) = all.as_chunks::<3>();
        let mut halves = halves.iter().map(|[x, y, z]| DVec3::new(*x, *y, *z));
        let at = halves.next()?;
        (at, halves.map(DVec3::length).sum())
    };
    Some(Ball {
        at: moved.point(at),
        reach: reach * moved.largest(),
    })
}

/// A tile whose content is to be read.
#[derive(Debug)]
struct Wanted {
    name: String,
    moved: Moved,
}

/// What a tileset is being read into.
struct Reading<'a> {
    files: &'a dyn SourceFiles,
    ask: &'a ImportAsk,
    /// Where the middle of the part that is wanted is.
    middle: Option<DVec3>,
    wanted: Vec<Wanted>,
    tiles: usize,
    sets: BTreeSet<String>,
    /// A ball round the first tile.
    whole: Option<Ball>,
    credits: BTreeSet<String>,
}

/// The name of a file that one in some folder speaks of.
fn beside(name: &str, address: &str) -> Result<String, ModelError> {
    let address = address.split(['?', '#']).next().unwrap_or_default();
    if address.contains(':') || address.starts_with('/') {
        return Err(ModelError::Unsupported(
            "tiles that are not in the folder of the tileset".to_owned(),
        ));
    }
    let mut parts: Vec<&str> = name.split('/').collect();
    parts.pop();
    for part in address.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(malformed("a tile is outside the folder of the tileset"));
                }
            }
            part => parts.push(part),
        }
    }
    // Spaces are all that programs write in another way.
    Ok(parts.join("/").replace("%20", " "))
}

impl Reading<'_> {
    fn is_near(&self, ball: Option<Ball>) -> bool {
        let (Some(middle), Some(around)) = (self.middle, self.ask.around) else {
            return true;
        };
        // A tile that says nothing may be anywhere.
        ball.is_none_or(|ball| (ball.at - middle).length() <= ball.reach + around.within_m)
    }

    fn set(&mut self, name: &str, moved: Moved, depth: usize) -> Result<(), ModelError> {
        if !self.sets.insert(name.to_owned()) {
            return Err(malformed("a tileset is in itself"));
        }
        let bytes = self.files.whole(name, MOST_TEXT_BYTES)?;
        let text = NullCodec
            .decode_data(DataFormat::Json, &bytes)
            .map_err(|error| malformed(format!("{name} is no tileset: {error}")))?;
        let root = text
            .get("root")
            .ok_or_else(|| malformed(format!("{name} is no tileset")))?;
        let credit = text
            .get("asset")
            .and_then(|it| it.get("copyright")?.as_str());
        self.credits.extend(credit.map(str::to_owned));
        self.tile(root, name, moved, true, depth)
    }

    fn tile(
        &mut self,
        tile: &Value,
        name: &str,
        moved: Moved,
        adds: bool,
        depth: usize,
    ) -> Result<(), ModelError> {
        self.tiles += 1;
        if self.tiles > MOST_TILES || depth > DEEPEST {
            return Err(too_large("too many tiles, or too deep in each other"));
        }
        let moved = moved.after(&Moved::of(tile)?);
        let ball = ball(tile, &moved);
        if self.whole.is_none() {
            self.whole = ball;
        }
        if !self.is_near(ball) {
            return Ok(());
        }
        let adds = match tile.get("refine").and_then(Value::as_str) {
            Some(how) => how.eq_ignore_ascii_case("ADD"),
            None => adds,
        };
        let children = tile.get("children").and_then(Value::as_array);
        let children = children.unwrap_or_default();
        let coarse = tile.get("geometricError").and_then(Value::as_f64);
        let is_fine = coarse.is_some_and(|it| it <= self.ask.detail_m) && self.ask.detail_m > 0.0;
        let goes_on = !children.is_empty() && !is_fine;
        let several = tile.get("contents").and_then(Value::as_array);
        let contents = tile.get("content").into_iter();
        for content in contents.chain(several.unwrap_or_default()) {
            let address = content.get("uri").or_else(|| content.get("url"));
            let Some(address) = address.and_then(Value::as_str) else {
                continue;
            };
            let file = beside(name, address)?;
            if file.to_lowercase().ends_with(".json") {
                // The tiles in it are finer than this one, and not instead.
                self.set(&file, moved, depth + 1)?;
            } else if adds || !goes_on {
                if self.wanted.len() >= MOST_CONTENTS {
                    return Err(too_large(format!(
                        "more than {MOST_CONTENTS} tiles: take a smaller part of it"
                    )));
                }
                self.wanted.push(Wanted { name: file, moved });
            }
        }
        if goes_on {
            for child in children {
                self.tile(child, name, moved, adds, depth + 1)?;
            }
        }
        Ok(())
    }
}

/// The models in the file of a tile, with what moves each.
fn contents(
    bytes: &[u8],
    moved: Moved,
    depth: usize,
    out: &mut Vec<(Vec<u8>, Moved)>,
    others: &mut usize,
) -> Result<(), ModelError> {
    let cut_short = || malformed("a tile is cut short");
    let number = |at: usize| -> Option<usize> {
        let bytes = bytes.get(at..at + 4)?.try_into().ok()?;
        usize::try_from(u32::from_le_bytes(bytes)).ok()
    };
    match bytes.get(..4).unwrap_or_default() {
        b"glTF" => out.push((bytes.to_vec(), moved)),
        b"b3dm" => {
            let long = |at: usize| number(at).ok_or_else(cut_short);
            let (text, numbers) = (long(12)?, long(16)?);
            let start = 28_usize;
            let text_end = start.checked_add(text).ok_or_else(cut_short)?;
            let mut model = text_end.checked_add(numbers).ok_or_else(cut_short)?;
            model = model.checked_add(long(20)?).ok_or_else(cut_short)?;
            model = model.checked_add(long(24)?).ok_or_else(cut_short)?;
            let table = bytes.get(start..text_end).ok_or_else(cut_short)?;
            let mut moved = moved;
            if !table.trim_ascii().is_empty() {
                let table = NullCodec.decode_data(DataFormat::Json, table);
                let table = table.map_err(|error| malformed(format!("a tile: {error}")))?;
                if let Some([x, y, z]) = self::numbers::<3>(&table, "RTC_CENTER") {
                    moved = moved.after(&Moved {
                        at: DVec3::new(x, y, z),
                        ..Moved::NOT
                    });
                }
            }
            let end = long(8)?.min(bytes.len());
            let model = bytes.get(model..end).ok_or_else(cut_short)?;
            out.push((model.to_vec(), moved));
        }
        b"cmpt" if depth < DEEPEST_IN_ONE => {
            let mut at = 16;
            for _ in 0..number(12).ok_or_else(cut_short)? {
                let long = number(at + 8).filter(|long| *long >= 12);
                let end = long.and_then(|long| at.checked_add(long));
                let end = end.ok_or_else(cut_short)?;
                let inner = bytes.get(at..end).ok_or_else(cut_short)?;
                contents(inner, moved, depth + 1, out, others)?;
                at = end;
            }
        }
        // Points, and models that stand in many places.
        b"pnts" | b"i3dm" | b"cmpt" => *others += 1,
        _ => return Err(ModelError::Unsupported("a tile that is no glTF".to_owned())),
    }
    Ok(())
}

/// Puts models together as one, with everything where it is on the ground.
struct Joining {
    limits: ModelLimits,
    model: ModelData,
    vertices: usize,
    indices: usize,
}

impl Joining {
    /// Adds the model of a tile. `place` says where something is on the ground,
    /// and `is_wanted` whether that is in the part that was asked for.
    fn add(
        &mut self,
        name: &str,
        model: ModelData,
        moved: &Moved,
        place: &dyn Fn(DVec3) -> DVec3,
        is_wanted: &dyn Fn(DVec3) -> bool,
    ) -> Result<(), ModelError> {
        // In glTF Y is up, and in tiles Z.
        let upright = moved.after(&Moved {
            axes: [DVec3::X, DVec3::Z, -DVec3::Y],
            at: DVec3::ZERO,
        });
        let first_texture = self.model.textures.len();
        let mut materials: BTreeMap<usize, usize> = BTreeMap::new();
        let mut stands: Vec<Moved> = Vec::with_capacity(model.nodes.len());
        let mut pieces = Vec::new();
        let mut foot = None;
        for node in &model.nodes {
            let on = node.parent.and_then(|at| stands.get(at)).copied();
            let here = on.unwrap_or(upright).carried(&node.local_transform);
            stands.push(here);
            for primitive in &node.primitives {
                let mesh = &primitive.mesh;
                let all: Vec<DVec3> = (mesh.positions.iter())
                    .map(|at| place(here.point(Vec3::from_array(*at).as_dvec3())))
                    .collect();
                if !all.iter().all(|at| at.is_finite()) {
                    return Err(malformed("a tile is at no place"));
                }
                let origin = place(here.at);
                // What points away from a surface goes the way two places on it
                // and the surface itself do, so it is found from where it ends.
                let normals = mesh.normals.iter().map(|normal| {
                    let normal = Vec3::from_array(*normal).as_dvec3();
                    let [x, y, z] = here.axes.map(|axis| place(here.at + axis) - origin);
                    let turned =
                        y.cross(z) * normal.x + z.cross(x) * normal.y + x.cross(y) * normal.z;
                    let turned = if here.is_mirrored() { -turned } else { turned };
                    turned.normalize_or(DVec3::Y).as_vec3().to_array()
                });
                let normals: Vec<[f32; 3]> = normals.collect();
                let (triangles, _) = mesh.indices.as_chunks::<3>();
                let mut order = Vec::with_capacity(mesh.indices.len());
                for [a, b, c] in triangles {
                    let corner = |it: &u32| all.get(*it as usize).copied();
                    let (Some(p), Some(q), Some(r)) = (corner(a), corner(b), corner(c)) else {
                        continue;
                    };
                    if is_wanted((p + q + r) * (1.0 / 3.0)) {
                        let turned = if here.is_mirrored() {
                            [*a, *c, *b]
                        } else {
                            [*a, *b, *c]
                        };
                        order.extend(turned);
                    }
                }
                if order.is_empty() {
                    continue;
                }
                let mut used = order.clone();
                used.sort_unstable();
                used.dedup();
                let indices = (order.iter())
                    .map(|it| used.binary_search(it).unwrap_or(0) as u32)
                    .collect();
                let foot = *foot.get_or_insert_with(|| {
                    let first = used.first().and_then(|it| all.get(*it as usize));
                    first.copied().unwrap_or(DVec3::ZERO)
                });
                let take = |it: &u32| *it as usize;
                let mesh = MeshData {
                    positions: (used.iter())
                        .filter_map(|it| all.get(take(it)))
                        .map(|at| (*at - foot).as_vec3().to_array())
                        .collect(),
                    normals: (used.iter())
                        .filter_map(|it| normals.get(take(it)).copied())
                        .collect(),
                    uvs: (used.iter())
                        .filter_map(|it| mesh.uvs.get(take(it)).copied())
                        .collect(),
                    colors: (used.iter())
                        .filter_map(|it| mesh.colors.get(take(it)).copied())
                        .collect(),
                    indices,
                };
                mesh.validate()
                    .map_err(|error| malformed(error.to_string()))?;
                self.vertices += mesh.positions.len();
                self.indices += mesh.indices.len();
                if self.vertices > self.limits.max_vertices
                    || self.indices > self.limits.max_indices()
                {
                    return Err(too_large(format!(
                        "more than {} corners: take a smaller part of it, or a coarser one",
                        self.limits.max_vertices
                    )));
                }
                let next = self.model.materials.len() + materials.len();
                let material = primitive
                    .material
                    .map(|it| *materials.entry(it).or_insert(next));
                pieces.push(ModelPrimitive {
                    mesh,
                    bones: None,
                    material,
                });
            }
        }
        let Some(foot) = foot else {
            return Ok(());
        };
        let mut kept: Vec<(usize, usize)> = materials.into_iter().map(|(a, b)| (b, a)).collect();
        kept.sort_unstable();
        for (_, old) in kept {
            let mut material = model.materials.get(old).cloned().unwrap_or_default();
            for texture in [
                &mut material.base_color_texture,
                &mut material.roughness_texture,
                &mut material.emissive_texture,
            ] {
                *texture = texture.map(|it| it + first_texture);
            }
            self.model.materials.push(material);
        }
        self.model.textures.extend(model.textures);
        if self.model.materials.len() > self.limits.max_materials
            || self.model.textures.len() > self.limits.max_textures
            || self.model.nodes.len() >= self.limits.max_nodes
        {
            return Err(too_large(
                "too many materials, pictures or tiles: take a smaller part of it",
            ));
        }
        self.model.nodes.push(ModelNode {
            name: name.to_owned(),
            local_transform: Transform {
                translation: foot,
                ..Transform::IDENTITY
            },
            primitives: pieces,
            ..ModelNode::default()
        });
        Ok(())
    }
}

impl ImportPort for TileSets {
    fn formats(&self) -> Vec<ImportFormat> {
        vec![ImportFormat {
            name: "3D Tiles".to_owned(),
            extensions: vec!["json".to_owned()],
        }]
    }

    fn import(
        &self,
        files: &dyn SourceFiles,
        name: &str,
        ask: &ImportAsk,
    ) -> Result<Imported, ModelError> {
        let on_earth = |around: &Around| {
            Geodetic::from_degrees(around.latitude_deg, around.longitude_deg, 0.0).to_ecef()
        };
        let mut reading = Reading {
            files,
            ask,
            middle: ask.around.as_ref().map(on_earth),
            wanted: Vec::new(),
            tiles: 0,
            sets: BTreeSet::new(),
            whole: None,
            credits: BTreeSet::new(),
        };
        reading.set(name, Moved::NOT, 0)?;
        let whole = reading.whole.unwrap_or(Ball {
            at: DVec3::ZERO,
            reach: 0.0,
        });
        // One that is nowhere near the surface is in metres from some place
        // nobody knows.
        let height = (whole.at.length() - EARTH_RADIUS_M).abs();
        let is_on_earth = height < EARTH_RADIUS_M * 0.1;
        let ground = match &ask.around {
            Some(around) if is_on_earth => Some(Ground::of(around)),
            Some(_) => {
                return Err(ModelError::Unsupported(
                    "tilesets that do not say where on the Earth they are, in part".to_owned(),
                ));
            }
            None if is_on_earth => {
                let at = Geodetic::from_ecef(whole.at);
                let low = at.height_m;
                Some(Ground::at(at.latitude_deg(), at.longitude_deg(), low))
            }
            None => None,
        };
        let place = |at: DVec3| match &ground {
            Some(ground) => ground.frame().to_local(at),
            None => DVec3::new(at.x, at.z, -at.y),
        };
        let within = ask.around.map(|around| around.within_m);
        let is_wanted = |at: DVec3| within.is_none_or(|within| along_the_ground(at) <= within);

        let mut joining = Joining {
            limits: ask.limits,
            model: ModelData::default(),
            vertices: 0,
            indices: 0,
        };
        let mut others = 0;
        for tile in &reading.wanted {
            let bytes = files.whole(&tile.name, MOST_TILE_BYTES)?;
            let mut models = Vec::new();
            contents(&bytes, tile.moved, 0, &mut models, &mut others)?;
            for (bytes, moved) in models {
                let model = self.models.decode(&bytes, ask.limits)?;
                joining.add(&tile.name, model, &moved, &place, &is_wanted)?;
            }
        }
        let mut notes = vec![format!("{} tiles were read", reading.wanted.len())];
        if others > 0 {
            notes.push(format!(
                "{others} tiles of points or of things that stand in many places are left out"
            ));
        }
        if joining.model.nodes.is_empty() {
            return Err(if others > 0 {
                ModelError::Unsupported(
                    "tiles of points or of things that stand in many places, and it has no others"
                        .to_owned(),
                )
            } else {
                malformed("there is nothing in it, or not in that part")
            });
        }
        Ok(Imported {
            model: joining.model,
            origin: ground.map(|ground| ground.origin),
            credits: reading.credits.into_iter().collect(),
            notes,
        })
    }
}
