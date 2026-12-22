use tickora_core::noise::Location;

use crate::math::mul_fx;
use crate::mixer::UNITY;

pub const BLOCKS_TO_OCCLUDE: i64 = 33;
pub const BLOCKS_TO_CLEAR: i64 = 12;
pub const OCCLUDED_GAIN: i64 = UNITY / 2;
const MUFFLE_COEFFICIENT: i64 = 6_522;
const MUFFLE_FRACTION_BITS: u32 = 8;

pub trait Occluder {
    fn occlusion(&self, listener: Location, source: Location) -> i64;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Muffle {
    poles: [i64; 2],
}

impl Muffle {
    pub(crate) fn apply(&mut self, value: i64, amount: i64) -> i64 {
        let input = value << MUFFLE_FRACTION_BITS;
        self.poles[0] += ((input - self.poles[0]) * MUFFLE_COEFFICIENT) >> 16;
        self.poles[1] += ((self.poles[0] - self.poles[1]) * MUFFLE_COEFFICIENT) >> 16;
        value + mul_fx((self.poles[1] >> MUFFLE_FRACTION_BITS) - value, amount)
    }
}

pub(crate) fn approach(current: i64, target: i64) -> i64 {
    let step = |blocks: i64| (UNITY + blocks - 1) / blocks;
    if target > current {
        (current + step(BLOCKS_TO_OCCLUDE)).min(target)
    } else {
        (current - step(BLOCKS_TO_CLEAR)).max(target)
    }
}

pub(crate) fn duck(occlusion: i64) -> i64 {
    UNITY - mul_fx(occlusion, UNITY - OCCLUDED_GAIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occlusion_fades_in_over_33_blocks_and_out_over_12() {
        let blocks = |from: i64, to: i64| {
            let mut at = from;
            let mut count = 0;
            while at != to {
                at = approach(at, to);
                count += 1;
            }
            count
        };
        assert_eq!(blocks(0, UNITY), 33);
        assert_eq!(blocks(UNITY, 0), 12);
        assert_eq!(duck(0), UNITY);
        assert_eq!(duck(UNITY), OCCLUDED_GAIN);
    }

    #[test]
    fn no_occlusion_leaves_the_sample_alone() {
        let mut muffle = Muffle::default();
        for value in [1_000_000, -1_000_000, 1, -1] {
            assert_eq!(muffle.apply(value, 0), value);
        }
    }
}
