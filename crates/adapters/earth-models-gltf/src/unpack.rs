//! Unpacking what extensions of glTF pack: the numbers of meshes by
//! meshoptimizer and by Draco. What comes of it is the same file with nothing
//! packed, which the rest of the adapter then reads like any other.
//!
//! The text of the file is looked at as plain JSON here, for the library knows
//! none of these extensions and refuses files that cannot do without them.

use crate::malformed;
use draco_core::{DataType, DecodeLimits, MeshDecoder};
use gltf::json::Value;
use ow_port_models::{ModelError, ModelLimits};
use std::borrow::Cow;

/// What meshoptimizer's packing goes by, under its first name and its last.
const MESHOPT: [&str; 2] = ["EXT_meshopt_compression", "KHR_meshopt_compression"];
/// What Draco's packing goes by.
const DRACO: &str = "KHR_draco_mesh_compression";
/// What pictures in KTX2 go by.
const BASISU: &str = "KHR_texture_basisu";
/// Numbers of meshes in fewer bytes, which [`crate::numbers`] reads.
const QUANTIZED: &str = "KHR_mesh_quantization";
/// The most bytes that one corner may unpack to, with all that is known of it.
const MOST_VERTEX_BYTES: usize = 128;
/// The most bytes of the order of corners, for each corner there may be.
const MOST_ORDER_BYTES: usize = 24;
/// The longest step from one value to the next that meshoptimizer has.
const LONGEST_STEP: usize = 256;

/// The names of the extensions that are dealt with here.
pub(crate) fn handled(name: &str) -> bool {
    MESHOPT.contains(&name) || [DRACO, BASISU, QUANTIZED].contains(&name)
}

fn number(from: &Value, name: &str) -> Option<usize> {
    usize::try_from(from.get(name)?.as_u64()?).ok()
}

/// A place in the bytes of a file, 0 on where it does not say.
fn range(from: &Value) -> Option<std::ops::Range<usize>> {
    let start = match from.get("byteOffset") {
        Some(_) => number(from, "byteOffset")?,
        None => 0,
    };
    Some(start..start.checked_add(number(from, "byteLength")?)?)
}

fn list<'a>(text: &'a mut Value, name: &str) -> &'a mut [Value] {
    let list = text.get_mut(name).and_then(Value::as_array_mut);
    list.map(Vec::as_mut_slice).unwrap_or_default()
}

/// What is being unpacked, and how much more may be.
struct Unpacking<'a> {
    packed: &'a [u8],
    numbers: Vec<u8>,
    bytes_left: usize,
    vertices_left: usize,
    faces_left: usize,
}

fn too_much() -> ModelError {
    ModelError::TooLarge("its meshes unpack to too much".to_owned())
}

impl Unpacking<'_> {
    /// Takes room for so many bytes, if there is any left.
    fn take(&mut self, bytes: usize) -> Result<(), ModelError> {
        self.bytes_left = self.bytes_left.checked_sub(bytes).ok_or_else(too_much)?;
        Ok(())
    }

    /// Puts unpacked numbers with the others, and says where they are.
    fn keep(&mut self, numbers: &[u8]) -> Value {
        // Where a number may begin: at a multiple of its own length.
        self.numbers
            .resize(self.numbers.len().next_multiple_of(4), 0);
        let mut place = object();
        set(&mut place, "buffer", 0_usize);
        set(&mut place, "byteOffset", self.numbers.len());
        set(&mut place, "byteLength", numbers.len());
        self.numbers.extend_from_slice(numbers);
        place
    }

    /// Unpacks what meshoptimizer packed.
    fn meshopt(&mut self, view: &mut Value) -> Result<(), ModelError> {
        let extensions = view.get_mut("extensions").and_then(Value::as_object_mut);
        let Some(how) = extensions.and_then(|them| {
            let found: Vec<Value> = MESHOPT.iter().filter_map(|it| them.remove(*it)).collect();
            found.into_iter().next()
        }) else {
            return Ok(());
        };
        let wrong = || malformed("it does not say how a mesh is packed");
        let (count, step) = (number(&how, "count"), number(&how, "byteStride"));
        let (count, step) = (count.ok_or_else(wrong)?, step.ok_or_else(wrong)?);
        let word = |name| how.get(name).and_then(Value::as_str);
        if number(&how, "buffer") != Some(0) || step == 0 || step > LONGEST_STEP {
            return Err(wrong());
        }
        let from = range(&how).and_then(|it| self.packed.get(it));
        let from = from.ok_or_else(|| malformed("a packed mesh is not there"))?;
        let long = count.checked_mul(step).ok_or_else(too_much)?;
        self.take(long)?;
        let spoiled = |error| malformed(&format!("a packed mesh is spoiled: {error}"));
        let mut numbers = vec![0; long];
        match (word("mode"), step) {
            (Some("ATTRIBUTES"), _) => {
                meshoptimizer::decode_vertex_buffer(&mut numbers, count, step, from, from.len())
                    .map_err(spoiled)?;
                match word("filter").unwrap_or("NONE") {
                    "NONE" => Ok(()),
                    "OCTAHEDRAL" => meshoptimizer::decode_filter_oct(&mut numbers, count, step),
                    "QUATERNION" => meshoptimizer::decode_filter_quat(&mut numbers, count, step),
                    "EXPONENTIAL" => meshoptimizer::decode_filter_exp(&mut numbers, count, step),
                    "COLOR" => meshoptimizer::decode_filter_color(&mut numbers, count, step),
                    _ => return Err(wrong()),
                }
                .map_err(spoiled)?;
            }
            (Some(mode @ ("TRIANGLES" | "INDICES")), 2 | 4) => {
                let mut order = vec![0_u32; count];
                if mode == "TRIANGLES" {
                    meshoptimizer::decode_index_buffer(&mut order, count, from, from.len())
                } else {
                    meshoptimizer::decode_index_sequence(&mut order, count, from, from.len())
                }
                .map_err(spoiled)?;
                for (slot, corner) in numbers.chunks_mut(step).zip(order) {
                    slot.copy_from_slice(corner.to_le_bytes().get(..step).ok_or_else(wrong)?);
                }
            }
            _ => return Err(wrong()),
        }
        let place = self.keep(&numbers);
        for name in ["buffer", "byteOffset", "byteLength"] {
            if let Some(value) = place.get(name) {
                set(view, name, value.clone());
            }
        }
        Ok(())
    }

    /// Unpacks a mesh that Draco packed. What the file says of each of its lists
    /// is replaced, or put after the others where two meshes share it.
    fn draco(
        &mut self,
        mesh: &mut Value,
        views: &mut Vec<Value>,
        accessors: &mut Vec<Value>,
    ) -> Result<(), ModelError> {
        let extensions = mesh.get_mut("extensions").and_then(Value::as_object_mut);
        let Some(how) = extensions.and_then(|them| them.remove(DRACO)) else {
            return Ok(());
        };
        let wrong = || malformed("it does not say how a mesh is packed");
        let from = number(&how, "bufferView").and_then(|it| views.get(it));
        let from = from.filter(|view| number(view, "buffer") == Some(0));
        let from = from.and_then(range).and_then(|it| self.packed.get(it));
        let from = from.ok_or_else(|| malformed("a packed mesh is not there"))?;
        let mut most = DecodeLimits::default();
        most.max_points = self.vertices_left as u64;
        most.max_faces = self.faces_left as u64;
        most.max_decoded_bytes = self.bytes_left as u64;
        let unpacked = MeshDecoder::new()
            .decode_bytes(from, most)
            .map_err(|error| malformed(&format!("a packed mesh is spoiled: {error}")))?;
        let (points, faces) = (unpacked.num_points(), unpacked.num_faces());
        self.vertices_left = (self.vertices_left.checked_sub(points)).ok_or_else(too_much)?;
        self.faces_left = (self.faces_left.checked_sub(faces)).ok_or_else(too_much)?;

        let mut add =
            |this: &mut Self, accessor: &mut Value, old: Option<usize>, numbers: &[u8]| {
                this.take(numbers.len())?;
                set(accessor, "bufferView", views.len());
                set(accessor, "byteOffset", 0_usize);
                views.push(this.keep(numbers));
                let is_free = |it: &&mut Value| it.get("bufferView").is_none();
                if let Some(old) = old
                    && let Some(slot) = accessors.get_mut(old).filter(is_free)
                {
                    *slot = accessor.clone();
                    return Ok(old);
                }
                accessors.push(accessor.clone());
                Ok::<usize, ModelError>(accessors.len() - 1)
            };
        let order: Vec<u8> = (unpacked.faces().iter())
            .flat_map(|face| face.iter().flat_map(|corner| corner.0.to_le_bytes()))
            .collect();
        let mut accessor = object();
        set(&mut accessor, "componentType", 5125_usize);
        set(&mut accessor, "count", faces * 3);
        set(&mut accessor, "type", "SCALAR");
        let order = add(self, &mut accessor, number(mesh, "indices"), &order)?;
        set(mesh, "indices", order);

        let packed = how.get("attributes").and_then(Value::as_object);
        for (name, id) in packed.ok_or_else(wrong)? {
            let id = id.as_u64().and_then(|it| u32::try_from(it).ok());
            let values = id.and_then(|it| unpacked.attribute_by_unique_id(it));
            let values = values.ok_or_else(wrong)?;
            let kind = match values.data_type() {
                DataType::Int8 => 5120_usize,
                DataType::Uint8 => 5121,
                DataType::Int16 => 5122,
                DataType::Uint16 => 5123,
                DataType::Uint32 => 5125,
                DataType::Float32 => 5126,
                other => {
                    return Err(ModelError::Unsupported(format!("numbers of {other:?}")));
                }
            };
            let shape = match values.num_components() {
                1 => "SCALAR",
                2 => "VEC2",
                3 => "VEC3",
                4 => "VEC4",
                _ => return Err(wrong()),
            };
            let spoiled = |error| malformed(&format!("a packed mesh is spoiled: {error}"));
            let numbers = values.read_packed_bytes(points).map_err(spoiled)?;
            let mut accessor = object();
            set(&mut accessor, "componentType", kind);
            set(&mut accessor, "count", points);
            set(&mut accessor, "type", shape);
            set(
                &mut accessor,
                "normalized",
                kind < 5125 && !name.starts_with("JOINTS"),
            );
            if name == "POSITION" {
                // The library asks for what nobody here reads.
                for most in ["min", "max"] {
                    set(&mut accessor, most, vec![0.0_f64; 3]);
                }
            }
            let old = mesh.get("attributes").and_then(|them| number(them, name));
            let place = add(self, &mut accessor, old, &numbers)?;
            if let Some(attributes) = mesh.get_mut("attributes") {
                set(attributes, name, place);
            }
        }
        Ok(())
    }
}

fn object() -> Value {
    Value::Object(Default::default())
}

fn set(on: &mut Value, name: &str, value: impl Into<Value>) {
    if let Some(on) = on.as_object_mut() {
        on.insert(name.to_owned(), value.into());
    }
}

/// Unpacks all that is packed in a file. Gives its numbers, with what came of
/// them after them.
pub(crate) fn unpack<'a>(
    text: &mut Value,
    numbers: &'a [u8],
    limits: &ModelLimits,
) -> Result<Cow<'a, [u8]>, ModelError> {
    let uses = text.get("extensionsUsed").and_then(Value::as_array);
    let uses: Vec<String> = (uses.into_iter().flatten().filter_map(Value::as_str))
        .filter(|name| handled(name))
        .map(str::to_owned)
        .collect();
    if let Some(needed) = text
        .get_mut("extensionsRequired")
        .and_then(Value::as_array_mut)
    {
        needed.retain(|name| !name.as_str().is_some_and(handled));
        if needed.is_empty()
            && let Some(text) = text.as_object_mut()
        {
            // An empty list is against the rules of glTF.
            text.remove("extensionsRequired");
        }
    }
    for texture in list(text, "textures") {
        let picture =
            (texture.get("extensions")).and_then(|them| them.get(BASISU)?.get("source").cloned());
        if let Some(picture) = picture {
            set(texture, "source", picture);
        }
    }
    let is_packed = |name: &str| name == DRACO || MESHOPT.contains(&name);
    if !uses.iter().any(|name| is_packed(name)) {
        return Ok(Cow::Borrowed(numbers));
    }

    let mut unpacking = Unpacking {
        packed: numbers,
        numbers: numbers.to_vec(),
        bytes_left: limits
            .max_vertices
            .saturating_mul(MOST_VERTEX_BYTES + MOST_ORDER_BYTES),
        vertices_left: limits.max_vertices,
        faces_left: limits.max_indices() / 3,
    };
    for view in list(text, "bufferViews") {
        unpacking.meshopt(view)?;
    }
    if uses.iter().any(|name| name == DRACO) {
        let mut taken = |name: &str| match text.get_mut(name).map(Value::take) {
            Some(Value::Array(list)) => list,
            _ => Vec::new(),
        };
        let (mut views, mut accessors) = (taken("bufferViews"), taken("accessors"));
        for mesh in list(text, "meshes") {
            for primitive in list(mesh, "primitives") {
                unpacking.draco(primitive, &mut views, &mut accessors)?;
            }
        }
        set(text, "bufferViews", views);
        set(text, "accessors", accessors);
    }
    let mut buffer = object();
    set(&mut buffer, "byteLength", unpacking.numbers.len());
    set(text, "buffers", vec![buffer]);
    Ok(Cow::Owned(unpacking.numbers))
}
