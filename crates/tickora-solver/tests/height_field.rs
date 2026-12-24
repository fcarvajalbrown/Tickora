mod common;
#[path = "common/shapes.rs"]
mod shapes;

use common::{SEED, random_raw, to_f64};
use shapes::{EIGHT_STEPS, near, near_vec, pill, placed, quarter_turn, r, small, v};
use std::path::PathBuf;
use tickora_solver::core;
use tickora_solver::distance::{
    self, CastOutput, DistanceInput, ShapeCastPairInput, ShapeProxy, SimplexCache, make_proxy,
    shape_distance,
};
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, PlaneResult, RayCastInput, ShapeCastInput};
use tickora_solver::height_field::{
    CONCAVE_EDGE1, CONCAVE_EDGE2, CONCAVE_EDGE3, HEIGHT_FIELD_DATA_SIZE, HEIGHT_FIELD_HOLE,
    HEIGHT_FIELD_VERSION, HeightFieldData, HeightFieldDef, INVERSE_CONCAVE_EDGE1,
    INVERSE_CONCAVE_EDGE2, INVERSE_CONCAVE_EDGE3, collide_mover_and_height_field,
    compute_height_field_aabb, convert_bytes_to_height_field, create_grid, create_height_field,
    create_wave, destroy_height_field, dump_height_data, get_height_field_compressed_heights,
    get_height_field_flags, get_height_field_material, get_height_field_material_indices,
    get_height_field_triangle, get_height_field_triangle_count, load_height_field,
    overlap_height_field, query_height_field, ray_cast_height_field, shape_cast_height_field,
};
use tickora_solver::math_functions::{
    Aabb, TRANSFORM_IDENTITY, Transform, VEC3_AXIS_X, VEC3_AXIS_Y, VEC3_ONE, VEC3_ZERO, Vec3,
    aabb_overlaps, add, cross, intersect_ray_triangle, inv_transform_point, max, min, mul_sv,
    normalize, signed_volume, sub, transform_point,
};
use tickora_solver::real::Real;

const ONE: Real = fix!(1.0);

fn flat_definition(count: i32, material_indices: Vec<u8>, clockwise: bool) -> HeightFieldDef {
    HeightFieldDef {
        heights: vec![Real::ZERO; (count * count) as usize],
        material_indices,
        scale: VEC3_ONE,
        count_x: count,
        count_z: count,
        global_minimum_height: fix!(-1.0),
        global_maximum_height: ONE,
        clockwise_winding: clockwise,
    }
}

fn flat_field(material_indices: Vec<u8>, clockwise: bool) -> HeightFieldData {
    create_height_field(&flat_definition(3, material_indices, clockwise))
}

fn wave_field() -> HeightFieldData {
    let scale = Vec3::new(fix!(2.0), fix!(1.5), fix!(2.0));
    create_wave(10, 10, scale, fix!(0.1), fix!(0.03333), false)
}

fn random_real(state: &mut u64, low: f64, high: f64) -> Real {
    Real::from_raw(random_raw(state, r(low).raw(), r(high).raw()))
}

fn random_vec(state: &mut u64, low: Vec3, high: Vec3) -> Vec3 {
    let mut within =
        |low: Real, high: Real| Real::from_raw(random_raw(state, low.raw(), high.raw()));
    Vec3::new(
        within(low.x, high.x),
        within(low.y, high.y),
        within(low.z, high.z),
    )
}

fn random_definition(state: &mut u64) -> HeightFieldDef {
    let count_x = random_raw(state, 2, 8) as i32;
    let count_z = random_raw(state, 2, 8) as i32;
    let cells = (count_x - 1) * (count_z - 1);
    HeightFieldDef {
        heights: (0..count_x * count_z)
            .map(|_| random_real(state, -1.2, 1.2))
            .collect(),
        material_indices: (0..cells)
            .map(|cell| match random_raw(state, 0, 6) {
                0 if cell > 0 => HEIGHT_FIELD_HOLE,
                index => index as u8,
            })
            .collect(),
        scale: Vec3::new(
            random_real(state, 0.4, 3.0),
            random_real(state, 0.1, 1.5),
            random_real(state, 0.4, 3.0),
        ),
        count_x,
        count_z,
        global_minimum_height: fix!(-1.0),
        global_maximum_height: ONE,
        clockwise_winding: random_raw(state, 0, 1) == 1,
    }
}

fn solid_triangles(field: &HeightFieldData) -> Vec<i32> {
    (0..get_height_field_triangle_count(field))
        .filter(|triangle| {
            get_height_field_material_indices(field)[(triangle >> 1) as usize] != HEIGHT_FIELD_HOLE
        })
        .collect()
}

fn point_cast(center: Vec3, radius: Real, translation: Vec3) -> ShapeCastInput {
    ShapeCastInput {
        proxy: make_proxy(&[center], radius),
        translation,
        max_fraction: ONE,
        can_encroach: false,
    }
}

fn ray(origin: Vec3, translation: Vec3) -> RayCastInput {
    RayCastInput {
        origin,
        translation,
        max_fraction: ONE,
    }
}

fn cast_at_every_triangle(field: &HeightFieldData, input: &ShapeCastInput) -> CastOutput {
    cast_at(field, input, solid_triangles(field))
}

fn cast_at(field: &HeightFieldData, input: &ShapeCastInput, triangles: Vec<i32>) -> CastOutput {
    let mut best = CastOutput::default();
    let mut best_fraction = input.max_fraction;
    for index in triangles {
        let output = distance::shape_cast(&ShapeCastPairInput {
            proxy_a: make_proxy(
                &get_height_field_triangle(field, index).vertices,
                Real::ZERO,
            ),
            proxy_b: input.proxy,
            transform: TRANSFORM_IDENTITY,
            translation_b: input.translation,
            max_fraction: best_fraction,
            can_encroach: input.can_encroach,
        });
        if output.hit && output.fraction < best_fraction {
            best_fraction = output.fraction;
            best = output;
            best.triangle_index = index;
        }
    }
    best
}

fn ray_at_every_triangle(field: &HeightFieldData, input: &RayCastInput) -> CastOutput {
    let mut best = CastOutput::default();
    let mut best_fraction = input.max_fraction;
    for index in solid_triangles(field) {
        let [a, b, c] = get_height_field_triangle(field, index).vertices;
        let fraction = intersect_ray_triangle(input.origin, input.translation, a, b, c);
        if fraction < best_fraction {
            best_fraction = fraction;
            best.hit = true;
            best.fraction = fraction;
            best.triangle_index = index;
        }
    }
    best
}

fn assert_same_cast(found: &CastOutput, wanted: &CastOutput, tolerance: Real, case: &str) {
    assert_eq!(found.hit, wanted.hit, "{case}: {found:?} {wanted:?}");
    assert!(
        !wanted.hit || (found.fraction - wanted.fraction).abs() <= tolerance,
        "{case}: {found:?} {wanted:?}"
    );
}

fn sweep_starts() -> Vec<Vec3> {
    (0..25)
        .map(|index| {
            let place =
                |step: i32| fix!(1.0) + fix!(4.0) * Real::from_int(step as i64) + fix!(0.05);
            Vec3::new(place(index / 5), fix!(4.0), place(index % 5))
        })
        .collect()
}

fn temporary_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("tickora_{name}_{}.txt", std::process::id()))
}

fn load_text(name: &str, text: &str) -> Option<HeightFieldData> {
    let path = temporary_file(name);
    std::fs::write(&path, text).unwrap();
    let field = load_height_field(&path);
    std::fs::remove_file(&path).unwrap();
    field
}

#[test]
fn a_grid_has_its_size_version_and_box() {
    let field = create_grid(4, 4, VEC3_ONE, false);
    assert_eq!((field.row_count, field.column_count), (4, 4));
    assert!(!field.clockwise);
    assert_eq!(field.version, HEIGHT_FIELD_VERSION);
    near_vec(field.aabb.lower_bound, VEC3_ZERO, EIGHT_STEPS);
    near_vec(field.aabb.upper_bound, v(3.0, 0.0, 3.0), EIGHT_STEPS);
    destroy_height_field(field);
}

#[test]
fn triangles_name_the_grid_points_of_their_cell() {
    let (rows, columns) = (4, 5);
    let field = create_grid(rows, columns, VEC3_ONE, false);
    assert_eq!(get_height_field_triangle_count(&field), 24);
    for index in 0..24 {
        let cell = index / 2;
        let point11 = cell / (columns - 1) * columns + cell % (columns - 1);
        let (point12, point21, point22) = (point11 + 1, point11 + columns, point11 + columns + 1);
        let triangle = get_height_field_triangle(&field, index);
        let wanted = if index % 2 == 0 {
            [point11, point21, point12]
        } else {
            [point22, point12, point21]
        };
        assert_eq!([triangle.i1, triangle.i2, triangle.i3], wanted);
        for (vertex, point) in triangle.vertices.iter().zip(wanted) {
            assert_eq!(vertex.x, Real::from_int((point % columns) as i64));
            assert_eq!(vertex.z, Real::from_int((point / columns) as i64));
        }
    }
}

#[test]
fn the_winding_turns_the_normal_over() {
    for (clockwise, wanted) in [(false, v(0.0, 1.0, 0.0)), (true, v(0.0, -1.0, 0.0))] {
        let field = flat_field(vec![0; 4], clockwise);
        for index in 0..8 {
            let [a, b, c] = get_height_field_triangle(&field, index).vertices;
            near_vec(normalize(cross(sub(b, a), sub(c, a))), wanted, EIGHT_STEPS);
        }
    }
}

#[test]
fn a_ray_hits_a_flat_field_halfway() {
    let field = create_height_field(&flat_definition(4, vec![0; 9], false));
    let output = ray_cast_height_field(&field, &ray(v(1.25, 10.0, 1.25), v(0.0, -20.0, 0.0)));
    assert!(output.hit);
    near(output.fraction, fix!(0.5), EIGHT_STEPS);
    near_vec(output.normal, v(0.0, 1.0, 0.0), EIGHT_STEPS);
    assert_eq!(output.triangle_index, 8);
}

#[test]
fn a_ball_overlaps_the_surface_only_when_it_reaches_it() {
    let field = create_grid(4, 4, VEC3_ONE, false);
    let above = make_proxy(&[v(1.5, 1.0, 1.5)], fix!(0.5));
    assert!(!overlap_height_field(&field, TRANSFORM_IDENTITY, &above));
    let through = make_proxy(&[v(1.5, 0.0, 1.5)], fix!(0.5));
    assert!(overlap_height_field(&field, TRANSFORM_IDENTITY, &through));
}

#[test]
fn a_field_survives_its_text_file() {
    let materials = vec![0, HEIGHT_FIELD_HOLE, 1, 2];
    let definition = HeightFieldDef {
        heights: [0.0, 0.5, -0.3, 0.1, 0.0, 0.0, 0.0, 0.2, 0.0]
            .map(r)
            .to_vec(),
        material_indices: materials.clone(),
        scale: v(1.5, 2.0, 0.75),
        clockwise_winding: true,
        ..flat_definition(3, Vec::new(), true)
    };
    let path = temporary_file("round_trip");
    dump_height_data(&definition, &path);
    let loaded = load_height_field(&path);
    std::fs::remove_file(&path).unwrap();
    let loaded = loaded.unwrap();

    assert_eq!((loaded.row_count, loaded.column_count), (3, 3));
    assert!(loaded.clockwise);
    near_vec(loaded.scale, definition.scale, EIGHT_STEPS);
    near(loaded.min_height, fix!(-1.0), EIGHT_STEPS);
    near(loaded.max_height, ONE, EIGHT_STEPS);
    assert_eq!(get_height_field_material_indices(&loaded), materials);
    let quantum = fix!(2.0) / Real::from_int(65535);
    for (&compressed, &height) in get_height_field_compressed_heights(&loaded)
        .iter()
        .zip(&definition.heights)
    {
        let recovered = loaded.min_height + loaded.height_scale * Real::from_int(compressed as i64);
        near(recovered, height, fix!(2.0) * quantum);
    }
}

#[test]
fn a_falling_ball_tests_every_cell_it_straddles() {
    let hole = HEIGHT_FIELD_HOLE;
    let field = flat_field(vec![0, hole, hole, hole], false);
    for (x, z, wanted) in [
        (1.05, 0.5, 0.4852098),
        (0.5, 1.05, 0.4852098),
        (1.05, 1.05, 0.4854226),
    ] {
        let input = point_cast(v(x, 10.0, z), fix!(0.3), v(0.0, -20.0, 0.0));
        let output = shape_cast_height_field(&field, &input);
        assert!(output.hit);
        near(output.fraction, r(wanted), fix!(2e-3));
    }
}

#[test]
fn a_cast_ball_finds_what_a_test_of_every_triangle_finds() {
    let field = wave_field();
    let input = point_cast(v(14.5, 4.0, 11.913), fix!(0.2), v(0.0, -8.0, 6.397));
    let wanted = cast_at_every_triangle(&field, &input);
    assert!(wanted.hit);
    let found = shape_cast_height_field(&field, &input);
    assert_same_cast(&found, &wanted, fix!(2e-3), "last row");

    let translations = [
        v(0.0, -8.0, 0.0),
        v(0.0, -8.0, 6.4),
        v(5.1, -8.0, 0.0),
        v(0.0, -8.0, -6.4),
        v(-5.1, -8.0, 0.0),
        v(6.0, -8.0, 5.0),
        v(-7.0, -8.0, 4.0),
        v(9.0, -3.0, -9.0),
    ];
    for start in sweep_starts() {
        for translation in translations {
            for radius in [fix!(0.15), fix!(0.4), fix!(0.9)] {
                let input = point_cast(start, radius, translation);
                assert_same_cast(
                    &shape_cast_height_field(&field, &input),
                    &cast_at_every_triangle(&field, &input),
                    fix!(2e-3),
                    &format!("{start:?} {translation:?} {radius:?}"),
                );
            }
        }
    }
}

#[test]
fn a_ray_finds_what_a_test_of_every_triangle_finds() {
    let field = wave_field();
    let translations = [
        v(0.0, -8.0, 0.0),
        v(0.0, -8.0, 12.0),
        v(12.0, -8.0, 0.0),
        v(0.0, -8.0, -12.0),
        v(-12.0, -8.0, 0.0),
        v(14.0, -8.0, 11.0),
        v(-13.0, -8.0, 9.0),
        v(16.0, -4.0, -15.0),
    ];
    for start in sweep_starts() {
        for translation in translations {
            let input = ray(start, translation);
            assert_same_cast(
                &ray_cast_height_field(&field, &input),
                &ray_at_every_triangle(&field, &input),
                fix!(1e-4),
                &format!("{start:?} {translation:?}"),
            );
        }
    }
}

#[test]
fn casts_hit_the_front_and_pass_the_back() {
    for (clockwise, front) in [(false, 1.0), (true, -1.0)] {
        let field = flat_field(vec![1, 0, 0, 0], clockwise);
        let toward = |side: f64| (v(0.3, 5.0 * side, 0.25), v(0.0, -10.0 * side, 0.0));

        let (start, translation) = toward(front);
        let ball = shape_cast_height_field(&field, &point_cast(start, fix!(0.2), translation));
        near(ball.fraction, fix!(0.48), fix!(0.01));
        let ray_hit = ray_cast_height_field(&field, &ray(start, translation));
        near(ray_hit.fraction, fix!(0.5), fix!(0.001));
        for output in [ball, ray_hit] {
            assert!(output.hit);
            assert!(output.normal.y * r(front) > fix!(0.99));
            assert_eq!((output.triangle_index, output.material_index), (0, 1));
            small(output.point.y, fix!(0.01));
        }

        let (start, translation) = toward(-front);
        let input = point_cast(start, fix!(0.2), translation);
        for missed in [
            shape_cast_height_field(&field, &input),
            ray_cast_height_field(&field, &ray(start, translation)),
        ] {
            assert!(!missed.hit);
            assert_eq!((missed.triangle_index, missed.material_index), (0, 0));
        }
    }
}

fn planes_at(field: &HeightFieldData, height: f64) -> i32 {
    let mover = pill(
        v(0.3, height - 0.05, 0.25),
        v(0.3, height + 0.05, 0.25),
        0.25,
    );
    collide_mover_and_height_field(&mut [PlaneResult::default(); 8], field, &mover)
}

#[test]
fn a_mover_collides_with_the_front_only() {
    let field = flat_field(Vec::new(), false);
    assert!(planes_at(&field, 0.2) > 0);
    assert_eq!(planes_at(&field, -0.2), 0);
    assert_eq!(planes_at(&field, -3.0), 0);
    assert_eq!(planes_at(&field, 3.0), 0);

    let turned = flat_field(Vec::new(), true);
    assert_eq!(planes_at(&turned, 0.2), 0);
    assert!(planes_at(&turned, -0.2) > 0);
}

#[test]
fn random_casts_find_what_a_test_of_every_triangle_finds() {
    let mut state = SEED;
    let (mut ball_hits, mut box_hits, mut ray_hits) = (0, 0, 0);
    for case in 0..6000 {
        let field = create_height_field(&random_definition(&mut state));
        let far = add(field.aabb.upper_bound, v(2.0, 0.0, 2.0));
        let start = random_vec(&mut state, v(-2.0, 2.5, -2.0), add(far, v(0.0, 3.0, 0.0)));
        let end = random_vec(&mut state, v(-2.0, -4.0, -2.0), add(far, v(0.0, 1.0, 0.0)));
        let translation = sub(end, start);
        let max_fraction = random_real(&mut state, 0.3, 1.0);

        let line = RayCastInput {
            origin: start,
            translation,
            max_fraction,
        };
        let found = ray_cast_height_field(&field, &line);
        let wanted = ray_at_every_triangle(&field, &line);
        assert_same_cast(&found, &wanted, Real::ZERO, &format!("ray {case}"));
        ray_hits += i32::from(found.hit);

        let half = random_vec(&mut state, v(0.05, 0.05, 0.05), v(0.7, 0.7, 0.7));
        let corners: Vec<Vec3> = (0..8)
            .map(|corner| {
                let side = |bit: i32, half: Real| if corner & bit == 0 { half } else { -half };
                add(
                    start,
                    Vec3::new(side(1, half.x), side(2, half.y), side(4, half.z)),
                )
            })
            .collect();
        for (proxy, hits) in [
            (make_proxy(&[start], half.x), &mut ball_hits),
            (make_proxy(&corners, Real::ZERO), &mut box_hits),
        ] {
            let input = ShapeCastInput {
                proxy,
                translation,
                max_fraction,
                can_encroach: false,
            };
            let found = shape_cast_height_field(&field, &input);
            let mut fronts = solid_triangles(&field);
            fronts.retain(|index| {
                let [a, b, c] = get_height_field_triangle(&field, *index).vertices;
                signed_volume(a, b, c, start) >= Real::ZERO
            });
            let wanted = cast_at(&field, &input, fronts);
            assert_same_cast(&found, &wanted, fix!(2e-3), &format!("shape {case}"));
            *hits += i32::from(found.hit);
        }
    }
    assert!(ray_hits > 500 && ball_hits > 500 && box_hits > 500);
}

#[test]
fn a_cast_keeps_the_choice_to_encroach() {
    let field = flat_field(Vec::new(), false);
    let mut seen = Vec::new();
    for can_encroach in [false, true] {
        let input = ShapeCastInput {
            can_encroach,
            ..point_cast(v(0.3, 0.17, 0.25), fix!(0.2), v(0.0, -1.0, 0.0))
        };
        let found = shape_cast_height_field(&field, &input);
        let wanted = cast_at_every_triangle(&field, &input);
        assert_same_cast(&found, &wanted, EIGHT_STEPS, "encroach");
        seen.push(found.fraction);
    }
    assert_ne!(seen[0], seen[1]);
}

#[test]
fn heights_are_cut_to_sixteen_bits_as_in_the_source() {
    let mut state = SEED;
    let product = |a: i64, b: i64| {
        let (exact, half) = (a as i128 * b as i128, 1i128 << 15);
        ((exact + half) >> 16) as i64
    };
    let quotient = |a: i64, b: i64| (((a as i128) << 16) / b as i128) as i64;
    for _ in 0..200 {
        let definition = HeightFieldDef {
            global_minimum_height: random_real(&mut state, -40.0, -0.5),
            global_maximum_height: random_real(&mut state, 0.5, 40.0),
            ..random_definition(&mut state)
        };
        let field = create_height_field(&definition);
        let low = definition.global_minimum_height.raw();
        let high = definition.global_maximum_height.raw();
        let step = quotient(high - low, 65535 << 16);
        assert_eq!(field.height_scale.raw(), step);
        let inverse = quotient(1 << 16, step);
        let clamped: Vec<i64> = definition
            .heights
            .iter()
            .map(|height| height.raw().clamp(low, high))
            .collect();
        let wanted: Vec<u16> = clamped
            .iter()
            .map(|height| (product(height - low, inverse) >> 16).min(65535) as u16)
            .collect();
        assert_eq!(get_height_field_compressed_heights(&field), wanted);

        let scale = definition.scale;
        let lowest = Real::from_raw(*clamped.iter().min().unwrap());
        let highest = Real::from_raw(*clamped.iter().max().unwrap());
        assert_eq!(
            field.aabb.lower_bound,
            Vec3::new(Real::ZERO, scale.y * lowest, Real::ZERO)
        );
        assert_eq!(
            field.aabb.upper_bound,
            Vec3::new(
                scale.x * Real::from_int((definition.count_x - 1) as i64),
                scale.y * highest,
                scale.z * Real::from_int((definition.count_z - 1) as i64)
            )
        );
    }
}

fn point_f64(point: Vec3) -> [f64; 3] {
    [to_f64(point.x), to_f64(point.y), to_f64(point.z)]
}

fn less(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot_f64(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normal_f64([a, b, c]: [[f64; 3]; 3]) -> [f64; 3] {
    let (e, f) = (less(b, a), less(c, a));
    let normal = [
        e[1] * f[2] - e[2] * f[1],
        e[2] * f[0] - e[0] * f[2],
        e[0] * f[1] - e[1] * f[0],
    ];
    let length = dot_f64(normal, normal).sqrt();
    normal.map(|part| part / length)
}

fn assert_edge_flags(field: &HeightFieldData, checked: &mut [i32; 4]) {
    let triangles: Vec<_> = solid_triangles(field)
        .into_iter()
        .map(|index| get_height_field_triangle(field, index))
        .collect();
    let edges = [
        (0, 1, CONCAVE_EDGE1, INVERSE_CONCAVE_EDGE1),
        (1, 2, CONCAVE_EDGE2, INVERSE_CONCAVE_EDGE2),
        (2, 0, CONCAVE_EDGE3, INVERSE_CONCAVE_EDGE3),
    ];
    let up = if field.clockwise { -1.0 } else { 1.0 };
    for triangle in &triangles {
        let names = [triangle.i1, triangle.i2, triangle.i3];
        let corners = triangle.vertices.map(point_f64);
        let normal = normal_f64(corners).map(|part| part * up);
        for (from, to, concave, inverse) in edges {
            let neighbour = triangles.iter().find(|other| {
                let others = [other.i1, other.i2, other.i3];
                others != names && others.contains(&names[from]) && others.contains(&names[to])
            });
            let Some(other) = neighbour else {
                assert_eq!(triangle.flags & (concave | inverse), 0);
                checked[0] += 1;
                continue;
            };
            let other_corners = other.vertices.map(point_f64);
            let other_normal = normal_f64(other_corners).map(|part| part * up);
            let apex = [other.i1, other.i2, other.i3]
                .iter()
                .position(|point| *point != names[from] && *point != names[to])
                .unwrap();
            let separation = dot_f64(normal, less(other_corners[apex], corners[0]));
            let cosine = dot_f64(normal, other_normal);
            if separation.abs() < 1e-3 || (cosine - 0.9962).abs() < 1e-3 {
                continue;
            }
            let flat = cosine > 0.9962;
            let wanted = [separation > 0.0 || flat, separation < 0.0 || flat];
            let found = [concave, inverse].map(|flag| triangle.flags & flag != 0);
            assert_eq!(found, wanted, "{names:?} {separation} {cosine}");
            checked[1 + if flat {
                0
            } else {
                1 + usize::from(separation > 0.0)
            }] += 1;
        }
    }
}

#[test]
fn edges_are_marked_by_how_their_triangles_meet() {
    let mut state = SEED;
    let mut checked = [0; 4];
    for case in 0..400 {
        let definition = random_definition(&mut state);
        let flatness = [1.0, 0.1][case % 2];
        let field = create_height_field(&HeightFieldDef {
            scale: mul_components(definition.scale, v(1.0, flatness, 1.0)),
            ..definition
        });
        assert_edge_flags(&field, &mut checked);
    }
    assert!(checked.iter().all(|count| *count > 500), "{checked:?}");
}

fn mul_components(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x * b.x, a.y * b.y, a.z * b.z)
}

#[test]
fn a_hole_has_no_marks_and_a_flat_cell_has_both() {
    let field = flat_field(vec![0, HEIGHT_FIELD_HOLE, 0, 0], false);
    let flags = get_height_field_flags(&field);
    assert_eq!(flags.len(), 8);
    assert_eq!(flags[2..4], [0, 0]);
    let both = |concave: i32| (concave | concave << 4) as u8;
    assert_eq!(flags[0], both(CONCAVE_EDGE2));
    assert_eq!(flags[1], both(CONCAVE_EDGE2 | CONCAVE_EDGE3));
    assert_eq!(flags[7], both(CONCAVE_EDGE2));
}

#[test]
fn a_triangle_has_the_material_of_its_cell() {
    let field = flat_field(vec![4, HEIGHT_FIELD_HOLE, 9, 2], false);
    let found: Vec<i32> = (0..8)
        .map(|index| get_height_field_material(&field, index))
        .collect();
    assert_eq!(found, [4, 4, 255, 255, 9, 9, 2, 2]);
}

#[test]
fn waves_and_grids_have_their_heights_and_holes() {
    let scale = v(0.5, 2.0, 0.25);
    let quantum = 512.0 / 65535.0;
    for make_holes in [false, true] {
        let wave = create_wave(7, 9, scale, fix!(0.1), fix!(0.2), make_holes);
        let grid = create_grid(7, 9, scale, make_holes);
        for field in [&wave, &grid] {
            assert_eq!((field.row_count, field.column_count), (7, 9));
            assert_eq!(
                (field.min_height, field.max_height),
                (fix!(-256.0), fix!(256.0))
            );
            assert_eq!(field.scale, scale);
            let holes: Vec<usize> = (0..48)
                .filter(|cell| get_height_field_material_indices(field)[*cell] == HEIGHT_FIELD_HOLE)
                .collect();
            assert_eq!(holes, if make_holes { vec![16, 32] } else { vec![] });
        }
        let height = |field: &HeightFieldData, index: usize| {
            let compressed = get_height_field_compressed_heights(field)[index];
            to_f64(field.min_height) + to_f64(field.height_scale) * f64::from(compressed)
        };
        for index in 0..63 {
            let (row, column) = ((index / 9) as f64, (index % 9) as f64);
            let turn = std::f64::consts::TAU;
            let wanted = (turn * 0.1 * row).sin() * (turn * 0.2 * column).sin();
            assert!((height(&wave, index) - wanted).abs() < 65535.0 / 65536.0 + 2.0 * quantum);
            let difference = height(&wave, index) - height(&grid, index);
            assert!((difference - wanted).abs() < 2.0 * quantum, "{index}");
        }
    }
}

#[test]
fn a_query_visits_the_triangles_of_every_cell_it_touches() {
    let mut state = SEED;
    let (mut visited, mut skipped) = (0, 0);
    for _ in 0..600 {
        let field = create_height_field(&random_definition(&mut state));
        let far = add(field.aabb.upper_bound, VEC3_ONE);
        let a = random_vec(&mut state, v(-1.0, -1.5, -1.0), far);
        let b = random_vec(&mut state, v(-1.0, -1.5, -1.0), far);
        let bounds = Aabb {
            lower_bound: min(a, b),
            upper_bound: max(a, b),
        };
        let mut found = Vec::new();
        query_height_field(&field, bounds, |a, b, c, index| {
            assert_eq!([a, b, c], get_height_field_triangle(&field, index).vertices);
            found.push(index);
            true
        });
        let wanted: Vec<i32> = solid_triangles(&field)
            .into_iter()
            .filter(|index| {
                let pair = [index & !1, index | 1];
                let points = pair.map(|index| get_height_field_triangle(&field, index).vertices);
                let cell = Aabb {
                    lower_bound: points.as_flattened().iter().copied().reduce(min).unwrap(),
                    upper_bound: points.as_flattened().iter().copied().reduce(max).unwrap(),
                };
                aabb_overlaps(bounds, cell)
            })
            .collect();
        assert_eq!(found, wanted);
        visited += found.len();
        skipped += solid_triangles(&field).len() - found.len();
    }
    assert!(visited > 1000 && skipped > 1000);
}

#[test]
fn a_query_ends_when_its_caller_says_so() {
    for clockwise in [false, true] {
        let field = flat_field(Vec::new(), clockwise);
        for limit in 1..=8 {
            let mut found = Vec::new();
            query_height_field(&field, field.aabb, |_, _, _, index| {
                found.push(index);
                found.len() < limit
            });
            assert_eq!(found, (0..limit as i32).collect::<Vec<_>>());
        }
    }
}

fn distance_to(field: &HeightFieldData, index: i32, proxy: ShapeProxy, use_radii: bool) -> Real {
    let input = DistanceInput {
        proxy_a: make_proxy(
            &get_height_field_triangle(field, index).vertices,
            Real::ZERO,
        ),
        proxy_b: proxy,
        transform: TRANSFORM_IDENTITY,
        use_radii,
    };
    shape_distance(&input, &mut SimplexCache::default(), None).distance
}

#[test]
fn an_overlap_is_a_triangle_within_reach() {
    let mut state = SEED;
    let mut counts = [0; 2];
    for case in 0..4000 {
        let field = create_height_field(&random_definition(&mut state));
        let low = v(-0.5, -1.5, -0.5);
        let center = random_vec(&mut state, low, add(field.aabb.upper_bound, VEC3_ONE));
        let reach = random_vec(&mut state, v(-0.5, -0.5, -0.5), v(0.5, 0.5, 0.5));
        let radius = random_real(&mut state, 0.02, 0.3);
        let local = [center, add(center, reach)];
        let gap = solid_triangles(&field)
            .into_iter()
            .map(|index| distance_to(&field, index, make_proxy(&local, radius), true))
            .min()
            .unwrap();
        if (gap - fix!(0.0005)).abs() < fix!(0.002) && gap > Real::ZERO {
            continue;
        }
        let transform = Transform {
            p: v(3.0, -2.0, 5.0),
            q: quarter_turn([VEC3_AXIS_X, VEC3_AXIS_Y][case % 2]),
        };
        let proxy = make_proxy(
            &local.map(|point| transform_point(transform, point)),
            radius,
        );
        let wanted = gap < fix!(0.0005);
        assert_eq!(
            overlap_height_field(&field, transform, &proxy),
            wanted,
            "{case} {gap:?}"
        );
        counts[usize::from(wanted)] += 1;
    }
    assert!(counts.iter().all(|count| *count > 300), "{counts:?}");
}

#[test]
fn a_mover_gets_a_plane_from_every_front_within_reach() {
    let mut state = SEED;
    let mut planes_seen = 0;
    for case in 0..4000 {
        let field = create_height_field(&random_definition(&mut state));
        let far = add(field.aabb.upper_bound, v(0.5, 0.5, 0.5));
        let center1 = random_vec(&mut state, v(-0.5, -1.5, -0.5), far);
        let mover = Capsule {
            center1,
            center2: add(
                center1,
                random_vec(&mut state, v(-0.3, 0.1, -0.3), v(0.3, 0.8, 0.3)),
            ),
            radius: random_real(&mut state, 0.1, 0.5),
        };
        let middle = mul_sv(fix!(0.5), add(mover.center1, mover.center2));
        let segment = make_proxy(&[mover.center1, mover.center2], Real::ZERO);
        let mut wanted = Vec::new();
        let mut close = false;
        for index in solid_triangles(&field) {
            let [a, b, c] = get_height_field_triangle(&field, index).vertices;
            let volume = signed_volume(a, b, c, middle);
            let gap = distance_to(&field, index, segment, false);
            close |= volume.abs() < fix!(0.001) || (gap - mover.radius).abs() < fix!(0.001);
            if volume >= Real::ZERO && gap > Real::ZERO && gap <= mover.radius {
                wanted.push((index, mover.radius - gap));
            }
        }
        if close {
            continue;
        }
        let mut planes = [PlaneResult::default(); 128];
        let count = collide_mover_and_height_field(&mut planes, &field, &mover) as usize;
        let found = &planes[..count];
        assert_eq!(
            found
                .iter()
                .map(|plane| (plane.triangle_index, plane.plane.offset))
                .collect::<Vec<_>>(),
            wanted,
            "{case}"
        );
        for plane in found {
            let material = get_height_field_material(&field, plane.triangle_index);
            assert_eq!((plane.material_index, plane.child_index), (material, 0));
        }
        if count > 1 {
            let mut few = [PlaneResult::default(); 1];
            assert_eq!(collide_mover_and_height_field(&mut few, &field, &mover), 1);
            assert_eq!(few[0], planes[0]);
        }
        planes_seen += count;
    }
    assert!(planes_seen > 1000, "{planes_seen}");
}

#[test]
fn the_box_of_a_turned_field_holds_its_triangles() {
    let mut state = SEED;
    let field = create_height_field(&random_definition(&mut state));
    let transform = Transform {
        p: v(3.0, -2.0, 5.0),
        q: quarter_turn(VEC3_AXIS_X),
    };
    let bounds = compute_height_field_aabb(&field, transform);
    for index in solid_triangles(&field) {
        for vertex in get_height_field_triangle(&field, index).vertices {
            let point = transform_point(transform, vertex);
            near_vec(
                max(min(point, bounds.upper_bound), bounds.lower_bound),
                point,
                fix!(0.0005),
            );
            near_vec(inv_transform_point(transform, point), vertex, fix!(0.0005));
        }
    }
    let moved = compute_height_field_aabb(&field, placed(v(1.0, 2.0, 3.0)));
    near_vec(
        moved.lower_bound,
        add(field.aabb.lower_bound, v(1.0, 2.0, 3.0)),
        fix!(0.0005),
    );
    let size = |a: Aabb| sub(a.upper_bound, a.lower_bound);
    let (turned, own) = (size(bounds), size(field.aabb));
    near_vec(turned, Vec3::new(own.x, own.z, own.y), fix!(0.0005));
}

#[test]
fn the_bytes_of_a_field_lie_where_the_source_puts_them() {
    let field = create_wave(4, 6, v(0.5, 1.0, 0.25), fix!(0.1), fix!(0.2), false);
    assert_eq!(HEIGHT_FIELD_DATA_SIZE, 144);
    assert_eq!(field.heights_offset, 144);
    assert_eq!(field.material_offset, 144 + 48);
    assert_eq!(field.flags_offset, 144 + 48 + 16);
    assert_eq!(field.byte_count, 144 + 48 + 16 + 32);
    let mut bytes = field.to_bytes();
    assert_eq!(bytes.len(), 240);
    let number = |at: usize| i64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
    assert_eq!(number(0) as u64, HEIGHT_FIELD_VERSION);
    assert_eq!(number(8) as u64, field.hash);
    assert_eq!(number(40), fix!(2.5).raw());
    assert_eq!(number(56), fix!(0.75).raw());
    assert_eq!((number(64), number(72)), (-256 << 16, 256 << 16));
    assert_eq!(number(80), field.height_scale.raw());
    assert_eq!((number(88), number(104)), (1 << 15, 1 << 14));
    assert_eq!(number(112), 6 | 4 << 32);
    assert_eq!(number(136), 0);
    assert_eq!(&bytes[208..238], get_height_field_flags(&field));
    bytes[8..16].fill(0);
    assert_eq!(field.hash, core::hash64_non_zero(&bytes));
    assert_eq!(field.to_bytes_with_hash(0), bytes);
}

#[test]
fn the_content_hash_tells_fields_apart() {
    let definition = flat_definition(3, vec![0; 4], false);
    let hash = create_height_field(&definition).hash;
    assert_eq!(create_height_field(&definition.clone()).hash, hash);
    let mut higher = definition.clone();
    higher.heights[4] = fix!(0.5);
    let mut other_material = definition.clone();
    other_material.material_indices[3] = 1;
    let mut turned = definition.clone();
    turned.clockwise_winding = true;
    let mut wider = definition.clone();
    wider.scale.x = fix!(1.5);
    for changed in [higher, other_material, turned, wider] {
        assert_ne!(create_height_field(&changed).hash, hash);
    }
    let without_materials = flat_definition(3, Vec::new(), false);
    assert_eq!(create_height_field(&without_materials).hash, hash);
}

#[test]
fn broken_bytes_are_refused() {
    let bytes = wave_field().to_bytes();
    assert!(convert_bytes_to_height_field(&bytes).is_some());
    assert!(HeightFieldData::from_bytes(&bytes[..143]).is_none());
    assert!(HeightFieldData::from_bytes(&bytes[..bytes.len() - 1]).is_none());
    for (place, value) in [(0, 1i32), (112, -1), (116, 1000), (120, -8), (128, 1 << 20)] {
        let mut broken = bytes.clone();
        broken[place..place + 4].copy_from_slice(&value.to_le_bytes());
        assert!(HeightFieldData::from_bytes(&broken).is_none(), "{place}");
    }
}

#[test]
fn a_text_file_is_read_word_by_word() {
    let spread = "2 2\n1.0 1.0\n1.0 -1.0 1.0\n0\n0.25 -0.5\n0 1\n\n7\n";
    let field = load_text("spread", spread).unwrap();
    let wanted = create_height_field(&HeightFieldDef {
        heights: vec![fix!(0.25), fix!(-0.5), Real::ZERO, ONE],
        ..flat_definition(2, vec![7], false)
    });
    assert_eq!(field.to_bytes(), wanted.to_bytes());

    for (case, text) in [
        "",
        "2 2 1 1 1 -1 1 0 0 0 0 0",
        "2 2 1 1 1 -1 1 0 0 0 0",
        "2 2 1 1 1 -1 1 0 0 0 height 0 7",
        "2 2 1 1 1 -1 1 0 0 0 0 999999999999999 7",
        "1 4 1 1 1 -1 1 0 0 0 0 0",
        "-3 -3 1 1 1 -1 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0",
        "2147483647 2147483647 1 1 1 -1 1 0",
    ]
    .iter()
    .enumerate()
    {
        assert!(
            load_text(&format!("broken_{case}"), text).is_none(),
            "{text}"
        );
    }
    assert!(load_height_field(temporary_file("absent")).is_none());
}

#[test]
fn a_definition_without_materials_is_written_with_the_first() {
    let definition = flat_definition(3, Vec::new(), false);
    let path = temporary_file("no_materials");
    dump_height_data(&definition, &path);
    let loaded = load_height_field(&path);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(
        loaded.unwrap().to_bytes(),
        create_height_field(&definition).to_bytes()
    );
}
