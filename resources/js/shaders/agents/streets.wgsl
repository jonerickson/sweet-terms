struct Params {
    viewProj: mat4x4f,
}

@group(0) @binding(0) var<uniform> params: Params;
// Each street's two ends, in metres.
@group(0) @binding(1) var<storage, read> streets: array<vec4f>;

const CORNERS = array<vec2f, 6>(
    vec2f(0.0, -1.0), vec2f(1.0, -1.0), vec2f(0.0, 1.0),
    vec2f(0.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
);

const HALF_WIDTH_M: f32 = 4.0;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> @builtin(position) vec4f {
    let street = streets[instance];
    let corner = CORNERS[vertex];
    let along = normalize(street.zw - street.xy);
    let across = vec2f(-along.y, along.x);

    // Each end overshoots by the half width so that streets meet without gaps at intersections.
    let position = mix(street.xy - along * HALF_WIDTH_M, street.zw + along * HALF_WIDTH_M, corner.x)
        + across * corner.y * HALF_WIDTH_M;
    return params.viewProj * vec4f(position.x, 0.0, position.y, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4f {
    return vec4f(0.227, 0.165, 0.145, 1.0);
}
