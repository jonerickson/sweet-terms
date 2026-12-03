// Bloom, tone mapping, a vignette and a little film grain, on the way to the screen.

struct Params {
    exposure: f32,
    bloom: f32,
    time: f32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var glow: texture_2d<f32>;
@group(0) @binding(3) var sceneSampler: sampler;

const AGX_DARKEST_EV: f32 = -12.47393;
const AGX_BRIGHTEST_EV: f32 = 4.026069;

// AgX, after Troy Sobotka, in Benjamin Wrensch's compact fit: bright colours lose saturation on
// their way to white the way film does, instead of clipping to a primary. Returns display-encoded colour.
fn agx(linear: vec3f) -> vec3f {
    let toAgx = mat3x3f(
        0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336,
        0.0792237451477643, 0.0791661274605434, 0.879142973793104,
    );
    let fromAgx = mat3x3f(
        1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
        -0.0990297440797205, -0.0989611768448433, 1.15107367264116,
    );

    var x = clamp(log2(max(toAgx * linear, vec3f(1e-10))), vec3f(AGX_DARKEST_EV), vec3f(AGX_BRIGHTEST_EV));
    x = (x - AGX_DARKEST_EV) / (AGX_BRIGHTEST_EV - AGX_DARKEST_EV);
    let x2 = x * x;
    let x4 = x2 * x2;
    x = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;

    // A little more contrast and colour than the base curve, which is deliberately flat.
    let luma = dot(x, vec3f(0.2126, 0.7152, 0.0722));
    x = pow(max(x, vec3f(0.0)), vec3f(1.06));
    x = luma + (x - luma) * 1.3;

    return clamp(fromAgx * x, vec3f(0.0), vec3f(1.0));
}

fn grain(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

@fragment
fn fs_main(@builtin(position) pixel: vec4f, @location(0) uv: vec2f) -> @location(0) vec4f {
    var color = textureSampleLevel(scene, sceneSampler, uv, 0.0).rgb;
    color += textureSampleLevel(glow, sceneSampler, uv, 0.0).rgb * params.bloom;
    let from_centre = uv - 0.5;
    color *= 1.0 - dot(from_centre, from_centre) * 0.6;
    color = agx(color * params.exposure);

    color += (grain(pixel.xy + fract(params.time) * 91.7) - 0.5) * 0.018;
    return vec4f(color, 1.0);
}
