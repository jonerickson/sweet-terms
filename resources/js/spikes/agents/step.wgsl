struct Params {
    viewProj: mat4x4f,
    viewport: vec2f,
    focal: f32,
    count: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read_write> agents: array<vec4u>;
@group(0) @binding(2) var<storage, read_write> visible: array<vec4f>;
@group(0) @binding(3) var<storage, read_write> args: array<atomic<u32>, 4>;

// Positions are integers in 1/16 m; streets form a grid of 64 m blocks.
const CELL: u32 = 1024u;
const BLOCKS: u32 = 64u;
const HALF_WORLD: f32 = 2048.0;

fn pcg(value: u32) -> u32 {
    let state = value * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn approach(position: u32, goal: u32, speed: u32) -> u32 {
    if position < goal {
        return position + min(speed, goal - position);
    }
    return position - min(speed, position - goal);
}

@compute @workgroup_size(256)
fn cs_main(@builtin(global_invocation_id) id: vec3u) {
    let index = id.x;
    if index >= params.count {
        return;
    }

    var agent = agents[index];
    let goal = vec2u(agent.z & 0xffffu, agent.z >> 16u) * CELL;
    let speed = agent.w & 0xffu;

    if agent.x != goal.x {
        agent.x = approach(agent.x, goal.x, speed);
    } else if agent.y != goal.y {
        agent.y = approach(agent.y, goal.y, speed);
    } else {
        let roll = pcg(index ^ pcg(agent.w >> 8u));
        agent.z = (roll % (BLOCKS + 1u)) | (((roll >> 12u) % (BLOCKS + 1u)) << 16u);
        agent.w = agent.w + 256u;
    }
    agents[index] = agent;

    let world = vec2f(agent.xy) / 16.0 - HALF_WORLD;
    let clip = params.viewProj * vec4f(world.x, 0.0, world.y, 1.0);
    let reach = clip.w * 1.02;
    if clip.w > 0.0 && abs(clip.x) <= reach && abs(clip.y) <= reach {
        let slot = atomicAdd(&args[1], 1u);
        visible[slot] = vec4f(world, f32(index & 0xffu), 0.0);
    }
}
