// What shows above the horizon: the sky as the air scatters it, the sun or moon, and stars once it is dark.

import { skyUv } from "./atmosphere.wgsl";
import { Scene, hash1 } from "./scene.wgsl";

struct Params {
    forward: vec3f,
    tanHalfFov: f32,
    right: vec3f,
    aspect: f32,
    up: vec3f,
}

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<uniform> params: Params;
@group(0) @binding(2) var skyMap: texture_2d<f32>;
@group(0) @binding(3) var skySampler: sampler;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) ray: vec3f,
}

// Farther than anything in the city, so the depth of field treats the sky as the far distance.
const SKY_DISTANCE_M: f32 = 30000.0;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> Varyings {
    let corner = vec2f(f32((vertex << 1u) & 2u), f32(vertex & 2u)) * 2.0 - 1.0;
    var out: Varyings;
    out.position = vec4f(corner, 1.0, 1.0);
    out.ray = params.forward
        + params.right * corner.x * params.tanHalfFov * params.aspect
        + params.up * corner.y * params.tanHalfFov;
    return out;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let ray = normalize(in.ray);
    var color = textureSampleLevel(skyMap, skySampler, skyUv(ray), 0.0).rgb;

    // The disc is drawn larger than life, as a lens would flare it, and dimmer after dark, when it is the moon.
    let toward = dot(ray, scene.sunDir);
    let disc = smoothstep(0.99955, 0.9998, toward) * mix(26.0, 9.0, scene.night);
    let halo = pow(max(toward, 0.0), 220.0) * mix(0.5, 0.25, scene.night);
    color += scene.sunColor * (disc + halo) * smoothstep(-0.01, 0.02, ray.y);

    let cell = floor(ray * 240.0);
    let roll = hash1(cell.xz + cell.y * 17.0);
    let twinkle = 0.6 + 0.4 * sin(scene.time * 2.0 + roll * 90.0);
    color += vec3f(0.85, 0.9, 1.0) * step(0.997, roll) * twinkle * 0.5 * scene.night * smoothstep(0.03, 0.25, ray.y);

    return vec4f(color, SKY_DISTANCE_M);
}
