// Every frame: place each walking citizen between its last two ticks and keep those on screen.

struct Params {
    viewProj: mat4x4f,
    alpha: f32,
    // One shop to pick out: its door's intersection plus one, with its trade above bit 20. Zero for none.
    focus: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> agents: array<vec4u>;
@group(0) @binding(2) var<storage, read> edges: array<vec2u>;
// Intersection positions in metres, centred on the city.
@group(0) @binding(3) var<storage, read> nodes: array<vec2f>;
@group(0) @binding(4) var<storage, read_write> visible: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> args: array<atomic<u32>, 4>;
// How far to the right of the middle of each street its walkers keep, in metres: on the kerb,
// out of the way of the traffic.
@group(0) @binding(6) var<storage, read> kerbs: array<f32>;

const WALKING: u32 = 1u;

// Citizens share a kerb without sharing a line: each keeps their own distance from its middle.
const SPREAD_M: f32 = 2.2;

fn place(packed: u32, index: u32) -> vec2f {
    let street = edges[packed & 0xffffu];
    let along = f32(packed >> 16u) / f32(street.y);
    let begins = nodes[street.x & 0xffffu];
    let ends = nodes[street.x >> 16u];
    let heading = normalize(ends - begins);
    let lane = (f32((index * 2654435761u) >> 24u) / 255.0 - 0.5) * SPREAD_M;
    return mix(begins, ends, along) + vec2f(-heading.y, heading.x) * (kerbs[packed & 0xffffu] + lane);
}

@compute @workgroup_size(256)
fn cs_main(@builtin(global_invocation_id) id: vec3u) {
    let index = id.x;
    if index >= arrayLength(&agents) {
        return;
    }

    let agent = agents[index];
    if (agent.y >> 24u) != WALKING {
        return;
    }

    let world = mix(place(agent.z, index), place(agent.x, index), params.alpha);
    let clip = params.viewProj * vec4f(world.x, 0.0, world.y, 1.0);
    let reach = clip.w * 1.02;
    if clip.w > 0.0 && abs(clip.x) <= reach && abs(clip.y) <= reach {
        let slot = atomicAdd(&args[1], 1u);
        // The last float is the errand, eight more if another shop is being picked out, sixteen
        // more if this citizen is bound for the one that is, and in its fraction the way the street runs as a part of a turn.
        let street = edges[agent.x & 0xffffu];
        let run = nodes[street.x >> 16u] - nodes[street.x & 0xffffu];
        let turn = fract(atan2(run.y, run.x) / 6.2831853 + 1.0) * 0.999;
        let errand = min(agent.w, 7u);
        let wanted = (agent.y & 0xffffu) + 1u == (params.focus & 0xfffffu) && errand == params.focus >> 20u;
        let aside = params.focus != 0u && !(errand != 0u && wanted);
        let bound = params.focus != 0u && !aside;
        visible[slot] = vec4f(
            world,
            f32(index & 0xffu),
            f32(errand + select(0u, 8u, aside) + select(0u, 16u, bound)) + turn,
        );
    }
}
