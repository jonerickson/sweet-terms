// After each tick's count: let every door's warmth and every street's tread fade a little, and
// add what has just been counted. Both are what the eye is shown, not what the books record.

@group(0) @binding(0) var<storage, read_write> arrived: array<atomic<u32>>;
@group(0) @binding(1) var<storage, read_write> afoot: array<atomic<u32>>;
// Customers lately through each door, by intersection and trade. One arrival adds one.
@group(0) @binding(2) var<storage, read_write> warmth: array<f32>;
// Citizens lately walking each direction of each street.
@group(0) @binding(3) var<storage, read_write> tread: array<f32>;

// At ten ticks a second an arrival's glow halves in about three and a half seconds.
// `CUSTOMERS_A_MINUTE` in `engine/citizens.ts` is worked out from this; change the two together.
const WARMTH_KEPT: f32 = 0.98;
// Slow enough that a kerb's glow drifts rather than flickers as walkers step on and off it.
const TREAD_KEPT: f32 = 0.985;

@compute @workgroup_size(256)
fn cs_main(@builtin(global_invocation_id) id: vec3u) {
    let index = id.x;
    if index < arrayLength(&warmth) {
        warmth[index] = warmth[index] * WARMTH_KEPT + f32(atomicExchange(&arrived[index], 0u));
    }
    if index < arrayLength(&tread) {
        tread[index] = mix(f32(atomicExchange(&afoot[index], 0u)), tread[index], TREAD_KEPT);
    }
}
