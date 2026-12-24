use crate::constants::linear_slop;
use crate::geometry::{CollisionPlane, PlaneSolverResult};
use crate::math_functions::{
    Vec3, abs_float, clamp_float, dot, min_float, mul_add, mul_sub, plane_separation,
};

pub fn solve_planes(target_delta: Vec3, planes: &mut [CollisionPlane]) -> PlaneSolverResult {
    for plane in planes.iter_mut() {
        plane.push = fix!(0.0);
    }

    let mut delta = target_delta;
    let tolerance = linear_slop();

    let mut iteration = 0;
    while iteration < 20 {
        let mut total_push = fix!(0.0);
        for plane in planes.iter_mut() {
            let separation = plane_separation(plane.plane, delta) + linear_slop();

            let mut push = -separation;

            let accumulated_push = plane.push;
            plane.push = clamp_float(plane.push + push, fix!(0.0), plane.push_limit);
            push = plane.push - accumulated_push;
            delta = mul_add(delta, push, plane.plane.normal);

            total_push += abs_float(push);
        }

        if total_push < tolerance {
            break;
        }

        iteration += 1;
    }

    PlaneSolverResult {
        delta,
        iteration_count: iteration,
    }
}

pub fn clip_vector(vector: Vec3, planes: &[CollisionPlane]) -> Vec3 {
    let mut v = vector;

    for plane in planes {
        if plane.push == fix!(0.0) || !plane.clip_velocity {
            continue;
        }

        v = mul_sub(
            v,
            min_float(fix!(0.0), dot(v, plane.plane.normal)),
            plane.plane.normal,
        );
    }

    v
}
