// The two triangles of a square that reaches from -1 to 1 each way: the corners of every flat
// thing drawn, which each shader stretches to the shape it wants.
export const CORNERS = array<vec2f, 6>(
    vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0),
    vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0),
);
