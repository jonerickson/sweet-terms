import {
    type Frame,
    type Gpu,
    type Surface,
    type Target,
    type Timer,
    draw,
    effect,
    sampler,
    storage,
    target,
} from 'vgpu';

import { FLOATS_PER_BOX, type Skyline } from '../net/worldFiles';
import buildingShader from '../shaders/city/buildings.wgsl';
import beamShader from '../shaders/city/beams.wgsl';
import flatsShader from '../shaders/city/flats.wgsl';
import glowShader from '../shaders/city/glows.wgsl';
import groundShader from '../shaders/city/ground.wgsl';
import moteShader from '../shaders/city/motes.wgsl';
import roadShader from '../shaders/city/roads.wgsl';
import shadowShader from '../shaders/city/shadow.wgsl';
import skyShader from '../shaders/city/sky.wgsl';
import skyMapShader from '../shaders/city/skyMap.wgsl';
import treadShader from '../shaders/city/tread.wgsl';
import treeShadowShader from '../shaders/city/treeShadow.wgsl';
import treeShader from '../shaders/city/trees.wgsl';
import compositeShader from '../shaders/post/composite.wgsl';
import depthOfFieldShader from '../shaders/post/depthOfField.wgsl';
import downsampleShader from '../shaders/post/downsample.wgsl';
import upsampleShader from '../shaders/post/upsample.wgsl';
import { FLOATS_PER_GLOW, type Moving } from './boxes';
import { type CameraView, FOV_Y, focalLength, lookAt, multiply, orthographic } from './camera';
import type { Citizens } from './citizens';
import type { CityGeometry } from './cityGeometry';
import { SANTA_BOXES } from './santa';
import { type Sky, skyAt } from './timeOfDay';

interface SceneFrame {
    view: CameraView;
    citizens?: Citizens;
    /** How far the citizens are between their previous tick and their current one. */
    alpha: number;
    /** Fraction of the day/night cycle; see `skyAt`. */
    day: number;
    seconds: number;
    /** The sleigh and its team as boxes, on the days they fly. */
    santa?: Float32Array<ArrayBuffer>;
}

/** Best first. Each tier costs roughly half the GPU time of the one before it. */
export const QUALITIES = ['ultra', 'high', 'medium', 'low'] as const;
export type Quality = (typeof QUALITIES)[number];

interface Tier {
    /** Device pixels drawn per CSS pixel, at most. The picture is scaled up to the canvas. */
    pixelRatio: number;
    shadowMapSize: number;
    depthOfField: boolean;
    /** Trees, rooftop clutter, parked cars and boats. */
    props: boolean;
    /** How much of the traffic is on the roads, from none of it to all of it. */
    traffic: number;
}

const TIERS: Record<Quality, Tier> = {
    ultra: { pixelRatio: 2, shadowMapSize: 4096, depthOfField: true, props: true, traffic: 1 },
    high: { pixelRatio: 1.5, shadowMapSize: 4096, depthOfField: true, props: true, traffic: 1 },
    medium: { pixelRatio: 1, shadowMapSize: 2048, depthOfField: true, props: true, traffic: 0.5 },
    low: { pixelRatio: 0.75, shadowMapSize: 2048, depthOfField: false, props: false, traffic: 0 },
};

const SUN_DISTANCE_M = 8000;
const BLOOM_LEVELS = 5;
/** Sunlit cream sits just below this, so by day only glints bloom and by night every window does. */
const BLOOM_THRESHOLD = 3.4;
const BOX_VERTICES = 30;
const SKY_MAP_SIZE: [number, number] = [256, 64];
/** The light is worked out afresh once the day has moved on this far: a second of it. */
const LIGHT_HOLDS_FOR = 1 / 86_400;

/**
 * The city as "The Display Case": a lit, shadowed miniature on a cake board, drawn in HDR and finished
 * with bloom, tilt-shift depth of field and a filmic grade.
 */
export async function createCityScene(
    gpu: Gpu,
    output: Surface,
    geometry: CityGeometry,
    skylineData: Skyline,
    startingQuality: Quality,
    /** Times each pass on the GPU, where the browser allows it. */
    timer?: Timer,
    /** Things that move, such as traffic and boats, each rebuilt by its owner before every frame. */
    movers: Moving[] = [],
) {
    const buildings = storage(gpu, skylineData.boxes.byteLength, 'read');
    const flats = storage(gpu, skylineData.flats.byteLength, 'read');
    const flatCount = skylineData.flats.length / FLOATS_PER_BOX;
    const streets = storage(gpu, geometry.streets.byteLength, 'read');
    buildings.write(skylineData.boxes);
    flats.write(skylineData.flats);
    streets.write(geometry.streets);
    const roadClasses = storage(gpu, geometry.roads.byteLength, 'read');
    roadClasses.write(geometry.roads);

    let quality = startingQuality;
    let tier = TIERS[quality];
    const size = (shift: number): [number, number] => {
        const scale = Math.min(1, tier.pixelRatio / output.dpr);
        return [
            Math.max(1, Math.round(output.size[0] * scale) >> shift),
            Math.max(1, Math.round(output.size[1] * scale) >> shift),
        ];
    };

    // Alpha carries each pixel's distance from the eye, which survives the MSAA resolve where depth does not.
    const hdr = target(gpu, { size: size(0), format: 'rgba16float', depth: true, msaa: true });
    const focused = target(gpu, { size: size(0), format: 'rgba16float' });
    const shadowMap = target(gpu, {
        size: [tier.shadowMapSize, tier.shadowMapSize],
        format: 'r8unorm',
        depth: 'depth32float',
    });
    const downs = levels((level) => target(gpu, { size: size(level + 1), format: 'rgba16float' }));
    const ups = levels((level) => target(gpu, { size: size(level + 1), format: 'rgba16float' })).slice(0, -1);

    const linear = sampler(gpu, { minFilter: 'linear', magFilter: 'linear' });
    const shadowSampler = sampler(gpu, { compare: 'less-equal', minFilter: 'linear', magFilter: 'linear' });
    const lit = { shadowMap, shadowSampler };
    // The sky from horizon to zenith, all the way round; see `skyUv` in `shaders/city/atmosphere.wgsl`.
    const skyMap = target(gpu, { size: SKY_MAP_SIZE, format: 'rgba16float' });
    const skySampler = sampler(gpu, {
        minFilter: 'linear',
        magFilter: 'linear',
        addressModeU: 'repeat',
        addressModeV: 'clamp-to-edge',
    });
    const reflected = { skyMap, skySampler };
    const skyBake = effect(gpu, skyMapShader, {});
    const timed = (name: string) => (timer ? { timer: timer.span(name) } : {});

    const casters = draw(gpu, {
        shader: shadowShader,
        vertices: BOX_VERTICES,
        instances: skylineData.total,
        writeMask: [],
        set: { buildings },
    });
    // The crowns of the trees are the last boxes of the skyline, and are found inside their boxes
    // by a shader of their own.
    const firstCrown = skylineData.total - skylineData.crowns;
    const crowns = { instances: skylineData.crowns, firstInstance: firstCrown };
    const crownShadows = draw(gpu, {
        shader: treeShadowShader,
        vertices: BOX_VERTICES,
        writeMask: [],
        set: { buildings },
        ...crowns,
    });
    const sleigh = storage(gpu, SANTA_BOXES * FLOATS_PER_BOX * 4, 'read');
    const sleighShadow = draw(gpu, {
        shader: shadowShader,
        vertices: BOX_VERTICES,
        instances: SANTA_BOXES,
        writeMask: [],
        set: { buildings: sleigh },
    });
    const sky = draw(gpu, {
        shader: skyShader,
        vertices: 3,
        depth: { write: false, compare: 'always' },
        set: reflected,
    });
    const ground = draw(gpu, {
        shader: groundShader,
        vertices: 6,
        set: { params: { half: geometry.half }, ...lit, ...reflected },
    });
    // Water, lawns and paving lie a hair above the ground, and streets a hair above those, so each
    // simply paints over what is beneath it. That is also how a street becomes a bridge.
    const patches = draw(gpu, {
        shader: flatsShader,
        vertices: 6,
        instances: flatCount,
        depth: { compare: 'always' },
        set: { flats, ...lit, ...reflected },
    });
    const roads = draw(gpu, {
        shader: roadShader,
        vertices: 6,
        // As kerb, as bare asphalt and as marked carriageway: see the shader.
        instances: (geometry.streets.length / 4) * 3,
        depth: { compare: 'always' },
        set: { streets, classes: roadClasses, ...lit },
    });
    const skyline = draw(gpu, {
        shader: buildingShader,
        vertices: BOX_VERTICES,
        instances: skylineData.total,
        set: { buildings, ...lit, ...reflected },
    });
    const flight = draw(gpu, {
        shader: buildingShader,
        vertices: BOX_VERTICES,
        instances: SANTA_BOXES,
        set: { buildings: sleigh, ...lit, ...reflected },
    });
    const trees = draw(gpu, { shader: treeShader, vertices: BOX_VERTICES, set: { buildings, ...lit }, ...crowns });
    // The citizens and what they do to the shops and streets are light laid over the finished
    // city: they hide nothing, and leave alone the distance kept in alpha.
    const overlaid = {
        blend: { color: { src: 'src-alpha', dst: 'one-minus-src-alpha' }, alpha: { src: 'zero', dst: 'one' } },
        depth: { write: false },
    } as const;
    const people = draw(gpu, { shader: moteShader, vertices: 6, ...overlaid });
    const beams = draw(gpu, { shader: beamShader, vertices: 6, ...overlaid });
    const footfall = draw(gpu, {
        shader: treadShader,
        vertices: 6,
        ...overlaid,
        depth: { write: false, compare: 'always' },
    });

    const moving = movers.map((mover) => {
        const boxes = storage(gpu, Math.max(mover.boxes.byteLength, FLOATS_PER_BOX * 4), 'read');
        const glows = storage(gpu, Math.max(mover.glows.byteLength, FLOATS_PER_GLOW * 4), 'read');
        return {
            mover,
            boxes,
            glows,
            shadows: draw(gpu, {
                shader: shadowShader,
                vertices: BOX_VERTICES,
                writeMask: [],
                set: { buildings: boxes },
            }),
            bodies: draw(gpu, {
                shader: buildingShader,
                vertices: BOX_VERTICES,
                set: { buildings: boxes, ...lit, ...reflected },
            }),
            // Light is added to what lies under it, and leaves alone the distance kept in alpha.
            light: draw(gpu, {
                shader: glowShader,
                vertices: 6,
                blend: { color: { src: 'one', dst: 'one' }, alpha: { src: 'zero', dst: 'one' } },
                depth: { write: false },
                set: { glows },
            }),
        };
    });

    const downsamples = downs.map((_, index) =>
        effect(gpu, downsampleShader, {
            set: {
                params: { threshold: index === 0 ? BLOOM_THRESHOLD : 0 },
                source: index === 0 ? hdr : downs[index - 1],
                sourceSampler: linear,
            },
        }),
    );
    // Back up the chain, each level adding the glow gathered below it.
    const upsamples = ups.map((_, index) =>
        effect(gpu, upsampleShader, {
            set: {
                source: index === ups.length - 1 ? downs[downs.length - 1] : ups[index + 1],
                base: downs[index],
                sourceSampler: linear,
            },
        }),
    );
    const depthOfField = effect(gpu, depthOfFieldShader, { set: { scene: hdr, sceneSampler: linear } });
    const composite = effect(gpu, compositeShader, { set: { scene: focused, glow: ups[0], sceneSampler: linear } });

    const fit = () => {
        hdr.resize(size(0));
        focused.resize(size(0));
        downs.forEach((level, index) => level.resize(size(index + 1)));
        ups.forEach((level, index) => level.resize(size(index + 1)));
        shadowMap.resize([tier.shadowMapSize, tier.shadowMapSize]);
        composite.set({ scene: tier.depthOfField ? focused : hdr });
    };
    const stopResizing = output.onResize(fit);

    await Promise.all([
        casters.compile(shadowMap),
        skyBake.compile(skyMap),
        crownShadows.compile(shadowMap),
        ...[sky, ground, patches, roads, skyline, trees, people, beams, footfall].map((drawn) => drawn.compile(hdr)),
        ...moving.map((each) => each.light.compile(hdr)),
        ...downsamples.map((pass, index) => pass.compile(downs[index])),
        ...upsamples.map((pass, index) => pass.compile(ups[index])),
        depthOfField.compile(focused),
        composite.compile(output),
    ]);

    // Working out the light walks the atmosphere a few hundred times, and painting the sky map
    // walks it for every texel: both are done when the day has moved on, not every frame.
    let held: { day: number; light: Sky } | undefined;

    return {
        /** Flats and boxes drawn at the current quality: trees, clutter and whatever moves are left out of the lowest. */
        get boxes() {
            const moved = moving.reduce((sum, each) => sum + each.mover.count, 0);
            return flatCount + (tier.props ? skylineData.total + moved : skylineData.structures);
        },
        /** How much of the traffic there is room for at the current quality, from 0 to 1. */
        get traffic() {
            return tier.traffic;
        },
        get quality() {
            return quality;
        },

        setQuality(next: Quality) {
            quality = next;
            tier = TIERS[next];
            fit();
        },

        render(frame: Frame, { view, citizens, alpha, day, seconds, santa }: SceneFrame) {
            const moved = held === undefined || !(Math.abs(day - held.day) <= LIGHT_HOLDS_FOR);
            if (held === undefined || moved) {
                held = { day, light: skyAt(day) };
                skyBake.set({ params: held.light.atmosphere });
            }
            const light = held.light;
            const shadow = shadowFor(view, light.sunDir, tier.shadowMapSize);
            const scene = {
                viewProj: view.viewProj,
                shadowProj: shadow.matrix,
                eye: view.eye,
                night: light.night,
                sunDir: light.sunDir,
                fogDensity: 0.28 / view.distance,
                sunColor: light.sunColor,
                time: seconds,
                skyColor: light.skyColor,
                shadowTexel: shadow.texel,
                bounceColor: light.bounceColor,
                fogStart: view.distance * 0.85,
                fogColor: light.fogColor,
            };
            const boxes = { instances: tier.props ? firstCrown : skylineData.structures };
            const afoot = tier.props ? moving.filter((each) => each.mover.count > 0) : [];

            casters.set({ params: { shadowProj: shadow.matrix } });
            sky.set({ scene, params: skyRays(view, hdr.size[0] / hdr.size[1]) });
            ground.set({ scene });
            patches.set({ scene });
            roads.set({ scene });
            skyline.set({ scene });
            trees.set({ scene });
            crownShadows.set({ params: { shadowProj: shadow.matrix, sunDir: light.sunDir, time: seconds } });
            for (const each of afoot) {
                const { mover } = each;
                if (mover.dirty !== false) {
                    each.boxes.write(mover.boxes.subarray(0, mover.count * FLOATS_PER_BOX));
                    each.glows.write(mover.glows.subarray(0, mover.glowCount * FLOATS_PER_GLOW));
                    mover.dirty &&= false;
                }
                each.shadows.set({ params: { shadowProj: shadow.matrix } });
                each.bodies.set({ scene });
                each.light.set({ scene });
            }
            if (santa) {
                sleigh.write(santa);
                sleighShadow.set({ params: { shadowProj: shadow.matrix } });
                flight.set({ scene });
            }
            depthOfField.set({
                params: { focus: view.distance, strength: 1.1, reach: Math.max(3, hdr.size[1] / 110) },
            });
            composite.set({ params: { exposure: light.exposure, bloom: 0.5, time: seconds } });

            if (citizens) {
                const focal = focalLength(hdr.size[1]);
                people.set({ scene, params: { focal }, visible: citizens.visible });
                beams.set({
                    scene,
                    params: { focal, focus: citizens.focusSlot },
                    doors: citizens.doors,
                    warmth: citizens.warmth,
                });
                // From far off the kerbs carry the footfall; close to, the citizens do.
                const { count: _, ...streets } = citizens.streets;
                footfall.set({ scene, params: { strength: treadStrength(view.distance) }, ...streets });
                citizens.cull(frame, view.viewProj, alpha);
            }

            if (moved) {
                frame.pass({ target: skyMap, ...timed('sky') }, skyBake);
            }
            frame.pass({ target: shadowMap, clearDepth: 1, ...timed('shadows') }, (pass) => {
                pass.draw(casters, boxes);
                if (tier.props) {
                    pass.draw(crownShadows);
                }
                for (const each of afoot) {
                    pass.draw(each.shadows, { instances: each.mover.count });
                }
                if (santa) {
                    pass.draw(sleighShadow);
                }
            });
            frame.pass({ target: hdr, clear: [...light.fogColor, 1], clearDepth: 1, ...timed('scene') }, (pass) => {
                pass.draw(sky);
                pass.draw(ground);
                pass.draw(patches);
                pass.draw(roads);
                if (citizens) {
                    pass.draw(footfall, { instances: citizens.streets.count });
                }
                for (const each of afoot) {
                    if (each.mover.glowCount > 0) {
                        pass.draw(each.light, { instances: each.mover.glowCount });
                    }
                }
                pass.draw(skyline, boxes);
                for (const each of afoot) {
                    pass.draw(each.bodies, { instances: each.mover.count });
                }
                if (tier.props) {
                    pass.draw(trees);
                }
                if (santa) {
                    pass.draw(flight);
                }
                if (citizens) {
                    pass.draw(people, { indirect: citizens.drawArgs });
                    if (citizens.shops > 0) {
                        pass.draw(beams, { instances: citizens.shops });
                    }
                }
            });

            downsamples.forEach((pass, index) =>
                frame.pass({ target: downs[index], ...timed(`bloom down ${index}`) }, pass),
            );
            for (let index = upsamples.length - 1; index >= 0; index--) {
                frame.pass({ target: ups[index], ...timed(`bloom up ${index}`) }, upsamples[index]);
            }
            if (tier.depthOfField) {
                frame.pass({ target: focused, ...timed('focus') }, depthOfField);
            }
            frame.pass({ target: output, ...timed('grade') }, composite);
        },

        dispose() {
            stopResizing();
        },
    };
}

/** How strongly the kerbs glow with footfall, from the camera's distance to what it looks at. */
function treadStrength(distance: number): number {
    const far = Math.min(1, Math.max(0, (distance - 220) / 700));
    return 0.25 + 0.75 * far * far * (3 - 2 * far);
}

function levels(make: (level: number) => Target): Target[] {
    return Array.from({ length: BLOOM_LEVELS }, (_, level) => make(level));
}

/** The directions the sky shader needs to turn a pixel into a ray. */
function skyRays(view: CameraView, aspect: number) {
    const forward = normalize(view.target.map((value, axis) => value - view.eye[axis]));
    const right = normalize([-forward[2], 0, forward[0]]);
    const up = [
        right[1] * forward[2] - right[2] * forward[1],
        right[2] * forward[0] - right[0] * forward[2],
        right[0] * forward[1] - right[1] * forward[0],
    ];
    return { forward, tanHalfFov: Math.tan(FOV_Y / 2), right, aspect, up };
}

/** The sun's view of whatever the camera is looking at: tight when zoomed in, the whole city when not. */
function shadowFor(view: CameraView, sunDir: number[], mapSize: number) {
    const reach = Math.min(3400, Math.max(180, view.distance * 0.75));
    const texel = (reach * 2) / mapSize;
    const centre = [view.target[0], 0, view.target[2]];
    const sun = centre.map((value, axis) => value + sunDir[axis] * SUN_DISTANCE_M);

    // Moving a whole texel at a time keeps shadow edges from crawling as the camera pans.
    const light = lookAt(sun, centre);
    const originX = light[12];
    const originY = light[13];
    light[12] = Math.round(originX / texel) * texel;
    light[13] = Math.round(originY / texel) * texel;

    return { matrix: multiply(orthographic(reach, 100, SUN_DISTANCE_M * 2), light), texel };
}

function normalize(vector: number[]): number[] {
    const length = Math.hypot(vector[0], vector[1], vector[2]) || 1;
    return [vector[0] / length, vector[1] / length, vector[2] / length];
}
