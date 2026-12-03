// The crowns of the trees: oaks and limes in rounded clumps, firs in skirts, and now and then one
// in blossom or turned gold. Trunks are ordinary boxes and are drawn with the buildings.

import { boxVertex, formOf } from "./box.wgsl";
import { BLOSSOM, CONIFER, GOLDEN, crown } from "./canopy.wgsl";
import { Scene, ambient, finish, hash1, lin, sunlight } from "./scene.wgsl";

@group(0) @binding(0) var<uniform> scene: Scene;
// Three vectors per crown: placement, size, and seed / kind / species.
@group(0) @binding(1) var<storage, read> buildings: array<vec4f>;
@group(0) @binding(2) var shadowMap: texture_depth_2d;
@group(0) @binding(3) var shadowSampler: sampler_comparison;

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

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    var out: Varyings;
    out.place = buildings[instance * 3u];
    out.size = buildings[instance * 3u + 1u];
    out.style = buildings[instance * 3u + 2u];
    out.world = boxVertex(vertex, out.place, out.size, formOf(0.0, out.size, 0.0)).world;
    out.position = scene.viewProj * vec4f(out.world, 1.0);
    return out;
}

fn foliage(species: u32, seed: f32) -> vec3f {
    if species == CONIFER {
        return mix(vec3f(0.13, 0.3, 0.21), vec3f(0.22, 0.4, 0.25), seed);
    }
    if species == BLOSSOM {
        return mix(vec3f(0.95, 0.66, 0.74), vec3f(0.99, 0.88, 0.88), seed);
    }
    if species == GOLDEN {
        return mix(vec3f(0.62, 0.68, 0.26), vec3f(0.86, 0.7, 0.24), seed);
    }
    return mix(vec3f(0.25, 0.46, 0.22), vec3f(0.48, 0.63, 0.3), seed);
}

@fragment
fn fs_main(in: Varyings) -> Drawn {
    let seed = in.style.x;
    let species = u32(in.style.z);
    let sight = normalize(in.world - scene.eye);
    let found = crown(scene.eye, sight, in.place, in.size, seed, species, scene.time);
    if found.reach < 0.0 {
        discard;
    }
    let world = scene.eye + sight * found.reach;
    let normal = found.normal;

    // Leaves in tufts, which melt into one green before they can shimmer.
    let grain = vec2f(world.x + world.y * 0.7, world.z - world.y * 0.6) * select(2.6, 4.2, species == CONIFER);
    let tuft = hash1(floor(grain)) * 0.6 + hash1(floor(grain * 2.3 + 7.0)) * 0.4;
    let detail = clamp(1.5 - (fwidth(grain.x) + fwidth(grain.y)) * 0.6, 0.0, 1.0);
    let albedo = lin(foliage(species, seed)) * mix(1.0, 0.72 + 0.56 * tuft, detail);

    // Light gets a little way round a crown and into it, and the sky does not reach the folds.
    let sun = sunlight(scene, shadowMap, shadowSampler, world, normal, in.position.xy);
    let facing = max((dot(normal, scene.sunDir) + 0.25) / 1.25, 0.0);
    let occlusion = mix(0.4, 1.0, found.up) * (1.0 - 0.6 * found.fold);
    let color = albedo * (scene.sunColor * facing * sun * (1.0 - 0.35 * found.fold) + ambient(scene, normal) * occlusion);

    let clip = scene.viewProj * vec4f(world, 1.0);
    return Drawn(finish(scene, color, world), clip.z / clip.w);
}
