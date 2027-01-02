// A lit wall or roof whose picture says how far out each place stands. Near the camera what
// lies deeper is moved aside as it would be seen, and light falls on every slope. Bevy's own
// shader for a lit surface does the rest.

import bevy_pbr::render::pbr_bindings;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Relief {
    // How far a place at 1 stands before one at 0, in metres, and what places on the surface
    // itself have.
    depth: vec4<f32>,
    // From how far, in metres, places start to be drawn where they are on the flat surface, and
    // from where on all are; and the same for light.
    fades: vec4<f32>,
    // How many cells the picture is wide and high, how deep the room behind each is, in metres,
    // or 0, and the share of windows whose light differs from building to building.
    rooms: vec4<f32>,
    // From how far, in metres, rooms start to be drawn flat, and from where on all are.
    room_fades: vec4<f32>,
};

@group(3) @binding(100) var<uniform> relief: Relief;

// Into how many layers the depth is cut to find what a ray meets, seen from the side and from
// straight before it.
const MOST_LAYERS: f32 = 14.0;
const LEAST_LAYERS: f32 = 5.0;
// How far along the surface a ray may go for each metre in, so that nothing is stretched
// without end at a shallow angle.
const MOST_ASIDE: f32 = 3.0;
// The steepest slope light falls on, in metres for each metre.
const STEEPEST: f32 = 1.6;
// How far off, in metres, something that stands out keeps light from all around off a place, how
// much of it for each metre it is out for each metre it is off, and the least that is left.
const SHADES_WITHIN: f32 = 0.09;
const SHADES_BY: f32 = 0.3;
const LEAST_OPEN: f32 = 0.5;

// What the picture says of a clear pane whose room is dark at night.
const CLEAR: f32 = 0.251;
// A room by day: how much of the light outside is on what is right behind the pane, how much of
// that is left at the far wall, and how much of the sky painted on the pane is kept.
const DAY_IN: f32 = 0.3;
const DAY_FAR: f32 = 0.16;
const PAINTED_SKY: f32 = 0.3;
// How much of what comes to it a pane of two sheets mirrors straight on, as Bevy counts it.
const PANE_MIRRORS: f32 = 0.72;
// Where the lamp of a room is, from its left, from its top and from the pane, as shares; how
// bright a wall by it is, and how soon that falls off with each metre squared.
const LAMP: vec3<f32> = vec3<f32>(0.5, 0.1, 0.5);
const LAMP_NEAR: f32 = 2.1;
const LAMP_FALLS: f32 = 0.42;
// The colours of the light of a room: a warm bulb, a cooler one, and a screen.
const WARM: vec3<f32> = vec3<f32>(1.0, 0.6, 0.27);
const COOL: vec3<f32> = vec3<f32>(1.0, 0.72, 0.43);
const SCREEN: vec3<f32> = vec3<f32>(0.28, 0.45, 0.9);

// A number from 0 to 1 that is the same for the same three, and no other.
fn chance(these: vec3<f32>) -> f32 {
    let bits = vec3<u32>(vec3<i32>(these) + vec3<i32>(65536));
    var n = bits.x * 374761393u + bits.y * 668265263u + bits.z * 2147483647u;
    n = (n ^ (n >> 13u)) * 1274126177u;
    n = n ^ (n >> 16u);
    return f32(n & 0xffffu) / 65535.0;
}

// What is seen of a room: the colour of what is there, how much daylight comes to it and how
// much light of its lamp.
struct Seen {
    color: vec3<f32>,
    day: f32,
    lamp: f32,
};

// What a ray meets that enters a room `size` metres wide, high and deep at a place on its pane,
// both from the left, from the top and inwards. `own` are numbers that tell the room from others.
fn room(size: vec3<f32>, from_there: vec3<f32>, way: vec3<f32>, own: vec4<f32>) -> Seen {
    let steep = select(way, vec3<f32>(1e-4), abs(way) < vec3<f32>(1e-4));
    let ends = select(vec3<f32>(0.0), size, steep > vec3<f32>(0.0));
    let far = (ends - from_there) / steep;
    let to_it = min(far.x, min(far.y, far.z));
    var at = from_there + way * to_it;
    let wall = mix(vec3<f32>(0.62, 0.57, 0.48), vec3<f32>(0.5, 0.56, 0.58), own.x)
        * mix(0.75, 1.1, own.y);
    var out: Seen;
    var facing = 1.0;
    if far.y <= to_it {
        // The ceiling, or a floor of wood with a rug on it.
        out.color = vec3<f32>(0.72, 0.7, 0.66);
        if steep.y > 0.0 {
            let rug = abs(at.xz - size.xz * vec2<f32>(0.5, 0.52));
            let on_rug = rug.x < size.x * 0.32 && rug.y < size.z * 0.24;
            out.color = select(vec3<f32>(0.25, 0.15, 0.08), mix(vec3<f32>(0.36, 0.1, 0.07),
                vec3<f32>(0.12, 0.18, 0.28), own.z), on_rug);
        }
    } else if far.z <= to_it {
        out.color = wall;
        let on = at.xy / size.xy;
        // A door in the far wall, or a picture on it.
        let door = abs(on.x - mix(0.16, 0.84, step(0.5, own.w)));
        let hangs = abs(on - vec2<f32>(mix(0.62, 0.38, step(0.5, own.w)), 0.42));
        if door < 0.12 && on.y > 0.28 {
            out.color = select(wall * 0.35, vec3<f32>(0.66, 0.62, 0.55), door > 0.1);
        } else if hangs.x < 0.13 && hangs.y < 0.11 {
            let frame = hangs.x > 0.115 || hangs.y > 0.092;
            let painted = vec3<f32>(own.z, own.w, 1.0 - own.z) * 0.4 + 0.08;
            out.color = select(painted, vec3<f32>(0.08, 0.05, 0.03), frame);
        }
    } else {
        out.color = wall * 0.92;
    }
    // What stands in the room, as flat shapes one behind the other.
    for (var thing = 0; thing < 3; thing += 1) {
        let deep = size.z * (0.86 - 0.24 * f32(thing));
        let reached = (deep - from_there.z) / max(way.z, 1e-3);
        if reached < to_it && reached > 0.0 {
            let there = from_there + way * reached;
            let drawn = fract(own[thing] * vec3<f32>(7.0, 13.0, 29.0));
            let high = size.y * mix(0.2, 0.34, drawn.y);
            let wide = size.x * mix(0.14, 0.26, drawn.x);
            let middle = size.x * mix(0.25, 0.75, drawn.z);
            let aside = abs(there.x - middle);
            let up = size.y - there.y;
            var is_there = aside < wide && up < high;
            var color = mix(vec3<f32>(0.2, 0.1, 0.05), vec3<f32>(0.13, 0.16, 0.2), drawn.y);
            if thing == 2 {
                // A plant, a lamp on a foot, or nothing.
                let leaf = length(vec2<f32>(aside, up - 0.95) / vec2<f32>(0.26, 0.36));
                let pot = aside < 0.13 && up < 0.42;
                is_there = drawn.y > 0.5 && (pot || leaf < 1.0);
                color = select(vec3<f32>(0.05, 0.12, 0.04), vec3<f32>(0.4, 0.2, 0.12), pot);
            } else if thing == 0 && up > high * 0.62 && aside > wide * 0.84 {
                is_there = false;
            }
            if is_there {
                at = there;
                out.color = color;
            }
        }
    }
    let to_lamp = (at - size * LAMP) * vec3<f32>(1.0, 0.8, 1.0);
    out.lamp = LAMP_NEAR / (1.0 + LAMP_FALLS * dot(to_lamp, to_lamp));
    out.day = DAY_IN * mix(1.0, DAY_FAR, clamp(at.z / size.z, 0.0, 1.0));
    return out;
}

// How the picture lies on the surface where a pixel is.
struct Laid {
    // How much of the picture one metre along the surface is, along each side of the picture.
    along_u: vec3<f32>,
    along_v: vec3<f32>,
    // Whether there is a picture there at all: bare places are one point of it.
    is_laid: bool,
};

// How it lies, by how the place and the picture change from one pixel to the next.
fn laid(place_x: vec3<f32>, place_y: vec3<f32>, uv_x: vec2<f32>, uv_y: vec2<f32>) -> Laid {
    let turned = uv_x.x * uv_y.y - uv_x.y * uv_y.x;
    if abs(turned) < 1e-16 {
        return Laid(vec3<f32>(0.0), vec3<f32>(0.0), false);
    }
    // One whole picture along each of its sides, in metres.
    let u = (place_x * uv_y.y - place_y * uv_x.y) / turned;
    let v = (place_y * uv_x.x - place_x * uv_y.x) / turned;
    return Laid(u / dot(u, u), v / dot(v, v), true);
}

// How far out a place stands, from 0 for the deepest to 1.
fn stands(uv: vec2<f32>, uv_x: vec2<f32>, uv_y: vec2<f32>) -> f32 {
    return textureSampleGrad(
        pbr_bindings::metallic_roughness_texture,
        pbr_bindings::metallic_roughness_sampler,
        uv,
        uv_x,
        uv_y,
    ).r;
}

// What is seen in a window.
struct Looks {
    // How clear the pane is, and how much of the room behind it is drawn and not its picture.
    clear: f32,
    near: f32,
    // The colour of the room by day, and the light it gives off at night.
    color: vec3<f32>,
    gives: vec3<f32>,
    // What the light that the picture gives off is multiplied by: no two buildings are lit alike.
    tint: vec3<f32>,
};

fn looked_into(
    uv: vec2<f32>,
    uv_x: vec2<f32>,
    uv_y: vec2<f32>,
    lies: Laid,
    ray: vec3<f32>,
    normal: vec3<f32>,
    away: f32,
    paint: vec3<f32>,
) -> Looks {
    var looks = Looks(0.0, 0.0, vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(1.0));
    let place = uv * relief.rooms.xy;
    let cell = floor(place);
    // Whose building it is, by its paint.
    let house = round(dot(paint, vec3<f32>(211.0, 307.0, 401.0)));
    let own = vec4<f32>(
        chance(vec3<f32>(cell, house)),
        chance(vec3<f32>(cell, house + 1009.0)),
        chance(vec3<f32>(cell, house + 2003.0)),
        chance(vec3<f32>(cell, house + 3001.0)),
    );
    let is_dark = own.w < relief.rooms.w;
    let by_screen = own.w > 0.93;
    let light = select(mix(WARM, COOL, own.y * own.y), SCREEN, by_screen)
        * select(mix(0.3, 0.8, own.z), 0.3, by_screen);
    // The picture has warm light of its own.
    looks.tint = select(light / WARM, vec3<f32>(0.0), is_dark);
    let says = textureSampleGrad(
        pbr_bindings::metallic_roughness_texture,
        pbr_bindings::metallic_roughness_sampler,
        uv,
        uv_x,
        uv_y,
    ).b;
    looks.near = 1.0 - smoothstep(relief.room_fades.x, relief.room_fades.y, away);
    looks.clear = smoothstep(CLEAR * 0.5, CLEAR * 0.9, says);
    if !lies.is_laid || looks.near <= 0.0 || looks.clear <= 0.0 {
        return looks;
    }
    // One metre along the picture is so many cells.
    let along = lies.along_u * relief.rooms.x;
    let down = lies.along_v * relief.rooms.y;
    let size = vec3<f32>(1.0 / length(along), 1.0 / length(down), relief.rooms.z);
    let way = vec3<f32>(
        -dot(ray, along) * size.x,
        -dot(ray, down) * size.y,
        max(dot(ray, normal), 0.02),
    );
    let seen = room(size, vec3<f32>((place - cell) * size.xy, 0.0), way, own);
    looks.color = seen.color * seen.day;
    let lit = clamp((says - CLEAR) / (1.0 - CLEAR), 0.0, 1.0);
    looks.gives = seen.color * seen.lamp * lit * select(light, vec3<f32>(0.0), is_dark);
    return looks;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var seen = in;
    var tilt = vec3<f32>(0.0);
    var open = 1.0;
    var looks = Looks(0.0, 0.0, vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(1.0));
    @if(VERTEX_UVS_A) {
        let uv_x = dpdx(in.uv);
        let uv_y = dpdy(in.uv);
        let place_x = dpdx(in.world_position.xyz);
        let place_y = dpdy(in.world_position.xyz);
        let to_eye = view.world_position - in.world_position.xyz;
        let away = length(to_eye);
        let deep = relief.depth.x;
        let level = relief.depth.y;
        let lit = 1.0 - smoothstep(relief.fades.z, relief.fades.w, away);
        if lit > 0.0 {
            let lies = laid(place_x, place_y, uv_x, uv_y);
            if lies.is_laid {
                let normal = normalize(in.world_normal);
                let ray = to_eye / away;
                let facing = max(dot(ray, normal), 0.001);
                let moves = 1.0 - smoothstep(relief.fades.x, relief.fades.y, away);
                if moves > 0.0 {
                    // How far the ray goes aside for each metre in, on the picture.
                    var aside = (normal * facing - ray) / facing;
                    let far = length(aside);
                    aside *= min(1.0, MOST_ASIDE / max(far, 0.001)) * deep * moves;
                    let step = vec2<f32>(dot(aside, lies.along_u), dot(aside, lies.along_v));
                    let layers = ceil(mix(MOST_LAYERS, LEAST_LAYERS, facing));
                    let start = in.uv - step * (1.0 - level);
                    var at = 1.0;
                    var there = stands(start, uv_x, uv_y);
                    var at_before = 1.0;
                    var there_before = there;
                    for (var layer = 1.0; layer <= layers && there < at; layer += 1.0) {
                        at_before = at;
                        there_before = there;
                        at = 1.0 - layer / layers;
                        there = stands(start + step * (1.0 - at), uv_x, uv_y);
                    }
                    // Between the last two layers the ray and the surface meet.
                    let short = max(at_before - there_before, 0.0);
                    let under = max(there - at, 0.0);
                    let met = mix(at_before, at, short / max(short + under, 0.0001));
                    seen.uv = start + step * (1.0 - met);
                    // Less of the sky is seen from a place with something before it on any side.
                    let here = stands(seen.uv, uv_x, uv_y);
                    let to_u = lies.along_u * SHADES_WITHIN;
                    let to_v = lies.along_v * SHADES_WITHIN;
                    let by = vec2<f32>(length(to_u), length(to_v));
                    let over = max(stands(seen.uv - vec2<f32>(0.0, by.y), uv_x, uv_y) - here, 0.0);
                    let left = max(stands(seen.uv - vec2<f32>(by.x, 0.0), uv_x, uv_y) - here, 0.0);
                    let right = max(stands(seen.uv + vec2<f32>(by.x, 0.0), uv_x, uv_y) - here, 0.0);
                    let shut = (2.0 * over + left + right) * deep / SHADES_WITHIN;
                    open = 1.0 - moves * min(shut * SHADES_BY, 1.0 - LEAST_OPEN);
                }
                // The slope, from one dot of the picture, or one pixel where that is wider, to
                // the next.
                let dots = vec2<f32>(textureDimensions(pbr_bindings::metallic_roughness_texture));
                let reach = max(0.75 / dots, 0.5 * max(abs(uv_x), abs(uv_y)));
                let right = stands(seen.uv + vec2<f32>(reach.x, 0.0), uv_x, uv_y);
                let left = stands(seen.uv - vec2<f32>(reach.x, 0.0), uv_x, uv_y);
                let down = stands(seen.uv + vec2<f32>(0.0, reach.y), uv_x, uv_y);
                let up = stands(seen.uv - vec2<f32>(0.0, reach.y), uv_x, uv_y);
                let slope = vec2<f32>(right - left, down - up) * deep / (2.0 * reach);
                tilt = (lies.along_u * slope.x + lies.along_v * slope.y) * lit;
                let steep = length(tilt);
                tilt *= min(1.0, STEEPEST / max(steep, 0.001));
            }
        }
        if relief.rooms.z > 0.0 {
            var paint = vec3<f32>(1.0);
            @if(VERTEX_COLORS)
            paint = in.color.rgb;
            let lies = laid(place_x, place_y, uv_x, uv_y);
            looks = looked_into(seen.uv, uv_x, uv_y, lies, to_eye / away,
                normalize(in.world_normal), away, paint);
        }
    }
    var pbr_input = pbr_input_from_standard_material(seen, is_front);
    pbr_input.material.base_color.a = 1.0;
    pbr_input.N = normalize(pbr_input.N - tilt);
    pbr_input.diffuse_occlusion *= open;
    if relief.rooms.z > 0.0 {
        let emissive = pbr_input.material.emissive;
        let much = looks.clear * looks.near;
        let gives = pbr_bindings::material.emissive.rgb * looks.gives;
        pbr_input.material.emissive = vec4<f32>(mix(emissive.rgb * looks.tint, gives, much), emissive.a);
        let painted = pbr_input.material.base_color.rgb;
        pbr_input.material.base_color = vec4<f32>(
            mix(painted, looks.color + painted * PAINTED_SKY, much), 1.0);
        pbr_input.material.reflectance =
            mix(pbr_input.material.reflectance, vec3<f32>(PANE_MIRRORS), looks.clear);
    }
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
