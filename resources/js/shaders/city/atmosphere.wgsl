// Sunlight scattered by air and haze on its way to the eye: why the sky is blue overhead, pale at
// the horizon and red at dusk. `engine/atmosphere.ts` is the same model for the CPU, which sets
// the colour of the sun, the ambient light and the haze from it; change the two together.

const PLANET_M: f32 = 6371000.0;
const AIR_M: f32 = 100000.0;
const EYE_M: f32 = 200.0;
const RAYLEIGH = vec3f(0.0000055, 0.000013, 0.0000224);
const MIE: f32 = 0.000021;
const RAYLEIGH_SCALE_M: f32 = 8000.0;
const MIE_SCALE_M: f32 = 1200.0;
const MIE_G: f32 = 0.758;
const STEPS: i32 = 16;
const LIGHT_STEPS: i32 = 4;
const PI: f32 = 3.14159265;

// How far it is along `ray` from `origin`, inside the atmosphere, to its outer edge.
fn toSpace(origin: vec3f, ray: vec3f) -> f32 {
    let b = dot(origin, ray);
    let outer = PLANET_M + AIR_M;
    let c = (length(origin) - outer) * (length(origin) + outer);
    return -b + sqrt(max(b * b - c, 0.0));
}

// Air and haze met in one step of `metres` at `position`.
fn thickness(position: vec3f, metres: f32) -> vec2f {
    let height = max(length(position) - PLANET_M, 0.0);
    return vec2f(exp(-height / RAYLEIGH_SCALE_M), exp(-height / MIE_SCALE_M)) * metres;
}

// The sky's radiance along `ray`, for a sun of unit irradiance in the direction `sun`.
export fn scatter(ray: vec3f, sun: vec3f) -> vec3f {
    let origin = vec3f(0.0, PLANET_M + EYE_M, 0.0);
    let reach = toSpace(origin, ray);
    let toward = dot(ray, sun);
    let rayleighPhase = 3.0 / (16.0 * PI) * (1.0 + toward * toward);
    let g2 = MIE_G * MIE_G;
    let miePhase = 3.0 / (8.0 * PI) * (1.0 - g2) * (1.0 + toward * toward)
        / ((2.0 + g2) * pow(1.0 + g2 - 2.0 * MIE_G * toward, 1.5));

    var behind = vec2f(0.0);
    var rayleigh = vec3f(0.0);
    var mie = vec3f(0.0);
    for (var march = 0; march < STEPS; march++) {
        // Steps lengthen with distance: near the horizon most of the air is in the first few
        // kilometres, and even steps would look straight past it.
        let near = f32(march) / f32(STEPS);
        let middle = (f32(march) + 0.5) / f32(STEPS);
        let position = origin + ray * middle * middle * reach;
        let here = thickness(position, (2.0 * near + 1.0 / f32(STEPS)) / f32(STEPS) * reach);

        let lightStride = toSpace(position, sun) / f32(LIGHT_STEPS);
        var ahead = vec2f(0.0);
        for (var lightMarch = 0; lightMarch < LIGHT_STEPS; lightMarch++) {
            ahead += thickness(position + sun * (f32(lightMarch) + 0.5) * lightStride, lightStride);
        }

        let through = behind + 0.5 * here + ahead;
        behind += here;
        let kept = exp(-(RAYLEIGH * through.x + MIE * 1.1 * through.y));
        rayleigh += here.x * kept;
        mie += here.y * kept;
    }
    return rayleighPhase * RAYLEIGH * rayleigh + miePhase * MIE * mie;
}

// Where a direction is in the sky map: all the way round, and from the horizon to the zenith with
// more of the map spent near the horizon, where the sky changes fastest.
export fn skyUv(direction: vec3f) -> vec2f {
    let turn = atan2(direction.z, direction.x) / (2.0 * PI) + 0.5;
    return vec2f(turn, clamp(sqrt(max(direction.y, 0.0)), 0.01, 0.995));
}

export fn skyDirection(uv: vec2f) -> vec3f {
    let up = uv.y * uv.y;
    let angle = (uv.x - 0.5) * 2.0 * PI;
    let level = sqrt(max(1.0 - up * up, 0.0));
    return vec3f(cos(angle) * level, up, sin(angle) * level);
}
