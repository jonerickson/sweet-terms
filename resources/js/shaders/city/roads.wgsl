// Asphalt streets with concrete kerbs, a dashed centre line and lamplight pooling at the corners.
// Every street is drawn three times: first all of them as kerb, then all of them as bare asphalt a
// little narrower, both with rounded ends, and last each street's own length with its markings.
// Where streets meet, at any angle, the asphalt runs together and the kerbs go round the outside,
// and no street's rounded end is painted across the lanes of the next.

import { CORNERS } from "../quad.wgsl";
import { LAMPLIGHT, Scene, finish, hash1, lin, shade, sunlight } from "./scene.wgsl";

@group(0) @binding(0) var<uniform> scene: Scene;
// Each street's two ends, in metres.
@group(0) @binding(1) var<storage, read> streets: array<vec4f>;
// Each street's class, and half the width of the widest road crossing it at either end.
@group(0) @binding(2) var<storage, read> classes: array<vec4f>;
@group(0) @binding(3) var shadowMap: texture_depth_2d;
@group(0) @binding(4) var shadowSampler: sampler_comparison;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // Metres along the street, its length, and metres across it.
    @location(1) lane: vec3f,
    // 0 for the kerb, 1 for bare asphalt, 2 for the marked length.
    @location(2) @interpolate(flat) carriageway: u32,
    // Class, and how far from each end the intersection reaches.
    @location(3) @interpolate(flat) way: vec3f,
}

const LOCAL: u32 = 0u;
const COLLECTOR: u32 = 1u;
const ARTERIAL: u32 = 2u;
const HIGHWAY: u32 = 3u;
// `Road::half_width_m` in the simulation, and `ROAD_HALF_WIDTHS_M` in `engine/cityGeometry.ts`.
const HALF_WIDTHS_M = array<f32, 4>(5.0, 6.5, 9.0, 14.0);
// Also `KERB_M` in `engine/citizens.ts`, which walks the citizens along the middle of it.
const KERB_M: f32 = 0.9;
// The traffic keeps to the lanes drawn here: `LANES_M` in `engine/traffic.ts`.
const LANE_M: f32 = 3.5;
const WHITE = vec3f(0.95, 0.93, 0.88);
const YELLOW = vec3f(0.95, 0.74, 0.22);

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    let count = arrayLength(&streets);
    let street = streets[instance % count];
    let way = classes[instance % count];
    let half = HALF_WIDTHS_M[u32(way.x)];
    let corner = vec2f(CORNERS[vertex].x * 0.5 + 0.5, CORNERS[vertex].y);
    let span = distance(street.xy, street.zw);
    let along = (street.zw - street.xy) / span;
    let across = vec2f(-along.y, along.x);

    // Each end runs on by the half width, to be rounded off where it meets other streets.
    let metres = mix(-half, span + half, corner.x);
    let ground = street.xy + along * metres + across * corner.y * half;

    var out: Varyings;
    out.world = vec3f(ground.x, 0.05, ground.y);
    out.position = scene.viewProj * vec4f(out.world, 1.0);
    out.lane = vec3f(metres, span, corner.y * half);
    out.carriageway = instance / count;
    out.way = way.xyz;
    return out;
}

// A painted line `half` metres either side of `at`, softened where a pixel covers `soft` metres.
fn stripe(at: f32, half: f32, soft: f32) -> f32 {
    return 1.0 - smoothstep(half - soft * 0.5, half + soft * 0.5, abs(at));
}

fn dashes(along: f32) -> f32 {
    return step(0.6, fract(along / 9.0));
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let soft = fwidth(in.lane.z) + 0.01;
    let detail = clamp(1.6 - fwidth(in.lane.x) * 0.7, 0.0, 1.0);
    let rank = u32(in.way.x);
    let beyond = max(max(-in.lane.x, in.lane.x - in.lane.y), 0.0);
    let from_middle = length(vec2f(beyond, in.lane.z));
    let half = HALF_WIDTHS_M[rank];
    // A highway has shoulders where a street has kerbs.
    let kerb = select(KERB_M, 0.6, rank == HIGHWAY);
    if from_middle > half - kerb * f32(min(in.carriageway, 1u)) {
        discard;
    }
    let marked = f32(in.carriageway == 2u);
    let out = abs(in.lane.z);
    let reach = half - kerb;

    // Markings stop where the street runs into the road that crosses it.
    let from_start = in.lane.x - in.way.y;
    let from_end = in.lane.y - in.lane.x - in.way.z;
    let meets_start = step(0.5, in.way.y);
    let meets_end = step(0.5, in.way.z);
    let to_junction = min(mix(1000.0, from_start, meets_start), mix(1000.0, from_end, meets_end));
    let room = step(in.way.y + in.way.z + 16.0, in.lane.y);
    let crossing_m = select(4.6, 0.0, rank == HIGHWAY);
    let clear = step(crossing_m, to_junction) * step(0.0, in.lane.x) * step(in.lane.x, in.lane.y) * marked;
    // The marked length stops at the junction, and leaves the junction itself bare.
    if in.carriageway == 2u && (beyond > 0.0 || to_junction < 0.0) {
        discard;
    }

    var albedo = lin(vec3f(0.66, 0.65, 0.63)) * (0.94 + 0.06 * hash1(floor(in.world.xz * 0.9)));
    if in.carriageway >= 1u {
        // Asphalt is never one grey: it is patched, and worn paler where the wheels run.
        let mottle = hash1(floor(in.world.xz / 6.0)) * 0.5 + hash1(floor(in.world.xz * 1.7)) * 0.5;
        let in_lane = fract((out - select(0.0, 1.0, rank >= ARTERIAL)) / LANE_M);
        let worn = (smoothstep(0.12, 0.26, in_lane) * smoothstep(0.42, 0.3, in_lane)
            + smoothstep(0.58, 0.7, in_lane) * smoothstep(0.88, 0.74, in_lane)) * clear;
        let tone = select(0.36, 0.3, rank == HIGHWAY);
        albedo = lin(vec3f(tone, tone, tone + 0.015)) * (0.86 + 0.2 * mottle * detail + 0.1 * worn * detail);

        var paint = 0.0;
        var colour = lin(WHITE);
        if rank == LOCAL {
            paint = stripe(in.lane.z, 0.07, soft) * dashes(in.lane.x);
        } else if rank == COLLECTOR {
            // A double line down the middle, and a parking lane marked off on either side.
            let middle = stripe(out - 0.16, 0.06, soft);
            let parking = stripe(out - (reach - 2.3), 0.05, soft) * dashes(in.lane.x * 2.0);
            paint = max(middle, parking * 0.7);
            colour = mix(lin(WHITE), lin(YELLOW), middle);
        } else if rank == ARTERIAL {
            // Two lanes each way either side of a painted median.
            let median = stripe(out - 0.9, 0.07, soft);
            let hatch = step(out, 0.8) * step(0.75, fract((in.lane.x + in.lane.z) / 2.4)) * 0.6;
            let lanes = stripe(out - (1.0 + LANE_M), 0.06, soft) * dashes(in.lane.x);
            paint = max(max(median, hatch), lanes);
            colour = mix(lin(WHITE), lin(YELLOW), max(median, hatch));
        } else {
            // Three lanes each way, a barrier between them and a shoulder outside.
            let lanes = max(stripe(out - (1.0 + LANE_M), 0.07, soft), stripe(out - (1.0 + 2.0 * LANE_M), 0.07, soft))
                * dashes(in.lane.x);
            let edges = max(stripe(out - (1.0 + 3.0 * LANE_M), 0.08, soft), stripe(out - 0.95, 0.08, soft));
            paint = max(lanes, edges);
            colour = mix(lin(WHITE), lin(YELLOW), stripe(out - 0.95, 0.12, soft));
            albedo = mix(albedo, albedo * 1.25, step(1.0 + 3.0 * LANE_M + 0.1, out) * marked);
        }
        albedo = mix(albedo, colour, paint * 0.8 * clear * detail);

        if rank == HIGHWAY {
            let barrier = stripe(in.lane.z, 0.42, soft);
            albedo = mix(albedo, lin(vec3f(0.7, 0.69, 0.66)) * (0.9 + 0.1 * step(0.5, fract(in.lane.x / 4.0))), barrier * marked);
        } else {
            // A stop line across the lanes arriving at a junction, and a crossing beyond it.
            // Traffic keeps to the right, which is the side of a street where `lane.z` is above zero.
            let arriving = select(-in.lane.z, in.lane.z, from_end < from_start);
            let stop = stripe(to_junction - crossing_m + 0.3, 0.2, soft) * step(0.15, arriving);
            let zebra = stripe(to_junction - 2.1, 1.4, soft) * step(0.5, fract(in.lane.z / 1.1 + 0.25))
                * step(out, reach - 0.3);
            albedo = mix(albedo, lin(WHITE), max(stop, zebra) * 0.75 * detail * room * marked);
        }
    }

    let normal = vec3f(0.0, 1.0, 0.0);
    let sun = sunlight(scene, shadowMap, shadowSampler, in.world, normal, in.position.xy);
    var color = shade(scene, albedo, normal, sun, 1.0);

    // Lamplight pools where streets cross. It falls off with distance from the corner alone, so
    // that every street lying under a pool is lit alike.
    let from_start_m = length(vec2f(in.lane.x, in.lane.z));
    let from_end_m = length(vec2f(in.lane.y - in.lane.x, in.lane.z));
    let to_corner = min(mix(1000.0, from_start_m, meets_start), mix(1000.0, from_end_m, meets_end));
    let pool = exp(-to_corner * to_corner / 220.0);
    // A highway is lit from end to end, by tall lamps down its middle.
    let lit = max(pool, f32(rank == HIGHWAY) * 0.55 * (0.7 + 0.3 * cos(in.lane.x * 0.196)));
    color += albedo * lin(LAMPLIGHT) * 2.2 * lit * scene.night;

    return finish(scene, color, in.world);
}
