use tickora_solver::constants::linear_slop;
use tickora_solver::fix;
use tickora_solver::geometry::CollisionPlane;
use tickora_solver::math_functions::{Plane, VEC3_ZERO, Vec3, dot};
use tickora_solver::mover::{clip_vector, solve_planes};
use tickora_solver::real::Real;

fn vector(x: Real, y: Real, z: Real) -> Vec3 {
    Vec3 { x, y, z }
}

fn plane(normal: Vec3, offset: Real) -> CollisionPlane {
    CollisionPlane {
        plane: Plane { normal, offset },
        push_limit: Real::MAX,
        push: Real::ZERO,
        clip_velocity: true,
    }
}

#[test]
fn the_deeper_of_two_parallel_planes_decides() {
    let up = vector(Real::ZERO, Real::ZERO, Real::ONE);
    let mut planes = [plane(up, fix!(0.5)), plane(up, Real::ONE)];
    let result = solve_planes(VEC3_ZERO, &mut planes);
    assert_eq!(result.iteration_count, 2);
    assert!((result.delta.z - Real::ONE).abs() < fix!(0.0055));
}

#[test]
fn a_target_deep_behind_two_planes_takes_every_round() {
    let mut planes = [
        plane(
            vector(Real::ZERO, fix!(-0.23941046), fix!(0.970918416)),
            fix!(0.390724182),
        ),
        plane(vector(Real::ZERO, Real::ZERO, Real::ONE), fix!(1.49998093)),
    ];
    let target = vector(fix!(-2.5390625), Real::ZERO, fix!(-73.6880798));
    for one in &mut planes {
        one.plane.offset -= dot(one.plane.normal, target);
    }
    assert_eq!(solve_planes(VEC3_ZERO, &mut planes).iteration_count, 20);
}

#[test]
fn a_push_stops_at_its_limit_and_starts_from_nothing_each_time() {
    let up = vector(Real::ZERO, Real::ZERO, Real::ONE);
    let mut planes = [CollisionPlane {
        push_limit: fix!(0.25),
        push: fix!(9.0),
        ..plane(up, Real::ONE)
    }];
    let result = solve_planes(VEC3_ZERO, &mut planes);
    assert_eq!(result.delta, vector(Real::ZERO, Real::ZERO, fix!(0.25)));
    assert_eq!(planes[0].push, fix!(0.25));
}

#[test]
fn a_mover_rests_just_inside_a_plane() {
    let wall = vector(-Real::ONE, Real::ZERO, Real::ZERO);
    let mut planes = [plane(wall, Real::ZERO)];
    let along = vector(fix!(0.5), fix!(0.25), Real::ZERO);
    let result = solve_planes(along, &mut planes);
    assert_eq!(result.delta, vector(linear_slop(), fix!(0.25), Real::ZERO));
}

#[test]
fn speed_is_cut_only_by_planes_that_pushed_and_only_towards_them() {
    let wall = vector(-Real::ONE, Real::ZERO, Real::ZERO);
    let speed = vector(fix!(2.0), fix!(3.0), Real::ZERO);
    let pushed = CollisionPlane {
        push: fix!(0.1),
        ..plane(wall, Real::ZERO)
    };
    let slid = vector(Real::ZERO, fix!(3.0), Real::ZERO);
    assert_eq!(clip_vector(speed, &[pushed]), slid);
    assert_eq!(clip_vector(speed, &[plane(wall, Real::ZERO)]), speed);
    let soft = CollisionPlane {
        clip_velocity: false,
        ..pushed
    };
    assert_eq!(clip_vector(speed, &[soft]), speed);
    let away = vector(fix!(-2.0), fix!(3.0), Real::ZERO);
    assert_eq!(clip_vector(away, &[pushed]), away);
}
