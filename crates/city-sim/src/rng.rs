//! Deterministic randomness. Simulation decisions use stateless 32-bit hashes, which a WGSL
//! shader can reproduce exactly; world generation uses a small sequential generator.

/// PCG output permutation over a 32-bit state: every operation exists in WGSL `u32` arithmetic.
pub const fn hash32(value: u32) -> u32 {
    let state = value.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// A roll that depends only on its inputs, so the order agents are processed in cannot change it.
pub const fn mix(seed: u32, a: u32, b: u32) -> u32 {
    hash32(a ^ hash32(b ^ hash32(seed)))
}

pub struct SplitMix64(u64);

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub const fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A value in `0..bound`. The slight modulo bias is irrelevant for world generation.
    pub const fn below(&mut self, bound: u64) -> u64 {
        self.next_u64() % bound
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_are_stable_across_releases() {
        assert_eq!(hash32(0), 129_708_002);
        assert_eq!(hash32(1), 2_831_084_092);
        assert_eq!(mix(7, 1, 2), mix(7, 1, 2));
        assert_ne!(mix(7, 1, 2), mix(7, 2, 1));
    }
}
