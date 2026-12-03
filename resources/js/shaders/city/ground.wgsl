// The pavement, the cake board the city stands on, and the dark tabletop beyond it.

import { skyUv } from "./atmosphere.wgsl";
import { Scene, finish, hash1, lin, shade, sunlight } from "./scene.wgsl";

struct Params {
    // Half the width of the city, in metres.
    half: f32,
}

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<uniform> params: Params;
@group(0) @binding(2) var shadowMap: texture_depth_2d;
@group(0) @binding(3) var shadowSampler: sampler_comparison;
@group(0) @binding(4) var skyMap: texture_2d<f32>;
@group(0) @binding(5) var skySampler: sampler;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
}

const CORNERS = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
    vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
);

const REACH_M: f32 = 30000.0;
const BOARD_MARGIN_M: f32 = 170.0;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> Varyings {
    let corner = CORNERS[vertex] * REACH_M;
    var out: Varyings;
    out.world = vec3f(corner.x, 0.0, corner.y);
    out.position = scene.viewProj * vec4f(out.world, 1.0);
    return out;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let p = in.world.xz;
    let outside = abs(p) - vec2f(params.half);
    let from_city = length(max(outside, vec2f(0.0))) + min(max(outside.x, outside.y), 0.0);
    // A scalloped edge, like the doily under a cake.
    let from_board = from_city - BOARD_MARGIN_M + 14.0 * abs(sin(atan2(p.y, p.x) * 44.0));

    var albedo: vec3f;
    if from_city < 12.0 {
        // Paving slabs, each a slightly different grey.
        albedo = lin(vec3f(0.74, 0.72, 0.69)) * (0.9 + 0.1 * hash1(floor(p * 0.5)));
    } else if from_board < 0.0 {
        let gilt = smoothstep(-34.0, -30.0, from_board) * smoothstep(-22.0, -26.0, from_board);
        albedo = mix(lin(vec3f(1.0, 0.965, 0.914)), lin(vec3f(0.86, 0.68, 0.36)), gilt);
    } else {
        // The board rests on the table, and darkens it where they meet.
        albedo = lin(vec3f(0.17, 0.13, 0.27)) * mix(0.3, 1.0, smoothstep(0.0, 90.0, from_board));
    }

    let normal = vec3f(0.0, 1.0, 0.0);
    let sun = sunlight(scene, shadowMap, shadowSampler, in.world, normal, in.position.xy);
    let lit = finish(scene, shade(scene, albedo, normal, sun, 1.0), in.world);
    // Far away the table dissolves into the sky behind it, so the horizon has no edge.
    let away = normalize(in.world - scene.eye);
    let horizon = textureSampleLevel(skyMap, skySampler, skyUv(vec3f(away.x, 0.0, away.z)), 0.0).rgb;
    return vec4f(mix(lit.rgb, horizon, smoothstep(3500.0, 11000.0, length(p))), lit.a);
}
