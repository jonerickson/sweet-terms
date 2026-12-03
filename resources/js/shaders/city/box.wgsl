// One vertex of a building: a box with no floor, placed and sized by its instance.

export struct BoxVertex {
    world: vec3f,
    normal: vec3f,
    // Walls: metres along the face and metres above the base. Roofs: metres from the centre.
    wall: vec2f,
    // Half the width of the face this vertex belongs to.
    faceHalf: f32,
    // The way the face looks out along and across the box's long axis; a roof looks neither way.
    side: vec2f,
}

// How a kind of box departs from a plain box.
export struct Form {
    // How much of its footprint it has lost by the time it reaches its top, along and across its
    // long axis. Below zero it flares instead, as a hull does from its waterline to its deck.
    taper: vec2f,
    // How much of its width it has lost at its forward end: a hull's bow.
    prow: f32,
    // How far its top has moved forward, in half lengths: a sail's head stands at its mast.
    lean: f32,
}

const ROOF_KIND: f32 = 5.0;
const CABIN_KIND: f32 = 9.0;
const HULL_KIND: f32 = 10.0;
const SAIL_KIND: f32 = 11.0;

// Roofs narrow to a ridge with clipped ends. A vehicle's glass rakes in by the same slope
// whatever its length, and less on a bus or a van, which is `variant` 1. A hull is square at the
// stern and comes to a point when `variant` is 1, which is the bow built on ahead of it.
export fn formOf(kind: f32, size: vec4f, variant: f32) -> Form {
    if kind == ROOF_KIND {
        return Form(vec2f(0.1, 1.0), 0.0, 0.0);
    }
    if kind == CABIN_KIND {
        let rake = select(0.62, 0.16, variant > 0.5) * size.z;
        return Form(min(vec2f(rake, 0.3 * rake) / size.xy, vec2f(0.7, 0.4)), 0.0, 0.0);
    }
    if kind == HULL_KIND {
        return Form(vec2f(select(-0.03, -0.12, variant > 0.5), -0.22), select(0.0, 0.93, variant > 0.5), 0.0);
    }
    if kind == SAIL_KIND {
        return Form(vec2f(1.0, 0.0), 0.0, 1.0);
    }
    return Form(vec2f(0.0), 0.0, 0.0);
}

// `place` is centre x, z and the unit direction of the long axis; `size` is the two half extents,
// the height and the height of the base above the ground.
export fn boxVertex(vertex: u32, place: vec4f, size: vec4f, form: Form) -> BoxVertex {
    var faces = array<vec3f, 5>(
        vec3f(1.0, 0.0, 0.0), vec3f(-1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), vec3f(0.0, 0.0, -1.0), vec3f(0.0, 1.0, 0.0),
    );
    var quad = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
        vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
    );

    let face = vertex / 6u;
    let corner = quad[vertex % 6u];
    let outward = faces[face];
    let u = place.zw;
    let v = vec2f(-u.y, u.x);

    var local: vec3f;
    var out: BoxVertex;
    if face == 4u {
        local = vec3f(corner.x, 1.0, corner.y);
        out.wall = corner * size.xy;
        out.faceHalf = size.x;
    } else {
        local = outward + vec3f(-outward.z, 0.0, outward.x) * corner.x + vec3f(0.0, corner.y, 0.0);
        out.faceHalf = select(size.x, size.y, face < 2u);
        out.wall = vec2f(corner.x * out.faceHalf, (corner.y * 0.5 + 0.5) * size.z);
    }

    let up = local.y * 0.5 + 0.5;
    let taper = form.taper;
    let narrow = (vec2f(1.0) - taper * up) * vec2f(1.0, 1.0 - form.prow * (local.x * 0.5 + 0.5));
    let ground = place.xy + u * (local.x * narrow.x + form.lean * up) * size.x + v * local.z * size.y * narrow.y;
    out.world = vec3f(ground.x, size.w + up * size.z, ground.y);
    out.side = outward.xz;

    // A wall that leans in by its whole half extent over its height faces that much upward, and
    // the sides of a bow face that much forward.
    if face == 4u {
        out.normal = vec3f(0.0, 1.0, 0.0);
        return out;
    }
    let level = normalize(u * (outward.x + abs(outward.z) * form.prow * size.y) + v * outward.z * 2.0 * size.x) * size.z;
    out.normal = normalize(vec3f(level.x, select(taper.y * size.y, taper.x * size.x, face < 2u), level.y));
    return out;
}
