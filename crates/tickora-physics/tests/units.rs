use tickora_core::fx::Fx;
use tickora_core::rng::Rng;
use tickora_physics::turn::{Axes, Rotation, sin_cos};
use tickora_physics::units::{to_centimetres, to_fx, to_metres, to_real};
use tickora_solver::real::Real;

#[test]
fn a_value_that_leaves_the_solver_and_goes_back_is_the_same() {
    let mut rng = Rng::from_seed(22);
    let furthest = Real::from_int(100_000).raw();
    let edges = [0, 1, -1, furthest, -furthest, 32_767, 32_768, -32_769];
    let random = (0..200_000).map(|_| (rng.next_u64() as i64) % furthest);
    for raw in edges.into_iter().chain(random) {
        let value = Real::from_raw(raw);
        assert_eq!(to_metres(to_centimetres(value)), value, "{raw}");
        assert_eq!(to_real(to_fx(value)), value, "{raw}");
    }
}

#[test]
fn a_metre_is_a_hundred_centimetres() {
    assert_eq!(to_metres(Fx::from_int(100)), Real::ONE);
    assert_eq!(to_metres(Fx::from_int(-250)), Real::from_raw(-163_840));
    assert_eq!(to_centimetres(Real::HALF), Fx::from_int(50));
}

#[test]
fn a_length_goes_to_the_nearest_step_of_the_solver() {
    for count in -2_000..2_000 {
        let length = Fx::from_ratio(count, 100);
        let back = to_centimetres(to_metres(length));
        assert!((back - length).abs().to_f64() <= 0.000_763, "{count}");
    }
}

#[test]
fn sines_agree_with_the_ones_of_the_computer() {
    for hundredths in (-72_000..72_000).step_by(7) {
        let (sine, cosine) = sin_cos(Fx::from_ratio(hundredths, 100));
        let angle = (hundredths as f64 / 100.0).to_radians();
        assert!((sine.to_f64() - angle.sin()).abs() < 1e-9, "{hundredths}");
        assert!((cosine.to_f64() - angle.cos()).abs() < 1e-9, "{hundredths}");
    }
}

#[test]
fn right_angles_are_exact() {
    let turned = Axes::from_degrees(Fx::ZERO, Fx::from_int(90), Fx::ZERO);
    let point = turned.turn(tickora_core::noise::Location::new(
        Fx::from_int(200),
        Fx::from_int(30),
        Fx::from_int(7),
    ));
    assert_eq!([point.x, point.y, point.z], [-30, 200, 7].map(Fx::from_int));
}

#[test]
fn a_rotation_holds_the_axes_it_was_made_from() {
    let mut rng = Rng::from_seed(5);
    for _ in 0..2_000 {
        let mut angle = || Fx::from_ratio((rng.next_u64() % 72_000) as i64 - 36_000, 100);
        let (pitch, yaw, roll) = (angle(), angle(), angle());
        let axes = Axes::from_degrees(pitch, yaw, roll);
        let kept = Rotation::from_axes(&axes).axes();
        for (one, other) in [
            (axes.forward, kept.forward),
            (axes.right, kept.right),
            (axes.up, kept.up),
        ] {
            for (a, b) in [(one.x, other.x), (one.y, other.y), (one.z, other.z)] {
                assert!((a - b).abs().to_f64() < 2e-4, "{pitch:?} {yaw:?} {roll:?}");
            }
        }
    }
}
