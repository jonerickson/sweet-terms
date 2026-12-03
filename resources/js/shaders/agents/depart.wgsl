// Applies one tick's departures: each citizen sets off from where they stand towards a destination.

struct Params {
    nodeCount: u32,
    departCount: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read_write> agents: array<vec4u>;
@group(0) @binding(2) var<storage, read> outEdges: array<vec4u>;
@group(0) @binding(3) var<storage, read> hops: array<u32>;
// x: agent, y: dest | speed << 16 | errand << 24.
@group(0) @binding(4) var<storage, read> departs: array<vec2u>;

const WALKING: u32 = 1u;

fn next_slot(node: u32, dest: u32) -> u32 {
    let index = dest * params.nodeCount + node;
    return (hops[index >> 2u] >> ((index & 3u) * 8u)) & 0xffu;
}

@compute @workgroup_size(64)
fn cs_main(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= params.departCount {
        return;
    }

    let depart = departs[id.x];
    var agent = agents[depart.x];
    let here = agent.y & 0xffffu;
    let dest = depart.y & 0xffffu;

    agent.x = outEdges[here][next_slot(here, dest)];
    agent.y = (depart.y & 0xffffffu) | (WALKING << 24u);
    // The spare word carries what they are going out to buy, for the eye and not for the walk.
    agent.w = depart.y >> 24u;
    agent.z = agent.x;
    agents[depart.x] = agent;
}
