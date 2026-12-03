import { FLOATS_PER_BOX } from '../net/worldFiles';
import { CREAM, type Moving, PROP, type Pose, STEEL, boxWriter, mulberry } from './boxes';
import type { CityGeometry } from './cityGeometry';

const BIRDS = 36;
const BOXES_PER_BIRD = 2;
/** Gulls are drawn several times life size, or they would be dust. */
const SCALE = 3;
const CRUISE_M_PER_S = 11;
const HEIGHT_M = [18, 46];
/** How far a bird looks for its neighbours, and how close is too close. */
const SIGHT_M = 26;
const ELBOW_ROOM_M = 7;
/** Boids (Reynolds, 1987): pulls toward the middle of the neighbours, away from the nearest, and into line with them. */
const COHESION = 0.35;
const SEPARATION = 5;
const ALIGNMENT = 0.8;
/** The pull toward the place over the river that the flock is making for. */
const HOMING = 0.25;

export type Birds = ReturnType<typeof createBirds>;

/** A flock of gulls that wheels up and down the river. Scenery, like the traffic. */
export function createBirds(geometry: CityGeometry, seed = 1) {
    const random = mulberry(seed);
    const river = geometry.river;
    const reaches = river.length / 3;
    const count = reaches >= 4 ? BIRDS : 0;
    /** The middle of the river some share of the way along the part of it that is in the city. */
    const over = (share: number): [number, number] => {
        const reach = Math.min(Math.max(Math.round((0.2 + 0.6 * share) * (reaches - 1)), 0), reaches - 1);
        return [river[reach * 3], river[reach * 3 + 1]];
    };

    const place = new Float32Array(count * 3);
    const flight = new Float32Array(count * 3);
    const [homeX, homeZ] = count ? over(0.5) : [0, 0];
    for (let bird = 0; bird < count; bird++) {
        place.set(
            [homeX + (random() - 0.5) * 80, HEIGHT_M[0] + random() * 20, homeZ + (random() - 0.5) * 80],
            bird * 3,
        );
        const bearing = random() * 6.2832;
        flight.set([Math.cos(bearing) * CRUISE_M_PER_S, 0, Math.sin(bearing) * CRUISE_M_PER_S], bird * 3);
    }

    const boxes = new Float32Array(count * BOXES_PER_BIRD * FLOATS_PER_BOX);
    const writer = boxWriter(boxes);
    const pose: Pose = { x: 0, z: 0, ahead: [1, 0], base: 0 };

    return {
        moving: { boxes, count: 0, glows: new Float32Array(0), glowCount: 0 } as Moving,
        birds: count,

        /** Fly every bird on by a moment; `seconds` is the time of day, which sets where the flock is making for. */
        fly(elapsed: number, seconds: number) {
            const dt = Math.min(elapsed, 0.1);
            const [goalX, goalZ] = count ? over(0.5 + 0.5 * Math.sin(seconds * 0.021)) : [0, 0];

            for (let bird = 0; bird < count; bird++) {
                const [x, y, z] = place.subarray(bird * 3, bird * 3 + 3);
                let [midX, midY, midZ, wayX, wayY, wayZ, awayX, awayY, awayZ, seen] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                for (let other = 0; other < count; other++) {
                    const [dx, dy, dz] = [place[other * 3] - x, place[other * 3 + 1] - y, place[other * 3 + 2] - z];
                    const apart = Math.hypot(dx, dy, dz);
                    if (other === bird || apart > SIGHT_M) {
                        continue;
                    }
                    seen++;
                    [midX, midY, midZ] = [midX + dx, midY + dy, midZ + dz];
                    [wayX, wayY, wayZ] = [
                        wayX + flight[other * 3],
                        wayY + flight[other * 3 + 1],
                        wayZ + flight[other * 3 + 2],
                    ];
                    if (apart < ELBOW_ROOM_M) {
                        const shove = (ELBOW_ROOM_M - apart) / ELBOW_ROOM_M / Math.max(apart, 0.1);
                        [awayX, awayY, awayZ] = [awayX - dx * shove, awayY - dy * shove, awayZ - dz * shove];
                    }
                }
                const flock = Math.max(seen, 1);
                const [vx, vy, vz] = flight.subarray(bird * 3, bird * 3 + 3);
                // Too low and it climbs, too high and it sinks; between, it goes where the flock goes.
                const lift = y < HEIGHT_M[0] ? HEIGHT_M[0] - y : y > HEIGHT_M[1] ? HEIGHT_M[1] - y : 0;
                let ax =
                    (COHESION * midX) / flock +
                    SEPARATION * awayX +
                    ALIGNMENT * (wayX / flock - vx) * Math.sign(seen) +
                    HOMING * (goalX - x) * 0.1;
                let ay = (COHESION * midY) / flock + SEPARATION * awayY - 0.6 * vy + 0.5 * lift;
                let az =
                    (COHESION * midZ) / flock +
                    SEPARATION * awayZ +
                    ALIGNMENT * (wayZ / flock - vz) * Math.sign(seen) +
                    HOMING * (goalZ - z) * 0.1;
                const pull = Math.hypot(ax, ay, az);
                if (pull > 9) {
                    [ax, ay, az] = [(ax * 9) / pull, (ay * 9) / pull, (az * 9) / pull];
                }

                let [nx, ny, nz] = [vx + ax * dt, vy + ay * dt, vz + az * dt];
                const pace = Math.hypot(nx, nz) || 1;
                const held = Math.min(Math.max(pace, CRUISE_M_PER_S * 0.7), CRUISE_M_PER_S * 1.3) / pace;
                [nx, ny, nz] = [nx * held, Math.min(Math.max(ny, -3), 3), nz * held];
                flight.set([nx, ny, nz], bird * 3);
                place.set([x + nx * dt, y + ny * dt, z + nz * dt], bird * 3);
            }

            writer.seek(0);
            for (let bird = 0; bird < count; bird++) {
                [pose.x, pose.base, pose.z] = place.subarray(bird * 3, bird * 3 + 3);
                const pace = Math.hypot(flight[bird * 3], flight[bird * 3 + 2]) || 1;
                pose.ahead = [flight[bird * 3] / pace, flight[bird * 3 + 2] / pace];
                // Boxes cannot roll, so a wingbeat is the wings drawn in and let out again.
                const beat = 0.55 + 0.45 * Math.abs(Math.sin(seconds * 7 + bird * 1.9));
                writer.put(pose, 0, 0, 0, 0.5 * SCALE, 0.16 * SCALE, 0.14 * SCALE, PROP, CREAM);
                writer.put(
                    pose,
                    0.02 * SCALE,
                    0,
                    0.1 * SCALE,
                    0.2 * SCALE,
                    1.3 * SCALE * beat,
                    0.04 * SCALE,
                    PROP,
                    STEEL,
                );
            }
            this.moving.count = writer.count;
        },

        /** Where a bird is, for tests. */
        whereabouts(bird: number): [number, number, number] {
            return [place[bird * 3], place[bird * 3 + 1], place[bird * 3 + 2]];
        },
    };
}
