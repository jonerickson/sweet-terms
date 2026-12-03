// The whole sky above the horizon, painted into a small map once a frame. The sky itself, and
// everything that reflects it, reads from the map.

import { scatter, skyDirection } from "./atmosphere.wgsl";

struct Params {
    sun: vec3f,
    sunPower: f32,
    moon: vec3f,
    moonPower: f32,
    // What a city throws up into its own night sky.
    glow: vec3f,
}

@group(0) @binding(0) var<uniform> params: Params;

@fragment
fn fs_main(@location(0) uv: vec2f) -> @location(0) vec4f {
    let ray = skyDirection(uv);
    var color = scatter(ray, params.sun) * params.sunPower + params.glow * (1.0 + 2.0 * pow(1.0 - ray.y, 6.0));
    if params.moonPower > 0.0 {
        color += scatter(ray, params.moon) * params.moonPower;
    }
    return vec4f(color, 1.0);
}
