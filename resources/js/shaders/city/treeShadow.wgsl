// The crowns of the trees as the sun sees them, for the shadow map.

import { boxVertex, formOf } from "./box.wgsl";
import { crown } from "./canopy.wgsl";

struct Params {
    shadowProj: mat4x4f,
    sunDir: vec3f,
    time: f32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> buildings: array<vec4f>;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) @interpolate(flat) place: vec4f,
    @location(2) @interpolate(flat) size: vec4f,
    @location(3) @interpolate(flat) style: vec4f,
}

struct Drawn {
    @location(0) color: vec4f,
    @builtin(frag_depth) depth: f32,
}

// The sun is far enough away that every ray from it runs the same way.
const SUN_M: f32 = 200.0;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    var out: Varyings;
    out.place = buildings[instance * 3u];
    out.size = buildings[instance * 3u + 1u];
    out.style = buildings[instance * 3u + 2u];
    out.world = boxVertex(vertex, out.place, out.size, formOf(0.0, out.size, 0.0)).world;
    out.position = params.shadowProj * vec4f(out.world, 1.0);
    return out;
}

@fragment
fn fs_main(in: Varyings) -> Drawn {
    let origin = in.world + params.sunDir * SUN_M;
    let found = crown(origin, -params.sunDir, in.place, in.size, in.style.x, u32(in.style.z), params.time);
    if found.reach < 0.0 {
        discard;
    }
    let clip = params.shadowProj * vec4f(origin - params.sunDir * found.reach, 1.0);
    return Drawn(vec4f(0.0), clip.z / clip.w);
}
