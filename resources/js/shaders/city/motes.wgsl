// Citizens, drawn as what they are to the game: trips. Each is a bead of light with a short
// tail lying along its street, in the colour of the trade it has set off to buy from, or plain
// when it is only going home or to work.

import { Scene, finish, lin, trade_colour } from "./scene.wgsl";

struct Params {
    // Pixels per metre at one metre from the camera.
    focal: f32,
}

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<uniform> params: Params;
// Each citizen in view: x, z, identity, and the errand with the street's direction in its fraction.
@group(0) @binding(2) var<storage, read> visible: array<vec4f>;

struct Varyings {
    @builtin(position) position: vec4f,
    // In bead radii: along the street from the bead's middle, and across it.
    @location(0) at: vec2f,
    @location(1) world: vec3f,
    @location(2) @interpolate(flat) tint: vec4f,
    // The tail's length in bead radii, and how strongly the bead glows of itself.
    @location(3) @interpolate(flat) look: vec2f,
}

const CORNERS = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
    vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
);

const RADIUS_M: f32 = 1.0;
const HOVER_M: f32 = 1.4;
const MIN_RADIUS_PX: f32 = 1.7;
const TAIL: f32 = 7.0;

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Varyings {
    let citizen = visible[instance];
    let corner = CORNERS[vertex];
    let code = u32(floor(citizen.w));
    let errand = code & 7u;
    let aside = (code & 8u) != 0u;
    // Bound for the one shop being looked at: drawn large enough to count.
    let bound = (code & 16u) != 0u;
    let turn = fract(citizen.w) * 6.2831853;
    let along = vec3f(cos(turn), 0.0, sin(turn));
    let across = vec3f(-along.z, 0.0, along.x);

    let middle = vec3f(citizen.x, HOVER_M, citizen.y);
    let radius_px = RADIUS_M * params.focal / max(distance(scene.eye, middle), 0.01);
    let radius = RADIUS_M * max(1.0, MIN_RADIUS_PX / radius_px) * select(1.0, 1.8, bound);
    // Someone on an errand is the one worth following, so their tail is the longer.
    let tail = select(TAIL * 0.45, TAIL, errand != 0u);

    let at = vec2f(mix(-tail, 1.3, corner.x * 0.5 + 0.5), corner.y * 1.3);
    let world = middle + along * at.x * radius + across * at.y * radius;

    // Plain trips are pale and short-tailed, so that they never outshine an errand.
    let plain = lin(vec3f(0.96, 0.95, 0.99));
    var tint = vec4f(plain, 0.8);
    var glow = 0.7 * scene.night;
    if errand != 0u {
        tint = vec4f(trade_colour(errand), 1.0);
        glow = mix(0.45, 3.6, scene.night);
    }
    if aside {
        tint = vec4f(mix(tint.rgb, plain, 0.85), tint.a * 0.14);
        glow *= 0.1;
    }

    var out: Varyings;
    out.position = scene.viewProj * vec4f(world, 1.0);
    out.at = at;
    out.world = world;
    out.tint = tint;
    out.look = vec2f(tail, glow);
    return out;
}

@fragment
fn fs_main(in: Varyings) -> @location(0) vec4f {
    let from_middle = length(in.at);
    let bead = smoothstep(1.0, 0.86, from_middle);
    // A dark rim, so that a pale bead shows on pale paving and a bright one on a lit street.
    let rim = smoothstep(0.5, 0.8, from_middle) * bead;
    // The tail narrows and thins the further behind it trails.
    let behind = clamp(-in.at.x / in.look.x, 0.0, 1.0);
    let width = mix(0.8, 0.12, behind);
    let streak = smoothstep(width, width * 0.3, abs(in.at.y)) * pow(1.0 - behind, 1.6) * 0.6
        * step(in.at.x, 0.0);
    let cover = max(bead, streak) * in.tint.a;
    if cover < 0.01 {
        discard;
    }

    // A bead takes the day's light like a painted thing, and after dark shines by itself.
    let paint = mix(in.tint.rgb, vec3f(0.012, 0.01, 0.03), rim * 0.85);
    let lit = paint * (scene.sunColor * 0.8 + scene.skyColor * 0.7) + paint * in.look.y;
    return vec4f(finish(scene, lit, in.world).rgb, cover);
}
