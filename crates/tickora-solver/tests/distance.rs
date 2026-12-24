mod common;

use common::{random_raw, to_f64};
use tickora_solver::distance::{
    CastOutput, DistanceInput, DistanceOutput, ShapeCastPairInput, ShapeProxy, Simplex,
    SimplexCache, Sweep, ToiInput, ToiOutput, ToiState, compute_proxy_aabb, get_point_support,
    get_proxy_support, get_sweep_transform, make_local_proxy, make_proxy, shape_cast,
    shape_distance, time_of_impact,
};
use tickora_solver::fix;
use tickora_solver::hull::make_box_hull;
use tickora_solver::math_functions::{
    QUAT_IDENTITY, Quat, TRANSFORM_IDENTITY, Transform, VEC3_AXIS_Z, VEC3_ZERO, Vec3, add,
    distance, dot, inv_transform_point, is_normalized, length_squared, make_quat_from_axis_angle,
    mul_sv, normalize_quat, scalar_triple_product, segment_distance, sub, transform_point,
};
use tickora_solver::real::Real;

const MOST_ROOT_ITERATIONS: i32 = 50;
const SLOP: Real = fix!(0.005);
const EIGHT_STEPS: Real = Real::from_raw(8);
const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

struct Hash(u64);

impl Hash {
    fn new() -> Hash {
        Hash(FNV_OFFSET)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(FNV_PRIME);
        }
    }

    fn whole(&mut self, value: i64) {
        self.bytes(&value.to_le_bytes());
    }

    fn vector(&mut self, value: Vec3) {
        for part in [value.x, value.y, value.z] {
            self.whole(part.raw());
        }
    }
}

type Point = [f64; 3];

fn point_f64(value: Vec3) -> Point {
    [to_f64(value.x), to_f64(value.y), to_f64(value.z)]
}

fn along(start: Point, amount: f64, direction: Point) -> Point {
    std::array::from_fn(|i| start[i] + amount * direction[i])
}

fn minus(a: Point, b: Point) -> Point {
    along(a, -1.0, b)
}

fn dot_f64(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length_f64(a: Point) -> f64 {
    dot_f64(a, a).sqrt()
}

fn largest_gap(a: Point, b: Point) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f64::max)
}

fn distance_to_box(point: Point, half: Point) -> f64 {
    length_f64(std::array::from_fn(|i| (point[i].abs() - half[i]).max(0.0)))
}

fn random_point(state: &mut u64, limit: i64) -> Vec3 {
    let x = random_raw(state, -limit, limit);
    let y = random_raw(state, -limit, limit);
    let z = random_raw(state, -limit, limit);
    raw_vec3(x, y, z)
}

fn raw_vec3(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Real::from_raw(x), Real::from_raw(y), Real::from_raw(z))
}

#[track_caller]
fn assert_small(value: Real, tolerance: Real) {
    assert!(value.abs() <= tolerance, "{value:?} above {tolerance:?}");
}

fn moved_to(p: Vec3) -> Transform {
    Transform {
        p,
        q: QUAT_IDENTITY,
    }
}

fn square() -> ShapeProxy {
    let one = Real::ONE;
    make_proxy(
        &[
            Vec3::new(-one, -one, Real::ZERO),
            Vec3::new(one, -one, Real::ZERO),
            Vec3::new(one, one, Real::ZERO),
            Vec3::new(-one, one, Real::ZERO),
        ],
        Real::ZERO,
    )
}

fn upright_segment(x: Real) -> ShapeProxy {
    make_proxy(
        &[
            Vec3::new(x, -Real::ONE, Real::ZERO),
            Vec3::new(x, Real::ONE, Real::ZERO),
        ],
        Real::ZERO,
    )
}

fn measure(input: &DistanceInput) -> DistanceOutput {
    shape_distance(input, &mut SimplexCache::default(), None)
}

#[test]
fn the_furthest_point_matches_the_stored_result() {
    let tolerance = 4.0 / 65536.0;
    let mut state = 0x5EED0001;
    let mut hash = Hash::new();
    let mut clear_winners = 0;
    for _ in 0..1000 {
        let count = 1 + (state % 32) as usize;
        let points: Vec<Vec3> = (0..count)
            .map(|_| random_point(&mut state, 262144))
            .collect();
        let axis = random_point(&mut state, 65536);
        if axis == VEC3_ZERO {
            continue;
        }
        let found = get_proxy_support(&make_proxy(&points, Real::ZERO), axis);
        assert_eq!(found, get_point_support(&points, axis));

        let reach: Vec<f64> = points
            .iter()
            .map(|&point| dot_f64(point_f64(point), point_f64(axis)))
            .collect();
        let mut best = 0;
        for index in 1..count {
            if reach[index] > reach[best] {
                best = index;
            }
        }
        let second = (0..count)
            .filter(|&index| index != best)
            .map(|index| reach[index])
            .fold(f64::NEG_INFINITY, f64::max);
        if reach[best] - second > tolerance {
            clear_winners += 1;
            assert_eq!(found as usize, best);
        } else {
            assert!(reach[best] - reach[found as usize] <= tolerance);
        }
        hash.whole(found as i64);
    }
    assert!(clear_winners >= 900);
    assert_eq!(hash.0, 0x4c95c48c555a9369);
}

#[test]
fn a_ball_beside_a_box_matches_the_stored_result() {
    let mut state = 0x5EED0002;
    let mut hash = Hash::new();
    let mut accepted = 0;
    while accepted < 256 {
        let half: [i64; 3] = std::array::from_fn(|_| random_raw(&mut state, 6553, 131072));
        let radius = Real::from_raw(random_raw(&mut state, 3276, 32768));
        let centre = random_point(&mut state, 262144);
        let corners: [Vec3; 8] = std::array::from_fn(|i| {
            let side = |bit: usize| if i & bit != 0 { 1 } else { -1 };
            raw_vec3(side(1) * half[0], side(2) * half[1], side(4) * half[2])
        });
        let output = measure(&DistanceInput {
            proxy_a: make_proxy(&corners, Real::ZERO),
            proxy_b: make_proxy(&[VEC3_ZERO], radius),
            transform: moved_to(centre),
            use_radii: true,
        });

        let half = half.map(|raw| raw as f64 / 65536.0);
        let from = point_f64(centre);
        let on_box = std::array::from_fn(|i| from[i].clamp(-half[i], half[i]));
        let gap = minus(from, on_box);
        let core = length_f64(gap);
        let expected = core - to_f64(radius);
        if expected < 0.01 {
            continue;
        }
        let normal = gap.map(|part| part / core);
        assert!((to_f64(output.distance) - expected).abs() <= 2e-4);
        assert!(largest_gap(point_f64(output.point_a), on_box) <= 2e-4);
        let on_ball = along(from, -to_f64(radius), normal);
        assert!(largest_gap(point_f64(output.point_b), on_ball) <= 2e-4);
        assert!(largest_gap(point_f64(output.normal), normal) <= 1e-3);

        hash.whole(output.distance.raw());
        hash.vector(output.point_a);
        hash.vector(output.point_b);
        hash.vector(output.normal);
        hash.bytes(&output.iterations.to_le_bytes());
        accepted += 1;
    }
    assert_eq!(hash.0, 0xfcae1d0ac36fc733);
}

fn closest_on_segments(p1: Point, q1: Point, p2: Point, q2: Point) -> (Point, Point) {
    let d1 = minus(q1, p1);
    let d2 = minus(q2, p2);
    let r = minus(p1, p2);
    let a = dot_f64(d1, d1);
    let e = dot_f64(d2, d2);
    let f = dot_f64(d2, r);
    let c = dot_f64(d1, r);
    let b = dot_f64(d1, d2);
    let denominator = a * e - b * b;
    let mut s = if denominator != 0.0 {
        ((b * f - c * e) / denominator).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut t = (b * s + f) / e;
    if t < 0.0 {
        t = 0.0;
        s = (-c / a).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a).clamp(0.0, 1.0);
    }
    (along(p1, s, d1), along(p2, t, d2))
}

#[test]
fn two_capsules_apart_match_the_stored_result() {
    let mut state = 0x5EED0003;
    let mut hash = Hash::new();
    let mut accepted = 0;
    while accepted < 256 {
        let mut raws = [[0; 3]; 4];
        for axis in 0..3 {
            for end in &mut raws {
                end[axis] = random_raw(&mut state, -131072, 131072);
            }
        }
        let radius_a = Real::from_raw(random_raw(&mut state, 3277, 19660));
        let radius_b = Real::from_raw(random_raw(&mut state, 3277, 19660));
        let ends = raws.map(|[x, y, z]| raw_vec3(x, y, z));
        let [p1, q1, p2, q2] = ends.map(point_f64);
        let (along_a, along_b) = (minus(q1, p1), minus(q2, p2));
        let lengths = length_f64(along_a) * length_f64(along_b);
        if length_f64(along_a) < 0.05 || length_f64(along_b) < 0.05 {
            continue;
        }
        let (on_a, on_b) = closest_on_segments(p1, q1, p2, q2);
        let gap = minus(on_b, on_a);
        let core = length_f64(gap);
        let expected = core - to_f64(radius_a) - to_f64(radius_b);
        if expected < 0.01 {
            continue;
        }
        let output = measure(&DistanceInput {
            proxy_a: make_proxy(&ends[..2], radius_a),
            proxy_b: make_proxy(&ends[2..], radius_b),
            transform: TRANSFORM_IDENTITY,
            use_radii: true,
        });
        assert!((to_f64(output.distance) - expected).abs() <= 2e-4);
        let turned = [
            along_a[1] * along_b[2] - along_a[2] * along_b[1],
            along_a[2] * along_b[0] - along_a[0] * along_b[2],
            along_a[0] * along_b[1] - along_a[1] * along_b[0],
        ];
        if length_f64(turned) / lengths > 0.1 {
            let normal = gap.map(|part| part / core);
            let surface_a = along(on_a, to_f64(radius_a), normal);
            let surface_b = along(on_b, -to_f64(radius_b), normal);
            assert!(largest_gap(point_f64(output.point_a), surface_a) <= 5e-4);
            assert!(largest_gap(point_f64(output.point_b), surface_b) <= 5e-4);
        }
        hash.whole(output.distance.raw());
        hash.vector(output.point_a);
        hash.vector(output.point_b);
        hash.whole(output.iterations as i64);
        accepted += 1;
    }
    assert_eq!(hash.0, 0x772f2ce5bb02c4a8);
}

fn hash_cast(hash: &mut Hash, output: &CastOutput) {
    hash.whole(output.hit as i64);
    hash.whole(output.fraction.raw());
    hash.vector(output.normal);
    hash.vector(output.point);
    hash.whole(output.iterations as i64);
}

fn scaled_way(from: Vec3, to: Vec3, scale: i64) -> Vec3 {
    mul_sv(Real::from_raw(scale), sub(to, from))
}

fn core_target(total_radius: f64) -> f64 {
    let slop = to_f64(SLOP);
    slop.max(total_radius - slop)
}

fn core_tolerance() -> f64 {
    0.25 * to_f64(SLOP) + 2e-4
}

fn cast_balls_at_balls(hash: &mut Hash) {
    let mut state = 0x5EED0004;
    let mut accepted = 0;
    while accepted < 128 {
        let radius_a = random_raw(&mut state, 3277, 32768);
        let radius_b = random_raw(&mut state, 3277, 32768);
        let start = random_point(&mut state, 196608);
        let from = point_f64(start);
        let total = (radius_a + radius_b) as f64 / 65536.0;
        if length_f64(from) <= total + 0.1 {
            continue;
        }
        let aim = random_point(&mut state, (radius_a + radius_b) * 3 / 10);
        let scale = random_raw(&mut state, 78643, 131072);
        let translation = scaled_way(start, aim, scale);
        let way = point_f64(translation);
        let target = core_target(total);
        let a = dot_f64(way, way);
        let b = 2.0 * dot_f64(from, way);
        let c = dot_f64(from, from) - target * target;
        let discriminant = b * b - 4.0 * a * c;
        if a <= 0.0 || discriminant < 0.0 {
            continue;
        }
        let root = discriminant.sqrt();
        let first = [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)]
            .into_iter()
            .filter(|time| (0.0..=1.0).contains(time))
            .fold(2.0, f64::min);
        if first > 1.0 {
            continue;
        }
        let place = along(from, first, way);
        let normal = place.map(|part| part / length_f64(place));
        let output = shape_cast(&ShapeCastPairInput {
            proxy_a: make_proxy(&[VEC3_ZERO], Real::from_raw(radius_a)),
            proxy_b: make_proxy(&[VEC3_ZERO], Real::from_raw(radius_b)),
            transform: moved_to(start),
            translation_b: translation,
            max_fraction: Real::ONE,
            can_encroach: false,
        });
        assert!(output.hit);
        let stopped = along(from, to_f64(output.fraction), way);
        assert!((length_f64(stopped) - target).abs() <= core_tolerance());
        assert!(largest_gap(point_f64(output.normal), normal) <= 2e-3);
        hash_cast(hash, &output);
        accepted += 1;
    }
}

struct FallOntoBox {
    half: [i64; 3],
    radius: Real,
    start: Vec3,
    translation: Vec3,
}

impl FallOntoBox {
    fn half_f64(&self) -> Point {
        self.half.map(|raw| raw as f64 / 65536.0)
    }

    fn target(&self) -> f64 {
        core_target(to_f64(self.radius))
    }

    fn time_of_contact(&self) -> Option<f64> {
        let (from, way) = (point_f64(self.start), point_f64(self.translation));
        let half = self.half_f64();
        if way[1] >= 0.0 {
            return None;
        }
        let time = (from[1] - half[1] - self.target()) / -way[1];
        let place = along(from, time, way);
        let above = place[0].abs() <= half[0] && place[2].abs() <= half[2];
        ((0.0..=1.0).contains(&time) && above).then_some(time)
    }

    fn miss_of_target_at(&self, fraction: Real) -> f64 {
        let (from, way) = (point_f64(self.start), point_f64(self.translation));
        let stopped = along(from, to_f64(fraction), way);
        (distance_to_box(stopped, self.half_f64()) - self.target()).abs()
    }

    fn corners(&self, sign_of_first: i64) -> ShapeProxy {
        let corners: [Vec3; 8] = std::array::from_fn(|i| {
            let side = |bit: usize| {
                if i & bit == 0 {
                    sign_of_first
                } else {
                    -sign_of_first
                }
            };
            raw_vec3(
                side(4) * self.half[0],
                side(2) * self.half[1],
                side(1) * self.half[2],
            )
        });
        make_proxy(&corners, Real::ZERO)
    }
}

fn random_fall(state: &mut u64, scales: [i64; 2]) -> FallOntoBox {
    let half: [i64; 3] = std::array::from_fn(|_| random_raw(state, 13107, 131072));
    let radius = Real::from_raw(random_raw(state, 3277, 32768));
    let reach = [half[0] * 4 / 5, half[2] * 4 / 5];
    let aim_x = random_raw(state, -reach[0], reach[0]);
    let aim_z = random_raw(state, -reach[1], reach[1]);
    let height = random_raw(state, 13107, 131072);
    let spread = height * 3 / 10;
    let offset_x = random_raw(state, -spread, spread);
    let offset_z = random_raw(state, -spread, spread);
    let scale = random_raw(state, scales[0], scales[1]);
    let aim = raw_vec3(aim_x, half[1], aim_z);
    let start = add(aim, raw_vec3(offset_x, height, offset_z));
    FallOntoBox {
        half,
        radius,
        start,
        translation: scaled_way(start, aim, scale),
    }
}

fn cast_balls_at_boxes(hash: &mut Hash) {
    let mut state = 0x5EED0005;
    let mut accepted = 0;
    while accepted < 128 {
        let fall = random_fall(&mut state, [72090, 98304]);
        if fall.time_of_contact().is_none() {
            continue;
        }
        let output = shape_cast(&ShapeCastPairInput {
            proxy_a: fall.corners(1),
            proxy_b: make_proxy(&[VEC3_ZERO], fall.radius),
            transform: moved_to(fall.start),
            translation_b: fall.translation,
            max_fraction: Real::ONE,
            can_encroach: false,
        });
        assert!(output.hit);
        assert!(fall.miss_of_target_at(output.fraction) <= core_tolerance());
        assert!(largest_gap(point_f64(output.normal), [0.0, 1.0, 0.0]) <= 2e-3);
        hash_cast(hash, &output);
        accepted += 1;
    }
}

#[test]
fn moving_balls_match_the_stored_result() {
    let mut hash = Hash::new();
    cast_balls_at_balls(&mut hash);
    cast_balls_at_boxes(&mut hash);
    assert_eq!(hash.0, 0x9d9b9e1c2c2f9d12);
}

fn hash_impact(hash: &mut Hash, output: &ToiOutput) {
    hash.whole(output.state as i64);
    hash.whole(output.fraction.raw());
    hash.whole(output.distance.raw());
    hash.vector(output.point);
    hash.vector(output.normal);
}

fn impact_of(fall: &FallOntoBox) -> ToiOutput {
    time_of_impact(&ToiInput {
        proxy_a: fall.corners(-1),
        proxy_b: make_proxy(&[VEC3_ZERO], fall.radius),
        sweep_a: Sweep::default(),
        sweep_b: Sweep {
            c1: fall.start,
            c2: add(fall.start, fall.translation),
            ..Sweep::default()
        },
        max_fraction: Real::ONE,
    })
}

#[test]
fn times_of_impact_match_the_stored_result() {
    let mut hash = Hash::new();
    let mut state = 0x5EED0006;
    let mut hits = 0;
    while hits < 128 {
        let fall = random_fall(&mut state, [72090, 98304]);
        if fall.time_of_contact().is_none() {
            continue;
        }
        let output = impact_of(&fall);
        hash_impact(&mut hash, &output);
        assert_eq!(output.state, ToiState::Hit);
        assert!(fall.miss_of_target_at(output.fraction) <= core_tolerance());
        hits += 1;
    }
    let mut state = 0x5EED0007;
    let mut misses = 0;
    while misses < 64 {
        let fall = random_fall(&mut state, [19661, 39322]);
        let end = point_f64(add(fall.start, fall.translation));
        if distance_to_box(end, fall.half_f64()) < fall.target() + 0.05 {
            continue;
        }
        let output = impact_of(&fall);
        hash_impact(&mut hash, &output);
        assert_eq!(output.state, ToiState::Separated);
        assert_eq!(output.fraction, Real::ONE);
        misses += 1;
    }
    assert_eq!(hash.0, 0x4dc971821b379a21);
}

#[test]
fn two_segments_find_their_closest_points() {
    let one = Real::ONE;
    let result = segment_distance(
        Vec3::new(-one, -one, Real::ZERO),
        Vec3::new(-one, one, Real::ZERO),
        Vec3::new(fix!(2.0), Real::ZERO, Real::ZERO),
        Vec3::new(one, Real::ZERO, Real::ZERO),
    );
    assert_small(result.fraction1 - Real::HALF, EIGHT_STEPS);
    assert_small(result.fraction2 - one, EIGHT_STEPS);
    let expected_a = Vec3::new(-one, Real::ZERO, Real::ZERO);
    let expected_b = Vec3::new(one, Real::ZERO, Real::ZERO);
    assert_small(distance(result.point1, expected_a), EIGHT_STEPS);
    assert_small(distance(result.point2, expected_b), EIGHT_STEPS);
}

#[test]
fn a_square_and_a_segment_keep_their_distance() {
    let input = DistanceInput {
        proxy_a: square(),
        proxy_b: upright_segment(fix!(2.0)),
        transform: TRANSFORM_IDENTITY,
        use_radii: false,
    };
    assert_small(measure(&input).distance - Real::ONE, EIGHT_STEPS);
}

#[test]
fn a_point_over_a_very_long_edge_finds_its_foot() {
    for metres in [128, 256, 257, 512, 1024] {
        let length = Real::from_int(metres);
        let point = Vec3::new(fix!(4.0) + length / fix!(4.0), fix!(6.0), Real::ZERO);
        let input = DistanceInput {
            proxy_a: make_proxy(
                &[
                    Vec3::new(fix!(3.0), fix!(4.0), Real::ZERO),
                    Vec3::new(fix!(3.0) + length, fix!(4.0), Real::ZERO),
                ],
                Real::ZERO,
            ),
            proxy_b: make_proxy(&[point], Real::ZERO),
            transform: TRANSFORM_IDENTITY,
            use_radii: false,
        };
        let mut cache = SimplexCache::default();
        for _ in 0..2 {
            let output = shape_distance(&input, &mut cache, None);
            assert_small(output.distance - fix!(2.0), fix!(0.001));
            assert_small(output.point_a.x - point.x, Real::from_raw(metres + 2));
            assert_small(output.point_a.y - fix!(4.0), Real::from_raw(2));
            assert_small(output.point_b.x - point.x, Real::from_raw(2));
            assert_small(output.point_b.y - point.y, Real::from_raw(2));
        }
    }
}

#[test]
fn a_point_close_to_a_face_reaches_the_face() {
    let hull = make_box_hull(
        Real::from_raw(50405),
        Real::from_raw(13881),
        Real::from_raw(82776),
    );
    let input = DistanceInput {
        proxy_a: make_proxy(&hull.box_points, Real::ZERO),
        proxy_b: make_proxy(&[raw_vec3(-56397, -13760, 81479)], Real::ZERO),
        transform: TRANSFORM_IDENTITY,
        use_radii: false,
    };
    let output = measure(&input);
    let foot = sub(output.point_a, raw_vec3(-50405, -13760, 81479));
    for part in [foot.x, foot.y, foot.z, output.distance - raw_real(5992)] {
        assert_small(part, raw_real(13));
    }
    let normal = add(output.normal, Vec3::new(Real::ONE, Real::ZERO, Real::ZERO));
    for part in [normal.x, normal.y, normal.z] {
        assert_small(part, raw_real(66));
    }
}

fn raw_real(value: i64) -> Real {
    Real::from_raw(value)
}

#[test]
fn a_remembered_simplex_with_equal_points_is_forgotten() {
    let mut state = common::SEED;
    let mut tried = 0;
    while tried < 20 {
        let [a, b, c] = std::array::from_fn(|_| random_point(&mut state, 2_000_000));
        let volume = scalar_triple_product(sub(b, a), sub(c, a), sub(b, a));
        let metric = volume / fix!(6.0);
        if metric < Real::EPSILON {
            continue;
        }
        let input = DistanceInput {
            proxy_a: make_proxy(&[VEC3_ZERO], Real::ZERO),
            proxy_b: make_proxy(&[a, b, c, b], Real::ZERO),
            transform: TRANSFORM_IDENTITY,
            use_radii: false,
        };
        let mut cache = SimplexCache {
            metric,
            count: 4,
            index_a: [0; 4],
            index_b: [0, 1, 2, 3],
        };
        let mut steps = [Simplex::default(); 1];
        let output = shape_distance(&input, &mut cache, Some(&mut steps));
        assert_eq!(steps[0].count, 1);
        let fresh = measure(&input);
        assert_eq!(output.distance, fresh.distance);
        assert_eq!(output.normal, fresh.normal);
        assert_eq!(output.point_b, fresh.point_b);
        tried += 1;
    }
}

fn encroaching_cast(gap: Real, translation_b: Vec3) -> ShapeCastPairInput {
    ShapeCastPairInput {
        proxy_a: square(),
        proxy_b: upright_segment(Real::ONE + gap),
        transform: TRANSFORM_IDENTITY,
        translation_b,
        max_fraction: Real::ONE,
        can_encroach: true,
    }
}

fn two_millimetres() -> Real {
    fix!(1.002) - Real::ONE
}

fn five_millimetres() -> Real {
    fix!(1.005) - Real::ONE
}

fn sideways(x: Real, y: Real) -> Vec3 {
    Vec3::new(x, y, Real::ZERO)
}

#[test]
fn a_segment_moving_at_a_square_stops_at_its_side() {
    let input = ShapeCastPairInput {
        can_encroach: false,
        ..encroaching_cast(Real::ONE, sideways(-fix!(2.0), Real::ZERO))
    };
    let output = shape_cast(&input);
    assert!(output.hit);
    assert_small(output.fraction - Real::HALF, fix!(0.005));
    assert_eq!(output.triangle_index, -1);
}

#[test]
fn a_shape_almost_touching_may_leave_or_slide() {
    let away = encroaching_cast(two_millimetres(), sideways(Real::ONE, Real::ZERO));
    assert!(!shape_cast(&away).hit);
    let slide = encroaching_cast(two_millimetres(), sideways(Real::ZERO, fix!(2.0)));
    assert!(!shape_cast(&slide).hit);
    let graze = encroaching_cast(five_millimetres(), sideways(-fix!(0.001), fix!(2.0)));
    assert!(!shape_cast(&graze).hit);
}

#[test]
fn a_shape_almost_touching_closes_the_gap_to_half_a_slop() {
    let closing = encroaching_cast(two_millimetres(), sideways(-Real::ONE, Real::ZERO));
    let output = shape_cast(&closing);
    assert!(output.hit);
    assert_small(output.fraction, EIGHT_STEPS);
    assert_small(output.normal.x - Real::ONE, fix!(0.001));

    let mut graded = encroaching_cast(five_millimetres(), sideways(-Real::ONE, Real::ZERO));
    let output = shape_cast(&graded);
    assert!(output.hit);
    assert_eq!(output.fraction.raw(), 164);
    assert_small(output.normal.x - Real::ONE, fix!(0.001));
    assert_small(output.point.x - Real::ONE, EIGHT_STEPS);

    graded.max_fraction = fix!(0.002);
    assert!(!shape_cast(&graded).hit);
    graded.max_fraction = fix!(0.003);
    assert_eq!(shape_cast(&graded).fraction.raw(), 164);
}

#[test]
fn a_cast_that_starts_too_close_reports_a_hit_at_once() {
    let mut touching = encroaching_cast(two_millimetres(), sideways(Real::ONE, Real::ZERO));
    touching.can_encroach = false;
    let output = shape_cast(&touching);
    assert!(output.hit);
    assert_eq!(output.fraction, Real::ZERO);

    let overlapped = encroaching_cast(-Real::HALF, sideways(Real::ONE, Real::ZERO));
    assert!(shape_cast(&overlapped).hit);
}

#[test]
fn a_segment_swept_at_a_square_hits_halfway() {
    let input = ToiInput {
        proxy_a: square(),
        proxy_b: upright_segment(fix!(2.0)),
        sweep_a: Sweep::default(),
        sweep_b: Sweep {
            c2: sideways(-fix!(2.0), Real::ZERO),
            ..Sweep::default()
        },
        max_fraction: Real::ONE,
    };
    let output = time_of_impact(&input);
    assert_eq!(output.state, ToiState::Hit);
    assert_small(output.fraction - Real::HALF, fix!(0.005));
}

#[test]
fn a_local_proxy_and_its_bounds_follow_the_transform() {
    let transform = Transform {
        p: Vec3::new(fix!(3.0), -fix!(2.0), fix!(5.0)),
        q: make_quat_from_axis_angle(VEC3_AXIS_Z, fix!(0.7)),
    };
    let mut proxy = square();
    proxy.radius = fix!(0.25);
    let local = make_local_proxy(&proxy, transform);
    assert_eq!((local.count, local.radius), (4, proxy.radius));
    for index in 0..4 {
        let expected = inv_transform_point(transform, proxy.points[index]);
        assert_small(distance(local.points[index], expected), EIGHT_STEPS);
        let back = transform_point(transform, local.points[index]);
        assert_small(distance(back, proxy.points[index]), EIGHT_STEPS);
    }
    let bounds = compute_proxy_aabb(&proxy);
    let reach = Vec3::new(fix!(1.25), fix!(1.25), fix!(0.25));
    assert_eq!(bounds.upper_bound, reach);
    assert_eq!(bounds.lower_bound, sub(VEC3_ZERO, reach));
}

#[test]
fn a_sweep_turns_about_the_centre_of_mass() {
    let local_center = Vec3::new(Real::ONE, Real::ZERO, Real::ZERO);
    let sweep = Sweep {
        local_center,
        c1: Vec3::new(fix!(2.0), Real::ZERO, Real::ZERO),
        c2: Vec3::new(fix!(4.0), fix!(2.0), Real::ZERO),
        q1: QUAT_IDENTITY,
        q2: make_quat_from_axis_angle(VEC3_AXIS_Z, fix!(1.0)),
    };
    for (time, x, y) in [
        (Real::ZERO, 2.0, 0.0),
        (Real::HALF, 3.0, 1.0),
        (Real::ONE, 4.0, 2.0),
    ] {
        let centre = transform_point(get_sweep_transform(&sweep, time), local_center);
        assert!(largest_gap(point_f64(centre), [x, y, 0.0]) < 1e-3);
    }
}

fn rod(half_length: Real) -> ShapeProxy {
    make_proxy(
        &[
            Vec3::new(-half_length, Real::ZERO, Real::ZERO),
            Vec3::new(half_length, Real::ZERO, Real::ZERO),
        ],
        fix!(0.05),
    )
}

#[test]
fn a_spinning_rod_meets_a_crossed_rod_and_a_box_from_either_side() {
    let boxed = make_proxy(
        &make_box_hull(fix!(0.5), fix!(0.5), fix!(0.5)).box_points,
        Real::ZERO,
    );
    let still = Sweep {
        q1: make_quat_from_axis_angle(VEC3_AXIS_Z, fix!(1.2)),
        q2: make_quat_from_axis_angle(VEC3_AXIS_Z, fix!(1.2)),
        ..Sweep::default()
    };
    let falling = Sweep {
        c1: Vec3::new(fix!(0.1), Real::ZERO, fix!(2.0)),
        c2: Vec3::new(fix!(0.1), Real::ZERO, -fix!(2.0)),
        q1: QUAT_IDENTITY,
        q2: make_quat_from_axis_angle(Vec3::new(Real::ZERO, Real::ONE, Real::ZERO), fix!(0.4)),
        ..Sweep::default()
    };
    for target in [rod(fix!(1.0)), boxed] {
        let rod = rod(fix!(0.8));
        let first = time_of_impact(&ToiInput {
            proxy_a: target,
            proxy_b: rod,
            sweep_a: still,
            sweep_b: falling,
            max_fraction: Real::ONE,
        });
        let second = time_of_impact(&ToiInput {
            proxy_a: rod,
            proxy_b: target,
            sweep_a: falling,
            sweep_b: still,
            max_fraction: Real::ONE,
        });
        for output in [first, second] {
            assert_eq!(output.state, ToiState::Hit);
        }
        assert!((to_f64(first.fraction) - to_f64(second.fraction)).abs() < 1e-3);
        let at_impact = DistanceInput {
            proxy_a: target,
            proxy_b: make_proxy(
                &rod.points[..2]
                    .iter()
                    .map(|&point| {
                        transform_point(get_sweep_transform(&falling, first.fraction), point)
                    })
                    .map(|point| {
                        inv_transform_point(get_sweep_transform(&still, Real::ZERO), point)
                    })
                    .collect::<Vec<_>>(),
                rod.radius,
            ),
            transform: TRANSFORM_IDENTITY,
            use_radii: false,
        };
        let core = to_f64(measure(&at_impact).distance);
        let target_core = core_target(to_f64(target.radius + rod.radius));
        assert!((core - target_core).abs() <= core_tolerance() + 2e-4);
        assert!(is_normalized(first.normal));
        assert!(dot(first.normal, second.normal) < -fix!(0.99));
    }
}

#[test]
fn shapes_that_overlap_have_no_distance_and_no_normal() {
    let hull = make_box_hull(fix!(0.5), fix!(0.5), fix!(0.5));
    let input = DistanceInput {
        proxy_a: make_proxy(&hull.box_points, Real::ZERO),
        proxy_b: make_proxy(&hull.box_points, Real::ZERO),
        transform: moved_to(Vec3::new(fix!(0.3), fix!(0.2), fix!(0.1))),
        use_radii: false,
    };
    let output = measure(&input);
    assert_eq!((output.distance, output.normal), (Real::ZERO, VEC3_ZERO));
    assert_eq!(output.point_a, output.point_b);
    let sweep_b = Sweep {
        c1: input.transform.p,
        c2: input.transform.p,
        ..Sweep::default()
    };
    let impact = time_of_impact(&ToiInput {
        proxy_a: input.proxy_a,
        proxy_b: input.proxy_b,
        sweep_a: Sweep::default(),
        sweep_b,
        max_fraction: Real::ONE,
    });
    assert_eq!(impact.state, ToiState::Overlapped);
    assert_eq!(impact.fraction, Real::ZERO);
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
    assert!((output.distance.raw() - 349).abs() <= 0);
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

struct TurnToFlat {
    halves: [Vec3; 2],
    turn: Quat,
    places: [Vec3; 2],
}

fn impact_while_turning_flat(case: &TurnToFlat) -> ToiOutput {
    let [proxy_a, proxy_b] = case.halves.map(|half| {
        let hull = make_box_hull(half.x, half.y, half.z);
        make_proxy(&hull.box_points, Real::ZERO)
    });
    time_of_impact(&ToiInput {
        proxy_a,
        proxy_b,
        sweep_a: Sweep::default(),
        sweep_b: Sweep {
            c1: case.places[0],
            c2: case.places[1],
            q1: case.turn,
            ..Sweep::default()
        },
        max_fraction: Real::ONE,
    })
}

#[test]
fn boxes_whose_edges_end_parallel_have_a_time_of_impact() {
    let case = TurnToFlat {
        halves: [
            raw_vec3(128343, 112061, 174590),
            raw_vec3(56250, 153980, 171796),
        ],
        turn: Quat {
            v: raw_vec3(-11811, -40118, 33436),
            s: Real::from_raw(37788),
        },
        places: [
            raw_vec3(389127, -369174, 231913),
            raw_vec3(85945, 187202, -177087),
        ],
    };
    let output = impact_while_turning_flat(&case);
    assert_eq!(output.state, ToiState::Hit);
    assert_eq!(output.fraction, Real::from_raw(17053));
    assert_eq!(output.point, raw_vec3(128377, -112219, 127934));
    assert_eq!(output.normal, raw_vec3(14058, -64010, 0));
}

#[test]
fn a_time_rounded_past_the_end_does_not_stop_the_search() {
    let case = TurnToFlat {
        halves: [
            raw_vec3(16935, 47686, 11231),
            raw_vec3(158666, 129649, 60426),
        ],
        turn: Quat {
            v: raw_vec3(25836, -44892, -27130),
            s: Real::from_raw(29598),
        },
        places: [
            raw_vec3(-196927, 121866, -99959),
            raw_vec3(-142423, 103700, -25700),
        ],
    };
    let output = impact_while_turning_flat(&case);
    assert_eq!(output.state, ToiState::Failed);
    assert_eq!(output.fraction, Real::from_raw(30513));
    assert_eq!(output.root_iterations, 265);
}

fn random_vec3(state: &mut u64, low: i64, high: i64) -> Vec3 {
    let [x, y, z] = std::array::from_fn(|_| random_raw(state, low, high));
    raw_vec3(x, y, z)
}

#[test]
fn boxes_that_turn_flat_meet_at_the_same_time_in_every_build() {
    let mut state = 0x5EED0011;
    let mut hash = Hash::new();
    for _ in 0..20000 {
        let halves = [0; 2].map(|_| random_vec3(&mut state, 3277, 262144));
        let turn = normalize_quat(Quat {
            v: random_vec3(&mut state, -65536, 65536),
            s: Real::from_raw(random_raw(&mut state, -65536, 65536)),
        });
        let places = [0; 2].map(|_| random_vec3(&mut state, -393216, 393216));
        let case = TurnToFlat {
            halves,
            turn,
            places,
        };
        hash_impact(&mut hash, &impact_while_turning_flat(&case));
    }
    assert_eq!(hash.0, 0x94f42b570dda50c);
}
