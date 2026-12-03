/**
 * The same atmosphere as `shaders/city/atmosphere.wgsl`, for the few directions the CPU needs each
 * frame: the colour of the sun once it has come through the air, and of the sky that lights the
 * shade. Change the two together.
 */

type Vec3 = [number, number, number];

const PLANET_M = 6371000;
const AIR_M = 100000;
const EYE_M = 200;
const RAYLEIGH: Vec3 = [0.0000055, 0.000013, 0.0000224];
const MIE = 0.000021;
const RAYLEIGH_SCALE_M = 8000;
const MIE_SCALE_M = 1200;
const MIE_G = 0.758;
const STEPS = 16;
const LIGHT_STEPS = 4;

const ORIGIN: Vec3 = [0, PLANET_M + EYE_M, 0];

function toSpace(origin: Vec3, ray: Vec3): number {
    const b = origin[0] * ray[0] + origin[1] * ray[1] + origin[2] * ray[2];
    const c = Math.hypot(...origin) ** 2 - (PLANET_M + AIR_M) ** 2;
    return -b + Math.sqrt(Math.max(b * b - c, 0));
}

/** Air and haze met along `ray` from `origin` to the edge of the atmosphere. */
function thicknessAlong(origin: Vec3, ray: Vec3, steps: number): [number, number] {
    const stride = toSpace(origin, ray) / steps;
    let air = 0;
    let haze = 0;
    for (let step = 0; step < steps; step++) {
        const along = (step + 0.5) * stride;
        const height = Math.max(
            Math.hypot(origin[0] + ray[0] * along, origin[1] + ray[1] * along, origin[2] + ray[2] * along) - PLANET_M,
            0,
        );
        air += Math.exp(-height / RAYLEIGH_SCALE_M) * stride;
        haze += Math.exp(-height / MIE_SCALE_M) * stride;
    }
    return [air, haze];
}

function kept(air: number, haze: number): Vec3 {
    return [
        Math.exp(-(RAYLEIGH[0] * air + MIE * 1.1 * haze)),
        Math.exp(-(RAYLEIGH[1] * air + MIE * 1.1 * haze)),
        Math.exp(-(RAYLEIGH[2] * air + MIE * 1.1 * haze)),
    ];
}

/** The share of a sun's light, by colour, that reaches the ground from the direction `sun`. */
export function transmittance(sun: Vec3): Vec3 {
    return kept(...thicknessAlong(ORIGIN, sun, STEPS * 2));
}

/** The sky's radiance along `ray`, for a sun of unit irradiance in the direction `sun`. */
export function scatter(ray: Vec3, sun: Vec3): Vec3 {
    const reach = toSpace(ORIGIN, ray);
    const toward = ray[0] * sun[0] + ray[1] * sun[1] + ray[2] * sun[2];
    const rayleighPhase = (3 / (16 * Math.PI)) * (1 + toward * toward);
    const g2 = MIE_G * MIE_G;
    const miePhase =
        ((3 / (8 * Math.PI)) * (1 - g2) * (1 + toward * toward)) / ((2 + g2) * (1 + g2 - 2 * MIE_G * toward) ** 1.5);

    let airBehind = 0;
    let hazeBehind = 0;
    const rayleigh: Vec3 = [0, 0, 0];
    const mie: Vec3 = [0, 0, 0];
    for (let step = 0; step < STEPS; step++) {
        const along = ((step + 0.5) / STEPS) ** 2 * reach;
        const stride = ((2 * step + 1) / STEPS ** 2) * reach;
        const position: Vec3 = [ORIGIN[0] + ray[0] * along, ORIGIN[1] + ray[1] * along, ORIGIN[2] + ray[2] * along];
        const height = Math.max(Math.hypot(...position) - PLANET_M, 0);
        const air = Math.exp(-height / RAYLEIGH_SCALE_M) * stride;
        const haze = Math.exp(-height / MIE_SCALE_M) * stride;

        const [airAhead, hazeAhead] = thicknessAlong(position, sun, LIGHT_STEPS);
        const through = kept(airBehind + air / 2 + airAhead, hazeBehind + haze / 2 + hazeAhead);
        airBehind += air;
        hazeBehind += haze;
        for (let channel = 0; channel < 3; channel++) {
            rayleigh[channel] += air * through[channel];
            mie[channel] += haze * through[channel];
        }
    }
    return [
        rayleighPhase * RAYLEIGH[0] * rayleigh[0] + miePhase * MIE * mie[0],
        rayleighPhase * RAYLEIGH[1] * rayleigh[1] + miePhase * MIE * mie[1],
        rayleighPhase * RAYLEIGH[2] * rayleigh[2] + miePhase * MIE * mie[2],
    ];
}
