// Tilt-shift: only what sits at the focus distance is sharp, which is what makes a city read as a model.

struct Params {
    focus: f32,
    strength: f32,
    // Largest blur radius, in pixels.
    reach: f32,
}

@group(0) @binding(0) var<uniform> params: Params;
// Colour, with the distance from the eye in alpha.
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var sceneSampler: sampler;

const TAPS: i32 = 28;
const GOLDEN_ANGLE: f32 = 2.39996323;

fn blur_radius(far: f32) -> f32 {
    return clamp(abs(far - params.focus) / params.focus * params.strength, 0.0, 1.0) * params.reach;
}

@fragment
fn fs_main(@location(0) uv: vec2f) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(scene));
    let centre = textureSampleLevel(scene, sceneSampler, uv, 0.0);
    let radius = blur_radius(centre.a);

    var color = centre.rgb;
    var weight = 1.0;
    for (var tap = 0; tap < TAPS; tap++) {
        let ring = sqrt((f32(tap) + 0.5) / f32(TAPS)) * radius;
        let angle = f32(tap) * GOLDEN_ANGLE;
        let found = textureSampleLevel(scene, sceneSampler, uv + vec2f(cos(angle), sin(angle)) * ring * texel, 0.0);
        // Something sharp must not smear into the blur around it.
        let share = clamp(blur_radius(found.a) - ring + 1.0, 0.0, 1.0);
        color += found.rgb * share;
        weight += share;
    }
    return vec4f(color / weight, 1.0);
}
