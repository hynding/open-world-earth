// How little light from all around gets to each place, out of how far off everything drawn is.
// First worked out for one dot in four, then smoothed, and then laid over the lit scene.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Lens {
    // Half of the view to the side and up, one metre before the camera, in metres; the nearest
    // distance drawn, in metres; and how dark the darkest corner is, 0 to 1.
    half_view: vec4<f32>,
};

@if(MULTISAMPLED)
@group(0) @binding(0) var depths: texture_depth_multisampled_2d;
@else
@group(0) @binding(0) var depths: texture_depth_2d;
@group(0) @binding(1) var<uniform> lens: Lens;
@if(SMOOTHS || LAYS)
@group(0) @binding(2) var shade: texture_2d<f32>;

// How many dots of the scene one of the shade is, each way.
const COARSER: i32 = 2;
// At how many places round it a dot looks for what keeps light off, and how many turns they
// make round it.
const PLACES: i32 = 12;
const TURNS: f32 = 7.0;
// In which order the dots of every four by four are, so that those next to one another look far
// apart.
const ORDERS: array<i32, 16> =
    array<i32, 16>(0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
// How far off those are at most, in metres, how much farther for each metre away from the
// camera, and the most, as a share of the height of the view.
const REACH_M: f32 = 1.3;
const REACH_GROWS: f32 = 0.022;
const REACH_MOST: f32 = 0.22;
// How steeply something has to stand over a surface to count, as a sine, and how strongly it
// does.
const LEAST_SINE: f32 = 0.06;
const STRENGTH: f32 = 2.5;
// The least light that is left, as a share.
const LEAST: f32 = 0.3;
// From where to where the shade is lost, in metres.
const LOST: vec2<f32> = vec2<f32>(60.0, 130.0);
// The distance of what has nothing before it, in metres, and the most of anything: the shade
// keeps distances in half a number each, which holds no more than 65,504. What comes of more
// is for each card to say.
const ENDLESS: f32 = 6.0e4;
const TURN: f32 = 6.2831853;

fn away_m(dot_at: vec2<i32>) -> f32 {
    let within = clamp(dot_at, vec2<i32>(0), vec2<i32>(textureDimensions(depths)) - 1);
    let depth = textureLoad(depths, within, 0);
    return min(select(ENDLESS, lens.half_view.z / max(depth, 1.0e-9), depth > 1.0e-8), ENDLESS);
}

// A number from 0 to 1 for each dot, the same every time.
fn chance(at: vec2<f32>) -> f32 {
    return fract(52.982919 * fract(dot(at, vec2<f32>(0.06711056, 0.00583715))));
}

// Where what is drawn in a dot is, as the camera sees it, in metres.
fn seen(dot_at: vec2<i32>, size: vec2<f32>) -> vec3<f32> {
    let side = (vec2<f32>(dot_at) + 0.5) / size * 2.0 - 1.0;
    return vec3<f32>(side * vec2<f32>(lens.half_view.x, -lens.half_view.y), -1.0) * away_m(dot_at);
}

// The smaller of two steps from a place to those beside it: the other may go over an edge.
fn shorter(one: vec3<f32>, two: vec3<f32>) -> vec3<f32> {
    return select(two, one, abs(one.z) < abs(two.z));
}

// How much light is left, and how far off the place is, in metres.
@if(!SMOOTHS && !LAYS)
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec2<f32> {
    let size = vec2<f32>(textureDimensions(depths));
    let cell = vec2<i32>(in.position.xy);
    let dot_at = cell * COARSER;
    let here = seen(dot_at, size);
    let away = -here.z;
    let strong = lens.half_view.w * (1.0 - smoothstep(LOST.x, LOST.y, away));
    if strong <= 0.0 {
        return vec2<f32>(1.0, away);
    }
    let across = shorter(seen(dot_at + vec2<i32>(1, 0), size) - here,
        here - seen(dot_at - vec2<i32>(1, 0), size));
    let down = shorter(seen(dot_at + vec2<i32>(0, 1), size) - here,
        here - seen(dot_at - vec2<i32>(0, 1), size));
    let normal = normalize(cross(down, across));
    let reach = REACH_M + REACH_GROWS * away;
    // That many dots.
    let wide = min(reach / (away * lens.half_view.y) * 0.5, REACH_MOST) * size.y;
    // Each of sixteen neighbours looks another way; the smoothing takes them together.
    var orders = ORDERS;
    let order = orders[(cell.x & 3) + (cell.y & 3) * 4];
    let turned = f32(order) / 16.0;
    // And a little by chance, or a long straight edge near by would show in steps.
    let begins = (f32((order * 11) & 15) + chance(in.position.xy)) / 16.0;
    var stopped = 0.0;
    for (var place = 0; place < PLACES; place += 1) {
        let far = (f32(place) + 0.1 + 0.9 * begins) / f32(PLACES);
        let way = (far * TURNS + turned) * TURN;
        let off = vec2<f32>(cos(way), sin(way)) * max(far * wide, 1.0);
        let there = seen(dot_at + vec2<i32>(round(off)), size) - here;
        let long = length(there);
        let sine = dot(there, normal) / max(long, 1.0e-4);
        let near = 1.0 - clamp(long * long / (reach * reach), 0.0, 1.0);
        stopped += near * max(sine - LEAST_SINE, 0.0);
    }
    let left = max(1.0 - STRENGTH * stopped / f32(PLACES), LEAST);
    return vec2<f32>(1.0 - strong * (1.0 - left), away);
}

// How much one dot of the shade counts for a place so far off: what is farther or nearer by more
// than a slope makes is another thing.
fn alike(one: f32, away: f32) -> f32 {
    return max(1.0 - abs(one - away) / (0.03 * away + 0.05), 0.0) + 0.0001;
}

// How much a dot of the shade counts for one so many away: that is every four in a row, and those
// beside them, taken together, and every four by four hold all ways that are looked.
const COUNTS: array<f32, 5> = array<f32, 5>(1.0, 2.0, 2.0, 2.0, 1.0);

// The same smoothed.
@if(SMOOTHS)
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec2<f32> {
    let cell = vec2<i32>(in.position.xy);
    let most = vec2<i32>(textureDimensions(shade)) - 1;
    let away = textureLoad(shade, cell, 0).g;
    var sum = vec2<f32>(0.0);
    if away > LOST.y {
        return vec2<f32>(1.0, away);
    }
    var counts = COUNTS;
    for (var row = -2; row <= 2; row += 1) {
        for (var column = -2; column <= 2; column += 1) {
            let at = clamp(cell + vec2<i32>(column, row), vec2<i32>(0), most);
            let one = textureLoad(shade, at, 0).rg;
            sum += vec2<f32>(one.x, 1.0) * alike(one.y, away)
                * counts[row + 2] * counts[column + 2];
        }
    }
    return vec2<f32>(sum.x / sum.y, away);
}

// What the lit scene is multiplied by.
@if(LAYS)
@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dot_at = vec2<i32>(in.position.xy);
    let away = away_m(dot_at);
    if away > LOST.y {
        return vec4<f32>(1.0);
    }
    let most = vec2<i32>(textureDimensions(shade)) - 1;
    let place = vec2<f32>(dot_at) / f32(COARSER);
    let first = floor(place);
    let part = place - first;
    var sum = vec2<f32>(0.0);
    for (var corner = 0; corner < 4; corner += 1) {
        let off = vec2<i32>(corner & 1, corner >> 1);
        let one = textureLoad(shade, clamp(vec2<i32>(first) + off, vec2<i32>(0), most), 0).rg;
        let share = mix(1.0 - part, part, vec2<f32>(off));
        sum += vec2<f32>(one.x, 1.0) * (share.x * share.y + 0.001) * alike(one.y, away);
    }
    let left = sum.x / sum.y;
    return vec4<f32>(left, left, left, 1.0);
}
