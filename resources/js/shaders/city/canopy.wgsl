// The crown of a tree. Each is one box, and its shape is found inside the box along the line of
// sight: a broadleaf is a cluster of rounded clumps and a conifer is a stack of skirts. A crown
// built from boxes would need dozens to look this round, and there are tens of thousands of trees.

export const CONIFER: u32 = 1u;
export const BLOSSOM: u32 = 2u;
export const GOLDEN: u32 = 3u;

const CLUMPS: u32 = 7u;
const SKIRTS: u32 = 4u;

export struct Crown {
    // Metres along the ray to the crown, or less than nothing where the ray misses it.
    reach: f32,
    normal: vec3f,
    // From 0 out in the open to 1 in a fold between clumps or up under a skirt.
    fold: f32,
    // From 0 at the foot of the crown to 1 at its top.
    up: f32,
}

fn roll(seed: f32, salt: f32) -> f32 {
    return fract(sin(seed * 91.7 + salt * 37.3) * 43758.5453);
}

// One clump: its middle and, last, its radius, with the crown's box as the cube from -1 to 1.
fn clump(index: u32, seed: f32) -> vec4f {
    if index == 0u {
        return vec4f(0.0, -0.12, 0.0, 0.68);
    }
    if index == 1u {
        return vec4f(0.16 * (roll(seed, 1.0) - 0.5), 0.44, 0.16 * (roll(seed, 2.0) - 0.5), 0.47);
    }
    let salt = f32(index);
    let turn = seed * 6.2832 + salt * 1.2566 + 0.5 * roll(seed, salt);
    let radius = 0.4 + 0.11 * roll(seed, salt + 9.0);
    return vec4f(cos(turn) * 0.43, -0.3 + 0.55 * roll(seed, salt + 5.0), sin(turn) * 0.43, radius);
}

// Where a ray from `origin` along `ray` meets the crown standing in a box. `place` and `size` are
// the box's, as `boxVertex` takes them. The crown leans with the wind, further the higher it goes.
export fn crown(origin: vec3f, ray: vec3f, place: vec4f, size: vec4f, seed: f32, species: u32, time: f32) -> Crown {
    let radii = vec3f(size.x, size.z * 0.5, size.y);
    let middle = vec3f(place.x, size.w + size.z * 0.5, place.y);
    let gust = 0.035 * vec2f(sin(time * 1.1 + seed * 40.0 + place.x * 0.05), sin(time * 0.83 + seed * 23.0 + place.y * 0.05));

    var start = (origin - middle) / radii;
    var along = ray / radii;
    start = vec3f(start.x - gust.x * (start.y + 1.0), start.y, start.z - gust.y * (start.y + 1.0));
    along = vec3f(along.x - gust.x * along.y, along.y, along.z - gust.y * along.y);

    var out = Crown(-1.0, vec3f(0.0, 1.0, 0.0), 0.0, 0.0);
    var nearest = 1e9;
    var facing = vec3f(0.0, 1.0, 0.0);
    let a = dot(along, along);

    if species == CONIFER {
        for (var skirt = 0u; skirt < SKIRTS; skirt++) {
            let foot = -1.0 + f32(skirt) * 0.42;
            let tall = 0.74;
            let slope = (0.95 - f32(skirt) * 0.2) / tall;
            let k = slope * slope;
            let q = start - vec3f(0.0, foot + tall, 0.0);
            let qa = dot(along.xz, along.xz) - k * along.y * along.y;
            let qb = dot(q.xz, along.xz) - k * q.y * along.y;
            let qc = dot(q.xz, q.xz) - k * q.y * q.y;
            let inside = qb * qb - qa * qc;
            if inside < 0.0 || abs(qa) < 1e-9 {
                continue;
            }
            let root = sqrt(inside);
            for (var which = 0; which < 2; which++) {
                let t = (-qb + select(root, -root, which == 0) * sign(qa)) / qa;
                let drop = -(q.y + t * along.y);
                if t > 0.0 && t < nearest && drop >= 0.0 && drop <= tall {
                    nearest = t;
                    let at = q + along * t;
                    facing = vec3f(at.x, k * drop, at.z);
                    // Dark up under the skirt above, and at the very foot of the lowest.
                    out.fold = select(smoothstep(0.75, 0.3, drop / tall), 0.0, skirt + 1u == SKIRTS)
                        + 0.35 * smoothstep(0.8, 1.0, drop / tall);
                }
            }
        }
    } else {
        var struck = 0u;
        for (var index = 0u; index < CLUMPS; index++) {
            let ball = clump(index, seed);
            let q = start - ball.xyz;
            let b = dot(q, along);
            let inside = b * b - a * (dot(q, q) - ball.w * ball.w);
            if inside < 0.0 {
                continue;
            }
            let t = (-b - sqrt(inside)) / a;
            if t > 0.0 && t < nearest {
                nearest = t;
                struck = index;
                facing = q + along * t;
            }
        }
        if nearest < 1e9 {
            // The nearer a neighbouring clump, the deeper the fold.
            let at = start + along * nearest;
            var gap = 1.0;
            for (var index = 0u; index < CLUMPS; index++) {
                let ball = clump(index, seed);
                gap = min(gap, select(distance(at, ball.xyz) - ball.w, 1.0, index == struck));
            }
            out.fold = 1.0 - smoothstep(0.0, 0.2, gap);
        }
    }

    if nearest < 1e9 {
        out.reach = nearest;
        out.normal = normalize(facing / radii);
        out.up = clamp((start.y + along.y * nearest) * 0.5 + 0.5, 0.0, 1.0);
    }
    return out;
}
