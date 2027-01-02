//! What a page does one after the other, so that no frame has to do all of it.
//!
//! Before the graphics card can draw with a shader, its text is put together from all that it
//! imports, for each way of drawing anew. Elsewhere a thread beside the frame does that. In a
//! page the frame does, and Bevy does all that is asked for at once: 0.2 s and more, when
//! Bevy's own passes begin and when a street is first seen.

use crate::composing::is_made_beside;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::mesh::Mesh;
use bevy::prelude::*;
use bevy::shader::{Shader, ShaderImport, Source};
use std::collections::{HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};

/// How many shaders that something is drawn with are let in at a time.
const SHADERS_AT_A_TIME: usize = 3;
/// For how many frames no shader has to come before those that came are let in. One let in
/// before what it imports is put together in vain.
const QUIET_FRAMES: u32 = 2;

/// Has shaders wait until all have come, and then go to the renderer a few at a time.
pub(crate) struct ShadersInTurnPlugin;

impl Plugin for ShadersInTurnPlugin {
    fn build(&self, app: &mut App) {
        // After Bevy has told of what was loaded, and before the renderer takes it.
        app.init_resource::<HeldShaders>()
            .add_systems(Last, let_shaders_in.after(crate::unnamed::use_own_names));
    }
}

/// The shaders that have come and that the renderer does not know of yet.
#[derive(Resource, Default)]
pub(crate) struct HeldShaders {
    held: VecDeque<(AssetId<Shader>, Shader)>,
    let_in: HashSet<AssetId<Shader>>,
    quiet_frames: u32,
}

impl HeldShaders {
    /// Whether the renderer has all that have come.
    pub(crate) fn are_in(&self) -> bool {
        self.held.is_empty() && !self.let_in.is_empty()
    }
}

/// Whether something is drawn with a shader, rather than that others import it.
fn draws(shader: &Shader) -> bool {
    match &shader.source {
        Source::Wesl(text) | Source::Wgsl(text) => {
            ["@vertex", "@fragment", "@compute"].map(|entry| text.contains(entry)) != [false; 3]
        }
        Source::SpirV(_) => true,
    }
}

fn let_shaders_in(
    mut came: MessageReader<AssetEvent<Shader>>,
    mut shaders: ResMut<Assets<Shader>>,
    mut all: ResMut<HeldShaders>,
) {
    let all = &mut *all;
    all.quiet_frames += 1;
    for event in came.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        if all.let_in.contains(id) || shaders.get(*id).is_some_and(is_made_beside) {
            continue;
        }
        // Nobody is told that it goes, for it comes back.
        if let Some(shader) = shaders.remove_untracked(*id) {
            all.held.push_back((*id, shader));
            all.quiet_frames = 0;
        }
    }
    if all.held.is_empty() || all.quiet_frames < QUIET_FRAMES {
        return;
    }
    let imported: HashSet<ShaderImport> = (all.held.iter())
        .flat_map(|(_, shader)| shader.imports.iter().cloned())
        .collect();
    let mut left = SHADERS_AT_A_TIME;
    for (id, shader) in std::mem::take(&mut all.held) {
        if draws(&shader) && !imported.contains(&shader.import_path) {
            if left == 0 {
                all.held.push_back((id, shader));
                continue;
            }
            left -= 1;
        }
        all.let_in.insert(id);
        // This only fails for one that nobody wants any more.
        let _ = shaders.insert(id, shader);
    }
}

/// What tells apart the ways of drawing that need a shader of their own: the kind of a
/// material and that of a mesh.
pub(crate) type Kind = (u64, u64);

/// What a thing waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum For {
    /// To be seen.
    Sight,
    /// To cast a shadow, which takes another shader.
    Shadow,
}

/// Lets the renderer see one new kind of thing in a frame, and another one cast its first
/// shadow, which takes little. The first thing of each kind waits its turn out of sight or
/// without a shadow, and with it all others of that kind.
#[derive(Default)]
pub(crate) struct KindsInTurn {
    seen: HashSet<(Kind, For)>,
    waiting: VecDeque<((Kind, For), Vec<Entity>)>,
}

impl KindsInTurn {
    /// Takes in a thing that was made, and has it wait if its kind has to.
    pub(crate) fn take_in(
        &mut self,
        kind: Kind,
        casts_shadows: bool,
        entity: Entity,
        commands: &mut Commands,
    ) {
        if self.waits((kind, For::Sight), entity) {
            commands.entity(entity).insert(RenderLayers::none());
        }
        if casts_shadows && self.waits((kind, For::Shadow), entity) {
            commands.entity(entity).insert(NotShadowCaster);
        }
    }

    /// Whether a thing has to wait, and if so in which line.
    fn waits(&mut self, what: (Kind, For), entity: Entity) -> bool {
        if self.seen.contains(&what) {
            return false;
        }
        match self.waiting.iter_mut().find(|(known, _)| *known == what) {
            Some((_, entities)) => entities.push(entity),
            None => self.waiting.push_back((what, vec![entity])),
        }
        true
    }

    /// Shows the next kind. It is called once in each frame, after all that was made in it.
    pub(crate) fn show_next(&mut self, commands: &mut Commands) {
        // The shadow first, so that a kind is never new in both ways in one frame.
        for purpose in [For::Shadow, For::Sight] {
            let may_come = |(kind, its): &(Kind, For)| {
                *its == purpose
                    && (purpose == For::Sight || self.seen.contains(&(*kind, For::Sight)))
            };
            let next = (self.waiting.iter()).position(|(what, _)| may_come(what));
            let Some((what, entities)) = next.and_then(|next| self.waiting.remove(next)) else {
                continue;
            };
            self.seen.insert(what);
            for entity in entities {
                // It may be gone by now.
                let Ok(mut entity) = commands.get_entity(entity) else {
                    continue;
                };
                match purpose {
                    For::Sight => entity.try_remove::<RenderLayers>(),
                    For::Shadow => entity.try_remove::<NotShadowCaster>(),
                };
            }
        }
    }
}

/// The part of a [`Kind`] that goes by the corners of a mesh.
pub(crate) fn kind_of_mesh(mesh: &Mesh) -> u64 {
    let mut kind = DefaultHasher::new();
    for (attribute, _) in mesh.attributes() {
        attribute.id.hash(&mut kind);
        attribute.format.hash(&mut kind);
    }
    kind.finish()
}

/// The part of a [`Kind`] that goes by a material. `surface` is a number for which of our own
/// materials it is part of.
pub(crate) fn kind_of_material(surface: u8, material: &StandardMaterial) -> u64 {
    let mut kind = DefaultHasher::new();
    surface.hash(&mut kind);
    std::mem::discriminant(&material.alpha_mode).hash(&mut kind);
    material.cull_mode.hash(&mut kind);
    material.double_sided.hash(&mut kind);
    material.unlit.hash(&mut kind);
    for picture in [
        &material.base_color_texture,
        &material.emissive_texture,
        &material.metallic_roughness_texture,
        &material.normal_map_texture,
    ] {
        picture.is_some().hash(&mut kind);
    }
    kind.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::world::CommandQueue;

    fn let_in(app: &App) -> Vec<String> {
        let mut paths: Vec<String> = (app.world().resource::<Assets<Shader>>().iter())
            .map(|(_, shader)| shader.path.clone())
            .collect();
        paths.sort();
        paths
    }

    #[test]
    fn shaders_wait_for_the_last_and_go_in_a_few_at_a_time() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Shader>().add_plugins(ShadersInTurnPlugin);
        let add = |app: &mut App, name: &str, text: &str| {
            let shader = Shader::from_wesl(text.to_owned(), format!("shaders/{name}.wesl"));
            let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
            shaders.add(shader)
        };
        let mut kept = Vec::new();
        for number in 0..5 {
            let text = "@fragment fn f() {}";
            kept.push(add(&mut app, &format!("pass{number}"), text));
        }
        app.update();
        kept.push(add(&mut app, "sums", "fn sum() {}"));
        app.update();
        assert!(let_in(&app).is_empty(), "before the last had come");
        for expected in [0, 4, 6, 6] {
            app.update();
            assert_eq!(let_in(&app).len(), expected);
            assert_eq!(
                app.world().resource::<HeldShaders>().are_in(),
                expected == 6
            );
        }
        // Each still has the handle it was given.
        let shaders = app.world().resource::<Assets<Shader>>();
        assert!(kept.iter().all(|handle| shaders.contains(handle)));
    }

    #[test]
    fn one_new_kind_is_shown_in_a_frame_and_casts_its_shadow_in_another() {
        let mut world = World::new();
        let mut turns = KindsInTurn::default();
        let things: Vec<Entity> = (0..4).map(|_| world.spawn_empty().id()).collect();
        let kinds = [
            ((1, 1), true),
            ((2, 1), false),
            ((1, 1), true),
            ((1, 1), false),
        ];
        let mut frame =
            |world: &mut World, act: &mut dyn FnMut(&mut KindsInTurn, &mut Commands)| {
                let mut queue = CommandQueue::default();
                act(&mut turns, &mut Commands::new(&mut queue, world));
                queue.apply(world);
                let waits = |thing: &Entity| {
                    let sight = world.get::<RenderLayers>(*thing).is_some();
                    (sight, world.get::<NotShadowCaster>(*thing).is_some())
                };
                things.iter().map(waits).collect::<Vec<(bool, bool)>>()
            };
        let show =
            &mut |turns: &mut KindsInTurn, commands: &mut Commands| turns.show_next(commands);
        let waits = frame(&mut world, &mut |turns, commands| {
            for ((kind, casts), thing) in kinds.iter().zip(&things) {
                turns.take_in(*kind, *casts, *thing, commands);
            }
            turns.show_next(commands);
        });
        let (no, shadow, sight) = ((false, false), (false, true), (true, false));
        assert_eq!(waits, [shadow, sight, shadow, no]);
        assert_eq!(frame(&mut world, show), [no; 4]);
        // One of a kind that was seen does not wait, but for its first shadow.
        let waits = frame(&mut world, &mut |turns, commands| {
            turns.take_in(kinds[0].0, true, things[0], commands);
            turns.take_in(kinds[1].0, true, things[1], commands);
        });
        assert_eq!(waits, [no, shadow, no, no]);
        assert_eq!(frame(&mut world, show), [no; 4]);
    }
}
