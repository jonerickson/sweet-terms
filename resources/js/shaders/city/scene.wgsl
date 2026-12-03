// What every surface in the city needs to light itself: the camera, the sun and the air.

export struct Scene {
    viewProj: mat4x4f,
    shadowProj: mat4x4f,
    eye: vec3f,
    night: f32,
    sunDir: vec3f,
    fogDensity: f32,
    sunColor: vec3f,
    time: f32,
    skyColor: vec3f,
    // Metres of ground covered by one shadow-map texel.
    shadowTexel: f32,
    bounceColor: vec3f,
    fogStart: f32,
    fogColor: vec3f,
}

// Lamps, lit windows and whatever else glows warm after dark.
export const LAMPLIGHT = vec3f(1.0, 0.788, 0.541);

// Where the shadow map is sampled round a point, in texels: a sunflower's spiral, each tap the
// golden angle on from the last and `sqrt((tap + 0.5) / 12) * 2.4` out.
// Each pixel turns the whole pattern by an angle of its own.
const SHADOW_TAP_COUNT: i32 = 12;
const SHADOW_TAPS = array<vec2f, SHADOW_TAP_COUNT>(
    vec2f(0.489898, 0.0),
    vec2f(-0.625678, 0.573173),
    vec2f(0.09577, -1.091251),
    vec2f(0.788627, 1.028624),
    vec2f(-1.447227, -0.255994),
    vec2f(1.37094, -0.87208),
    vec2f(-0.458553, 1.705793),
    vec2f(-0.87451, -1.683815),
    vec2f(1.897336, 0.692904),
    vec2f(-1.973862, 0.814782),
    vec2f(0.951532, -2.033368),
    vec2f(0.703158, 2.241778),
);

export fn lin(srgb: vec3f) -> vec3f {
    return pow(srgb, vec3f(2.2));
}

// Bakery, lunch counter, boutique, night spot, corner grocer: `TRADE_COLOURS` in `support/trades.ts`.
export fn trade_colour(trade: u32) -> vec3f {
    var colours = array<vec3f, 6>(
        vec3f(1.0, 1.0, 1.0),
        vec3f(0.949, 0.702, 0.239),
        vec3f(0.941, 0.392, 0.235),
        vec3f(0.878, 0.353, 0.659),
        vec3f(0.557, 0.486, 1.0),
        vec3f(0.298, 0.78, 0.467),
    );
    return lin(colours[min(trade, 5u)]);
}

export fn hash1(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// How much of the sun reaches `world`, from 0 in full shadow to 1.
export fn sunlight(
    scene: Scene,
    map: texture_depth_2d,
    compare: sampler_comparison,
    world: vec3f,
    normal: vec3f,
    // The pixel being shaded: each one turns the sampling pattern differently, trading stair-steps for grain.
    pixel: vec2f,
) -> f32 {
    // A face turned well away from the sun gets none of it whatever the map says, and nothing
    // that lights a surface, however soft its terminator, looks further round than this.
    if dot(normal, scene.sunDir) < -0.3 {
        return 0.0;
    }

    let clip = scene.shadowProj * vec4f(world + normal * scene.shadowTexel * 1.6, 1.0);
    let uv = vec2f(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5);
    let texel = 1.0 / vec2f(textureDimensions(map));

    let spin = fract(52.9829189 * fract(dot(pixel, vec2f(0.06711056, 0.00583715)))) * 6.2831853;
    let turn = vec2f(cos(spin), sin(spin));
    let turned = mat2x2f(turn.x, turn.y, -turn.y, turn.x);
    var lit = 0.0;
    for (var tap = 0; tap < SHADOW_TAP_COUNT; tap++) {
        lit += textureSampleCompareLevel(map, compare, uv + turned * SHADOW_TAPS[tap] * texel, clip.z - 0.00008);
    }

    // Beyond the shadow map's reach everything is sunlit.
    let edge = max(abs(clip.x), abs(clip.y));
    return mix(lit / f32(SHADOW_TAP_COUNT), 1.0, smoothstep(0.92, 1.0, edge));
}

// The light of the sky above and of the sunlit ground below, on a surface facing `direction`.
export fn ambient(scene: Scene, direction: vec3f) -> vec3f {
    return mix(scene.bounceColor, scene.skyColor, direction.y * 0.5 + 0.5);
}

// A matt surface: the sun where it reaches, and the sky filling what the sun misses.
export fn shade(scene: Scene, albedo: vec3f, normal: vec3f, sun: f32, occlusion: f32) -> vec3f {
    let facing = max(dot(normal, scene.sunDir), 0.0);
    return albedo * (scene.sunColor * facing * sun + ambient(scene, normal) * occlusion);
}

// What a surface is made of. `roughness` runs from a mirror at 0 to chalk at 1, and `reflectance`
// is how much it mirrors seen head on: 0.04 for paint, stone and glass, most of it for metal.
export struct Material {
    albedo: vec3f,
    roughness: f32,
    reflectance: f32,
    occlusion: f32,
}

// A surface with a sheen: the same as `shade`, plus the sun's highlight (GGX) and a soft
// reflection of the sky, both growing toward grazing angles as they do on anything real.
export fn shine(scene: Scene, material: Material, normal: vec3f, world: vec3f, sun: f32) -> vec3f {
    let toEye = normalize(scene.eye - world);
    let halfway = normalize(toEye + scene.sunDir);
    let facing = max(dot(normal, scene.sunDir), 0.0);
    let seen = max(dot(normal, toEye), 0.001);
    let aligned = max(dot(normal, halfway), 0.0);
    let grazing = pow(1.0 - max(dot(toEye, halfway), 0.0), 5.0);

    let alpha = max(material.roughness * material.roughness, 0.006);
    let a2 = alpha * alpha;
    let spread = aligned * aligned * (a2 - 1.0) + 1.0;
    let lobe = a2 / (3.14159265 * spread * spread);
    let masking = 0.5 / max(
        facing * sqrt(seen * seen * (1.0 - a2) + a2) + seen * sqrt(facing * facing * (1.0 - a2) + a2),
        0.0001,
    );
    let mirrored = material.reflectance + (1.0 - material.reflectance) * grazing;
    // `sunColor` is the sun's irradiance over pi, as `shade` wants it, so the highlight is scaled back up.
    // The moon is drawn brighter than it is so that the night can be seen; its glare is not.
    let highlight = min(lobe * masking * 3.14159265, 8.0) * mirrored * (1.0 - 0.9 * scene.night);

    let skyMirrored = material.reflectance
        + (max(1.0 - material.roughness, material.reflectance) - material.reflectance) * pow(1.0 - seen, 5.0);
    let diffuse = material.albedo * (1.0 - mirrored);
    return (diffuse + highlight) * scene.sunColor * facing * sun
        + (material.albedo * (1.0 - skyMirrored) * ambient(scene, normal)
            + skyMirrored * ambient(scene, reflect(-toEye, normal))) * material.occlusion;
}

// How much of something's light comes through the haze from `far` metres off.
export fn through_haze(scene: Scene, far: f32) -> f32 {
    return exp(-max(far - scene.fogStart, 0.0) * scene.fogDensity);
}

// Haze, and the distance from the eye in alpha for the depth-of-field pass.
export fn finish(scene: Scene, color: vec3f, world: vec3f) -> vec4f {
    let far = distance(scene.eye, world);
    return vec4f(mix(color, scene.fogColor, 1.0 - through_haze(scene, far)), far);
}
