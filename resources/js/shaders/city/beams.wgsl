// A column of light over every shop that is trading, as tall as its trade is brisk just now: each
// customer through the door lifts it, and it sinks again between them. A bar chart the city draws
// of itself.

import { Scene, finish, trade_colour } from "./scene.wgsl";

struct Params {
    focal: f32,
    // The slot of the one shop being picked out, plus one; zero for none.
    focus: f32,
}

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<uniform> params: Params;
// For each shop: x, the height of its roof, z, and its slot in `warmth` (intersection × 8 + trade).
@group(0) @binding(2) var<storage, read> doors: array<vec4f>;
@group(0) @binding(3) var<storage, read> warmth: array<f32>;

struct Varyings {
    @builtin(position) position: vec4f,
    // Across the beam from -1 to 1, and up it from 0 to 1.
    @location(0) at: vec2f,
    @location(1) world: vec3f,
    @location(2) @interpolate(flat) tint: vec4f,
}

const CORNERS = array<vec2f, 6>(
    vec2f(-1.0, 0.0), vec2f(1.0, 0.0), vec2f(-1.0, 1.0),
    vec2f(-1.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
);

const HALF_WIDTH_M: f32 = 2.6;
const MIN_HALF_WIDTH_PX: f32 = 2.2;
const STUB_M: f32 = 9.0;
const FULL_M: f32 = 80.0;
// The warmth at which a beam has reached about two thirds of its height.
const BRISK: f32 = 7.0;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    let door = doors[instance];
    let corner = CORNERS[vertex];
    let slot = u32(door.w);
    let level = 1.0 - exp(-warmth[slot] / BRISK);

    let foot = vec3f(door.x, door.y, door.z);
    let to_eye = scene.eye - foot;
    let right = normalize(vec3f(to_eye.z, 0.0, -to_eye.x));
    let half_px = HALF_WIDTH_M * params.focal / max(length(to_eye), 0.01);
    let half = HALF_WIDTH_M * max(1.0, MIN_HALF_WIDTH_PX / half_px);
    let height = STUB_M + FULL_M * level;

    let picked = params.focus == door.w + 1.0;
    let aside = params.focus != 0.0 && !picked;

    var out: Varyings;
    out.world = foot + right * corner.x * half + vec3f(0.0, corner.y * height, 0.0);
    out.position = scene.viewProj * vec4f(out.world, 1.0);
    out.at = corner;
    out.tint = vec4f(
        trade_colour(slot & 7u),
        (0.62 + 0.3 * level) * select(1.0, 0.15, aside),
    );
    return out;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let across = 1.0 - in.at.x * in.at.x;
    // Solid at the foot and gone at the top, with a bright spine.
    let cover = across * (0.45 + 0.55 * across) * (1.0 - in.at.y * in.at.y) * in.tint.a;
    if cover < 0.01 {
        discard;
    }
    let lit = in.tint.rgb * (scene.sunColor * 0.8 + scene.skyColor * 0.7)
        + in.tint.rgb * mix(0.5, 3.5, scene.night);
    return vec4f(finish(scene, lit, in.world).rgb, min(cover, 0.92));
}
