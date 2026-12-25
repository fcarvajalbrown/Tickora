use super::gjk::shape_distance;
use super::types::{CastOutput, DistanceInput, ShapeCastPairInput, SimplexCache, Sweep};
use crate::constants::linear_slop;
use crate::core::NULL_INDEX;
use crate::math_functions::{
    Transform, VEC3_ZERO, dot, is_normalized, lerp, max_float, mul_add, nlerp, rotate_vector, sub,
};
use crate::real::Real;

pub fn get_sweep_transform(sweep: &Sweep, time: Real) -> Transform {
    let mut transform = Transform {
        q: nlerp(sweep.q1, sweep.q2, time),
        p: VEC3_ZERO,
    };
    transform.p = sub(
        lerp(sweep.c1, sweep.c2, time),
        rotate_vector(transform.q, sweep.local_center),
    );
    transform
}

pub(crate) fn get_final_sweep_transform(sweep: &Sweep) -> Transform {
    let mut transform = Transform {
        q: sweep.q2,
        p: VEC3_ZERO,
    };
    transform.p = sub(sweep.c2, rotate_vector(transform.q, sweep.local_center));
    transform
}

pub fn shape_cast(input: &ShapeCastPairInput) -> CastOutput {
    let linear_slop = linear_slop();
    let total_radius = input.proxy_a.radius + input.proxy_b.radius;
    let mut target = max_float(linear_slop, total_radius - linear_slop);
    let tolerance = fix!(0.25) * linear_slop;

    debug_assert!(target > tolerance);

    let mut cache = SimplexCache::default();

    let mut alpha = fix!(0.0);

    let mut distance_input = DistanceInput {
        proxy_a: input.proxy_a,
        proxy_b: input.proxy_b,
        transform: input.transform,
        use_radii: false,
    };

    let delta2 = input.translation_b;
    let mut output = CastOutput {
        triangle_index: NULL_INDEX,
        ..CastOutput::default()
    };

    let max_iterations = 20;

    for iteration in 0..max_iterations {
        output.iterations += 1;

        let distance_output = shape_distance(&distance_input, &mut cache, None);

        if distance_output.distance < target + tolerance {
            if iteration == 0 {
                if input.can_encroach && distance_output.distance > fix!(2.0) * linear_slop {
                    target = distance_output.distance - linear_slop;
                } else if input.can_encroach && distance_output.distance > fix!(0.0) {
                    let retained = fix!(0.5) * linear_slop;
                    let needed = distance_output.distance - retained;

                    let approach = -dot(delta2, distance_output.normal);

                    if approach <= max_float(needed, fix!(0.0)) {
                        return output;
                    }

                    let fraction = if needed > fix!(0.0) {
                        needed / approach
                    } else {
                        fix!(0.0)
                    };
                    if fraction >= input.max_fraction {
                        return output;
                    }

                    output.fraction = fraction;
                    output.point = mul_add(
                        distance_output.point_a,
                        input.proxy_a.radius,
                        distance_output.normal,
                    );
                    output.normal = distance_output.normal;
                    output.hit = true;
                    return output;
                } else {
                    output.hit = true;

                    let c1 = mul_add(
                        distance_output.point_a,
                        input.proxy_a.radius,
                        distance_output.normal,
                    );
                    let c2 = mul_add(
                        distance_output.point_b,
                        -input.proxy_b.radius,
                        distance_output.normal,
                    );
                    output.point = lerp(c1, c2, fix!(0.5));
                    return output;
                }
            } else {
                if distance_output.distance > fix!(0.0) && !is_normalized(distance_output.normal) {
                    return output;
                }

                output.fraction = alpha;
                output.point = mul_add(
                    distance_output.point_a,
                    input.proxy_a.radius,
                    distance_output.normal,
                );
                output.normal = distance_output.normal;
                output.hit = true;
                return output;
            }
        }

        debug_assert!(distance_output.distance > fix!(0.0));
        debug_assert!(is_normalized(distance_output.normal));

        let denominator = dot(delta2, distance_output.normal);
        if denominator >= fix!(0.0) {
            return output;
        }

        alpha += (target - distance_output.distance) / denominator;
        if alpha >= input.max_fraction {
            return output;
        }

        distance_input.transform.p = mul_add(input.transform.p, alpha, delta2);
    }

    output
}
