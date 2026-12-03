// One simulation tick for every citizen. Must match `advance` in crates/city-sim/src/world.rs exactly.

struct Params {
    nodeCount: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
// x: edge | offset << 16, y: dest | speed << 16 | state << 24, z: x as of the previous tick, w: spare.
@group(0) @binding(1) var<storage, read_write> agents: array<vec4u>;
// x: from | to << 16, y: length.
@group(0) @binding(2) var<storage, read> edges: array<vec2u>;
@group(0) @binding(3) var<storage, read> outEdges: array<vec4u>;
@group(0) @binding(4) var<storage, read> hops: array<u32>;

const WALKING: u32 = 1u;

fn next_slot(node: u32, dest: u32) -> u32 {
    let index = dest * params.nodeCount + node;
    return (hops[index >> 2u] >> ((index & 3u) * 8u)) & 0xffu;
}

@compute @workgroup_size(256)
fn cs_main(@builtin(global_invocation_id) id: vec3u) {
    let index = id.x;
    if index >= arrayLength(&agents) {
        return;
    }

    var agent = agents[index];
    if (agent.y >> 24u) != WALKING {
        return;
    }

    let dest = agent.y & 0xffffu;
    let speed = (agent.y >> 16u) & 0xffu;
    var edge = agent.x & 0xffffu;
    var travelled = (agent.x >> 16u) + speed;
    var arrived = false;

    loop {
        let street = edges[edge];
        if travelled < street.y {
            break;
        }
        let reached = street.x >> 16u;
        if reached == dest {
            arrived = true;
            break;
        }
        travelled -= street.y;
        edge = outEdges[reached][next_slot(reached, dest)];
    }

    agent.z = agent.x;
    if arrived {
        agent.y = dest;
    } else {
        agent.x = edge | (travelled << 16u);
    }
    agents[index] = agent;
}
