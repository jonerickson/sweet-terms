// Everything that stands up, apart from the crowns of the trees: fondant buildings with royal-icing
// trim and striped awnings, houses under pitched roofs, tin sheds, the stadium's stands, street
// furniture, and whatever drives or sails.

import { CABIN, HULL, ROOF, SAIL, boxVertex, formOf } from "./box.wgsl";
import { skyUv } from "./atmosphere.wgsl";
import { LAMPLIGHT, Material, Scene, ambient, finish, hash1, lin, shine, sunlight } from "./scene.wgsl";

@group(0) @binding(0) var<uniform> scene: Scene;
// Three vectors per building: placement, size, and seed / kind / palette entry.
@group(0) @binding(1) var<storage, read> buildings: array<vec4f>;
@group(0) @binding(2) var shadowMap: texture_depth_2d;
@group(0) @binding(3) var shadowSampler: sampler_comparison;
@group(0) @binding(4) var skyMap: texture_2d<f32>;
@group(0) @binding(5) var skySampler: sampler;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) wall: vec2f,
    // Half width of this face, height, seed, kind.
    @location(3) @interpolate(flat) info: vec4f,
    // Half extents of the footprint, base height, palette entry.
    @location(4) @interpolate(flat) shape: vec4f,
    // What kind of parcel this is, counted from 1, or 0 when it is not to let.
    // For a vehicle or a hull, which of its shapes it is instead; see `formOf`.
    @location(5) @interpolate(flat) parcel: f32,
    // The way this face looks out along and across the box's long axis.
    @location(6) @interpolate(flat) side: vec2f,
}

// Kinds of box, of which `ROOF`, `CABIN`, `HULL` and `SAIL` are in `box.wgsl` with their shapes.
// Those that move are also named in `engine/boxes.ts`; change the two together.
// Tree trunks, rooftop clutter and street furniture: plain painted boxes.
const PROP: u32 = 3u;
const HOUSE: u32 = 4u;
const SHED: u32 = 6u;
const STAND: u32 = 7u;
// A vehicle below its windows, wheels and lamps and all; its glass above them is a `CABIN`.
const BODY: u32 = 8u;

// Palette entries a prop can be painted with. `engine/boxes.ts` names the ones that scenery
// uses; change the two together.
const TIN: u32 = 14u;
const LAMP: u32 = 20u;
const HELIPAD: u32 = 21u;
// A sleigh's paint, and the nose that lights its way.
const SANTA_RED: u32 = 22u;
const RED_NOSE: u32 = 23u;
// A boat's lights: red to port, green to starboard.
const PORT: u32 = 24u;
const STARBOARD: u32 = 25u;
// A traffic signal showing green, amber or red.
const SIGNAL: u32 = 26u;

const ICING = vec3f(1.0, 0.98, 0.95);
const GLASS = vec3f(0.231, 0.29, 0.478);
const FLOODLIGHT = vec3f(0.92, 0.96, 1.0);

const SHOPFRONT_M: f32 = 4.4;
const FLOOR_M: f32 = 3.3;
const ROOM_DEPTH_M: f32 = 5.0;
const WINDOW_GLOW: f32 = 5.5;

// How a building's upper floors are faced.
const PUNCHED: u32 = 0u;
const CURTAIN: u32 = 1u;
const RIBBON: u32 = 2u;
const BRICKWORK: u32 = 3u;
const FINS: u32 = 4u;

struct Facade {
    // Metres from one window to the next.
    bay: f32,
    // The opening within its bay and storey: left, right, sill, head, each 0..1.
    opening: vec4f,
    // How far in from a corner the first window may start.
    margin: f32,
}

fn facadeOf(style: u32) -> Facade {
    switch style {
        case CURTAIN { return Facade(1.6, vec4f(0.04, 0.96, 0.1, 0.97), 0.3); }
        case RIBBON { return Facade(5.6, vec4f(0.02, 0.98, 0.34, 0.76), 0.6); }
        case BRICKWORK { return Facade(2.4, vec4f(0.31, 0.69, 0.18, 0.8), 1.0); }
        case FINS { return Facade(1.9, vec4f(0.2, 0.8, 0.05, 0.95), 0.4); }
        default { return Facade(2.8, vec4f(0.26, 0.74, 0.2, 0.72), 1.0); }
    }
}

// Towers are glass or fins; lower buildings are masonry of one kind or another.
fn styleOf(seed: f32, height: f32) -> u32 {
    let roll = fract(seed * 53.7);
    if height > 46.0 {
        return select(select(FINS, CURTAIN, roll < 0.55), PUNCHED, roll > 0.88);
    }
    return select(select(select(BRICKWORK, RIBBON, roll < 0.62), PUNCHED, roll < 0.42), CURTAIN, roll > 0.92);
}

// The room behind a window: where a ray from the eye lands on its walls, floor or ceiling, and
// what light comes back from it. `lamp` is the light of its own fitting. `at` is metres from the room's lower left as seen from outside, `size` its
// width, height and depth, and `ray` the view direction with x along the wall, y up and z inward.
fn room(at: vec2f, size: vec3f, ray: vec3f, seed: f32, lamp: vec3f, daylight: vec3f) -> vec3f {
    // A ray dead square to the wall never meets a side wall. Its sideways part is kept away from
    // zero without losing its sign: with the wrong sign the wall is found behind the glass, and
    // one column of windows lights up thousands of times too bright.
    let across = select(-1.0, 1.0, ray.x > 0.0) * max(abs(ray.x), 0.0001);
    let rise = select(-1.0, 1.0, ray.y > 0.0) * max(abs(ray.y), 0.0001);
    let inward = vec3f(across, rise, max(ray.z, 0.04));
    let side = (select(0.0, size.x, inward.x > 0.0) - at.x) / inward.x;
    let level = (select(0.0, size.y, inward.y > 0.0) - at.y) / inward.y;
    let back = size.z / inward.z;
    let reach = max(min(back, min(side, level)), 0.0);
    let hit = vec3f(at, 0.0) + inward * reach;

    let paint = mix(vec3f(0.82, 0.78, 0.7), vec3f(0.62, 0.7, 0.76), fract(seed * 7.0));
    var surface = lin(paint) * 0.85;
    // Light from the ceiling fitting falls off down the walls.
    var lamplight = 0.35 + 0.65 * hit.y / size.y;
    if back <= side && back <= level {
        // Something stands against the back wall: a shelf, a sofa, a row of desks.
        let furnished = step(hit.y, 0.85 + 0.6 * fract(seed * 23.0)) * step(0.15, fract(hit.x / size.x * 2.0 + seed));
        surface = mix(lin(paint), lin(paint) * vec3f(0.42, 0.34, 0.3), furnished);
    } else if level < side {
        surface = select(lin(vec3f(0.55, 0.47, 0.4)), lin(vec3f(0.9, 0.89, 0.87)), inward.y > 0.0);
        lamplight = select(0.3, 1.5, inward.y > 0.0);
    }

    let depth = hit.z / size.z;
    return surface * (daylight * mix(1.0, 0.25, depth) + lamp * WINDOW_GLOW * 0.5 * lamplight);
}

// Coloured bulbs strung along the eaves of the houses that put them up, twinkling after dark.
fn fairyLights(along: f32, above: f32, seed: f32) -> vec3f {
    if fract(seed * 13.7) > 0.3 || above > 0.34 {
        return vec3f(0.0);
    }
    let bulb = floor(along / 0.55);
    let within = abs(fract(along / 0.55) - 0.5);
    let hue = u32(hash1(vec2f(bulb, seed * 61.0)) * 4.0);
    var colours = array<vec3f, 4>(
        vec3f(1.0, 0.16, 0.12), vec3f(0.2, 1.0, 0.3), vec3f(1.0, 0.75, 0.2), vec3f(0.25, 0.5, 1.0),
    );
    let twinkle = 0.65 + 0.35 * sin(scene.time * 2.3 + bulb * 2.1 + seed * 40.0);
    return colours[hue] * step(within, 0.22) * 7.0 * twinkle * scene.night;
}

fn palette(entry: u32) -> vec3f {
    var colors = array<vec3f, 21>(
        vec3f(1.0, 0.965, 0.914),
        vec3f(0.965, 0.788, 0.753),
        vec3f(0.749, 0.847, 0.69),
        vec3f(0.969, 0.863, 0.545),
        vec3f(0.435, 0.765, 0.78),
        vec3f(0.85, 0.8, 0.93),
        vec3f(0.98, 0.87, 0.8),
        vec3f(0.93, 0.93, 0.9),
        vec3f(0.36, 0.27, 0.23),
        vec3f(0.82, 0.8, 0.79),
        vec3f(0.32, 0.55, 0.58),
        vec3f(0.83, 0.52, 0.4),
        // Slate, brick, tin, rust, steel, stadium seats, roofing felt, sage, lamp glass.
        vec3f(0.4, 0.43, 0.5),
        vec3f(0.68, 0.36, 0.29),
        vec3f(0.6, 0.68, 0.73),
        vec3f(0.74, 0.5, 0.33),
        vec3f(0.9, 0.91, 0.92),
        vec3f(0.86, 0.3, 0.42),
        vec3f(0.3, 0.29, 0.32),
        vec3f(0.62, 0.72, 0.62),
        vec3f(1.0, 0.98, 0.94),
    );
    return lin(colors[entry % 21u]);
}

// What vehicles are painted, by the palette entry of their body and glass.
fn coachwork(entry: u32) -> vec3f {
    var colors = array<vec3f, 12>(
        vec3f(0.93, 0.92, 0.89),
        vec3f(0.68, 0.7, 0.72),
        vec3f(0.27, 0.29, 0.33),
        vec3f(0.1, 0.1, 0.12),
        vec3f(0.74, 0.13, 0.14),
        vec3f(0.15, 0.25, 0.5),
        vec3f(0.33, 0.6, 0.62),
        vec3f(0.94, 0.86, 0.68),
        // Taxis and school buses.
        vec3f(0.98, 0.74, 0.12),
        vec3f(0.84, 0.36, 0.5),
        vec3f(0.42, 0.56, 0.4),
        vec3f(0.55, 0.74, 0.88),
    );
    return lin(colors[entry % 12u]);
}

// What is under a pixel of a vehicle's side: 1 on a tyre, 2 on its hub, 3 in the shadow of the
// wheel arch, and 0 on the paint. `along` is metres forward of the middle.
fn wheel(along: f32, above: f32, half: f32, boxy: bool) -> f32 {
    let radius = select(0.33, 0.47, boxy);
    let axle = select(0.62, 0.66, boxy) * half;
    let from_axle = length(vec2f(abs(along) - axle, above - radius));
    return select(select(select(0.0, 3.0, from_axle < radius + 0.1), 1.0, from_axle < radius), 2.0, from_axle < radius * 0.5);
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    let size = buildings[instance * 3u + 1u];
    let style = buildings[instance * 3u + 2u];
    let box = boxVertex(vertex, buildings[instance * 3u], size, formOf(style.y, size, style.w));

    var out: Varyings;
    out.position = scene.viewProj * vec4f(box.world, 1.0);
    out.world = box.world;
    out.normal = box.normal;
    out.wall = box.wall;
    out.info = vec4f(box.faceHalf, size.z, style.x, style.y);
    out.shape = vec4f(size.xy, size.w, style.z);
    out.parcel = style.w;
    out.side = box.side;
    return out;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let normal = normalize(in.normal);
    let kind = u32(in.info.w);
    let height = in.info.y;
    let seed = in.info.z;
    let above = in.wall.y;
    let inset = in.info.x - abs(in.wall.x);
    // Metres of wall under one pixel: patterns dissolve into their average before they can shimmer.
    let footprint = fwidth(in.wall.x) + fwidth(in.wall.y);
    let detail = clamp(1.7 - footprint * 1.1, 0.0, 1.0);

    var albedo = palette(u32(in.shape.w));
    var emissive = vec3f(0.0);
    var occlusion = 1.0;
    var roughness = 0.85;
    var reflectance = 0.04;
    // Where there is glass: how much of this pixel it covers, the room behind it, and whether its lamp is on.
    var pane = 0.0;
    var cell = vec2f(0.0);
    var roomSize = vec3f(3.0, FLOOR_M, ROOM_DEPTH_M);
    var lit = 0.0;
    var glow = lin(LAMPLIGHT);

    if kind == BODY {
        let boxy = in.parcel > 0.5;
        albedo = coachwork(u32(in.shape.w));
        roughness = 0.32;
        reflectance = 0.06;
        occlusion = mix(0.55, 1.0, smoothstep(0.0, 0.7, above));
        let rubber = lin(vec3f(0.07, 0.07, 0.08));
        if normal.y < 0.5 {
            let sill = select(0.2, 0.34, boxy);
            // Lamps sit just in from the corners, two thirds of the way up.
            let lamp = step(abs(abs(in.wall.x) - (in.shape.y - 0.36)), 0.24) * step(abs(above - height * 0.68), 0.11);
            if above < sill {
                albedo = rubber;
                roughness = 0.9;
            } else if in.side.x > 0.5 {
                let grille = step(abs(in.wall.x), in.shape.y - 0.75) * step(abs(above - height * 0.6), 0.13);
                albedo = mix(mix(albedo, rubber, grille * detail), lin(ICING), lamp);
                emissive = lin(vec3f(1.0, 0.93, 0.78)) * lamp * (0.6 + 13.0 * scene.night);
            } else if in.side.x < -0.5 {
                albedo = mix(albedo, lin(vec3f(0.6, 0.04, 0.05)), lamp);
                emissive = lin(vec3f(1.0, 0.08, 0.05)) * lamp * (0.5 + 7.0 * scene.night);
            } else {
                let part = wheel(-in.side.y * in.wall.x, above, in.shape.x, boxy);
                if part > 0.5 {
                    albedo = select(rubber, lin(vec3f(0.62, 0.63, 0.65)), part > 1.5 && part < 2.5);
                    roughness = 0.8;
                    occlusion = select(0.75, 0.35, part > 2.5);
                }
            }
        }
    } else if kind == CABIN {
        let boxy = in.parcel > 0.5;
        albedo = coachwork(u32(in.shape.w));
        roughness = 0.32;
        reflectance = 0.06;
        if normal.y < 0.9 {
            // Glass all round between the waist and the roof, in frames, with a pillar now and then.
            let pitch = select(in.info.x * 1.04, 1.5, boxy);
            let pillar = step(abs(fract(in.wall.x / pitch + 0.5) - 0.5) * pitch, 0.07) * f32(abs(in.side.y) > 0.5);
            let glazed = step(0.06, above) * step(above, height - 0.13) * step(0.1, inset) * (1.0 - pillar);
            // Lit from inside after dark, faintly: a bus more than a car.
            let within = lin(LAMPLIGHT) * select(0.25, 1.6, boxy) * scene.night;
            albedo = mix(albedo, lin(vec3f(0.07, 0.1, 0.13)), glazed);
            emissive = within * glazed;
            roughness = mix(roughness, 0.08, glazed);
            reflectance = mix(reflectance, 0.09, glazed);
        }
    } else if kind == HULL {
        roughness = 0.5;
        if normal.y > 0.9 {
            // A planked deck inside the gunwale.
            let plank = step(0.08, fract(in.wall.y / 0.32));
            albedo = lin(vec3f(0.78, 0.63, 0.44)) * mix(0.92, 0.82 + 0.18 * plank, detail);
        } else if above > height - 0.16 {
            albedo = lin(ICING) * 0.95;
        } else if above < 0.42 {
            // Anti-fouling below the boot line, dark with weed where it is always wet.
            albedo = lin(vec3f(0.36, 0.1, 0.09)) * mix(0.5, 1.0, smoothstep(0.1, 0.4, above));
        }
        occlusion = mix(0.6, 1.0, smoothstep(0.0, 0.8, above));
    } else if kind == SAIL {
        // Cloth in panels, with the low sun coming through it.
        let seam = step(0.06, fract(above / 0.95));
        albedo = lin(ICING) * mix(0.96, 0.9 + 0.1 * seam, detail);
        emissive = albedo * scene.sunColor * 0.25 * max(scene.sunDir.y, 0.0);
        roughness = 0.9;
    } else if kind == PROP {
        occlusion = 0.85;
        roughness = 0.6;
        if u32(in.shape.w) == LAMP {
            emissive = lin(FLOODLIGHT) * 10.0 * scene.night;
        } else if u32(in.shape.w) == SANTA_RED {
            albedo = lin(vec3f(0.78, 0.07, 0.09));
            roughness = 0.45;
        } else if u32(in.shape.w) == RED_NOSE {
            albedo = lin(vec3f(0.9, 0.05, 0.05));
            emissive = lin(vec3f(1.0, 0.12, 0.08)) * (3.0 + 9.0 * scene.night);
        } else if u32(in.shape.w) >= SIGNAL {
            // A dark housing with one lamp lit, which has to be read in sunshine as well as after dark.
            var lamps = array<vec3f, 3>(vec3f(0.1, 1.0, 0.45), vec3f(1.0, 0.62, 0.05), vec3f(1.0, 0.08, 0.05));
            let showing = u32(in.shape.w) - SIGNAL;
            let third = clamp(u32((1.0 - above / height) * 3.0), 0u, 2u);
            let lens = step(abs(fract((1.0 - above / height) * 3.0) - 0.5), 0.32) * step(abs(in.wall.x), 0.13);
            albedo = lin(vec3f(0.08, 0.08, 0.09));
            emissive = lin(lamps[showing]) * lens * f32(third == 2u - showing) * (2.5 + 7.0 * scene.night);
            if normal.y > 0.5 {
                emissive = vec3f(0.0);
            }
        } else if u32(in.shape.w) == PORT {
            albedo = lin(vec3f(0.7, 0.06, 0.06));
            emissive = lin(vec3f(1.0, 0.1, 0.06)) * 9.0 * scene.night;
        } else if u32(in.shape.w) == STARBOARD {
            albedo = lin(vec3f(0.08, 0.55, 0.2));
            emissive = lin(vec3f(0.1, 1.0, 0.35)) * 9.0 * scene.night;
        } else if u32(in.shape.w) == HELIPAD {
            // A landing pad: a ring and an H on dark deck, with green lights round its edge.
            albedo = lin(vec3f(0.3, 0.32, 0.34));
            if normal.y > 0.9 {
                let reach = min(in.shape.x, in.shape.y);
                let from_middle = length(in.wall);
                let ring = step(abs(from_middle - reach * 0.78), 0.28);
                let letter = in.wall / (reach * 0.4);
                let bar = step(abs(letter.y), 0.14) * step(abs(letter.x), 0.62);
                let posts = step(abs(abs(letter.x) - 0.62), 0.14) * step(abs(letter.y), 1.0);
                albedo = mix(albedo, mix(lin(vec3f(0.95, 0.8, 0.25)), lin(ICING), max(bar, posts)), max(ring, max(bar, posts)) * detail);
                let around = atan2(in.wall.y, in.wall.x) / 6.2832 * 12.0;
                let light = step(abs(from_middle - reach * 0.94), 0.16) * step(abs(fract(around) - 0.5), 0.12);
                emissive = lin(vec3f(0.3, 1.0, 0.5)) * 5.0 * light * scene.night * detail;
            }
        }
    } else if kind == ROOF {
        // Tiles in courses up the slope; tin in ribs down it, and with a dull shine.
        let ribbed = u32(in.shape.w) == TIN;
        let course = select(step(0.5, fract(above / 0.5)), step(0.5, fract(in.wall.x / 1.1)), ribbed);
        albedo *= mix(0.94, 0.86 + 0.16 * course, detail);
        emissive = fairyLights(in.wall.x, above, seed) * detail;
        roughness = select(0.8, 0.55, ribbed);
        reflectance = select(0.04, 0.22, ribbed);
    } else if kind == HOUSE {
        let front = in.info.x > in.shape.y - 0.01;
        occlusion = mix(0.6, 1.0, smoothstep(0.0, 3.0, above));
        albedo *= mix(0.97, 0.93 + 0.08 * step(0.5, fract(above / 0.42)), detail);

        roomSize = vec3f(3.1, 2.9, 4.0);
        cell = vec2f(in.wall.x / roomSize.x + 0.5, (above - 0.6) / roomSize.y);
        let within = fract(cell);
        pane = step(0.3, within.x) * step(within.x, 0.7) * step(0.22, within.y) * step(within.y, 0.68)
            * step(0.8, inset) * step(above, height - 0.5);
        let door = step(abs(in.wall.x), 0.6) * step(above, 2.15) * f32(front);
        pane *= 1.0 - step(abs(in.wall.x), 1.55) * step(above, 2.9) * f32(front);
        if above > height - 0.3 {
            albedo = lin(ICING);
        }
        // A second string round the door.
        emissive = fairyLights(above, abs(abs(in.wall.x) - 0.95) + 0.1, seed) * f32(front) * step(above, 2.6) * detail;
        albedo = mix(albedo, palette(u32(seed * 89.0) % 5u + 1u) * 0.6, door * detail);

        let roll = hash1(floor(cell) + vec2f(seed * 311.0, normal.x * 7.0 + normal.z * 13.0));
        lit = step(roll, scene.night * 0.62) * (0.5 + 0.7 * fract(roll * 17.0));
    } else if kind == SHED {
        let long_side = in.info.x > in.shape.y + 0.01 || in.shape.x - in.shape.y < 0.02;
        occlusion = mix(0.55, 1.0, smoothstep(0.0, 6.0, above));
        albedo *= mix(0.95, 0.9 + 0.1 * step(0.5, fract(in.wall.x / 0.6)), detail);
        roughness = 0.5;
        reflectance = 0.2;
        if above < 0.9 {
            albedo = palette(9u) * 0.9;
            roughness = 0.9;
            reflectance = 0.04;
        }

        // Loading doors along the long sides, and a strip of glazing under the eaves.
        let bay = fract(in.wall.x / 11.0 + 0.5) - 0.5;
        let door = step(abs(bay), 0.2) * step(above, 4.8) * step(4.0, inset) * f32(long_side);
        let slats = 0.75 + 0.25 * step(0.5, fract(above / 0.45));
        albedo = mix(albedo, palette(u32(seed * 61.0) % 4u + 14u) * 0.55 * slats, door * detail);

        roomSize = vec3f(2.2, 1.2, 9.0);
        cell = vec2f(in.wall.x / roomSize.x, (above - (height - 2.3)) / roomSize.y);
        pane = step(height - 2.3, above) * step(above, height - 1.1) * step(0.12, fract(cell.x)) * step(1.5, inset);
        lit = step(fract(seed * 13.7), 0.55) * scene.night * 0.6;
        glow = lin(FLOODLIGHT);
    } else if kind == STAND {
        if normal.y > 0.5 {
            // Rows of seats, cut by aisles, in two colours by block.
            let row = step(0.35, fract(in.wall.y / 0.85));
            let aisle = step(abs(fract(in.wall.x / 7.0 + 0.5) - 0.5), 0.07);
            let seats = mix(albedo, lin(ICING), seed * 0.75);
            albedo = mix(mix(seats * 0.9, mix(palette(9u), seats, row), detail), palette(9u), aisle * detail);
            emissive = albedo * lin(FLOODLIGHT) * 2.2 * scene.night;
        } else {
            albedo = palette(9u) * mix(0.8, 1.0, smoothstep(0.0, 5.0, above));
            let arch = step(abs(fract(in.wall.x / 4.0 + 0.5) - 0.5), 0.28) * step(above, 3.4) * step(0.3, above);
            albedo = mix(albedo, lin(GLASS) * 0.35, arch * detail);
            emissive = lin(LAMPLIGHT) * 3.0 * arch * detail * scene.night;
        }
    } else if normal.y > 0.5 {
        // A flat roof: gravel inside a pale parapet.
        let edge = min(in.shape.x - abs(in.wall.x), in.shape.y - abs(in.wall.y));
        let gravel = lin(vec3f(0.56, 0.54, 0.52)) * (0.9 + 0.1 * hash1(floor(in.world.xz * 1.5)));
        albedo = mix(lin(ICING) * 0.9, mix(gravel, albedo, 0.25), smoothstep(0.55, 0.75, edge));
        roughness = 0.95;
    } else {
        let grounded = in.shape.z < 0.5;
        let style = styleOf(seed, height + in.shape.z);
        occlusion = mix(0.5, 1.0, smoothstep(0.0, 8.0, in.world.y));

        if grounded && above < SHOPFRONT_M && ((in.parcel > 0.5 && in.parcel < 4.5) || in.parcel > 7.5) {
            if above > 3.1 {
                let accent = palette(u32(seed * 97.0) % 5u + 1u) * 0.85;
                let stripe = step(0.5, fract(in.wall.x / 1.4));
                albedo = mix(mix(lin(ICING), accent, 0.5), mix(lin(ICING), accent, stripe), detail);
            } else {
                roomSize = vec3f(4.2, 3.1, 7.0);
                cell = vec2f(in.wall.x / roomSize.x + 0.5, above / roomSize.y);
                let bay = fract(cell.x);
                pane = step(0.07, bay) * step(bay, 0.93) * step(0.45, above) * step(0.7, inset);
                lit = step(0.2 + 0.5 * fract(seed * 5.7), scene.night) * 0.8;
            }
        } else if above > height - 0.9 || (grounded && above > SHOPFRONT_M && above < SHOPFRONT_M + 0.4) {
            albedo = lin(ICING) * 0.92;
        } else {
            // An ordinary ground floor is a taller storey of the same windows.
            let facade = facadeOf(style);
            let lobby = grounded && above < SHOPFRONT_M;
            let start = select(select(0.5, SHOPFRONT_M + 0.4, grounded), 0.9, lobby);
            roomSize = vec3f(facade.bay, FLOOR_M, ROOM_DEPTH_M);
            cell = vec2f(in.wall.x / facade.bay + 0.5, (above - start) / FLOOR_M);
            let within = fract(cell);
            let open = facade.opening;
            pane = step(open.x, within.x) * step(within.x, open.y) * step(open.z, within.y) * step(within.y, open.w)
                * step(facade.margin, inset) * step(above, height - 1.7);

            if style == CURTAIN {
                // Between the panes there is only frame, and a tinted panel hiding each floor slab.
                let frame = step(within.x, open.x) + step(open.y, within.x);
                albedo = mix(albedo * 0.3 + lin(GLASS) * 0.25, lin(vec3f(0.2, 0.21, 0.23)), min(frame, 1.0) * detail);
                roughness = 0.25;
                reflectance = 0.06;
                glow = mix(lin(LAMPLIGHT), lin(FLOODLIGHT), 0.6);
            } else if style == BRICKWORK {
                let course = floor(above / 0.3);
                let brick = fract(vec2f(in.wall.x / 0.9 + 0.5 * (course % 2.0), above / 0.3));
                let mortar = 1.0 - step(0.06, brick.x) * step(0.12, brick.y);
                let fired = 0.85 + 0.3 * hash1(vec2f(floor(in.wall.x / 0.9 + 0.5 * (course % 2.0)), course) + seed * 91.0);
                albedo = mix(albedo, palette(13u), 0.72) * mix(1.0, mix(fired, 1.25, mortar), detail);
                // A stone lintel over each window.
                let lintel = step(open.x - 0.06, within.x) * step(within.x, open.y + 0.06)
                    * step(open.w, within.y) * step(within.y, open.w + 0.07) * step(facade.margin, inset);
                albedo = mix(albedo, lin(ICING) * 0.9, lintel * detail);
            } else if style == FINS {
                glow = mix(lin(LAMPLIGHT), lin(FLOODLIGHT), 0.4);
            }

            // Each window has its own moment to switch on, so dusk arrives as a wave.
            let roll = hash1(floor(cell) + vec2f(seed * 311.0, normal.x * 7.0 + normal.z * 13.0));
            let share = scene.night * (0.12 + 0.4 * fract(seed * 7.3));
            lit = step(roll, share) * (0.55 + 0.9 * fract(roll * 17.0));

            // From far away the wall is its windows and its masonry averaged, and a lit district
            // still glows without any window being resolved.
            let glazed = (open.y - open.x) * (open.w - open.z);
            albedo = mix(mix(albedo, lin(GLASS) * 0.5 + scene.skyColor * 0.5, glazed), albedo, detail);
            emissive += glow * WINDOW_GLOW * 0.16 * glazed * share * (1.0 - detail);
        }
    }

    let sun = sunlight(scene, shadowMap, shadowSampler, in.world, normal, in.position.xy);
    var color = shine(scene, Material(albedo, roughness, reflectance, occlusion), normal, in.world, sun);

    let glazing = pane * detail;
    if glazing > 0.0 {
        let toEye = normalize(scene.eye - in.world);
        let along = vec3f(-normal.z, 0.0, normal.x);
        let ray = vec3f(-dot(toEye, along), -toEye.y, dot(toEye, normal));
        let inside = room(
            fract(cell) * roomSize.xy,
            roomSize,
            ray,
            hash1(floor(cell) + seed * 57.0),
            glow * lit,
            // By day a room is far dimmer than the street outside it.
            scene.skyColor * 0.2 + scene.sunColor * 0.015,
        );

        // Glass shows the sky where it can see it, and the far side of the street where it cannot.
        let mirrored = reflect(-toEye, normal);
        let open_sky = smoothstep(-0.05, 0.35, mirrored.y) * mix(0.45, 1.0, smoothstep(0.0, 45.0, in.world.y));
        // Without the cap the disc of the sun or the moon comes back off a few panes as a blinding spark.
        let sky = min(textureSampleLevel(skyMap, skySampler, skyUv(mirrored), 0.0).rgb, scene.skyColor * 2.5 + 0.02);
        let street = lin(vec3f(0.75, 0.72, 0.7)) * (ambient(scene, -normal) + scene.sunColor * 0.12);
        let reflection = mix(street, sky, open_sky);
        let fresnel = 0.06 + 0.94 * pow(1.0 - max(dot(toEye, normal), 0.0), 5.0);
        // No two panes are hung quite true. Dead flat, a whole wall of glass mirrors the sun or
        // the moon as one hard streak that slides across it as the camera moves.
        let hung = vec2f(hash1(floor(cell) + seed * 23.0), hash1(floor(cell) + seed * 41.0)) - 0.5;
        let tilted = normalize(normal + along * hung.x * 0.05 + vec3f(0.0, hung.y * 0.05, 0.0));
        // Kept to a broad sheen: every pane in a column meets the sun at the same angle, so a
        // sharp highlight draws a white line down the wall.
        let glint = min(shine(scene, Material(vec3f(0.0), 0.6, 0.06, 1.0), tilted, in.world, sun), vec3f(0.35))
            * (1.0 - scene.night);

        let glass = inside * (1.0 - fresnel) * vec3f(0.82, 0.9, 0.92) + reflection * fresnel + glint;
        color = mix(color, glass, glazing);
    }

    return finish(scene, color + emissive, in.world);
}
