// Spread a smaller bloom level over the next one up.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var base: texture_2d<f32>;
@group(0) @binding(2) var sourceSampler: sampler;

@fragment
fn fs_main(@location(0) uv: vec2f) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(source));
    var glow = vec3f(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let weight = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
            glow += textureSampleLevel(source, sourceSampler, uv + texel * vec2f(f32(x), f32(y)), 0.0).rgb * weight;
        }
    }
    return vec4f(textureSampleLevel(base, sourceSampler, uv, 0.0).rgb + glow, 1.0);
}
