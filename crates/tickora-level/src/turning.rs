use tickora_project::{Hundredths, Object};
use tickora_render::Rotator;
use tickora_render::math::Vec3;

use crate::objects;
use crate::ray::{along, dot, minus};

pub const RING_PLANES: [[usize; 2]; 3] = [[2, 1], [0, 2], [0, 1]];
pub const WORLD_AXES: [Vec3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

pub fn rotator([forward, right, up]: [Vec3; 3]) -> Rotator {
    let flat = forward[0].hypot(forward[1]);
    let pitch = forward[2].atan2(flat);
    let (yaw, roll) = if flat > 1e-9 {
        (forward[1].atan2(forward[0]), (-right[2]).atan2(up[2]))
    } else {
        ((-right[0]).atan2(right[1]), 0.0)
    };
    Rotator::new(pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees())
}

fn spun(vector: Vec3, [from, to]: [Vec3; 2], degrees: f64) -> Vec3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (one, other) = (dot(vector, from), dot(vector, to));
    let turned = along(vector, from, one * cos - other * sin - one);
    along(turned, to, one * sin + other * cos - other)
}

pub fn turned(
    object: &Object,
    about: Vec3,
    axes: [Vec3; 3],
    ring: usize,
    degrees: f64,
) -> [Vec3; 2] {
    let plane = RING_PLANES[ring].map(|axis| axes[axis]);
    let own = objects::turn(object).axes();
    let Rotator { pitch, yaw, roll } = rotator(own.map(|axis| spun(axis, plane, degrees)));
    let from_middle = minus(object.at.map(Hundredths::to_f64), about);
    let at = along(about, spun(from_middle, plane, degrees), 1.0);
    [at, [pitch, yaw, roll]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rotator_comes_back_from_its_axes_also_straight_up() {
        for pitch in [-90.0, -89.0, -20.0, 0.0, 45.0, 90.0] {
            for yaw in [-170.0, 0.0, 35.5, 180.0] {
                for roll in [-150.0, 0.0, 15.0] {
                    let axes = Rotator::new(pitch, yaw, roll).axes();
                    let back = rotator(axes).axes();
                    for (one, other) in axes.iter().flatten().zip(back.iter().flatten()) {
                        assert!((one - other).abs() < 1e-9, "{pitch} {yaw} {roll}");
                    }
                }
            }
        }
    }

    #[test]
    fn each_ring_adds_to_its_own_angle() {
        for (ring, wanted) in [
            (0, [0.0, 0.0, 30.0]),
            (1, [30.0, 0.0, 0.0]),
            (2, [0.0, 30.0, 0.0]),
        ] {
            let plane = RING_PLANES[ring].map(|axis| WORLD_AXES[axis]);
            let Rotator { pitch, yaw, roll } =
                rotator(WORLD_AXES.map(|axis| spun(axis, plane, 30.0)));
            for (found, wanted) in [pitch, yaw, roll].iter().zip(wanted) {
                assert!((found - wanted).abs() < 1e-9, "ring {ring}: {found}");
            }
        }
    }
}
