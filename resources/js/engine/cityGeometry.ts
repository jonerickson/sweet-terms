import { type CityPack, UNITS_PER_M } from '../net/worldFiles';

/** From the middle of a local street, a collector, an arterial and the highway to the back of the kerb: `Road::half_width_m` in the simulation. */
export const ROAD_HALF_WIDTHS_M = [5, 6.5, 9, 14];

export type CityGeometry = ReturnType<typeof cityGeometry>;

/** The city's tables in the layouts the shaders read, in metres centred on the middle of the city. */
export function cityGeometry(city: CityPack) {
    const nodeCount = city.columns * city.rows;
    const edgeCount = city.edges.length / 3;

    let extent = 0;
    for (const coordinate of city.nodes) {
        extent = Math.max(extent, coordinate);
    }
    const centre = extent / 2;

    const nodes = new Float32Array(nodeCount * 2);
    for (let index = 0; index < nodes.length; index++) {
        nodes[index] = (city.nodes[index] - centre) / UNITS_PER_M;
    }

    const edges = new Uint32Array(edgeCount * 2);
    const streets = new Float32Array((edgeCount / 2) * 4);
    for (let edge = 0; edge < edgeCount; edge++) {
        const from = city.edges[edge * 3];
        const to = city.edges[edge * 3 + 1];
        edges[edge * 2] = from | (to << 16);
        edges[edge * 2 + 1] = city.edges[edge * 3 + 2];

        if (edge % 2 === 0) {
            streets.set([nodes[from * 2], nodes[from * 2 + 1], nodes[to * 2], nodes[to * 2 + 1]], edge * 2);
        }
    }

    // Beside each street's class the shader needs to know how wide a road crosses it at either end,
    // which is how far back from the intersection its markings stop.
    const meeting: number[][] = Array.from({ length: nodeCount }, () => []);
    for (let street = 0; street < edgeCount / 2; street++) {
        meeting[city.edges[street * 6]].push(street);
        meeting[city.edges[street * 6 + 1]].push(street);
    }
    const heading = (street: number) => {
        const [ax, ay, bx, by] = streets.subarray(street * 4, street * 4 + 4);
        const span = Math.hypot(bx - ax, by - ay);
        return [(bx - ax) / span, (by - ay) / span];
    };
    const crossed = (street: number, node: number) => {
        const [x, y] = heading(street);
        let widest = 0;
        for (const other of meeting[node]) {
            const [otherX, otherY] = heading(other);
            if (other !== street && Math.abs(x * otherX + y * otherY) < 0.8) {
                widest = Math.max(widest, ROAD_HALF_WIDTHS_M[city.roads[other]]);
            }
        }
        return widest;
    };
    const roads = new Float32Array((edgeCount / 2) * 4);
    for (let street = 0; street < edgeCount / 2; street++) {
        roads.set(
            [
                city.roads[street],
                crossed(street, city.edges[street * 6]),
                crossed(street, city.edges[street * 6 + 1]),
                0,
            ],
            street * 4,
        );
    }

    // The river as metres from the middle of the city: x, z and half the water's width.
    const river = new Float32Array(city.river.length);
    for (let index = 0; index < river.length; index++) {
        river[index] = (city.river[index] - (index % 3 === 2 ? 0 : centre)) / UNITS_PER_M;
    }

    return {
        nodes,
        edges,
        streets,
        roads,
        outEdges: new Uint32Array(city.outEdges),
        river,
        half: centre / UNITS_PER_M,
    };
}
