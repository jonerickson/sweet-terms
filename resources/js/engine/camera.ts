export const FOV_Y = (40 * Math.PI) / 180;

/** Pixels per metre at one metre from the camera, for sizing sprites in screen space. */
export function focalLength(viewportHeight: number): number {
    return viewportHeight / 2 / Math.tan(FOV_Y / 2);
}

export interface CameraView {
    viewProj: Float32Array;
    eye: number[];
    target: number[];
    distance: number;
}

/** Drag pans across the ground, alt- or right-drag orbits, and the wheel zooms. */
export function orbitCamera(canvas: HTMLCanvasElement, startDistance = 5200) {
    const target = [0, 0, 0];
    let distance = startDistance;
    let yaw = 0.6;
    let pitch = 0.75;
    const tilted = (radians: number) => Math.min(1.5, Math.max(0.04, radians));
    let dragging: { x: number; y: number; rotate: boolean } | null = null;
    let reveal: { startedAt: number; ms: number; distance: number; pitch: number; yaw: number } | null = null;
    const rest = { distance, pitch, yaw };
    let following: { place: () => [number, number]; lift: number } | null = null;
    let glide: { startedAt: number; ms: number; from: number[]; to: number[] } | null = null;
    let circling: { rate: number; last: number; home: typeof rest } | null = null;

    const settle = () => {
        if (circling) {
            const now = performance.now();
            const turn = (circling.rate * (now - circling.last)) / 1000;
            circling.last = now;
            rest.yaw += turn;
            if (!reveal) {
                yaw += turn;
            }
        }
        if (following) {
            const [x, z] = following.place();
            target[0] = x;
            target[1] = following.lift;
            target[2] = z;
        }
        if (glide) {
            const progress = Math.min(1, (performance.now() - glide.startedAt) / glide.ms);
            const eased = 1 - (1 - progress) ** 3;
            target[0] = glide.from[0] + (glide.to[0] - glide.from[0]) * eased;
            target[2] = glide.from[1] + (glide.to[1] - glide.from[1]) * eased;
            distance = glide.from[2] * (glide.to[2] / glide.from[2]) ** eased;
            if (progress === 1) {
                glide = null;
            }
        }
        if (!reveal) {
            return;
        }
        const progress = Math.min(1, (performance.now() - reveal.startedAt) / reveal.ms);
        const eased = progress * progress * progress * (progress * (progress * 6 - 15) + 10);
        // Zoom is perceived in ratios, so the pull-back is even in the logarithm of the distance.
        distance = reveal.distance * (rest.distance / reveal.distance) ** eased;
        pitch = reveal.pitch + (rest.pitch - reveal.pitch) * eased;
        yaw = reveal.yaw + (rest.yaw - reveal.yaw) * eased;
        if (progress === 1) {
            reveal = null;
        }
    };

    const onDown = (event: PointerEvent) => {
        reveal = null;
        glide = null;
        circling = null;
        if (following) {
            following = null;
            target[1] = 0;
        }
        dragging = { x: event.clientX, y: event.clientY, rotate: event.altKey || event.button === 2 };
        canvas.setPointerCapture(event.pointerId);
    };
    const onMove = (event: PointerEvent) => {
        if (!dragging) {
            return;
        }
        const dx = event.clientX - dragging.x;
        const dy = event.clientY - dragging.y;
        dragging.x = event.clientX;
        dragging.y = event.clientY;

        if (dragging.rotate) {
            yaw -= dx * 0.005;
            pitch = tilted(pitch + dy * 0.005);
            return;
        }
        const metresPerPixel = distance / canvas.clientHeight;
        target[0] -= (Math.cos(yaw) * dx + Math.sin(yaw) * dy) * metresPerPixel;
        target[2] -= (-Math.sin(yaw) * dx + Math.cos(yaw) * dy) * metresPerPixel;
    };
    const onUp = () => (dragging = null);
    const onWheel = (event: WheelEvent) => {
        event.preventDefault();
        reveal = null;
        glide = null;
        distance = Math.min(9000, Math.max(20, distance * Math.exp(event.deltaY * 0.0015)));
    };
    const onContextMenu = (event: Event) => event.preventDefault();

    canvas.addEventListener('pointerdown', onDown);
    canvas.addEventListener('pointermove', onMove);
    canvas.addEventListener('pointerup', onUp);
    canvas.addEventListener('wheel', onWheel, { passive: false });
    canvas.addEventListener('contextmenu', onContextMenu);

    return {
        /**
         * Look at a place in the city, in metres from its middle, from a given distance, tilt in degrees
         * above the horizon, and turn in degrees round from due south towards the east.
         */
        lookAt(x: number, z: number, from: number, tilt?: number, turn?: number) {
            target[0] = x;
            target[2] = z;
            distance = rest.distance = from;
            if (tilt !== undefined) {
                pitch = rest.pitch = tilted((tilt * Math.PI) / 180);
            }
            if (turn !== undefined) {
                yaw = rest.yaw = (turn * Math.PI) / 180;
            }
            reveal = null;
        },
        /** Keep something that moves, `lift` metres up, in the middle of the picture until the next drag. */
        follow(place: () => [number, number], lift: number, from: number) {
            reveal = null;
            glide = null;
            following = { place, lift };
            distance = from;
            pitch = tilted(0.32);
        },
        /** Travel to a place and come no closer than `within` metres. Any input takes over at once. */
        glideTo(x: number, z: number, within: number) {
            reveal = null;
            following = null;
            target[1] = 0;
            const to = [x, z, Math.min(distance, within)];
            const far = Math.hypot(x - target[0], z - target[2]) + Math.abs(distance - to[2]);
            if (far < 1) {
                return;
            }
            glide = { startedAt: performance.now(), ms: 900, from: [target[0], target[2], distance], to };
        },
        /** Open on one street corner and pull back to the resting view. Any input takes over at once. */
        revealFrom(closeUp: { distance: number; pitch: number; yaw: number }, seconds: number) {
            reveal = { ...closeUp, startedAt: performance.now(), ms: seconds * 1000 };
        },
        /** Settle into a pose and turn slowly about the place in view, until the next drag or `comeHome`. */
        circle(pose: { distance: number; pitch: number }, radiansASecond: number, seconds: number) {
            circling ??= { rate: radiansASecond, last: performance.now(), home: { ...rest } };
            rest.distance = pose.distance;
            rest.pitch = tilted(pose.pitch);
            reveal ??= { distance, pitch, yaw, startedAt: performance.now(), ms: seconds * 1000 };
        },
        /** Leave off circling and return to the view the camera rested at before it began. */
        comeHome(seconds: number) {
            if (!circling) {
                return;
            }
            rest.distance = circling.home.distance;
            rest.pitch = circling.home.pitch;
            rest.yaw = yaw;
            circling = null;
            reveal = { distance, pitch, yaw, startedAt: performance.now(), ms: seconds * 1000 };
        },
        view(aspect: number): CameraView {
            settle();
            const eye = [
                target[0] + distance * Math.cos(pitch) * Math.sin(yaw),
                target[1] + distance * Math.sin(pitch),
                target[2] + distance * Math.cos(pitch) * Math.cos(yaw),
            ];
            // The near plane follows the zoom, which keeps depth precise from a doorstep to the whole city.
            const projection = perspective(FOV_Y, aspect, Math.max(0.5, distance * 0.02), distance + 14000);
            return { viewProj: multiply(projection, lookAt(eye, target)), eye, target: [...target], distance };
        },
        viewProjection(aspect: number): Float32Array {
            return this.view(aspect).viewProj;
        },
        dispose() {
            canvas.removeEventListener('pointerdown', onDown);
            canvas.removeEventListener('pointermove', onMove);
            canvas.removeEventListener('pointerup', onUp);
            canvas.removeEventListener('wheel', onWheel);
            canvas.removeEventListener('contextmenu', onContextMenu);
        },
    };
}

// Column-major 4×4 matrices with WebGPU's 0..1 clip depth.
function perspective(fovY: number, aspect: number, near: number, far: number): Float32Array {
    const f = 1 / Math.tan(fovY / 2);
    const out = new Float32Array(16);
    out[0] = f / aspect;
    out[5] = f;
    out[10] = far / (near - far);
    out[11] = -1;
    out[14] = (far * near) / (near - far);
    return out;
}

export function orthographic(halfWidth: number, near: number, far: number): Float32Array {
    const out = new Float32Array(16);
    out[0] = 1 / halfWidth;
    out[5] = 1 / halfWidth;
    out[10] = 1 / (near - far);
    out[14] = near / (near - far);
    out[15] = 1;
    return out;
}

export function lookAt(eye: number[], target: number[]): Float32Array {
    const forward = normalize([eye[0] - target[0], eye[1] - target[1], eye[2] - target[2]]);
    const right = normalize([forward[2], 0, -forward[0]]);
    const up = [
        forward[1] * right[2] - forward[2] * right[1],
        forward[2] * right[0] - forward[0] * right[2],
        forward[0] * right[1] - forward[1] * right[0],
    ];
    const dot = (axis: number[]) => -(axis[0] * eye[0] + axis[1] * eye[1] + axis[2] * eye[2]);

    return new Float32Array([
        right[0],
        up[0],
        forward[0],
        0,
        right[1],
        up[1],
        forward[1],
        0,
        right[2],
        up[2],
        forward[2],
        0,
        dot(right),
        dot(up),
        dot(forward),
        1,
    ]);
}

export function multiply(a: Float32Array, b: Float32Array): Float32Array {
    const out = new Float32Array(16);
    for (let column = 0; column < 4; column++) {
        for (let row = 0; row < 4; row++) {
            let sum = 0;
            for (let k = 0; k < 4; k++) {
                sum += a[k * 4 + row] * b[column * 4 + k];
            }
            out[column * 4 + row] = sum;
        }
    }
    return out;
}

function normalize(vector: number[]): number[] {
    const length = Math.hypot(vector[0], vector[1], vector[2]) || 1;
    return [vector[0] / length, vector[1] / length, vector[2] / length];
}
