// After each tick: count who is on which street, and who has just reached the shop they set off for.

@group(0) @binding(0) var<storage, read_write> agents: array<vec4u>;
// For each intersection, eight counters: one for each trade a citizen can arrive there to buy.
// `ERRANDS` in `engine/citizens.ts`.
@group(0) @binding(1) var<storage, read_write> arrived: array<atomic<u32>>;
// For each direction of each street.
@group(0) @binding(2) var<storage, read_write> afoot: array<atomic<u32>>;

const WALKING: u32 = 1u;

@compute @workgroup_size(256)
fn cs_main(@builtin(global_invocation_id) id: vec3u) {
    let index = id.x;
    if index >= arrayLength(&agents) {
        return;
    }

    let agent = agents[index];
    if (agent.y >> 24u) == WALKING {
        atomicAdd(&afoot[agent.x & 0xffffu], 1u);
        return;
    }
    // The spare word holds the errand from setting off until the door is reached.
    if agent.w != 0u {
        atomicAdd(&arrived[(agent.y & 0xffffu) * 8u + min(agent.w, 7u)], 1u);
        agents[index].w = 0u;
    }
}
