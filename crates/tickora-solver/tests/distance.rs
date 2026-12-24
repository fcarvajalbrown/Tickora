use tickora_solver::distance::{
    DistanceInput, SimplexCache, Sweep, ToiInput, ToiState, make_proxy, shape_distance,
    time_of_impact,
};
use tickora_solver::fix;
use tickora_solver::hull::make_box_hull;
use tickora_solver::math_functions::{
    QUAT_IDENTITY, Transform, VEC3_ZERO, Vec3, dot, length_squared,
};
use tickora_solver::real::Real;

const MOST_ROOT_ITERATIONS: i32 = 50;

fn raw_vec3(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Real::from_raw(x), Real::from_raw(y), Real::from_raw(z))
}

#[test]
fn a_point_five_millimetres_from_an_edge_does_not_overlap() {
    let hull = make_box_hull(fix!(0.4), fix!(0.25), fix!(0.3));
    let corner = hull.box_points[6];
    let beside_the_edge = raw_vec3(84, -347, 7545);
    let point = Vec3::new(
        corner.x + beside_the_edge.x,
        corner.y + beside_the_edge.y,
        corner.z + beside_the_edge.z,
    );
    let input = DistanceInput {
        proxy_a: make_proxy(&hull.box_points, Real::ZERO),
        proxy_b: make_proxy(&[point], Real::ZERO),
        transform: Transform {
            p: VEC3_ZERO,
            q: QUAT_IDENTITY,
        },
        use_radii: false,
    };
    let output = shape_distance(&input, &mut SimplexCache::default(), None);
    assert!((output.distance.raw() - 357).abs() <= 10);
    assert!((length_squared(output.normal) - Real::ONE).abs() <= fix!(0.001));
    assert!(dot(output.normal, beside_the_edge) > fix!(0.005));
}

#[test]
fn a_search_too_fast_for_the_steps_of_time_gives_up_at_once() {
    let wall = make_box_hull(fix!(0.1), fix!(5.0), fix!(5.0));
    let radius = fix!(0.25);
    let start = -fix!(1000.3);
    let sweep_b = Sweep {
        c1: Vec3::new(start, Real::ZERO, Real::ZERO),
        c2: Vec3::new(fix!(1000.0), Real::ZERO, Real::ZERO),
        ..Sweep::default()
    };
    let input = ToiInput {
        proxy_a: make_proxy(&wall.box_points, Real::ZERO),
        proxy_b: make_proxy(&[VEC3_ZERO], radius),
        sweep_a: Sweep::default(),
        sweep_b,
        max_fraction: Real::ONE,
    };
    let output = time_of_impact(&input);
    assert_eq!(output.state, ToiState::Failed);
    assert_eq!(output.fraction, Real::ZERO);
    assert!(output.push_back_iterations <= output.distance_iterations);
    assert!(output.root_iterations < MOST_ROOT_ITERATIONS * output.distance_iterations / 4);
}
