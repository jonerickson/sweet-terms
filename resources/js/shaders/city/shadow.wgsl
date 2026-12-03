// Buildings as the sun sees them, for the shadow map.

import { boxVertex, formOf } from "./box.wgsl";

struct Params {
    shadowProj: mat4x4f,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> buildings: array<vec4f>;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> @builtin(position) vec4f {
    let size = buildings[instance * 3u + 1u];
    let style = buildings[instance * 3u + 2u];
    let box = boxVertex(vertex, buildings[instance * 3u], size, formOf(style.y, size, style.w));
    return params.shadowProj * vec4f(box.world, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4f {
    return vec4f(0.0);
}
