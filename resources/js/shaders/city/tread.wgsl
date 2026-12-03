// Where people are walking, laid on the pavements as warmth: the busier a kerb has lately been,
// the more it glows, in a cold light. Seen from far off, where one citizen is less than a pixel, this is the city's
// footfall; close to, it fades and the citizens themselves take over.

import { Scene, finish, lin } from "./scene.wgsl";

struct Params {
    // From 0 close to the ground to 1 far above it.
    strength: f32,
}

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<uniform> params: Params;
// x: from | to << 16, y: length in simulation units.
@group(0) @binding(2) var<storage, read> edges: array<vec2u>;
@group(0) @binding(3) var<storage, read> nodes: array<vec2f>;
@group(0) @binding(4) var<storage, read> kerbs: array<f32>;
// Citizens lately walking each direction of each street.
@group(0) @binding(5) var<storage, read> tread: array<f32>;
// How far short of each end the strip stops, in metres: the width of the road it meets there,
// so that two streets' strips never lie over one another in an intersection.
@group(0) @binding(6) var<storage, read> setbacks: array<vec2f>;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) at: vec2f,
    @location(1) world: vec3f,
    @location(2) @interpolate(flat) heat: f32,
}

const CORNERS = array<vec2f, 6>(
    vec2f(0.0, -1.0), vec2f(1.0, -1.0), vec2f(0.0, 1.0),
    vec2f(0.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
);

const HALF_WIDTH_M: f32 = 2.4;
// `UNITS_PER_M` in the world files.
const UNITS_PER_M: f32 = 256.0;
// Walkers to each hundred metres of kerb at which the glow is about two thirds of full.
const BUSY: f32 = 9.0;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    let street = edges[instance];
    let corner = CORNERS[vertex];
    let begins = nodes[street.x & 0xffffu];
    let ends = nodes[street.x >> 16u];
    let heading = normalize(ends - begins);
    let right = vec2f(-heading.y, heading.x);
    let span = distance(begins, ends);
    let setback = setbacks[instance];
    let along = mix(min(setback.x, span * 0.45), span - min(setback.y, span * 0.45), corner.x);
    let ground = begins + heading * along + right * (kerbs[instance] + corner.y * HALF_WIDTH_M);

    let per_hundred_m = tread[instance] / max(f32(street.y) / UNITS_PER_M, 1.0) * 100.0;

    var out: Varyings;
    out.world = vec3f(ground.x, 0.16, ground.y);
    out.position = scene.viewProj * vec4f(out.world, 1.0);
    out.at = corner;
    out.heat = (1.0 - exp(-per_hundred_m / BUSY)) * params.strength;
    return out;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let across = 1.0 - in.at.y * in.at.y;
    let cover = in.heat * across * 0.7;
    if cover < 0.01 {
        discard;
    }
    // Cold light, so that it is taken neither for lamplight nor for any one trade's custom.
    let ember = mix(lin(vec3f(0.3, 0.72, 0.95)), lin(vec3f(0.8, 0.97, 1.0)), in.heat);
    let lit = ember * (scene.sunColor * 0.8 + scene.skyColor * 0.7) + ember * mix(0.3, 2.2, scene.night);
    return vec4f(finish(scene, lit, in.world).rgb, cover);
}
