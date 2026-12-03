// Halve an image. With a threshold, keep only what is bright enough to bloom.

struct Params {
    threshold: f32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var sourceSampler: sampler;

@fragment
fn fs_main(@location(0) uv: vec2f) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(source));
    var color = vec3f(0.0);
    color += textureSampleLevel(source, sourceSampler, uv + texel * vec2f(-1.0, -1.0), 0.0).rgb;
    color += textureSampleLevel(source, sourceSampler, uv + texel * vec2f(1.0, -1.0), 0.0).rgb;
    color += textureSampleLevel(source, sourceSampler, uv + texel * vec2f(-1.0, 1.0), 0.0).rgb;
    color += textureSampleLevel(source, sourceSampler, uv + texel * vec2f(1.0, 1.0), 0.0).rgb;
    color *= 0.25;

    if params.threshold > 0.0 {
        let brightness = max(color.r, max(color.g, color.b));
        color *= max(brightness - params.threshold, 0.0) / max(brightness, 0.0001);
    }
    return vec4f(color, 1.0);
}
