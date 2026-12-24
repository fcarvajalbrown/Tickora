use super::{
    JointSim, JointType, prepare_distance_joint, prepare_motor_joint, prepare_parallel_joint,
    prepare_prismatic_joint, prepare_revolute_joint, prepare_spherical_joint, prepare_weld_joint,
    solve_distance_joint, solve_motor_joint, solve_parallel_joint, solve_prismatic_joint,
    solve_revolute_joint, solve_spherical_joint, solve_weld_joint, warm_start_distance_joint,
    warm_start_motor_joint, warm_start_parallel_joint, warm_start_prismatic_joint,
    warm_start_revolute_joint, warm_start_spherical_joint, warm_start_weld_joint,
};
use crate::body::{BodyState, get_body_transform};
use crate::math_functions::{
    VEC3_AXIS_Z, Vec3, abs_float, add, cross, length, min_float, mul_add, mul_quat, normalize,
    rotate_vector,
};
use crate::real::Real;
use crate::solver::{StepContext, make_soft};
use crate::world::World;

pub fn prepare_joint(world: &World, base: &mut JointSim, context: &StepContext) {
    let hertz = min_float(base.constraint_hertz, fix!(0.25) * context.inv_h);
    base.constraint_softness = make_soft(hertz, base.constraint_damping_ratio, context.h);

    match base.type_ {
        JointType::Filter => {}
        JointType::Distance => prepare_distance_joint(world, base, context),
        JointType::Motor => prepare_motor_joint(world, base, context),
        JointType::Parallel => prepare_parallel_joint(world, base, context),
        JointType::Prismatic => prepare_prismatic_joint(world, base, context),
        JointType::Revolute => prepare_revolute_joint(world, base, context),
        JointType::Spherical => prepare_spherical_joint(world, base, context),
        JointType::Weld => prepare_weld_joint(world, base, context),
    }
}

pub fn warm_start_joint(base: &mut JointSim, context: &StepContext, states: &mut [BodyState]) {
    match base.type_ {
        JointType::Filter => {}
        JointType::Distance => warm_start_distance_joint(base, states),
        JointType::Motor => warm_start_motor_joint(base, states),
        JointType::Parallel => warm_start_parallel_joint(base, states),
        JointType::Prismatic => warm_start_prismatic_joint(base, states),
        JointType::Revolute => warm_start_revolute_joint(base, states),
        JointType::Spherical => warm_start_spherical_joint(base, context, states),
        JointType::Weld => warm_start_weld_joint(base, states),
    }
}

pub fn solve_joint(
    base: &mut JointSim,
    context: &StepContext,
    states: &mut [BodyState],
    use_bias: bool,
) {
    match base.type_ {
        JointType::Filter => {}
        JointType::Distance => solve_distance_joint(base, context, states, use_bias),
        JointType::Motor => solve_motor_joint(base, context, states),
        JointType::Parallel => solve_parallel_joint(base, context, states),
        JointType::Prismatic => solve_prismatic_joint(base, context, states, use_bias),
        JointType::Revolute => solve_revolute_joint(base, context, states, use_bias),
        JointType::Spherical => solve_spherical_joint(base, context, states, use_bias),
        JointType::Weld => solve_weld_joint(base, context, states, use_bias),
    }
}

pub fn get_joint_reaction(world: &World, sim: &JointSim, inv_time_step: Real) -> (Real, Real) {
    let mut linear_impulse = fix!(0.0);
    let mut angular_impulse = fix!(0.0);

    match sim.type_ {
        JointType::Parallel => {
            let joint = sim.parallel();
            let impulse = Vec3 {
                x: joint.perp_impulse.x,
                y: joint.perp_impulse.y,
                z: fix!(0.0),
            };
            angular_impulse = length(impulse);
        }
        JointType::Distance => {
            let joint = sim.distance();
            linear_impulse = abs_float(
                joint.impulse + joint.lower_impulse - joint.upper_impulse + joint.motor_impulse,
            );
        }
        JointType::Motor => {
            let joint = sim.motor();
            linear_impulse = length(add(
                joint.linear_velocity_impulse,
                joint.linear_spring_impulse,
            ));
            angular_impulse = length(add(
                joint.angular_velocity_impulse,
                joint.angular_spring_impulse,
            ));
        }
        JointType::Prismatic => {
            let joint = sim.prismatic();
            let impulse = Vec3 {
                x: joint.motor_impulse + joint.lower_impulse - joint.upper_impulse,
                y: joint.perp_impulse.x,
                z: joint.perp_impulse.y,
            };
            linear_impulse = length(impulse);
            angular_impulse = length(joint.angular_impulse);
        }
        JointType::Revolute => {
            let joint = sim.revolute();
            linear_impulse = length(joint.linear_impulse);
            let impulse = Vec3 {
                x: joint.perp_impulse.x,
                y: joint.perp_impulse.y,
                z: joint.motor_impulse + joint.lower_impulse - joint.upper_impulse,
            };
            angular_impulse = length(impulse);
        }
        JointType::Spherical => {
            let joint = sim.spherical();
            linear_impulse = length(joint.linear_impulse);

            let xf_a = get_body_transform(world, sim.body_id_a);
            let xf_b = get_body_transform(world, sim.body_id_b);
            let q_a = mul_quat(xf_a.q, sim.local_frame_a.q);
            let q_b = mul_quat(xf_b.q, sim.local_frame_b.q);

            let cone_axis = rotate_vector(q_a, VEC3_AXIS_Z);
            let twist_axis = rotate_vector(q_b, VEC3_AXIS_Z);
            let swing_axis = normalize(cross(cone_axis, twist_axis));

            let mut impulse = add(joint.spring_impulse, joint.motor_impulse);
            impulse = mul_add(
                impulse,
                joint.lower_twist_impulse - joint.upper_twist_impulse,
                twist_axis,
            );
            impulse = mul_add(impulse, joint.swing_impulse, swing_axis);

            angular_impulse = length(impulse);
        }
        JointType::Weld => {
            let joint = sim.weld();
            linear_impulse = length(joint.linear_impulse);
            angular_impulse = length(joint.angular_impulse);
        }
        JointType::Filter => {}
    }

    (
        linear_impulse * inv_time_step,
        angular_impulse * inv_time_step,
    )
}
