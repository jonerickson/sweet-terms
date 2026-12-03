struct Params {
    viewProj: mat4x4f,
    viewport: vec2f,
    focal: f32,
    count: u32,
}

@group(0) @binding(0) var<uniform> params: Params;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec2f,
}

const CORNERS = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
    vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
);

const HALF_WORLD: f32 = 2048.0;
const BLOCK_M: f32 = 64.0;
const ROAD_HALF_WIDTH_M: f32 = 5.0;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> Varyings {
    let world = CORNERS[vertex] * HALF_WORLD;

    var out: Varyings;
    out.position = params.viewProj * vec4f(world.x, 0.0, world.y, 1.0);
    out.world = world;
    return out;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let cell = abs(fract((in.world + HALF_WORLD) / BLOCK_M + 0.5) - 0.5) * BLOCK_M;
    let distance_to_road = min(cell.x, cell.y);
    let edge = max(fwidth(distance_to_road), 0.001);
    let road = 1.0 - smoothstep(ROAD_HALF_WIDTH_M - edge, ROAD_HALF_WIDTH_M + edge, distance_to_road);

    let block = vec3f(0.165, 0.129, 0.251);
    let street = vec3f(0.227, 0.165, 0.145);
    return vec4f(mix(block, street, road), 1.0);
}
