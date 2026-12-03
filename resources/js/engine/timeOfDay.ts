import { scatter, transmittance } from './atmosphere';

type Rgb = [number, number, number];

export interface Sky {
    /** Unit vector toward whichever of the sun and the moon is lighting the city. */
    sunDir: Rgb;
    sunColor: Rgb;
    /** The light of the whole sky on a surface facing up, and of the ground on one facing down. */
    skyColor: Rgb;
    bounceColor: Rgb;
    fogColor: Rgb;
    /** 0 by day, 1 in full night; windows and lamps follow it. */
    night: number;
    /** How far the camera is stopped down: low at noon, opened up after dark. */
    exposure: number;
    /** What the sky map is painted from; see `shaders/city/skyMap.wgsl`. */
    atmosphere: { sun: Rgb; sunPower: number; moon: Rgb; moonPower: number; glow: Rgb };
}

/** Irradiance of the sun above the air. Every brightness in the scene is relative to this. */
const SUN_POWER = 10.5;
const MOON_POWER = 0.05;
/** Moonlight is nearly white, but reads as night only when it is blue. */
const MOONLIGHT: Rgb = [0.1, 0.13, 0.26];
const CITY_GLOW: Rgb = [0.018, 0.02, 0.045];
/** Light that has bounced around the sky more than once, which the model leaves out, fills shade this much more. */
const SKY_FILL = 2.8;
const GROUND_ALBEDO = 0.4;

/** Directions that between them stand for the whole sky, for the light it casts into shade. */
const DOME: Rgb[] = [[0, 1, 0], ...ring(0.6, 6)];
const HORIZON: Rgb[] = ring(0.035, 6);

/** The light at `day`, a fraction of the day/night cycle: 0.25 is sunrise, 0.5 noon, 0.75 sunset. */
export function skyAt(day: number): Sky {
    const height = Math.sin(2 * Math.PI * (day - 0.25));
    const azimuth = 2 * Math.PI * day + 0.9;
    const onArc = (elevation: number): Rgb => [
        Math.cos(azimuth) * Math.cos(elevation),
        Math.sin(elevation),
        Math.sin(azimuth) * Math.cos(elevation),
    ];

    // The moon takes the sun's place along the same arc, so shadows never jump at sunset.
    const sun = onArc(height);
    const moon = onArc(Math.max(0.16, -height));
    const daylight = smoothstep(-0.03, 0.1, height);
    const moonPower = MOON_POWER * (1 - smoothstep(-0.2, 0.0, height));

    const through = transmittance(onArc(Math.max(height, 0.01)));
    const sunColor = through.map(
        (kept, channel) => (kept * SUN_POWER * daylight) / Math.PI + MOONLIGHT[channel] * (1 - daylight),
    ) as Rgb;

    const radiance = (ray: Rgb): Rgb => {
        const fromSun = scatter(ray, sun);
        const fromMoon = moonPower > 0 ? scatter(ray, moon) : [0, 0, 0];
        return [0, 1, 2].map(
            (channel) => fromSun[channel] * SUN_POWER + fromMoon[channel] * moonPower + CITY_GLOW[channel],
        ) as Rgb;
    };
    const skyColor = average(DOME.map(radiance)).map((channel) => channel * SKY_FILL) as Rgb;
    const fogColor = average(HORIZON.map(radiance));

    const sunDir = onArc(Math.max(0.16, Math.abs(height)));
    const bounceColor = skyColor.map(
        (sky, channel) => GROUND_ALBEDO * (sky + sunColor[channel] * sunDir[1] * 0.6),
    ) as Rgb;

    const key = luminance(sunColor) * 0.6 + luminance(skyColor);
    return {
        sunDir,
        sunColor,
        skyColor,
        bounceColor,
        fogColor,
        night: darkness(day),
        exposure: Math.min(1.25, Math.max(0.4, 0.74 / key ** 0.55)),
        atmosphere: { sun, sunPower: SUN_POWER, moon, moonPower, glow: CITY_GLOW },
    };
}

/** How dark it is at `day`, from 0 by day to 1 in full night, for whatever only needs to know when lamps are lit. */
export function darkness(day: number): number {
    return 1 - smoothstep(-0.15, 0.1, Math.sin(2 * Math.PI * (day - 0.25)));
}

function ring(up: number, count: number): Rgb[] {
    const level = Math.sqrt(1 - up * up);
    return Array.from({ length: count }, (_, index) => {
        const angle = (index / count) * 2 * Math.PI;
        return [Math.cos(angle) * level, up, Math.sin(angle) * level];
    });
}

function average(colors: Rgb[]): Rgb {
    const sum = colors.reduce((total, color) => [total[0] + color[0], total[1] + color[1], total[2] + color[2]]);
    return [sum[0] / colors.length, sum[1] / colors.length, sum[2] / colors.length];
}

function luminance(color: Rgb): number {
    return color[0] * 0.2126 + color[1] * 0.7152 + color[2] * 0.0722;
}

function smoothstep(low: number, high: number, value: number): number {
    const t = Math.min(1, Math.max(0, (value - low) / (high - low)));
    return t * t * (3 - 2 * t);
}
