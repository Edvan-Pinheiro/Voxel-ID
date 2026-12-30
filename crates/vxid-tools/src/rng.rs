//! Tiny deterministic randomness helpers.
//!
//! Tools must be reproducible (the same seed always yields the same diff), so
//! instead of pulling the `rand` crate we use a seeded xorshift generator and
//! a stateless integer hash for position-dependent noise.

/// SplitMix64 finalizer: a fast, well-distributed 64-bit mixing function.
#[inline]
pub fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Stateless hash of an integer lattice point and a seed.
///
/// Independent of iteration order, which makes position-based noise
/// deterministic even when voxels are visited in hash-map order.
#[inline]
pub fn hash3(x: i32, y: i32, z: i32, seed: u64) -> u64 {
    let mut h = mix64(seed ^ 0x9E37_79B9_7F4A_7C15);
    h = mix64(h ^ (x as u32 as u64).wrapping_mul(0x8CB9_2BA7_2F3D_8DD7));
    h = mix64(h ^ (y as u32 as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    mix64(h ^ (z as u32 as u64).wrapping_mul(0xA076_1D64_78BD_642F))
}

/// Maps a hash to a float in `[0, 1)` (24 bits of precision).
#[inline]
pub fn unit_f32(h: u64) -> f32 {
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// Seeded xorshift64 pseudo random number generator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    /// Creates a generator. Any seed (including `0`) is valid.
    pub fn new(seed: u64) -> Self {
        let s = mix64(seed.wrapping_add(0x9E37_79B9_7F4A_7C15));
        Self {
            state: if s == 0 { 0x9E37_79B9_7F4A_7C15 } else { s },
        }
    }

    /// Next raw 64-bit value.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// Uniform float in `[0, 1)`.
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        unit_f32(self.next_u64())
    }

    /// Uniform integer in the inclusive range `[lo, hi]` (`lo` if `hi < lo`).
    pub fn range_i32(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        let span = (hi as i64 - lo as i64 + 1) as u64;
        (lo as i64 + (self.next_u64() % span) as i64) as i32
    }
}
