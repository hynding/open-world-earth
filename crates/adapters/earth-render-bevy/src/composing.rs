//! Has the text of shaders put together by the helpers of a page.
//!
//! Before the graphics card can draw with a shader, its text is put together from all that it
//! imports, for each way of drawing anew. That takes a page about 45 ms, and the frame in
//! which a kind of thing is first seen waits for it. So the way of drawing is given a shader
//! that is not there yet, and a copy of the program beside the page is asked for it. Until it
//! comes the thing is not drawn, as on a desktop, where a thread does the same work.

use crate::turns::HeldShaders;
use bevy::asset::{AssetId, uuid::Uuid};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor};
use bevy::render::renderer::RenderDevice;
use bevy::shader::{Shader, ShaderCache, ShaderCacheSource, ShaderDefVal, ShaderImport, Source};
use ow_port_task::{Errand, TaskId, TaskPort};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::marker::PhantomData;
use std::sync::{Mutex, PoisonError};

/// What a helper of a page knows the errand by.
pub const ERRAND: &str = "shader";
/// What the path of a shader begins with that was put together beside the page.
const MADE_BESIDE: &str = "made-beside/";
/// Ahead of all that makes the world: what waits for it is in sight.
const PRIORITY: f32 = f32::MAX;

/// A shader that is wanted for a way of drawing.
#[derive(Clone)]
struct Wish {
    /// What it will be known by.
    id: Uuid,
    /// What it is put together from.
    of: AssetId<Shader>,
    /// What is chosen in it.
    defs: Vec<ShaderDefVal>,
}

/// The shaders that were asked for since a page with helpers started.
#[derive(Default)]
struct Wishes {
    known: HashSet<Uuid>,
    new: Vec<Wish>,
}

/// It is asked for by a function of the material, which is given nothing but the way of
/// drawing. `None` where nobody is there to send for a shader.
static WISHES: Mutex<Option<Wishes>> = Mutex::new(None);

impl Wishes {
    /// The name of the shader `of` with those choices, which is asked for the first time.
    fn take_in(&mut self, of: AssetId<Shader>, defs: &[ShaderDefVal]) -> Uuid {
        let half = |salt: u64| {
            let mut hasher = DefaultHasher::new();
            (salt, of, defs).hash(&mut hasher);
            hasher.finish()
        };
        let id = Uuid::from_u64_pair(half(1), half(2));
        if self.known.insert(id) {
            let defs = defs.to_vec();
            self.new.push(Wish { id, of, defs });
        }
        id
    }

    /// Has a way of drawing wait for shaders that are made for it.
    fn put_in(&mut self, descriptor: &mut RenderPipelineDescriptor) {
        let mut swap = |shader: &mut Handle<Shader>, defs: &[ShaderDefVal]| {
            *shader = Handle::Uuid(self.take_in(shader.id(), defs), PhantomData);
        };
        let vertex = &mut descriptor.vertex;
        swap(&mut vertex.shader, &vertex.shader_defs);
        if let Some(fragment) = &mut descriptor.fragment {
            swap(&mut fragment.shader, &fragment.shader_defs);
        }
    }
}

/// Has the shaders of a way of drawing made beside the page, where there is somebody to do so.
pub(crate) fn make_beside(descriptor: &mut RenderPipelineDescriptor) {
    let mut wishes = WISHES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(wishes) = &mut *wishes {
        wishes.put_in(descriptor);
    }
}

/// Whether a shader needs nothing more done to it.
pub(crate) fn is_made_beside(shader: &Shader) -> bool {
    shader.path.starts_with(MADE_BESIDE)
}

/// Bevy's lit material as it is, in a page. Only what is added to a material is asked about
/// how it is drawn.
pub(crate) type PageMaterial = ExtendedMaterial<StandardMaterial, Unchanged>;

/// Nothing added.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(crate) struct Unchanged {}

impl MaterialExtension for Unchanged {
    fn specialize(
        _: &bevy::pbr::MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        make_beside(descriptor);
        Ok(())
    }
}

/// Sends for the shaders and takes them in.
pub(crate) struct ComposingPlugin;

/// Who makes them, and what each is for.
#[derive(Resource)]
pub(crate) struct Beside {
    tasks: Mutex<Box<dyn TaskPort>>,
    away: HashMap<TaskId, Wish>,
    /// Those that could not be made from what was there.
    failed: Vec<Wish>,
    all: AllShaders,
}

/// Every shader there is, as helpers are sent them. What one is made from is known only once it
/// is: a shader may name another anywhere in its text.
#[derive(Default)]
struct AllShaders {
    places: HashMap<AssetId<Shader>, u32>,
    bytes: Vec<u8>,
}

impl AllShaders {
    /// Takes in the shaders that are there now. Gives whether any of them is new.
    fn look(&mut self, shaders: &Assets<Shader>, given: &[ShaderDefVal]) -> bool {
        let own = || shaders.iter().filter(|(_, shader)| !is_made_beside(shader));
        if own().all(|(id, _)| self.places.contains_key(&id)) {
            return false;
        }
        *self = Self::default();
        for (place, (id, shader)) in own().enumerate() {
            self.places.insert(id, place as u32);
            write_shader(&mut self.bytes, shader, given);
        }
        true
    }

    /// The bytes of an errand: which shader is wanted, what is chosen in it, and all of them.
    /// `None` while it is not there.
    fn errand(&self, wish: &Wish) -> Option<Vec<u8>> {
        let place = self.places.get(&wish.of)?;
        let mut bytes = Vec::with_capacity(self.bytes.len() + 4_096);
        write_number(&mut bytes, *place);
        write_defs(&mut bytes, wish.defs.iter());
        bytes.extend_from_slice(&self.bytes);
        Some(bytes)
    }
}

impl Beside {
    /// Has shaders made by `tasks`, if it runs errands apart from the page. From now on they
    /// are asked for.
    pub(crate) fn start(tasks: Box<dyn TaskPort>) -> Option<Self> {
        if !tasks.runs_errands_apart() {
            return None;
        }
        *WISHES.lock().unwrap_or_else(PoisonError::into_inner) = Some(Wishes::default());
        Some(Self {
            tasks: Mutex::new(tasks),
            away: HashMap::default(),
            failed: Vec::new(),
            all: AllShaders::default(),
        })
    }
}

impl Plugin for ComposingPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<PageMaterial>::default())
            .add_systems(Update, send_for_shaders.run_if(resource_exists::<Beside>));
    }
}

fn send_for_shaders(
    mut beside: ResMut<Beside>,
    mut shaders: ResMut<Assets<Shader>>,
    held: Res<HeldShaders>,
    device: Res<RenderDevice>,
) {
    let Beside {
        tasks,
        away,
        failed,
        all,
    } = &mut *beside;
    let tasks = tasks.get_mut().unwrap_or_else(PoisonError::into_inner);
    for (task, output) in tasks.poll() {
        let Some(wish) = away.remove(&task) else {
            continue;
        };
        let text = output.downcast::<Vec<u8>>().ok();
        let text = text.and_then(|text| String::from_utf8(*text).ok());
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            failed.push(wish);
            continue;
        };
        let original = shaders.get(wish.of);
        let made = Shader {
            validate_shader: original
                .map(|shader| shader.validate_shader.clone())
                .unwrap_or_default(),
            ..Shader::from_wgsl(text, format!("{MADE_BESIDE}{}", wish.id))
        };
        // This only fails for one that nobody wants any more.
        let _ = shaders.insert(AssetId::Uuid { uuid: wish.id }, made);
    }
    if !held.are_in() {
        return;
    }
    let new = {
        let mut wishes = WISHES.lock().unwrap_or_else(PoisonError::into_inner);
        wishes
            .as_mut()
            .map(|wishes| std::mem::take(&mut wishes.new))
    };
    let mut new = new.unwrap_or_default();
    if new.is_empty() && failed.is_empty() {
        return;
    }
    let given = given_to_all(device.limits().max_storage_buffers_per_shader_stage);
    if all.look(&shaders, &given) {
        new.append(failed);
    }
    for wish in new {
        let Some(input) = all.errand(&wish) else {
            failed.push(wish);
            continue;
        };
        let run = Box::new(|input: &[u8]| compose(input).unwrap_or_default());
        let errand = Errand {
            name: ERRAND,
            input,
            run,
        };
        away.insert(tasks.spawn_errand(PRIORITY, errand), wish);
    }
}

/// What Bevy chooses in every shader on a card that lets each stage read so many buffers.
fn given_to_all(storage_buffers: u32) -> [ShaderDefVal; 3] {
    const NAME: &str = "AVAILABLE_STORAGE_BUFFER_BINDINGS";
    [
        ShaderDefVal::UInt(NAME.into(), storage_buffers),
        ShaderDefVal::Bool(format!("{NAME}__GE_3").into(), storage_buffers >= 3),
        ShaderDefVal::Bool(format!("{NAME}__GE_6").into(), storage_buffers >= 6),
    ]
}

fn write_shader(bytes: &mut Vec<u8>, shader: &Shader, given: &[ShaderDefVal]) {
    let (kind, text) = match &shader.source {
        Source::Wesl(text) => (0, text.as_ref()),
        Source::Wgsl(text) => (1, text.as_ref()),
        // It is not text, and no page has one.
        Source::SpirV(_) => (1, ""),
    };
    write_number(bytes, kind);
    write_text(bytes, text);
    write_text(bytes, &shader.path);
    write_import(bytes, &shader.import_path);
    write_number(bytes, shader.imports.len() as u32);
    for import in &shader.imports {
        write_import(bytes, import);
    }
    write_defs(bytes, given.iter().chain(&shader.shader_defs));
}

fn write_number(bytes: &mut Vec<u8>, number: u32) {
    bytes.extend_from_slice(&number.to_le_bytes());
}

fn write_text(bytes: &mut Vec<u8>, text: &str) {
    write_number(bytes, text.len() as u32);
    bytes.extend_from_slice(text.as_bytes());
}

fn write_import(bytes: &mut Vec<u8>, import: &ShaderImport) {
    let (kind, name) = match import {
        ShaderImport::AssetPath(name) => (0, name),
        ShaderImport::Custom(name) => (1, name),
    };
    write_number(bytes, kind);
    write_text(bytes, name);
}

fn write_defs<'a>(bytes: &mut Vec<u8>, defs: impl Iterator<Item = &'a ShaderDefVal> + Clone) {
    write_number(bytes, defs.clone().count() as u32);
    for def in defs {
        let (kind, name, value) = match def {
            ShaderDefVal::Bool(name, value) => (0, name, u32::from(*value)),
            ShaderDefVal::Int(name, value) => (1, name, value.cast_unsigned()),
            ShaderDefVal::UInt(name, value) => (2, name, *value),
        };
        write_number(bytes, kind);
        write_text(bytes, name);
        write_number(bytes, value);
    }
}

/// What is left to read of an errand.
struct Input<'a>(&'a [u8]);

impl Input<'_> {
    fn number(&mut self) -> Option<u32> {
        let (number, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*number))
    }

    fn text(&mut self) -> Option<String> {
        let length = self.number()? as usize;
        let (text, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        String::from_utf8(text.to_vec()).ok()
    }

    fn import(&mut self) -> Option<ShaderImport> {
        Some(match self.number()? {
            0 => ShaderImport::AssetPath(self.text()?),
            _ => ShaderImport::Custom(self.text()?),
        })
    }

    fn defs(&mut self) -> Option<Vec<ShaderDefVal>> {
        let mut defs = Vec::new();
        for _ in 0..self.number()? {
            let (kind, name, value) = (self.number()?, self.text()?.into(), self.number()?);
            defs.push(match kind {
                0 => ShaderDefVal::Bool(name, value != 0),
                1 => ShaderDefVal::Int(name, value.cast_signed()),
                _ => ShaderDefVal::UInt(name, value),
            });
        }
        Some(defs)
    }

    fn shader(&mut self) -> Option<Shader> {
        let kind = self.number()?;
        let text = self.text()?;
        // Not by way of a function that looks for what it imports: that is known.
        let mut shader = Shader::from_wgsl(text, self.text()?);
        if let (0, Source::Wgsl(text)) = (kind, &mut shader.source) {
            shader.source = Source::Wesl(std::mem::take(text));
        }
        shader.import_path = self.import()?;
        for _ in 0..self.number()? {
            shader.imports.push(self.import()?);
        }
        shader.shader_defs = self.defs()?;
        Some(shader)
    }
}

/// Does the errand [`ERRAND`]: puts the text of a shader together. `None` when that cannot be
/// done from what was sent.
pub fn compose(input: &[u8]) -> Option<Vec<u8>> {
    let mut input = Input(input);
    let wanted = input.number()?;
    let defs = input.defs()?;
    let mut cache: ShaderCache<String, ()> = ShaderCache::new((), |(), source, _| {
        Ok(match source {
            ShaderCacheSource::Wgsl(text) => text,
            ShaderCacheSource::SpirV(_) => String::new(),
        })
    });
    let id = |number| AssetId::Uuid {
        uuid: Uuid::from_u128(u128::from(number)),
    };
    let mut number = 0_u32;
    while !input.0.is_empty() {
        cache.set_shader(id(number), input.shader()?);
        number += 1;
    }
    match cache.get(0, id(wanted), &defs) {
        Ok(text) => Some(text.as_bytes().to_vec()),
        Err(problem) => {
            warn!("a shader could not be put together: {problem}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every declaration of a shader, sorted. The library puts shaders together by way of a
    /// hash map, so the order differs from one time to the next. It means nothing in WGSL.
    fn declarations(shader: &str) -> Vec<&str> {
        let mut all: Vec<&str> = shader.trim_end().split("\n\n").collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn a_shader_made_beside_the_page_is_the_one_the_page_would_make() {
        let mut shaders = Assets::<Shader>::default();
        let mut sums = Shader::from_wesl(
            "fn more(x: f32) -> f32 { return x + constants::STEP; }
             var<uniform> many: array<vec4<f32>, constants::MANY>;",
            "embedded://place/sums.wesl",
        );
        sums.shader_defs = vec![ShaderDefVal::UInt("MANY".into(), 7)];
        let whole = Shader::from_wesl(
            "import place::sums::{more, many};
             const WIDE: f32 = place::widths::ONE;
             @fragment fn f() -> @location(0) vec4<f32> {
                 var x = 1.0;
                 @if(WET) { x = more(x); }
                 @if(AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3) { x = x * 3.0; }
                 return many[0] * x * WIDE;
             }",
            "shaders/whole.wesl",
        );
        shaders.add(Shader::from_wesl("fn other() {}", "shaders/other.wesl"));
        // It is named where it is needed, and not imported.
        let widths = Shader::from_wesl("const ONE: f32 = 0.5;", "embedded://place/widths.wesl");
        let widths_kept = shaders.add(widths.clone());
        let sums_kept = shaders.add(sums.clone());
        let whole_kept = shaders.add(whole.clone());
        let defs = vec!["WET".into(), ShaderDefVal::Int("STEP".into(), -2)];
        let given = given_to_all(8);

        let mut wishes = Wishes::default();
        let id = wishes.take_in(whole_kept.id(), &defs);
        assert_eq!(wishes.take_in(whole_kept.id(), &defs), id);
        assert_ne!(wishes.take_in(whole_kept.id(), &[]), id);
        assert_eq!(wishes.new.len(), 2, "each is asked for once");

        let mut all = AllShaders::default();
        assert!(all.look(&shaders, &given));
        assert!(!all.look(&shaders, &given), "nothing is new");
        let input = all.errand(&wishes.new[0]).unwrap();
        let made = String::from_utf8(compose(&input).unwrap()).unwrap();

        let mut cache: ShaderCache<String, ()> = ShaderCache::new((), |(), source, _| {
            let ShaderCacheSource::Wgsl(text) = source else {
                panic!("it is text");
            };
            Ok(text)
        });
        let kept = [
            (&widths_kept, widths),
            (&sums_kept, sums),
            (&whole_kept, whole),
        ];
        for (handle, mut shader) in kept {
            shader.shader_defs.splice(0..0, given.iter().cloned());
            cache.set_shader(handle.id(), shader);
        }
        let by_the_page = cache.get(0, whole_kept.id(), &defs).unwrap();
        assert_eq!(declarations(&by_the_page), declarations(&made));
        for part in ["-2", "7", "3.0", "0.5"] {
            assert!(made.contains(part), "{part} is not in {made}");
        }
    }

    #[test]
    fn what_is_no_shader_comes_to_nothing() {
        assert_eq!(compose(&[]), None);
        assert_eq!(compose(&[1, 0, 0, 0, 0, 0, 0, 0, 9]), None);
    }

    #[test]
    fn a_way_of_drawing_waits_for_its_own_shaders() {
        let own = Handle::<Shader>::Uuid(Uuid::from_u128(5), PhantomData);
        let mut descriptor = RenderPipelineDescriptor::default();
        descriptor.vertex.shader = own.clone();
        // Nobody is there to make them, as on a desktop.
        make_beside(&mut descriptor);
        assert_eq!(descriptor.vertex.shader, own);
        let mut wishes = Wishes::default();
        wishes.put_in(&mut descriptor);
        assert_eq!(
            descriptor.vertex.shader.id(),
            AssetId::Uuid {
                uuid: wishes.new[0].id
            }
        );
        assert_eq!(wishes.new[0].of, own.id());
    }
}
