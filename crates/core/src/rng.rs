//! A tiny SplitMix64 generator.
//!
//! Rolled by hand so the core crate stays dependency-free and, more usefully, so tests can pin
//! a seed and get byte-identical sequences. The caller supplies entropy — on the web that is
//! the wall clock — which keeps this module free of any platform assumptions.

/// SplitMix64. Period 2^64, passes BigCrush, and is about as small as a decent PRNG gets.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Avoid the all-zero state, which is a fixed point for some mixers.
        Rng { state: seed ^ 0x9E37_79B9_7F4A_7C15 }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A uniform integer in `0..n`, debiased by rejection. Returns 0 when `n == 0`.
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        // Discard the tail of the u64 range that would otherwise skew low values upward.
        let zone = u64::MAX - (u64::MAX % n) - 1;
        loop {
            let candidate = self.next_u64();
            if candidate <= zone {
                return candidate % n;
            }
        }
    }

    /// A uniform integer in `low..=high`, inclusive at both ends.
    pub fn range_inclusive(&mut self, low: i64, high: i64) -> i64 {
        debug_assert!(low <= high, "empty range {low}..={high}");
        let span = (high - low) as u64 + 1;
        low + self.below(span) as i64
    }

    /// A uniform float in `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        // 53 bits is exactly the mantissa width, so every representable value is reachable.
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_seeds_diverge() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(2);
        let a: Vec<_> = (0..16).map(|_| a.next_u64()).collect();
        let b: Vec<_> = (0..16).map(|_| b.next_u64()).collect();
        assert_ne!(a, b);
    }

    #[test]
    fn below_stays_in_bounds_and_covers_the_range() {
        let mut rng = Rng::new(7);
        let mut seen = [0u32; 7];
        for _ in 0..70_000 {
            let v = rng.below(7);
            assert!(v < 7);
            seen[v as usize] += 1;
        }
        // With 10k expected per bucket, a ±20% band is loose enough never to flake but tight
        // enough to catch a genuinely broken distribution.
        for (i, count) in seen.iter().enumerate() {
            assert!(
                (8_000..12_000).contains(count),
                "bucket {i} got {count}, expected ~10000",
            );
        }
    }

    #[test]
    fn range_inclusive_hits_both_endpoints() {
        let mut rng = Rng::new(99);
        let (mut low, mut high) = (false, false);
        for _ in 0..10_000 {
            let v = rng.range_inclusive(-5, 5);
            assert!((-5..=5).contains(&v));
            low |= v == -5;
            high |= v == 5;
        }
        assert!(low && high, "endpoints unreachable");
    }

    #[test]
    fn floats_stay_in_unit_interval() {
        let mut rng = Rng::new(3);
        for _ in 0..10_000 {
            let v = rng.next_f64();
            assert!((0.0..1.0).contains(&v), "{v} outside [0, 1)");
        }
    }
}
