// Light that moving things throw on what is under them: headlamps and tail lamps on the road
// after dark, and the wash a boat leaves on the river. Each is a patch laid flat and added to the
// picture, so nothing here hides anything.

import { Scene, hash1, lin } from "./scene.wgsl";

@group(0) @binding(0) var<uniform> scene: Scene;
// Two vectors per patch: middle x, z and heading; then half the length and half the width of
// what casts it, which kind it is, and how strong.
@group(0) @binding(1) var<storage, read> glows: array<vec4f>;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // Metres ahead of the middle of the vehicle and to its right.
    @location(1) offset: vec2f,
    @location(2) @interpolate(flat) thrown: vec4f,
}

const CORNERS = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
    vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
);

const WASH: f32 = 1.0;
const BEAM_M: f32 = 20.0;
const WASH_LENGTHS: f32 = 5.0;
// `RIVER_DROP_M` in the simulation's skyline, less a little so that the wash lies on the water.
const WATER_M: f32 = -3.3;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    let place = glows[instance * 2u];
    let thrown = glows[instance * 2u + 1u];
    let corner = CORNERS[vertex];
    let wash = thrown.z == WASH;

    // Lamplight reaches well ahead and a little behind; a wash trails far astern and spreads.
    let ahead = select(thrown.x + BEAM_M, thrown.x, wash);
    let behind = select(thrown.x + 3.0, thrown.x * WASH_LENGTHS, wash);
    let aside = select(thrown.y + 3.5, thrown.y + thrown.x * WASH_LENGTHS * 0.4, wash);
    let offset = vec2f(mix(-behind, ahead, corner.x * 0.5 + 0.5), corner.y * aside);

    let heading = place.zw;
    let ground = place.xy + heading * offset.x + vec2f(-heading.y, heading.x) * offset.y;

    var out: Varyings;
    out.world = vec3f(ground.x, select(0.12, WATER_M, wash), ground.y);
    out.position = scene.viewProj * vec4f(out.world, 1.0);
    out.offset = offset;
    out.thrown = thrown;
    return out;
}

// One lamp's pool of light on the road, `at` metres ahead of it and to one side.
fn beam(at: vec2f) -> f32 {
    let ahead = max(at.x, 0.0);
    let spread = 0.45 + 0.2 * ahead;
    return exp(-at.y * at.y / (spread * spread)) * ahead / (ahead + 0.8) / (1.0 + ahead * ahead / 40.0)
        * smoothstep(BEAM_M, BEAM_M * 0.6, ahead);
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let half = in.thrown.xy;
    let far = distance(scene.eye, in.world);
    let haze = exp(-max(far - scene.fogStart, 0.0) * scene.fogDensity);
    var light = vec3f(0.0);

    if in.thrown.z == WASH {
        // Two arms of foam from the bow, churned water astern, and nothing where the hull is.
        let astern = half.x - in.offset.x;
        let out = abs(in.offset.y);
        let reach = half.x * WASH_LENGTHS;
        let fade = smoothstep(0.0, half.x * 0.5, astern) * (1.0 - smoothstep(reach * 0.25, reach, astern));
        let arm = exp(-pow((out - half.y * 0.55 - astern * 0.3) / (0.35 + astern * 0.07), 2.0)) / (1.0 + astern * 0.06);
        let churn = exp(-pow(out / (half.y * 0.75), 2.0)) * smoothstep(half.x * 1.7, half.x * 2.2, astern)
            * (1.0 - smoothstep(reach * 0.1, reach * 0.55, astern));
        let p = in.world.xz;
        let broken = 0.45 + 0.55 * hash1(floor(p * 2.2 + scene.time * vec2f(0.7, 0.4)))
            * (0.6 + 0.4 * sin(astern * 1.6 - scene.time * 3.0));
        let foam = (arm * 0.7 + churn * 0.6) * fade * broken * in.thrown.w;
        light = lin(vec3f(0.95, 0.97, 0.96)) * foam * (scene.skyColor * 0.7 + scene.sunColor * max(scene.sunDir.y, 0.0) * 0.5);
    } else {
        let lamp = vec2f(half.x, half.y - 0.36);
        let front = beam(in.offset - lamp) + beam(in.offset - lamp * vec2f(1.0, -1.0));
        let back = vec2f(-in.offset.x - half.x, abs(in.offset.y) - lamp.y);
        let rear = exp(-dot(back, back) / 1.6) * step(0.0, back.x);
        // On asphalt, which gives back about a tenth of what falls on it.
        light = (lin(vec3f(1.0, 0.9, 0.72)) * front * 1.1 + lin(vec3f(1.0, 0.06, 0.03)) * rear * 0.3)
            * in.thrown.w * scene.night;
    }

    // Alpha is the distance from the eye, which belongs to the ground underneath.
    return vec4f(light * haze, 0.0);
}
