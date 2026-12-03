struct Params {
    viewProj: mat4x4f,
    viewport: vec2f,
    focal: f32,
    count: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> visible: array<vec4f>;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) tint: vec3f,
}

const CORNERS = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
    vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
);

const PALETTE = array<vec3f, 6>(
    vec3f(1.0, 0.965, 0.914),
    vec3f(0.965, 0.788, 0.753),
    vec3f(0.749, 0.847, 0.69),
    vec3f(0.969, 0.863, 0.545),
    vec3f(0.435, 0.765, 0.78),
    vec3f(0.878, 0.271, 0.42),
);

const BODY_RADIUS_M: f32 = 0.45;
const MIN_RADIUS_PX: f32 = 1.25;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    let agent = visible[instance];
    let corner = CORNERS[vertex];

    var clip = params.viewProj * vec4f(agent.x, BODY_RADIUS_M, agent.y, 1.0);
    let radius_px = max(MIN_RADIUS_PX, BODY_RADIUS_M * params.focal / clip.w);
    clip = vec4f(clip.xy + corner * radius_px * 2.0 / params.viewport * clip.w, clip.zw);

    var out: Varyings;
    out.position = clip;
    out.uv = corner;
    out.tint = PALETTE[u32(agent.z) % 6u];
    return out;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let alpha = 1.0 - smoothstep(0.75, 1.0, length(in.uv));
    return vec4f(in.tint * alpha, alpha);
}
