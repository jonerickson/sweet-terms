// What lies flat on the ground between the streets: the river, lawns, the works' hardstanding,
// the stadium's plaza and its pitch.

import { skyUv } from "./atmosphere.wgsl";
import { Scene, ambient, finish, hash1, lin, shade, sunlight } from "./scene.wgsl";

@group(0) @binding(0) var<uniform> scene: Scene;
// Three vectors per flat: two corners, the other two, and seed / kind / detail / parcel mark.
@group(0) @binding(1) var<storage, read> flats: array<vec4f>;
@group(0) @binding(2) var shadowMap: texture_depth_2d;
@group(0) @binding(3) var shadowSampler: sampler_comparison;
@group(0) @binding(4) var skyMap: texture_2d<f32>;
@group(0) @binding(5) var skySampler: sampler;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // 0..1 across the flat, west to east and north to south.
    @location(1) across: vec2f,
    // Seed, kind, detail, parcel mark.
    @location(2) @interpolate(flat) style: vec4f,
    // Metres from west to east and from north to south.
    @location(3) @interpolate(flat) size: vec2f,
    // Which way the flat's west-to-east runs on the ground. A reach of river is a flat laid along
    // its course, so this is the way the river is flowing.
    @location(4) @interpolate(flat) axis: vec2f,
}

const CORNERS = array<vec2f, 6>(
    vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0),
    vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
);

const WATER: u32 = 1u;
const PITCH: u32 = 2u;
const YARD: u32 = 3u;
const PLAZA: u32 = 4u;
const ARENA: u32 = 5u;

const SPONGE = vec3f(0.6, 0.78, 0.52);
const STONE = vec3f(0.86, 0.8, 0.74);
const CHALK = vec3f(0.97, 0.96, 0.92);
const LAMP = vec3f(1.0, 0.788, 0.541);
const QUAY_M: f32 = 2.2;
// The road along the bank covers the first few metres of a block of river.
const BANK_ROAD_M: f32 = 5.0;
// The river lies this far below the street, behind its embankment walls.
const DROP_M: f32 = 3.4;
const SILT = vec3f(0.46, 0.5, 0.36);
const DEEP = vec3f(0.17, 0.3, 0.31);

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    let north = flats[instance * 3u];
    let south = flats[instance * 3u + 1u];
    let corner = CORNERS[vertex];
    let ground = mix(mix(north.xy, north.zw, corner.x), mix(south.xy, south.zw, corner.x), corner.y);

    var out: Varyings;
    out.world = vec3f(ground.x, 0.03, ground.y);
    out.position = scene.viewProj * vec4f(out.world, 1.0);
    out.across = corner;
    out.style = flats[instance * 3u + 2u];
    out.axis = normalize(north.zw - north.xy);
    out.size = vec2f(
        0.5 * (distance(north.xy, north.zw) + distance(south.xy, south.zw)),
        0.5 * (distance(north.xy, south.xy) + distance(north.zw, south.zw)),
    );
    return out;
}

// A line of the given half width, `at` metres away, drawn where one pixel covers `soft` metres.
fn line(at: f32, half: f32, soft: f32) -> f32 {
    return 1.0 - smoothstep(half - soft, half + soft, abs(at));
}

fn noise(p: vec2f) -> f32 {
    let cell = floor(p);
    let within = fract(p);
    let ease = within * within * (3.0 - 2.0 * within);
    return mix(
        mix(hash1(cell), hash1(cell + vec2f(1.0, 0.0)), ease.x),
        mix(hash1(cell + vec2f(0.0, 1.0)), hash1(cell + vec2f(1.0, 1.0)), ease.x),
        ease.y,
    );
}

// The tilt of the water's surface, and how much tilt there is that is too fine to draw. Eight
// trains of waves run downriver with the wind, each at the speed water gives a wave of its length;
// a train fades out before its crests come closer together than pixels, and what it would have
// added goes to roughen the surface instead, so distant water glitters broadly rather than shimmers.
fn waves(at: vec2f, time: f32, soft: f32) -> vec3f {
    // Gusts ruffle the river in patches and leave slicks of calm between them.
    let gust = 0.35 + 1.1 * noise(at / 46.0 + vec2f(time * 0.03, time * 0.011));
    let p = at + 2.2 * vec2f(sin(at.y * 0.061 + time * 0.07), sin(at.x * 0.047 - time * 0.05));

    var tilt = vec2f(0.0);
    var unseen = 0.0;
    var length_m = 17.0;
    var heading = 0.2;
    for (var train = 0; train < 8; train++) {
        let along = vec2f(cos(heading), sin(heading));
        let wavenumber = 6.2832 / length_m;
        let slope = 0.034 * gust * (1.0 + 0.5 * f32(train % 2));
        let drawn = clamp(length_m / (soft * 3.0) - 1.0, 0.0, 1.0);
        let phase = dot(p, along) * wavenumber - time * wavenumber * 1.25 * sqrt(length_m) + f32(train) * 1.7;
        tilt += along * cos(phase) * slope * drawn;
        unseen += slope * slope * 0.5 * (1.0 - drawn * drawn);
        length_m *= 0.62;
        heading = -heading * 1.35 + 0.31;
    }
    return vec3f(tilt, unseen);
}

// How far `at` is inside the nearest embankment, and which way that embankment faces. `at` is in
// metres from the flat's north-west corner; sides that are more river are not banks.
fn embankment(at: vec2f, size: vec2f, banks: u32) -> vec3f {
    var nearest = vec3f(1000.0, 0.0, 1.0);
    if (banks & 1u) != 0u && at.y < nearest.x { nearest = vec3f(at.y, 0.0, 1.0); }
    if (banks & 2u) != 0u && size.y - at.y < nearest.x { nearest = vec3f(size.y - at.y, 0.0, -1.0); }
    if (banks & 4u) != 0u && at.x < nearest.x { nearest = vec3f(at.x, 1.0, 0.0); }
    if (banks & 8u) != 0u && size.x - at.x < nearest.x { nearest = vec3f(size.x - at.x, -1.0, 0.0); }
    return vec3f(nearest.x - BANK_ROAD_M - QUAY_M, nearest.yz);
}

// How far it is from `at`, heading `toward`, to the buildings along the bank that way; huge when
// the river runs on that way instead.
fn toBank(at: vec2f, toward: vec2f, size: vec2f, banks: u32) -> f32 {
    var reach = 100000.0;
    if (banks & 1u) != 0u && toward.y < -0.001 { reach = min(reach, at.y / -toward.y); }
    if (banks & 2u) != 0u && toward.y > 0.001 { reach = min(reach, (size.y - at.y) / toward.y); }
    if (banks & 4u) != 0u && toward.x < -0.001 { reach = min(reach, at.x / -toward.x); }
    if (banks & 8u) != 0u && toward.x > 0.001 { reach = min(reach, (size.x - at.x) / toward.x); }
    return reach;
}

// How tall the city stands at a place, as `downtown` in the skyline generator has it.
fn skylineAt(p: vec2f) -> f32 {
    let town = exp(-dot(p, p) / (620.0 * 620.0))
        + 0.55 * exp(-dot(p - vec2f(1050.0, -800.0), p - vec2f(1050.0, -800.0)) / (380.0 * 380.0))
        + 0.4 * exp(-dot(p - vec2f(-1200.0, 600.0), p - vec2f(-1200.0, 600.0)) / (320.0 * 320.0));
    return mix(9.0, 85.0, clamp(town, 0.0, 1.0));
}

struct Sunk {
    // Where the line of sight ends, how far down the embankment wall that is (negative on the
    // water), the nearest bank there, and the same place within the flat.
    seen: vec3f,
    down_wall: f32,
    bank: vec3f,
    afloat: vec2f,
}

// Water lies below the street: what a pixel of river shows is where the line of sight comes down
// on the water, or on the wall of the far embankment if it meets that first.
fn sink(in: Varyings) -> Sunk {
    let local = in.across * in.size;
    var out = Sunk(in.world, -1.0, vec3f(1000.0, 0.0, 1.0), local);
    if u32(in.style.y) != WATER {
        return out;
    }
    let banks = u32(in.style.z);
    let here = embankment(local, in.size, banks);
    out.bank = here;
    if here.x > 0.0 {
        let sight = normalize(in.world - scene.eye);
        let run = sight.xz * min(DROP_M / max(-sight.y, 0.02), 90.0);
        let run_local = vec2f(dot(run, in.axis), dot(run, vec2f(-in.axis.y, in.axis.x)));
        let there = embankment(local + run_local, in.size, banks);
        var reached = 1.0;
        if there.x < 0.0 {
            reached = here.x / max(here.x - there.x, 0.001);
            out.down_wall = reached * DROP_M;
        }
        out.bank = embankment(local + run_local * reached, in.size, banks);
        out.afloat = local + run_local * reached;
        out.seen = vec3f(in.world.x + run.x * reached, 0.03 - DROP_M * reached, in.world.z + run.y * reached);
    }
    return out;
}

struct Drawn {
    @location(0) color: vec4f,
    @builtin(frag_depth) depth: f32,
}

// The river is drawn on a flat at street level but written into the depth buffer where it really
// lies, so that a bridge's piers and the boats stand in the water rather than under the ground.
@fragment
fn fs_main(in: Varyings) -> Drawn {
    let deep = scene.viewProj * vec4f(sink(in).seen, 1.0);
    return Drawn(paint(in), select(in.position.z, deep.z / deep.w, u32(in.style.y) == WATER));
}

fn paint(in: Varyings) -> vec4f {
    let kind = u32(in.style.y);
    let seed = in.style.x;
    let p = in.world.xz;
    // Metres from the middle of the flat.
    let at = (in.across - 0.5) * in.size;
    let inside = min(min(in.across.x, 1.0 - in.across.x) * in.size.x, min(in.across.y, 1.0 - in.across.y) * in.size.y);
    // Metres of ground under one pixel: lines soften, then patterns dissolve, before they can shimmer.
    let soft = (fwidth(p.x) + fwidth(p.y)) * 0.5 + 0.02;
    let detail = clamp(1.6 - soft, 0.0, 1.0);

    var normal = vec3f(0.0, 1.0, 0.0);
    let local = in.across * in.size;
    let sunk = sink(in);
    let seen = sunk.seen;
    let down_wall = sunk.down_wall;
    let bank = sunk.bank;
    let afloat = sunk.afloat;
    let sun = sunlight(scene, shadowMap, shadowSampler, seen, normal, in.position.xy);
    var albedo = lin(SPONGE);
    var extra = vec3f(0.0);

    if kind == WATER {
        let banks = u32(in.style.z);
        let flat_up = vec3f(0.0, 1.0, 0.0);
        let abeam = vec2f(-in.axis.y, in.axis.x);
        // The way the nearest embankment faces, on the ground rather than within the flat.
        let faces = in.axis * bank.y + abeam * bank.z;
        let frontage_here = dot(seen.xz, in.axis) * abs(bank.z) + dot(seen.xz, abeam) * abs(bank.y);
        let stone = lin(STONE) * (0.9 + 0.1 * hash1(floor(p * 0.8)));
        if bank.x <= 0.0 {
            // The coping along the top of the wall, with a joint every couple of metres.
            let joint = line(fract(frontage_here / 2.4) - 0.5, 0.012, soft / 2.4);
            return finish(scene, shade(scene, stone * (1.0 - 0.25 * joint * detail), flat_up, sun, 0.95), in.world);
        }

        let facing = vec3f(faces.x, 0.0, faces.y);
        if down_wall >= 0.0 {
            // Coursed stone, damp and green toward the waterline.
            let along = frontage_here;
            let course = floor(down_wall / 0.55);
            let block = vec2f(fract(along / 1.5 + 0.5 * (course % 2.0)), fract(down_wall / 0.55));
            let mortar = 1.0 - step(0.035, block.x) * step(0.08, block.y);
            let dressed = 0.82 + 0.3 * hash1(vec2f(floor(along / 1.5 + 0.5 * (course % 2.0)), course));
            var wall = lin(vec3f(0.62, 0.58, 0.54)) * mix(1.0, mix(dressed, 0.45, mortar), detail);
            let damp = smoothstep(DROP_M - 1.5, DROP_M - 0.15, down_wall + 0.25 * noise(vec2f(along * 0.6, 3.0)));
            wall = mix(wall, wall * lin(vec3f(0.42, 0.5, 0.34)), damp);
            // The wall shades itself under the coping, and the water lights its foot a little.
            let tucked = mix(0.35, 1.0, smoothstep(0.0, 0.45, down_wall)) * mix(1.0, 0.7, damp);
            let lit = shade(scene, wall, facing, sun * smoothstep(0.1, 0.5, down_wall), tucked);
            let lamps = lin(LAMP) * wall * 0.35 * exp(-down_wall / 1.6) * scene.night;
            return finish(scene, lit + lamps, seen);
        }

        let surface = waves(seen.xz, scene.time, soft);
        normal = normalize(vec3f(-surface.x, 1.0, -surface.y));
        let toward = normalize(scene.eye - seen);
        let rough = 0.0006 + surface.z;

        // The wall keeps the sun off the water at its foot when the sun is behind it.
        let sun_run = scene.sunDir.xz / max(length(scene.sunDir.xz), 0.001);
        let into_wall = -dot(sun_run, faces);
        let clears = bank.x / max(into_wall, 0.001) * scene.sunDir.y / max(length(scene.sunDir.xz), 0.001);
        let open_sun = sun * mix(1.0, smoothstep(DROP_M - 0.4, DROP_M + 0.4, clears), step(0.0, into_wall));

        // A town river is cloudy: light does not come back from the bed, only from the silt
        // hanging in the first metre, which is thickest in the slack water by the walls.
        let slack = exp(-bank.x / 3.5);
        let body = mix(lin(DEEP), lin(SILT), 0.25 + 0.5 * slack);
        var color = body * (scene.sunColor * max(scene.sunDir.y, 0.0) * open_sun * 0.55 + ambient(scene, flat_up) * 0.7);

        // What the surface mirrors: the sky, unless the buildings along a bank stand in the way.
        let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(normal, toward), 0.0), 5.0);
        var mirrored = reflect(-toward, normal);
        mirrored.y = abs(mirrored.y);
        var mirror = textureSampleLevel(skyMap, skySampler, skyUv(mirrored), 0.0).rgb;
        let level = max(length(mirrored.xz), 0.001);
        let heading = mirrored.xz / level;
        let reach = toBank(afloat, vec2f(dot(heading, in.axis), dot(heading, abeam)), in.size, banks);
        if reach < 50000.0 {
            let ashore = seen.xz + heading * reach;
            let frontage = dot(ashore, in.axis);
            // Buildings stand back across the bank road, each as tall as its own lot allows.
            let plot = floor(frontage / 26.0);
            let roofline = skylineAt(ashore) * (0.35 + 0.9 * hash1(vec2f(plot, 7.0)))
                * step(0.12, fract(frontage / 26.0));
            let rise = mirrored.y / level * (reach + 9.0) - DROP_M;
            let blur = 1.5 + 60.0 * sqrt(surface.z) + reach * 0.03;
            let blocked = 1.0 - smoothstep(roofline - blur, roofline + blur, rise);
            let sunlit = max(dot(-vec3f(heading.x, 0.0, heading.y), scene.sunDir), 0.0);
            var frontages = lin(vec3f(0.62, 0.56, 0.52)) * (0.6 + 0.4 * hash1(vec2f(plot, 3.0)))
                * (scene.sunColor * sunlit * 0.5 + ambient(scene, flat_up) * 0.8);
            // Lit windows, drawn out into wavering streaks by the ripples.
            let pane = vec2f(floor(frontage / 3.2), floor(rise / 3.3));
            let alight = step(hash1(pane + plot * 13.0), scene.night * 0.3) * step(1.0, rise);
            frontages += lin(LAMP) * 3.2 * alight * clamp(1.6 - soft * 0.5, 0.0, 1.0);
            frontages += lin(LAMP) * 0.25 * scene.night;
            mirror = mix(mirror, frontages, blocked);
        }
        color = mix(color, mirror, fresnel);

        // The sun's own reflection: a hard point on calm water, a broad path of glitter on rough.
        let halfway = normalize(scene.sunDir + toward);
        let tightness = 2.0 / rough;
        let glitter = min((tightness + 2.0) / 25.0 * pow(max(dot(normal, halfway), 0.0), tightness), 2.5)
            * mix(1.0, 0.1, smoothstep(0.0008, 0.004, rough));
        color += scene.sunColor * glitter * fresnel * 4.0 * open_sun * (1.0 - 0.9 * scene.night);

        // Embankment lamps lie on the water below them, and waver.
        let waver = 0.7 + 0.3 * sin(seen.x * 0.35 + seen.z * 0.27 + scene.time * 0.6) * clamp(1.0 - soft * 0.3, 0.0, 1.0);
        color += lin(LAMP) * 0.4 * exp(-bank.x / 4.0) * waver * scene.night;

        // Where water meets wall: a thread of foam, and the wall's own shade.
        let lapping = line(bank.x - 0.12 - 0.1 * sin(scene.time * 0.9 + (seen.x + seen.z) * 0.5), 0.1, soft);
        color = mix(color, shade(scene, lin(CHALK) * 0.8, flat_up, open_sun, 1.0), lapping * 0.35 * detail);
        color *= mix(0.72, 1.0, smoothstep(0.0, 2.5, bank.x));
        return finish(scene, color, seen);
    }

    if kind == PITCH {
        let stripe = step(0.5, fract(at.x / 11.0));
        albedo = mix(lin(vec3f(0.42, 0.68, 0.38)), lin(vec3f(0.5, 0.75, 0.43)), mix(0.5, stripe, detail));
        let half = in.size * 0.5 - vec2f(1.5);
        let box = vec2f(half.x - 15.0, min(half.y - 2.0, 18.0));
        var chalk = line(inside - 1.5, 0.22, soft);
        chalk = max(chalk, line(at.x, 0.22, soft));
        chalk = max(chalk, line(length(at) - 8.5, 0.22, soft));
        let in_box = step(abs(at.y), box.y + 0.22) * step(box.x - 0.22, abs(at.x));
        chalk = max(chalk, max(line(abs(at.x) - box.x, 0.22, soft) * step(abs(at.y), box.y), line(abs(at.y) - box.y, 0.22, soft)) * in_box);
        albedo = mix(albedo, lin(CHALK), chalk * step(1.2, inside) * detail);
        if in.style.z > 0.5 {
            // A school's field has a cinder track round it.
            let lanes = step(inside, 7.0) * step(0.6, inside);
            let cinder = lin(vec3f(0.72, 0.36, 0.27)) * (0.94 + 0.06 * hash1(floor(p * 1.3)));
            albedo = mix(albedo, mix(cinder, lin(CHALK), line(fract(inside / 1.22) - 0.5, 0.04, soft / 1.22) * detail), lanes);
        }
        // Floodlit after dark.
        extra = albedo * vec3f(0.9, 0.95, 1.0) * mix(2.6, 0.5, step(0.5, in.style.z)) * scene.night;
    } else if kind == ARENA {
        // Trodden dirt: raked in an arena inside its white rail, strewn with straw on a fairground.
        let grain = hash1(floor(p * 1.1)) * 0.6 + hash1(floor(p * 0.23)) * 0.4;
        albedo = lin(vec3f(0.66, 0.5, 0.36)) * (0.86 + 0.2 * grain);
        if in.style.z < 0.5 {
            let raked = 0.5 + 0.5 * sin(at.y * 3.1);
            albedo *= mix(1.0, 0.93 + 0.07 * raked, detail);
            albedo = mix(albedo, lin(CHALK), line(inside - 1.0, 0.16, soft));
            extra = albedo * vec3f(0.9, 0.95, 1.0) * 2.2 * scene.night;
        } else {
            let straw = step(0.72, hash1(floor(p * 2.3)));
            albedo = mix(albedo, lin(vec3f(0.83, 0.74, 0.47)), straw * 0.5 * detail);
            extra = albedo * lin(LAMP) * 1.4 * scene.night;
        }
    } else if kind == YARD {
        let grime = hash1(floor(p * 0.35)) * 0.5 + hash1(floor(p * 2.0)) * 0.5;
        albedo = lin(vec3f(0.5, 0.47, 0.46)) * (0.82 + 0.18 * grime);
        let bay = line(fract(at.x / 3.2 + 0.5) * 3.2 - 1.6, 0.09, soft) * step(inside, 7.5) * step(1.2, inside);
        albedo = mix(albedo, lin(vec3f(0.93, 0.8, 0.42)), bay * 0.7 * detail);
        albedo = mix(albedo, lin(STONE) * 0.8, 1.0 - smoothstep(0.5, 0.8, inside));
    } else if kind == PLAZA {
        let tile = abs(fract(p / 3.0) - 0.5);
        let joint = smoothstep(0.47, 0.5, max(tile.x, tile.y));
        albedo = lin(STONE) * (0.96 + 0.06 * hash1(floor(p / 3.0))) * (1.0 - 0.12 * joint * detail);
        extra = albedo * lin(LAMP) * 0.9 * scene.night;
    } else {
        let mottle = 0.9 + 0.1 * hash1(floor(p * 0.7));
        let tone = mix(vec3f(0.58, 0.76, 0.5), vec3f(0.68, 0.8, 0.52), seed);
        if in.style.z > 1.5 {
            // Fields: each a crop of its own, ploughed in furrows, inside a hedge.
            let plot = floor(p / 46.0 + seed * 9.0);
            let crop = hash1(plot);
            let ripe = mix(vec3f(0.52, 0.66, 0.36), vec3f(0.78, 0.72, 0.42), step(0.55, crop));
            let turned = step(0.82, crop);
            let furrow = 0.5 + 0.5 * sin((at.x * step(0.5, hash1(plot + 3.0)) + at.y * step(hash1(plot + 3.0), 0.5)) * 2.4);
            albedo = lin(mix(ripe, vec3f(0.5, 0.4, 0.3), turned)) * mottle * mix(1.0, 0.9 + 0.1 * furrow, detail);
            let hedge = abs(fract(p / 46.0 + seed * 9.0) - 0.5);
            albedo = mix(albedo, lin(vec3f(0.36, 0.5, 0.33)), smoothstep(0.47, 0.49, max(hedge.x, hedge.y)));
            albedo = mix(lin(vec3f(0.36, 0.5, 0.33)), albedo, smoothstep(0.9, 1.6, inside));
        } else if in.style.z > 0.5 {
            // Gardens: a clipped hedge round the block.
            albedo = lin(tone) * mottle;
            albedo = mix(lin(vec3f(0.45, 0.63, 0.44)), albedo, smoothstep(0.9, 1.2, inside));
        } else {
            // Parks: mown in stripes, with a gravel walk round the edge.
            let mown = step(0.5, fract((at.x + at.y) / 9.0));
            albedo = lin(SPONGE) * mottle * mix(1.0, 0.94 + 0.06 * mown * 2.0, detail);
            let walk = line(inside - 3.2, 1.0, soft);
            albedo = mix(albedo, lin(STONE), walk * 0.85);
        }
    }

    return finish(scene, shade(scene, albedo, normal, sun, 1.0) + extra, in.world);
}
