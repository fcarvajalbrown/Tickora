mod common;
#[path = "common/shapes.rs"]
mod shapes;

use common::{Hash, from_f64, random_raw, to_f64, turn};
use shapes::{EIGHT_STEPS, near, near_vec, placed, r, small, v};
use tickora_solver::constants::{MAX_MANIFOLD_POINTS, linear_slop, speculative_distance};
use tickora_solver::distance::SimplexCache;
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, Sphere};
use tickora_solver::hull::{
    BoxHull, HullData, Point2D, get_hull_edges, get_hull_planes, get_hull_points, hull_2d,
    make_box_hull, make_transformed_box_hull, simplify_hull_2d,
};
use tickora_solver::manifold::{
    LocalManifold, SatCache, SeparatingFeature, collide_capsule_and_sphere, collide_capsules,
    collide_hull_and_capsule, collide_hull_and_sphere, collide_hulls, collide_spheres,
    find_incident_face, flip_pair, make_feature_id,
};
use tickora_solver::math_functions::{
    TRANSFORM_IDENTITY, Transform, VEC3_AXIS_X, VEC3_AXIS_Y, VEC3_AXIS_Z, VEC3_ZERO, Vec2, Vec3,
    add, cross, dot, length, line_distance, mul_add, mul_sub, mul_sv, neg, normalize, sub,
    transform_point,
};
use tickora_solver::real::Real;
use tickora_solver::trig::PI;

const ROOT_2: Real = fix!(1.41421356);
const HALF_ROOT_2: Real = fix!(0.70710678);
const HALF: Real = Real::HALF;
const ZERO: Real = Real::ZERO;
const ONE: Real = Real::ONE;
const ROOM: i32 = 8;

const TILT_AXES: [Vec3; 4] = [
    Vec3::new(fix!(0.57735027), fix!(0.57735027), fix!(0.57735027)),
    Vec3::new(fix!(0.70710678), ZERO, fix!(0.70710678)),
    Vec3::new(fix!(0.26726124), fix!(0.53452248), fix!(0.80178373)),
    Vec3::new(fix!(-0.48507125), fix!(0.72760688), fix!(-0.48507125)),
];
const TILT_ANGLES: [Real; 9] = [
    ZERO,
    Real::from_raw(8),
    fix!(1e-4),
    fix!(1e-3),
    fix!(0.004),
    fix!(0.005),
    fix!(0.006),
    fix!(0.01),
    fix!(0.05),
];
const HALF_DIAGONAL: Real = fix!(0.87);

fn exact(axis: Vec3, angle: Real, position: Vec3) -> Transform {
    Transform::new(position, turn(axis, to_f64(angle)))
}

fn turned(axis: Vec3, angle: Real) -> Transform {
    exact(axis, angle, VEC3_ZERO)
}

fn slide_x(x: Real) -> Transform {
    placed(Vec3::new(x, ZERO, ZERO))
}

fn slide_y(y: Real) -> Transform {
    placed(Vec3::new(ZERO, y, ZERO))
}

fn cube(half: Real) -> BoxHull {
    make_box_hull(half, half, half)
}

fn turned_cube(half: Real, axis: Vec3, angle: Real) -> BoxHull {
    make_transformed_box_hull(half, half, half, turned(axis, angle))
}

fn crossed_edges(half: Real) -> [BoxHull; 2] {
    [VEC3_AXIS_Y, VEC3_AXIS_Z].map(|axis| turned_cube(half, axis, fix!(0.25) * PI))
}

fn meet(a: &BoxHull, b: &BoxHull, place: Transform, cache: &mut SatCache) -> LocalManifold {
    let mut manifold = LocalManifold::default();
    collide_hulls(&mut manifold, ROOM, &a.base, &b.base, place, cache);
    manifold
}

fn meet_anew(a: &BoxHull, b: &BoxHull, place: Transform) -> (LocalManifold, SatCache) {
    let mut cache = SatCache::default();
    (meet(a, b, place, &mut cache), cache)
}

fn meet_by(
    feature: SeparatingFeature,
    a: &BoxHull,
    b: &BoxHull,
    place: Transform,
) -> (LocalManifold, SatCache) {
    let mut cache = SatCache {
        type_: feature as u8,
        ..SatCache::default()
    };
    (meet(a, b, place, &mut cache), cache)
}

fn meet_ball(hull: &BoxHull, ball: &Sphere) -> LocalManifold {
    let mut manifold = LocalManifold::default();
    collide_hull_and_sphere(
        &mut manifold,
        ROOM,
        &hull.base,
        ball,
        TRANSFORM_IDENTITY,
        &mut SimplexCache::default(),
    );
    manifold
}

fn meet_capsule(hull: &BoxHull, capsule: &Capsule) -> LocalManifold {
    let mut manifold = LocalManifold::default();
    collide_hull_and_capsule(
        &mut manifold,
        ROOM,
        &hull.base,
        capsule,
        TRANSFORM_IDENTITY,
        &mut SimplexCache::default(),
    );
    manifold
}

fn balls(a: &Sphere, b: &Sphere, place: Transform) -> LocalManifold {
    let mut manifold = LocalManifold::default();
    collide_spheres(&mut manifold, ROOM, a, b, place);
    manifold
}

fn capsule_and_ball(a: &Capsule, b: &Sphere, place: Transform) -> LocalManifold {
    let mut manifold = LocalManifold::default();
    collide_capsule_and_sphere(&mut manifold, ROOM, a, b, place);
    manifold
}

fn capsules(a: &Capsule, b: &Capsule, place: Transform) -> LocalManifold {
    let mut manifold = LocalManifold::default();
    collide_capsules(&mut manifold, ROOM, a, b, place);
    manifold
}

fn is(cache: &SatCache, feature: SeparatingFeature) -> bool {
    cache.type_ == feature as u8
}

fn is_face(cache: &SatCache) -> bool {
    is(cache, SeparatingFeature::FaceAxisA) || is(cache, SeparatingFeature::FaceAxisB)
}

fn deepest(manifold: &LocalManifold) -> Real {
    manifold.points[..manifold.point_count as usize]
        .iter()
        .map(|point| point.separation)
        .min()
        .unwrap()
}

struct Edge {
    point: Vec3,
    way: Vec3,
}

struct Tolerances {
    normal: f64,
    separation: f64,
    point: f64,
}

fn hull_edge(hull: &HullData, index: u8, place: Transform) -> Edge {
    let edges = get_hull_edges(hull);
    let points = get_hull_points(hull);
    let edge = &edges[index as usize];
    let twin = &edges[edge.twin as usize];
    let tail = transform_point(place, points[edge.origin as usize]);
    let head = transform_point(place, points[twin.origin as usize]);
    Edge {
        point: tail,
        way: sub(head, tail),
    }
}

fn check_edge_contact(
    manifold: &LocalManifold,
    [a, b]: [&Edge; 2],
    outward: Vec3,
    radius: Real,
    tolerances: Tolerances,
) {
    let mut axis = normalize(cross(a.way, b.way));
    if dot(axis, outward) < ZERO {
        axis = neg(axis);
    }
    let of_normal = r(tolerances.normal);
    near_vec(manifold.normal, axis, of_normal);
    small(dot(manifold.normal, normalize(a.way)), of_normal);
    small(dot(manifold.normal, normalize(b.way)), of_normal);

    let closest = line_distance(a.point, a.way, b.point, b.way);
    let gap = dot(axis, sub(closest.point2, closest.point1)) - radius;
    let contact = &manifold.points[0];
    near(contact.separation, gap, r(tolerances.separation));

    let middle = add(mul_sub(closest.point1, radius, axis), closest.point2);
    near_vec(contact.point, mul_sv(HALF, middle), r(tolerances.point));
}

struct Sampler(u32);

impl Sampler {
    fn between(&mut self, lower: Real, upper: Real) -> Real {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        let part = Real::from_int((self.0 >> 8) as i64) / Real::from_int(1 << 24);
        lower + part * (upper - lower)
    }

    fn direction(&mut self) -> Vec3 {
        let x = self.between(-ONE, ONE);
        let y = self.between(-ONE, ONE);
        let z = self.between(-ONE, ONE);
        normalize(Vec3::new(x, y, z))
    }
}

#[test]
fn fifty_box_contacts_match_the_stored_result() {
    let cube = cube(ONE);
    let mut seed = 0x954CF87u32;
    let mut offset = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        Real::from_raw(((seed >> 16) & 0x3fff) as i64 - 0x2000)
    };
    let mut hash = 2166136261u32;
    let mut add_whole = |value: i64| {
        for byte in value.to_le_bytes() {
            hash = (hash ^ byte as u32).wrapping_mul(16777619);
        }
    };
    for _ in 0..50 {
        let x = offset();
        let z = offset();
        let mut manifold = LocalManifold::default();
        let place = placed(Vec3::new(x, fix!(1.9), z));
        let cache = &mut SatCache::default();
        collide_hulls(&mut manifold, 4, &cube.base, &cube.base, place, cache);
        assert_eq!(manifold.point_count, 4);
        for value in [4, 0, 0, 0] {
            add_whole(value);
        }
        for contact in &manifold.points[..4] {
            let Vec3 { x, y, z } = contact.point;
            for part in [x, y, z, contact.separation] {
                add_whole(part.raw());
            }
        }
    }
    assert_eq!(hash, 0x59A27095);
}

fn hash_one_point(hash: &mut Hash, manifold: &LocalManifold) {
    hash.whole(manifold.point_count as i64);
    hash.vector(manifold.normal);
    hash.vector(manifold.points[0].point);
    hash.whole(manifold.points[0].separation.raw());
}

struct BallAndBox {
    half: [Real; 3],
    radius: Real,
    center: [Real; 3],
}

impl BallAndBox {
    fn random(state: &mut u64, reach: impl Fn(Real, Real) -> i64) -> BallAndBox {
        let half = [0; 3].map(|_| Real::from_raw(random_raw(state, 13107, 98304)));
        let radius = Real::from_raw(random_raw(state, 3276, 32768));
        let center = half.map(|side| {
            let most = reach(side, radius);
            Real::from_raw(random_raw(state, -most, most))
        });
        BallAndBox {
            half,
            radius,
            center,
        }
    }

    fn contact(&self) -> LocalManifold {
        let [x, y, z] = self.half;
        let [cx, cy, cz] = self.center;
        let ball = Sphere {
            center: Vec3::new(cx, cy, cz),
            radius: self.radius,
        };
        meet_ball(&make_box_hull(x, y, z), &ball)
    }
}

fn largest_gap(value: Vec3, wanted: [f64; 3]) -> f64 {
    [value.x, value.y, value.z]
        .iter()
        .zip(wanted)
        .map(|(part, wanted)| (to_f64(*part) - wanted).abs())
        .fold(0.0, f64::max)
}

fn hash_balls_outside_a_box(hash: &mut Hash) {
    let mut state = 0x5EED0008;
    let mut accepted = 0;
    let mut regions = [0; 4];
    while accepted < 256 {
        let pair = BallAndBox::random(&mut state, |side, radius| (side + radius).raw() + 1310);
        let radius = to_f64(pair.radius);
        let center = pair.center.map(to_f64);
        let half = pair.half.map(to_f64);
        let nearest: [f64; 3] = std::array::from_fn(|i| center[i].clamp(-half[i], half[i]));
        let away: [f64; 3] = std::array::from_fn(|i| center[i] - nearest[i]);
        let squared: f64 = away.iter().map(|part| part * part).sum();
        let most = radius + to_f64(speculative_distance()) - 0.001;
        if !(0.001 * 0.001 < squared && squared < most * most) {
            continue;
        }
        let distance = squared.sqrt();
        let normal = away.map(|part| part / distance);
        let middle = std::array::from_fn(|i| 0.5 * (nearest[i] + center[i] - radius * normal[i]));

        let manifold = pair.contact();
        assert_eq!(manifold.point_count, 1);
        let contact = &manifold.points[0];
        assert!((to_f64(contact.separation) - (distance - radius)).abs() <= 2e-4);
        assert!(largest_gap(contact.point, middle) <= 2e-4);
        assert!(largest_gap(manifold.normal, normal) <= 1e-3);
        hash_one_point(hash, &manifold);
        regions[away.iter().filter(|part| **part != 0.0).count()] += 1;
        accepted += 1;
    }
    assert!(regions[1..].iter().all(|count| *count > 0));
}

fn hash_balls_inside_a_box(hash: &mut Hash) {
    let mut state = 0x5EED0009;
    let mut accepted = 0;
    while accepted < 128 {
        let pair = BallAndBox::random(&mut state, |side, _| side.raw() - 655);
        let mut faces: Vec<(f64, [f64; 3])> = (0..6)
            .map(|face| {
                let sign = if face % 2 == 0 { 1.0 } else { -1.0 };
                let axis = face / 2;
                let mut normal = [0.0; 3];
                normal[axis] = sign;
                let gap = sign * to_f64(pair.center[axis]) - to_f64(pair.half[axis]);
                (gap, normal)
            })
            .collect();
        faces.sort_by(|a, b| b.0.total_cmp(&a.0));
        if faces[0].0 - faces[1].0 < 0.01 {
            continue;
        }
        let manifold = pair.contact();
        assert_eq!(manifold.point_count, 1);
        let gap = faces[0].0 - to_f64(pair.radius);
        assert!((to_f64(manifold.points[0].separation) - gap).abs() <= 2e-4);
        assert!(largest_gap(manifold.normal, faces[0].1) <= 1e-3);
        hash_one_point(hash, &manifold);
        accepted += 1;
    }
}

#[test]
fn a_ball_on_a_box_matches_the_stored_result() {
    let mut hash = Hash::new();
    hash_balls_outside_a_box(&mut hash);
    hash_balls_inside_a_box(&mut hash);
    assert_eq!(hash.0, 0x199dcfdb1c30e814);
}

#[test]
fn a_small_box_on_a_larger_one_touches_with_its_four_corners() {
    let mut state = 0x5EED000B;
    let mut hash = Hash::new();
    let mut accepted = 0;
    while accepted < 256 {
        let mut random = |low, high| Real::from_raw(random_raw(&mut state, low, high));
        let half_a = [0; 3].map(|_| random(65536, 3 * 65536));
        let half_b = [0; 3].map(|_| random(6554, 32768));
        let yaw = random(-PI.raw(), PI.raw());
        let x = random(-65536, 65536);
        let z = random(-65536, 65536);
        let gap = random(-131, 983);

        let spin = turn(VEC3_AXIS_Y, to_f64(yaw));
        let (qy, qw) = (to_f64(spin.v.y), to_f64(spin.s));
        let (cosine, sine) = (1.0 - 2.0 * qy * qy, 2.0 * qy * qw);
        let [bx, _, bz] = half_b.map(to_f64);
        let extent_x = (bx * cosine).abs() + (bz * sine).abs();
        let extent_z = (bx * sine).abs() + (bz * cosine).abs();
        if to_f64(x).abs() + extent_x > to_f64(half_a[0]) - 0.02
            || to_f64(z).abs() + extent_z > to_f64(half_a[2]) - 0.02
        {
            continue;
        }

        let lower = make_box_hull(half_a[0], half_a[1], half_a[2]);
        let own = Transform::new(VEC3_ZERO, spin);
        let upper = make_transformed_box_hull(half_b[0], half_b[1], half_b[2], own);
        let place = placed(Vec3::new(x, half_a[1] + half_b[1] + gap, z));
        let (manifold, _) = meet_anew(&lower, &upper, place);
        assert_eq!(manifold.point_count, 4);
        assert!(largest_gap(manifold.normal, [0.0, 1.0, 0.0]) <= 1e-3);

        hash.bytes(&manifold.point_count.to_le_bytes());
        hash.vector(manifold.normal);
        for contact in &manifold.points[..4] {
            hash.vector(contact.point);
            hash.whole(contact.separation.raw());
        }

        let height = to_f64(half_a[1]) + 0.5 * to_f64(gap);
        for (side_x, side_z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let corner = [
                to_f64(x) + cosine * side_x * bx + sine * side_z * bz,
                height,
                to_f64(z) - sine * side_x * bx + cosine * side_z * bz,
            ];
            assert!(manifold.points[..4].iter().any(|contact| {
                largest_gap(contact.point, corner) <= 2e-4
                    && (to_f64(contact.separation) - to_f64(gap)).abs() <= 2e-4
            }));
        }
        accepted += 1;
    }
    assert_eq!(hash.0, 0x94feee3246c9936d);
}

#[test]
fn crossed_edges_touch_between_them() {
    let [a, b] = crossed_edges(HALF);
    for distance in [fix!(1.42), ROOT_2, fix!(1.41), fix!(1.3)] {
        let (manifold, cache) = meet_anew(&a, &b, slide_x(distance));
        assert_eq!(manifold.point_count, 1);
        assert!(is(&cache, SeparatingFeature::EdgePairAxis));
        near_vec(manifold.normal, VEC3_AXIS_X, EIGHT_STEPS);
        let contact = &manifold.points[0];
        near(contact.separation, distance - ROOT_2, EIGHT_STEPS);
        let middle = Vec3::new(HALF * distance, ZERO, ZERO);
        near_vec(contact.point, middle, EIGHT_STEPS);

        let by_hand = SeparatingFeature::ManualEdgePairAxis;
        let (forced, _) = meet_by(by_hand, &a, &b, slide_x(distance));
        assert_eq!(forced.point_count, 1);
        near(forced.points[0].separation, distance - ROOT_2, EIGHT_STEPS);
    }

    let (manifold, cache) = meet_anew(&a, &b, slide_x(fix!(1.5)));
    assert_eq!(manifold.point_count, 0);
    assert!(is(&cache, SeparatingFeature::EdgePairAxis));
    near(cache.separation, fix!(1.5) - ROOT_2, EIGHT_STEPS);
}

#[test]
fn crossed_edges_touch_at_any_size() {
    for scale in [fix!(100.0), ONE, fix!(0.2)] {
        let [a, b] = crossed_edges(HALF * scale);
        let gap = -fix!(0.002);
        let distance = scale * ROOT_2 + gap;
        let (manifold, cache) = meet_anew(&a, &b, slide_x(distance));
        let tolerance = EIGHT_STEPS * scale + Real::from_raw(48);
        assert_eq!(manifold.point_count, 1);
        assert!(is(&cache, SeparatingFeature::EdgePairAxis));
        near(manifold.normal.x, ONE, EIGHT_STEPS);
        near(manifold.points[0].separation, gap, tolerance);
        let middle = Vec3::new(HALF * distance, ZERO, ZERO);
        near_vec(manifold.points[0].point, middle, tolerance);
    }
}

#[test]
fn huge_crossed_edges_have_the_right_gap() {
    let scales = if cfg!(debug_assertions) {
        [128, 256, 512]
    } else {
        [8192, 16384, 32768]
    };
    for scale in scales.map(Real::from_int) {
        let [a, b] = crossed_edges(HALF * scale);
        let (manifold, cache) = meet_anew(&a, &b, slide_x(scale * ROOT_2 + ONE));
        assert_eq!(manifold.point_count, 0);
        assert!(is(&cache, SeparatingFeature::EdgePairAxis));
        near(cache.separation, ONE, EIGHT_STEPS * scale);
    }
}

#[test]
fn a_kept_edge_pair_answers_without_a_new_search() {
    let [a, b] = crossed_edges(HALF);
    let mut cache = SatCache::default();
    let first = meet(&a, &b, slide_x(fix!(1.41)), &mut cache);
    assert_eq!(first.point_count, 1);
    assert!(is(&cache, SeparatingFeature::EdgePairAxis));
    assert!(cache.index_a.is_multiple_of(2) && (cache.index_a as i32) < a.base.edge_count);
    assert!(cache.index_b.is_multiple_of(2) && (cache.index_b as i32) < b.base.edge_count);
    near(cache.separation, fix!(1.41) - ROOT_2, EIGHT_STEPS);
    let kept = cache;

    let near_by = meet(&a, &b, slide_x(fix!(1.4105)), &mut cache);
    assert_eq!(near_by.point_count, 1);
    assert_eq!(cache, kept);
    let gap = fix!(1.4105) - ROOT_2;
    near(near_by.points[0].separation, gap, EIGHT_STEPS);
    near(near_by.normal.x, ONE, EIGHT_STEPS);

    let apart = meet(&a, &b, slide_x(fix!(1.5)), &mut cache);
    assert_eq!(apart.point_count, 0);
    assert_eq!(cache, kept);

    let deeper = meet(&a, &b, slide_x(fix!(1.38)), &mut cache);
    assert_eq!(deeper.point_count, 1);
    near(cache.separation, fix!(1.38) - ROOT_2, EIGHT_STEPS);
}

#[test]
fn a_kept_face_answers_without_a_new_search() {
    let small_cube = cube(HALF);
    let wide = make_box_hull(fix!(2.0), HALF, fix!(2.0));
    for (a, b, feature) in [
        (&wide, &small_cube, SeparatingFeature::FaceAxisA),
        (&small_cube, &wide, SeparatingFeature::FaceAxisB),
    ] {
        let tilted = |gap: f64, tilt: f64| exact(VEC3_AXIS_Z, r(tilt), v(0.1, 1.0 + gap, 0.2));
        let (_, mut cache) = meet_by(
            if feature == SeparatingFeature::FaceAxisA {
                SeparatingFeature::ManualFaceAxisA
            } else {
                SeparatingFeature::ManualFaceAxisB
            },
            a,
            b,
            tilted(-0.01, 0.0),
        );
        assert!(is(&cache, feature));
        near(cache.separation, r(-0.01), EIGHT_STEPS);
        let kept = cache;

        let manifold = meet(a, b, tilted(-0.007, 0.0), &mut cache);
        assert_eq!((manifold.point_count, cache), (4, kept));
        near(deepest(&manifold), r(-0.007), EIGHT_STEPS);
        near(manifold.normal.y, ONE, EIGHT_STEPS);

        let manifold = meet(a, b, tilted(0.03, 0.0), &mut cache);
        assert_eq!((manifold.point_count, cache), (0, kept));

        let manifold = meet(a, b, tilted(-0.02, 0.0), &mut cache);
        assert_eq!(manifold.point_count, 4);
        near(cache.separation, r(-0.02), EIGHT_STEPS);
    }
}

#[test]
fn an_edge_contact_ends_where_the_edge_ends() {
    let [a, b] = crossed_edges(HALF);
    let distance = fix!(1.41);
    let by_hand = SeparatingFeature::ManualEdgePairAxis;

    let inside = placed(Vec3::new(distance, fix!(0.49), ZERO));
    let (manifold, _) = meet_by(by_hand, &a, &b, inside);
    assert_eq!(manifold.point_count, 1);
    near(
        manifold.points[0].separation,
        distance - ROOT_2,
        EIGHT_STEPS,
    );
    near(manifold.points[0].point.y, fix!(0.49), EIGHT_STEPS);

    let beyond = placed(Vec3::new(distance, fix!(0.55), ZERO));
    let (manifold, cache) = meet_by(by_hand, &a, &b, beyond);
    assert_eq!(manifold.point_count, 0);
    assert!(is(&cache, SeparatingFeature::InvalidAxis));

    let (manifold, cache) = meet_anew(&a, &b, beyond);
    assert_eq!(manifold.point_count, 0);
    assert!(cache.separation > ZERO);
}

#[test]
fn tilted_cubes_keep_their_face_contact_when_edges_are_almost_parallel() {
    let cube = cube(HALF);
    let overlap = fix!(0.01);
    let up = Vec3::new(ZERO, ONE - overlap, ZERO);
    for axis in TILT_AXES {
        for angle in TILT_ANGLES {
            let (manifold, cache) = meet_anew(&cube, &cube, exact(axis, angle, up));
            assert_eq!(manifold.point_count, 4);
            assert!(is_face(&cache));
            assert!(manifold.normal.y > fix!(0.998));
            let bound = HALF_DIAGONAL * angle + EIGHT_STEPS;
            for contact in &manifold.points[..4] {
                near(contact.separation, -overlap, bound);
            }
        }
    }
}

#[test]
fn almost_parallel_edges_never_claim_a_gap() {
    let cube = cube(HALF);
    let overlap = fix!(0.01);
    let up = Vec3::new(ZERO, ONE - overlap, ZERO);
    let by_hand = SeparatingFeature::ManualEdgePairAxis;
    for axis in TILT_AXES {
        for angle in TILT_ANGLES {
            let (manifold, cache) = meet_by(by_hand, &cube, &cube, exact(axis, angle, up));
            if angle == ZERO {
                assert_eq!(manifold.point_count, 0);
                assert!(is(&cache, by_hand));
            } else if manifold.point_count != 0 {
                assert_eq!(manifold.point_count, 1);
                assert!(manifold.normal.y > fix!(0.99));
                let gap = manifold.points[0].separation;
                assert!(gap <= ZERO);
                assert!(gap >= -overlap - HALF_DIAGONAL * angle - fix!(1e-4));
            }
        }
    }
}

#[test]
fn overlapping_boxes_always_touch() {
    let a = cube(HALF);
    let b = make_box_hull(fix!(0.4), fix!(0.6), HALF);
    let mut sampler = Sampler(12345);
    for i in 0..2000 {
        let axis = sampler.direction();
        let most = if i % 2 == 1 { fix!(0.01) } else { PI };
        let angle = sampler.between(-most, most);
        let offset = mul_sv(fix!(0.4), sampler.direction());
        let (manifold, _) = meet_anew(&a, &b, exact(axis, angle, offset));
        assert!(manifold.point_count > 0);
        near(length(manifold.normal), ONE, EIGHT_STEPS);
        assert!(deepest(&manifold) < ZERO);
    }
}

fn check_roof_contact(manifold: &LocalManifold, cache: &SatCache, overlap: Real) {
    let little = fix!(1e-4);
    assert_eq!(manifold.point_count, 4);
    assert!(is_face(cache));
    near(manifold.normal.y, HALF_ROOT_2, little);
    assert!(deepest(manifold) < -HALF_ROOT_2 * overlap + little);
    assert!(deepest(manifold) > -ROOT_2 * overlap - little);
}

#[test]
fn crossed_roofs_touch_with_a_face_until_the_edges_are_clearly_better() {
    let place = turned(VEC3_AXIS_X, fix!(0.25) * PI);
    let roof = make_transformed_box_hull(fix!(1.5), fix!(0.1), fix!(0.1), place);
    let ridge = fix!(0.1) * ROOT_2;
    let cross_at = |overlap: Real, angle: Real| {
        let lift = Vec3::new(ZERO, fix!(2.0) * ridge - overlap, ZERO);
        meet_anew(&roof, &roof, exact(VEC3_AXIS_Y, angle, lift))
    };

    let shallow = fix!(0.01);
    for angle in [ZERO, fix!(1e-3), fix!(0.02), fix!(0.1), HALF] {
        let (manifold, cache) = cross_at(shallow, angle);
        check_roof_contact(&manifold, &cache, shallow);
    }

    let deep = fix!(0.05);
    for angle in [fix!(0.05), fix!(0.1), fix!(0.2), HALF] {
        let (manifold, cache) = cross_at(deep, angle);
        assert_eq!(manifold.point_count, 1);
        assert!(is(&cache, SeparatingFeature::EdgePairAxis));
        near_vec(manifold.normal, VEC3_AXIS_Y, Real::from_raw(16));
        let contact = &manifold.points[0];
        near(contact.separation, -deep, fix!(1e-4));
        near(contact.point.y, ridge - HALF * deep, fix!(1e-4));
        small(contact.point.x, fix!(0.01));
        small(contact.point.z, fix!(0.01));
    }
    for angle in [ZERO, fix!(1e-4), fix!(1e-3), fix!(0.003)] {
        let (manifold, cache) = cross_at(deep, angle);
        check_roof_contact(&manifold, &cache, deep);
    }
}

fn check_box_edges(
    [a, b]: [&BoxHull; 2],
    place: Transform,
    least_sine: Real,
    tolerances: Tolerances,
) -> bool {
    let (manifold, cache) = meet_anew(a, b, place);
    if !is(&cache, SeparatingFeature::EdgePairAxis) || manifold.point_count != 1 {
        return false;
    }
    let edge_a = hull_edge(&a.base, cache.index_a, TRANSFORM_IDENTITY);
    let edge_b = hull_edge(&b.base, cache.index_b, place);
    if length(cross(normalize(edge_a.way), normalize(edge_b.way))) < least_sine {
        return false;
    }
    let outward = sub(transform_point(place, b.base.center), a.base.center);
    check_edge_contact(&manifold, [&edge_a, &edge_b], outward, ZERO, tolerances);
    true
}

#[test]
fn edge_contacts_of_yawed_boxes_follow_the_cross_product() {
    let a = turned_cube(HALF, VEC3_AXIS_Y, fix!(0.25) * PI);
    let mut count = 0;
    for roll in [fix!(0.18), fix!(0.25), fix!(0.32)] {
        let b = turned_cube(HALF, VEC3_AXIS_Z, roll * PI);
        for yaw in [-fix!(0.35), -fix!(0.15), ZERO, fix!(0.15), fix!(0.35)] {
            for distance in [fix!(1.38), fix!(1.40), ROOT_2, fix!(1.44)] {
                let place = exact(VEC3_AXIS_Y, yaw, Vec3::new(distance, ZERO, ZERO));
                let tolerances = Tolerances {
                    normal: 2e-4,
                    separation: 2e-4,
                    point: 2e-3,
                };
                count += check_box_edges([&a, &b], place, ZERO, tolerances) as i32;
            }
        }
    }
    assert!(count >= 15, "{count}");
}

#[test]
fn edge_contacts_of_random_boxes_follow_the_cross_product() {
    let mut sampler = Sampler(246813579);
    let b = cube(HALF);
    let mut count = 0;
    for _ in 0..2000 {
        let angle_a = sampler.between(fix!(0.2), HALF) * PI;
        let angle_b = sampler.between(fix!(0.2), HALF) * PI;
        let a = turned_cube(HALF, sampler.direction(), angle_a);
        let distance = sampler.between(fix!(1.2), fix!(1.55));
        let offset = mul_sv(distance, sampler.direction());
        let place = exact(sampler.direction(), angle_b, offset);
        let tolerances = Tolerances {
            normal: 1e-3,
            separation: 1e-3,
            point: 5e-3,
        };
        count += check_box_edges([&a, &b], place, fix!(0.1), tolerances) as i32;
    }
    assert!(count >= 100, "{count}");
}

#[test]
fn a_capsule_through_the_edge_of_a_box_is_pushed_off_the_edge() {
    let hull = cube(HALF);
    let corner = Edge {
        point: Vec3::new(HALF, HALF, ZERO),
        way: VEC3_AXIS_Z,
    };
    let outward = normalize(v(1.0, 1.0, 0.0));
    for depth in [fix!(0.12), fix!(0.18), fix!(0.25)] {
        for radius in [fix!(0.05), fix!(0.1), fix!(0.2)] {
            for tilt in [ZERO, fix!(0.25), -fix!(0.25)] {
                let way = normalize(Vec3::new(ONE, -ONE, tilt));
                let middle = mul_add(corner.point, -depth, outward);
                let capsule = Capsule {
                    center1: mul_add(middle, -HALF, way),
                    center2: mul_add(middle, HALF, way),
                    radius,
                };
                let manifold = meet_capsule(&hull, &capsule);
                assert_eq!(manifold.point_count, 1);
                assert!(manifold.points[0].separation < ZERO);
                let core = Edge {
                    point: capsule.center1,
                    way: sub(capsule.center2, capsule.center1),
                };
                let tolerances = Tolerances {
                    normal: 1e-4,
                    separation: 1e-4,
                    point: 1e-4,
                };
                check_edge_contact(&manifold, [&corner, &core], outward, radius, tolerances);
            }
        }
    }
}

fn check_a_dive_into_the_top(radius: Real, contact_at: impl Fn(Real) -> LocalManifold) {
    let start = HALF + radius + fix!(0.4) * speculative_distance();
    let step = (start - fix!(0.1)) / Real::from_int(400);
    let mut previous = None;
    let mut inside = 0;
    for i in 0..=400 {
        let y = start - Real::from_int(i) * step;
        let manifold = contact_at(y);
        assert!(manifold.point_count >= 1);
        for contact in &manifold.points[..manifold.point_count as usize] {
            near(contact.separation, y - HALF - radius, EIGHT_STEPS);
        }
        near_vec(manifold.normal, VEC3_AXIS_Y, EIGHT_STEPS);
        let gap = deepest(&manifold);
        if let Some(previous) = previous {
            near(previous - gap, step, EIGHT_STEPS);
        }
        previous = Some(gap);
        inside += (y <= HALF) as i32;
    }
    assert!(inside > 0 && inside < 401);
}

#[test]
fn a_ball_driven_into_a_box_has_no_jump_at_the_surface() {
    let hull = cube(HALF);
    let radius = fix!(0.15);
    check_a_dive_into_the_top(radius, |y| {
        let center = Vec3::new(ZERO, y, ZERO);
        meet_ball(&hull, &Sphere { center, radius })
    });
}

#[test]
fn a_capsule_driven_into_a_box_has_no_jump_at_the_surface() {
    let hull = cube(HALF);
    let radius = fix!(0.15);
    check_a_dive_into_the_top(radius, |y| {
        let capsule = Capsule {
            center1: Vec3::new(-fix!(0.3), y, ZERO),
            center2: Vec3::new(fix!(0.3), y, ZERO),
            radius,
        };
        meet_capsule(&hull, &capsule)
    });
}

#[test]
fn a_ball_counts_as_over_a_face_up_to_two_steps_past_its_side() {
    let hull = cube(HALF);
    for (past, is_over) in [(-1, true), (0, true), (2, true), (3, false)] {
        let ball = Sphere {
            center: Vec3::new(HALF + Real::from_raw(past), fix!(0.6), ZERO),
            radius: fix!(0.2),
        };
        let manifold = meet_ball(&hull, &ball);
        assert_eq!(manifold.point_count, 1);
        assert_eq!(manifold.normal == VEC3_AXIS_Y, is_over, "{past} steps");
    }
}

#[test]
fn edges_cross_even_when_one_face_leans_by_a_few_steps() {
    let short = cube(fix!(0.2));
    let mut place = exact(VEC3_AXIS_Z, fix!(0.25) * PI, v(0.2, 0.2, 0.39));
    for (x, y) in [(-2, 0), (2, 2)] {
        place.q.v.x = Real::from_raw(x);
        place.q.v.y = Real::from_raw(y);
        let by_hand = SeparatingFeature::ManualEdgePairAxis;
        let (manifold, _) = meet_by(by_hand, &short, &short, place);
        assert_eq!(manifold.point_count, 1);
        near_vec(manifold.normal, VEC3_AXIS_Z, EIGHT_STEPS);
        near(manifold.points[0].separation, r(-0.01), EIGHT_STEPS);
    }
}

#[test]
fn the_angle_at_which_edges_count_as_parallel_does_not_depend_on_their_length() {
    let own = turned(VEC3_AXIS_X, fix!(0.25) * PI);
    let lift = Vec3::new(ZERO, fix!(0.2) * ROOT_2 + fix!(0.025), ZERO);
    for (half_length, angle, ridges_meet) in [
        (0.3, 0.0065, false),
        (0.3, 0.0075, true),
        (1.5, 0.0065, false),
        (1.5, 0.02, true),
    ] {
        let roof = make_transformed_box_hull(r(half_length), fix!(0.1), fix!(0.1), own);
        let (_, cache) = meet_anew(&roof, &roof, exact(VEC3_AXIS_Y, r(angle), lift));
        let edge = hull_edge(&roof.base, cache.index_a, TRANSFORM_IDENTITY);
        let by_ridge = is(&cache, SeparatingFeature::EdgePairAxis) && edge.way.y == ZERO;
        assert_eq!(by_ridge, ridges_meet, "{half_length} {angle}");
        if ridges_meet {
            near(cache.separation, fix!(0.025), EIGHT_STEPS);
        }
    }
}

#[test]
fn the_first_of_equally_deep_faces_and_edges_is_taken() {
    let hull = cube(HALF);
    for (offset, normal, faces) in [
        (v(0.9, 0.9, 0.0), VEC3_AXIS_X, [1, 0]),
        (v(-0.9, 0.0, -0.9), neg(VEC3_AXIS_X), [0, 1]),
        (v(0.0, 0.9, -0.9), VEC3_AXIS_Y, [3, 2]),
    ] {
        let (by_a, cache_a) = meet_by(
            SeparatingFeature::ManualFaceAxisA,
            &hull,
            &hull,
            placed(offset),
        );
        let (by_b, cache_b) = meet_by(
            SeparatingFeature::ManualFaceAxisB,
            &hull,
            &hull,
            placed(offset),
        );
        assert_eq!([by_a.normal, by_b.normal], [normal; 2]);
        assert_eq!([cache_a.index_a, cache_b.index_b], faces);
    }

    let [a, b] = crossed_edges(HALF);
    let by_hand = SeparatingFeature::ManualEdgePairAxis;
    let (_, cache) = meet_by(by_hand, &a, &b, TRANSFORM_IDENTITY);
    assert_eq!([cache.index_a, cache.index_b], [6, 12]);
}

#[test]
fn a_flat_capsule_inside_a_box_touches_the_top_with_two_points() {
    let hull = cube(HALF);
    for y in [0.1, 0.2, 0.3, 0.4, 0.45] {
        for yaw in [0.0f64, 0.4, 0.8, 1.2] {
            for radius in [0.1, 0.15, 0.2] {
                for offset in [-0.1, 0.0, 0.1] {
                    let way = Vec3::new(from_f64(yaw.cos()), ZERO, from_f64(yaw.sin()));
                    let center = v(offset, y, 0.0);
                    let capsule = Capsule {
                        center1: mul_add(center, -fix!(0.3), way),
                        center2: mul_add(center, fix!(0.3), way),
                        radius: r(radius),
                    };
                    let manifold = meet_capsule(&hull, &capsule);
                    assert_eq!(manifold.point_count, 2);
                    near_vec(manifold.normal, VEC3_AXIS_Y, EIGHT_STEPS);
                    for contact in &manifold.points[..2] {
                        near(contact.separation, r(y - 0.5 - radius), EIGHT_STEPS);
                    }
                }
            }
        }
    }
}

#[test]
fn a_capsule_that_crosses_a_side_by_a_few_steps_keeps_both_points() {
    let hull = cube(HALF);
    for [near_x, far_x] in [[-5, 3], [-500, 300]].map(|pair| pair.map(Real::from_raw)) {
        let capsule = Capsule {
            center1: Vec3::new(HALF + near_x, HALF - Real::from_raw(2), -fix!(0.3)),
            center2: Vec3::new(HALF + far_x, HALF - Real::from_raw(3), fix!(0.3)),
            radius: fix!(0.05),
        };
        assert_eq!(meet_capsule(&hull, &capsule).point_count, 2);
    }
}

#[test]
fn every_pair_reports_points_before_it_touches() {
    let ball = Sphere {
        center: VEC3_ZERO,
        radius: fix!(0.25),
    };
    let big_ball = Sphere {
        center: VEC3_ZERO,
        radius: HALF,
    };
    let along = |axis: Vec3| Capsule {
        center1: mul_sv(-HALF, axis),
        center2: mul_sv(HALF, axis),
        radius: fix!(0.25),
    };
    let across = along(VEC3_AXIS_X);
    let deep = along(VEC3_AXIS_Z);
    let hull = cube(HALF);
    let margin = speculative_distance();

    for gap in [ZERO, fix!(0.25) * margin, fix!(0.75) * margin] {
        let at = |touching: Real| slide_y(touching + gap);
        let mut with_ball = LocalManifold::default();
        let mut with_capsule = LocalManifold::default();
        let cache = &mut SimplexCache::default();
        let place = at(fix!(0.75));
        collide_hull_and_sphere(&mut with_ball, 4, &hull.base, &ball, place, cache);
        let cache = &mut SimplexCache::default();
        collide_hull_and_capsule(&mut with_capsule, 4, &hull.base, &across, place, cache);
        for manifold in [
            balls(&big_ball, &ball, place),
            capsule_and_ball(&across, &ball, at(HALF)),
            capsules(&across, &deep, at(HALF)),
            with_ball,
            with_capsule,
            meet_anew(&hull, &hull, at(ONE)).0,
        ] {
            assert!(manifold.point_count > 0);
            near(deepest(&manifold), gap, EIGHT_STEPS);
        }
    }

    let far = fix!(1.5) * margin;
    let far_balls = balls(&big_ball, &ball, slide_y(fix!(0.75) + far));
    let far_capsule = capsule_and_ball(&across, &ball, slide_y(HALF + far));
    assert_eq!((far_balls.point_count, far_capsule.point_count), (0, 0));
}

#[test]
fn round_shapes_count_their_reach_to_the_last_step() {
    let step = Real::EPSILON;
    let radius = fix!(0.01);
    let ball = Sphere {
        center: VEC3_ZERO,
        radius,
    };
    let capsule = Capsule {
        center1: Vec3::new(-ONE, ZERO, ZERO),
        center2: VEC3_AXIS_X,
        radius,
    };
    let reach = radius + radius + speculative_distance();
    for (distance, wanted) in [(reach, 1), (reach + step, 0)] {
        let place = slide_y(distance);
        assert_eq!(balls(&ball, &ball, place).point_count, wanted);
        assert_eq!(capsule_and_ball(&capsule, &ball, place).point_count, wanted);
    }
}

#[test]
fn round_shapes_one_step_apart_are_pushed_along_that_step() {
    let radius = fix!(0.25);
    let ball = Sphere {
        center: VEC3_ZERO,
        radius,
    };
    let capsule = Capsule {
        center1: Vec3::new(-ONE, ZERO, ZERO),
        center2: VEC3_AXIS_X,
        radius,
    };
    for (offset, normal, gap) in [
        (VEC3_ZERO, VEC3_AXIS_Y, 0),
        (Vec3::new(ZERO, ZERO, Real::EPSILON), VEC3_AXIS_Z, 1),
    ] {
        let place = placed(offset);
        for manifold in [
            balls(&ball, &ball, place),
            capsule_and_ball(&capsule, &ball, place),
        ] {
            assert_eq!(manifold.point_count, 1);
            assert_eq!(manifold.normal, normal);
            let separation = Real::from_raw(gap) - radius - radius;
            assert_eq!(manifold.points[0].separation, separation);
        }
    }
}

#[test]
fn parallel_capsules_touch_with_two_points_and_crossed_ones_with_one() {
    let lying = Capsule {
        center1: v(-1.0, 0.0, 0.0),
        center2: v(1.0, 0.0, 0.0),
        radius: fix!(0.25),
    };
    let above = v(0.5, 0.49, 0.0);
    let along = capsules(&lying, &lying, placed(above));
    assert_eq!(along.point_count, 2);
    near_vec(along.normal, VEC3_AXIS_Y, EIGHT_STEPS);
    near_vec(along.points[0].point, v(-0.5, 0.245, 0.0), EIGHT_STEPS);
    near_vec(along.points[1].point, v(1.0, 0.245, 0.0), EIGHT_STEPS);
    assert_ne!(
        make_feature_id(along.points[0].pair),
        make_feature_id(along.points[1].pair)
    );

    let across = capsules(&lying, &lying, exact(VEC3_AXIS_Y, HALF * PI, above));
    assert_eq!(across.point_count, 1);
    near_vec(across.points[0].point, v(0.5, 0.245, 0.0), EIGHT_STEPS);
    near(across.points[0].separation, r(-0.01), EIGHT_STEPS);
}

#[test]
fn too_little_room_gives_no_points() {
    let ball = Sphere {
        center: VEC3_ZERO,
        radius: HALF,
    };
    let capsule = Capsule {
        center1: Vec3::new(-HALF, ZERO, ZERO),
        center2: Vec3::new(HALF, ZERO, ZERO),
        radius: HALF,
    };
    let hull = &cube(HALF).base;
    let place = slide_y(fix!(0.9));
    let simplex = &mut SimplexCache::default();
    let sat = &mut SatCache::default();
    let points_with = |fill: &mut dyn FnMut(&mut LocalManifold)| {
        let mut manifold = LocalManifold::default();
        fill(&mut manifold);
        manifold.point_count
    };
    let counts = [
        points_with(&mut |m| collide_spheres(m, 0, &ball, &ball, place)),
        points_with(&mut |m| collide_capsule_and_sphere(m, 0, &capsule, &ball, place)),
        points_with(&mut |m| collide_capsules(m, 1, &capsule, &capsule, place)),
        points_with(&mut |m| collide_hull_and_sphere(m, 0, hull, &ball, place, simplex)),
        points_with(&mut |m| collide_hull_and_capsule(m, 1, hull, &capsule, place, simplex)),
        points_with(&mut |m| collide_hulls(m, 3, hull, hull, place, sat)),
    ];
    assert_eq!(counts, [0; 6]);
}

#[test]
fn either_reference_face_names_the_points_alike() {
    let lower = cube(HALF);
    let upper = make_box_hull(fix!(0.4), HALF, fix!(0.6));
    let place = exact(VEC3_AXIS_Y, fix!(0.3), v(0.1, 0.99, 0.05));
    let names = |feature| {
        let (manifold, _) = meet_by(feature, &lower, &upper, place);
        assert!(manifold.point_count == MAX_MANIFOLD_POINTS as i32);
        near(manifold.normal.y, ONE, EIGHT_STEPS);
        let mut names: Vec<u32> = manifold.points[..MAX_MANIFOLD_POINTS]
            .iter()
            .map(|contact| make_feature_id(contact.pair))
            .collect();
        for contact in &manifold.points[..MAX_MANIFOLD_POINTS] {
            assert_eq!(flip_pair(flip_pair(contact.pair)), contact.pair);
        }
        names.sort();
        names
    };
    let by_a = names(SeparatingFeature::ManualFaceAxisA);
    let by_b = names(SeparatingFeature::ManualFaceAxisB);
    let shared = by_a.iter().filter(|name| by_b.contains(name)).count();
    assert!(shared >= 2, "{by_a:x?} {by_b:x?}");
}

#[test]
fn the_incident_face_looks_against_the_reference_face() {
    let hull = cube(HALF).base;
    for tilt in [-0.3, -0.1, 0.1, 0.3] {
        let down = normalize(v(tilt, -1.0, 0.5 * tilt));
        for (corner, point) in get_hull_points(&hull).iter().enumerate() {
            if point.y > ZERO {
                let face = find_incident_face(&hull, down, corner as i32);
                let planes = get_hull_planes(&hull);
                assert_eq!(planes[face as usize].normal, VEC3_AXIS_Y);
            }
        }
    }
}

fn flat_points(places: &[(f64, f64)]) -> Vec<Point2D> {
    places
        .iter()
        .enumerate()
        .map(|(index, &(x, y))| Point2D {
            p: Vec2::new(r(x), r(y)),
            separation: ZERO,
            original_index: index as i32,
        })
        .collect()
}

fn outline(places: &[(f64, f64)]) -> Vec<Point2D> {
    let mut points = flat_points(places);
    let mut hull = vec![Point2D::default(); 2 * places.len()];
    let count = hull_2d(&mut points, places.len() as i32, &mut hull);
    hull.truncate(count as usize);
    hull
}

fn sorted_indices(hull: &[Point2D]) -> Vec<i32> {
    let mut indices: Vec<i32> = hull.iter().map(|point| point.original_index).collect();
    indices.sort();
    indices
}

fn area(hull: &[Point2D]) -> f64 {
    let place = |point: &Point2D| (to_f64(point.p.x), to_f64(point.p.y));
    hull.iter()
        .zip(hull.iter().cycle().skip(1))
        .map(|(a, b)| (place(a), place(b)))
        .map(|((ax, ay), (bx, by))| 0.5 * (ax * by - ay * bx))
        .sum()
}

#[test]
fn an_outline_drops_inner_doubled_and_in_line_points() {
    let square = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let inner = [(0.0, 0.0), (0.5, 0.25), (-0.3, 0.6), (0.1, -0.4)];
    let hull = outline(&[square, inner].concat());
    assert_eq!(sorted_indices(&hull), [0, 1, 2, 3]);
    assert!(area(&hull) > 0.0);

    let row: Vec<(f64, f64)> = (0..5).map(|x| (x as f64, 0.0)).collect();
    assert_eq!(outline(&row).len(), 2);
    assert_eq!(outline(&[(0.0, 0.0); 4]).len(), 1);

    let little = 0.1 * to_f64(linear_slop());
    let mut doubled = square.to_vec();
    doubled.push((-1.0 + little, -1.0 + little));
    assert_eq!(sorted_indices(&outline(&doubled)), [0, 1, 2, 3]);
}

#[test]
fn an_outline_does_not_depend_on_the_order() {
    let places = [
        (-2.0, -1.0),
        (0.0, -1.5),
        (2.0, -1.0),
        (2.5, 0.5),
        (1.0, 2.0),
        (-1.0, 1.8),
        (-2.5, 0.4),
        (0.2, 0.1),
    ];
    let order = [5, 2, 7, 0, 4, 6, 1, 3];
    assert_eq!(sorted_indices(&outline(&places)), [0, 1, 2, 3, 4, 5, 6]);
    let shuffled = outline(&order.map(|index: usize| places[index]));
    let mut found: Vec<usize> = shuffled
        .iter()
        .map(|point| order[point.original_index as usize])
        .collect();
    found.sort();
    assert_eq!(found, [0, 1, 2, 3, 4, 5, 6]);
}

#[test]
fn an_outline_of_twenty_points_is_cut_to_six() {
    let places: Vec<(f64, f64)> = (0..20)
        .map(|i| 2.0 * to_f64(PI) * i as f64 / 20.0)
        .map(|angle| (angle.cos(), angle.sin()))
        .collect();
    let mut hull = outline(&places);
    assert_eq!(hull.len(), 20);
    let count = simplify_hull_2d(&mut hull, 20, 6);
    assert_eq!(count, 6);
    assert!(area(&hull[..6]) > 0.0);
}

fn random_place(state: &mut u64, distance: Real) -> Transform {
    let mut part = || Real::from_raw(random_raw(state, -65536, 65536));
    let way = Vec3::new(part(), part(), part());
    let axis = Vec3::new(part(), part(), part());
    let angle = PI * part();
    exact(normalize(axis), angle, mul_sv(distance, normalize(way)))
}

fn random_capsule(state: &mut u64) -> Capsule {
    let mut between = |low, high| Real::from_raw(random_raw(state, low, high));
    let half = between(6554, 65536);
    let lean = between(-32768, 32768);
    Capsule {
        center1: Vec3::new(-half, lean, ZERO),
        center2: Vec3::new(half, -lean, lean),
        radius: between(3277, 32768),
    }
}

fn hash_manifold(hash: &mut Hash, manifold: &LocalManifold) -> i32 {
    let count = manifold.point_count;
    hash.whole(count as i64);
    if count > 0 {
        hash.vector(manifold.normal);
    }
    for contact in &manifold.points[..count as usize] {
        hash.vector(contact.point);
        hash.whole(contact.separation.raw());
        hash.whole(make_feature_id(contact.pair) as i64);
    }
    count
}

#[test]
fn every_build_gives_the_same_contacts() {
    let mut state = 0xC0117AC7;
    let mut hash = Hash::new();
    let mut counts = [0; 5];
    for _ in 0..4000 {
        let mut half = || Real::from_raw(random_raw(&mut state, 9830, 65536));
        let hulls = [0; 2].map(|_| make_box_hull(half(), half(), half()));
        let ball = Sphere {
            center: VEC3_ZERO,
            radius: half(),
        };
        let rods = [0; 2].map(|_| random_capsule(&mut state));
        let distance = Real::from_raw(random_raw(&mut state, 0, 98304));
        let place = random_place(&mut state, distance);
        let mut sat = SatCache::default();
        let mut simplexes = [SimplexCache::default(); 2];
        for step in 0..3 {
            let mut place = place;
            place.p.y += Real::from_raw(120 * step);
            let mut results = [LocalManifold::default(); 5];
            let [ball_on_rod, rod_on_rod, ball_on_box, rod_on_box, box_on_box] = &mut results;
            collide_capsule_and_sphere(ball_on_rod, 4, &rods[0], &ball, place);
            collide_capsules(rod_on_rod, 4, &rods[0], &rods[1], place);
            let [for_ball, for_rod] = &mut simplexes;
            let lower = &hulls[0].base;
            collide_hull_and_sphere(ball_on_box, 4, lower, &ball, place, for_ball);
            collide_hull_and_capsule(rod_on_box, 4, lower, &rods[1], place, for_rod);
            collide_hulls(box_on_box, 4, lower, &hulls[1].base, place, &mut sat);
            for (count, manifold) in counts.iter_mut().zip(&results) {
                *count += (hash_manifold(&mut hash, manifold) > 0) as i32;
            }
            hash.whole(sat.separation.raw());
            hash.bytes(&[sat.type_, sat.index_a, sat.index_b, sat.hit]);
        }
    }
    assert!(counts.iter().all(|count| *count > 2000), "{counts:?}");
    assert_eq!(hash.0, 0x38607f5a2490e0a4);
}

#[test]
fn every_build_gives_the_same_contacts_of_capsules_along_a_face() {
    let mut state = 77;
    let mut hash = Hash::new();
    for index in 0..10000 {
        let mut random = |low, high| Real::from_raw(random_raw(&mut state, low, high));
        let hull = turned_cube(HALF, VEC3_AXIS_Z, random(5000, 45000));
        let normal = get_hull_planes(&hull.base)[index % 6].normal;
        let size = random(20000, 60000);
        let along = Vec3::new(
            random(-1, 1) - size * normal.y,
            size * normal.x,
            random(-40000, 40000),
        );
        let middle = [0; 3].map(|_| random(-40000, 40000));
        let middle = Vec3::new(middle[0], middle[1], middle[2]);
        let rod = Capsule {
            center1: sub(middle, along),
            center2: add(middle, along),
            radius: fix!(0.05),
        };
        hash_manifold(&mut hash, &meet_capsule(&hull, &rod));
    }
    assert_eq!(hash.0, 0x68d59c509802009d);
}

#[test]
fn a_long_capsule_deep_in_a_long_box_always_touches() {
    let mut state = 0x10C6;
    for _ in 0..20000 {
        let half = Real::from_raw(random_raw(&mut state, 65536, 6553600));
        let hull = make_box_hull(half, HALF, HALF);
        let reach = Real::from_raw(random_raw(&mut state, 65536, 6553600));
        let rod = Capsule {
            center1: Vec3::new(-reach, ZERO, ZERO),
            center2: Vec3::new(reach, ZERO, ZERO),
            radius: fix!(0.1),
        };
        let place = random_place(&mut state, fix!(0.4));
        let mut manifold = LocalManifold::default();
        let cache = &mut SimplexCache::default();
        collide_hull_and_capsule(&mut manifold, 4, &hull.base, &rod, place, cache);
        assert!(manifold.point_count > 0);
        assert!(deepest(&manifold) < ZERO);
    }
}
