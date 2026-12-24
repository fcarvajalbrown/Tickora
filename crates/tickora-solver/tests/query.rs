mod common;
#[path = "common/shapes.rs"]
mod shapes;

use common::scene::step;
use common::{SEED, random_raw, xorshift};
use shapes::{
    EIGHT_STEPS, ball, made_of, material, near, near_vec, pill, placed, quarter_turn, r, small,
    two_material_mesh, v, world_with_body, world_without_gravity,
};
use tickora_solver::body::{
    BodyPlaneResult, body_cast_ray, body_cast_shape, body_collide_mover, body_get_transform,
    body_overlap_shape, body_time_of_impact_mover, create_body,
};
use tickora_solver::distance::{ShapeProxy, make_proxy};
use tickora_solver::dynamic_tree::TreeStats;
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, PlaneResult};
use tickora_solver::height_field::{HeightFieldDef, create_height_field};
use tickora_solver::hull::{BoxHull, make_box_hull, make_transformed_box_hull};
use tickora_solver::id::{BodyId, NULL_SHAPE_ID, ShapeId};
use tickora_solver::math_functions::{
    Aabb, POS_ZERO, TRANSFORM_IDENTITY, Transform, VEC3_AXIS_X, VEC3_AXIS_Y, VEC3_AXIS_Z, VEC3_ONE,
    VEC3_ZERO, Vec3, is_normalized, make_quat_from_axis_angle, normalize_quat, offset_pos,
};
use tickora_solver::mesh::get_mesh_material_indices;
use tickora_solver::real::Real;
use tickora_solver::shape::{
    create_capsule_shape, create_height_field_shape, create_hull_shape, create_mesh_shape,
    create_sphere_shape, shape_get_mesh_material_count, shape_is_valid, shape_ray_cast,
};
use tickora_solver::trig::PI;
use tickora_solver::types::{BodyDef, BodyType, Filter, QueryFilter, ShapeDef};
use tickora_solver::world::{
    World, world_cast_mover, world_cast_ray, world_cast_ray_closest, world_cast_shape,
    world_collide_mover, world_overlap_aabb, world_overlap_shape,
};

const ONE: Real = fix!(1.0);

fn far_away() -> Vec3 {
    v(1.0e6, -2.0e6, 5.0e5)
}

fn every_shape() -> QueryFilter {
    QueryFilter::default()
}

fn point_proxy(radius: f64) -> ShapeProxy {
    make_proxy(&[VEC3_ZERO], r(radius))
}

fn box_proxy(hull: &BoxHull) -> ShapeProxy {
    make_proxy(&hull.box_points, Real::ZERO)
}

fn world_with_ball(center: Vec3, radius: f64) -> (World, BodyId, ShapeId) {
    let (mut world, body) = world_with_body();
    let shape = create_sphere_shape(
        &mut world,
        body,
        &ShapeDef::default(),
        &ball(center, radius),
    );
    (world, body, shape)
}

fn world_with_box(half: f64) -> (World, BodyId, ShapeId) {
    let (mut world, body) = world_with_body();
    let hull = make_box_hull(r(half), r(half), r(half));
    let shape = create_hull_shape(&mut world, body, &ShapeDef::default(), &hull.base);
    (world, body, shape)
}

mod body_ray {
    use super::*;

    #[test]
    fn hits_a_ball() {
        let (world, body, shape) = world_with_ball(VEC3_ZERO, 1.0);
        let pose = placed(v(5.0, 0.0, 0.0));
        let ray = v(10.0, 0.0, 0.0);
        let hit = body_cast_ray(&world, body, POS_ZERO, ray, &every_shape(), ONE, pose);
        assert!(hit.hit);
        assert_eq!(hit.shape_id, shape);
        near(hit.fraction, r(0.4), EIGHT_STEPS);
        near_vec(hit.normal, v(-1.0, 0.0, 0.0), EIGHT_STEPS);
        near_vec(hit.point, v(4.0, 0.0, 0.0), r(1e-4));
    }

    #[test]
    fn passes_a_ball() {
        let (world, body, _) = world_with_ball(VEC3_ZERO, 1.0);
        let pose = placed(v(5.0, 0.0, 0.0));
        let ray = v(0.0, 10.0, 0.0);
        let hit = body_cast_ray(&world, body, POS_ZERO, ray, &every_shape(), ONE, pose);
        assert!(!hit.hit);
    }

    #[test]
    fn stops_at_the_closest_shape() {
        let (mut world, body, closest) = world_with_ball(VEC3_ZERO, 1.0);
        let behind = ball(v(4.0, 0.0, 0.0), 1.0);
        create_sphere_shape(&mut world, body, &ShapeDef::default(), &behind);
        let origin = v(-5.0, 0.0, 0.0);
        let ray = v(10.0, 0.0, 0.0);
        let pose = TRANSFORM_IDENTITY;
        let hit = body_cast_ray(&world, body, origin, ray, &every_shape(), ONE, pose);
        assert!(hit.hit);
        assert_eq!(hit.shape_id, closest);
        near(hit.fraction, r(0.4), EIGHT_STEPS);
    }

    #[test]
    fn follows_a_turned_body() {
        let (world, body, _) = world_with_ball(v(0.0, 2.0, 0.0), 0.5);
        let pose = Transform::new(VEC3_ZERO, quarter_turn(VEC3_AXIS_Z));
        let ray = v(-4.0, 0.0, 0.0);
        let hit = body_cast_ray(&world, body, POS_ZERO, ray, &every_shape(), ONE, pose);
        assert!(hit.hit);
        near(hit.fraction, r(0.375), EIGHT_STEPS);
        near(hit.normal.x, ONE, EIGHT_STEPS);
        near(hit.point.x, r(-1.5), r(1e-4));
    }

    #[test]
    fn is_the_same_far_from_the_origin() {
        let (world, body, _) = world_with_ball(VEC3_ZERO, 1.0);
        let pose = placed(offset_pos(far_away(), v(5.0, 0.0, 0.0)));
        let ray = v(10.0, 0.0, 0.0);
        let hit = body_cast_ray(&world, body, far_away(), ray, &every_shape(), ONE, pose);
        assert!(hit.hit);
        near(hit.fraction, r(0.4), EIGHT_STEPS);
        near_vec(hit.normal, v(-1.0, 0.0, 0.0), EIGHT_STEPS);
    }
}

mod body_shape_cast {
    use super::*;

    fn cast(
        world: &World,
        body: BodyId,
        origin: Vec3,
        translation: Vec3,
        pose: Transform,
    ) -> tickora_solver::body::BodyCastResult {
        let filter = every_shape();
        let proxy = point_proxy(0.5);
        body_cast_shape(
            world,
            body,
            origin,
            &proxy,
            translation,
            &filter,
            ONE,
            false,
            pose,
        )
    }

    #[test]
    fn hits_a_box() {
        let (world, body, shape) = world_with_box(1.0);
        let pose = placed(v(5.0, 0.0, 0.0));
        let hit = cast(&world, body, POS_ZERO, v(10.0, 0.0, 0.0), pose);
        assert!(hit.hit);
        assert_eq!(hit.shape_id, shape);
        near(hit.fraction, r(0.35), r(1e-2));
        near(hit.normal.x, -ONE, r(1e-4));
        near(hit.point.x, r(4.0), r(1e-3));
    }

    #[test]
    fn passes_a_box() {
        let (world, body, _) = world_with_box(1.0);
        let pose = placed(v(5.0, 0.0, 0.0));
        assert!(!cast(&world, body, POS_ZERO, v(0.0, 10.0, 0.0), pose).hit);
    }

    #[test]
    fn follows_a_turned_body() {
        let (world, body, _) = world_with_ball(v(0.0, 2.0, 0.0), 1.0);
        let pose = Transform::new(VEC3_ZERO, quarter_turn(VEC3_AXIS_Z));
        let hit = cast(&world, body, POS_ZERO, v(-4.0, 0.0, 0.0), pose);
        assert!(hit.hit);
        near(hit.fraction, r(0.125), r(1e-2));
        near(hit.normal.x, ONE, r(1e-4));
        near(hit.point.x, -ONE, r(1e-3));
    }

    #[test]
    fn is_the_same_far_from_the_origin() {
        let (world, body, _) = world_with_box(1.0);
        let pose = placed(offset_pos(far_away(), v(5.0, 0.0, 0.0)));
        let hit = cast(&world, body, far_away(), v(10.0, 0.0, 0.0), pose);
        assert!(hit.hit);
        near(hit.fraction, r(0.35), r(1e-2));
        near(hit.normal.x, -ONE, r(1e-4));
    }
}

mod body_overlap {
    use super::*;

    fn overlaps(origin: Vec3, pose: Transform, filter: &QueryFilter) -> bool {
        let (world, body, _) = world_with_box(1.0);
        body_overlap_shape(&world, body, origin, &point_proxy(0.5), filter, pose)
    }

    #[test]
    fn is_true_inside_and_false_outside() {
        let pose = placed(v(5.0, 0.0, 0.0));
        assert!(overlaps(v(5.0, 0.0, 0.0), pose, &every_shape()));
        assert!(!overlaps(v(20.0, 0.0, 0.0), pose, &every_shape()));
    }

    #[test]
    fn uses_the_given_pose() {
        assert!(overlaps(POS_ZERO, TRANSFORM_IDENTITY, &every_shape()));
        assert!(!overlaps(
            POS_ZERO,
            placed(v(20.0, 0.0, 0.0)),
            &every_shape()
        ));
    }

    #[test]
    fn obeys_the_filter() {
        let nothing = QueryFilter {
            mask_bits: 0,
            ..QueryFilter::default()
        };
        assert!(!overlaps(POS_ZERO, TRANSFORM_IDENTITY, &nothing));
    }
}

fn count_overlaps(world: &World, origin: Vec3, proxy: &ShapeProxy) -> i32 {
    let mut hits = 0;
    world_overlap_shape(world, origin, proxy, &every_shape(), |_| {
        hits += 1;
        true
    });
    hits
}

fn world_with_static_box(position: Vec3, half: f64) -> World {
    let (mut world, _) = world_with_body();
    let body = create_body(
        &mut world,
        &BodyDef {
            position,
            ..BodyDef::default()
        },
    );
    let hull = make_box_hull(r(half), r(half), r(half));
    create_hull_shape(&mut world, body, &ShapeDef::default(), &hull.base);
    world.step(fix!(0.016666667), 1);
    world
}

#[test]
fn a_box_moved_by_its_points_overlaps_the_same_as_one_moved_by_its_origin() {
    let world = world_with_static_box(v(10.0, 0.0, 0.0), 1.0);
    let five = fix!(5.0);
    for (offset, wanted) in [(v(10.0, 0.0, 0.0), 1), (v(100.0, 0.0, 0.0), 0)] {
        let baked = make_transformed_box_hull(five, five, five, placed(offset));
        let local = make_box_hull(five, five, five);
        assert_eq!(count_overlaps(&world, POS_ZERO, &box_proxy(&baked)), wanted);
        assert_eq!(count_overlaps(&world, offset, &box_proxy(&local)), wanted);
    }
}

#[test]
fn a_turned_bar_no_longer_overlaps() {
    let world = world_with_static_box(v(3.0, 0.0, 0.0), 0.5);
    let bar = |pose| make_transformed_box_hull(r(4.0), r(0.3), r(0.3), pose);
    let aligned = bar(TRANSFORM_IDENTITY);
    let turned = bar(Transform::new(VEC3_ZERO, quarter_turn(VEC3_AXIS_Y)));
    assert_eq!(count_overlaps(&world, POS_ZERO, &box_proxy(&aligned)), 1);
    assert_eq!(count_overlaps(&world, POS_ZERO, &box_proxy(&turned)), 0);
}

mod body_mover {
    use super::*;

    fn touch(
        world: &World,
        body: BodyId,
        mover: &Capsule,
        pose: Transform,
        capacity: usize,
    ) -> Vec<BodyPlaneResult> {
        let mut planes = [BodyPlaneResult::default(); 4];
        let count = body_collide_mover(
            world,
            body,
            &mut planes[..capacity],
            POS_ZERO,
            mover,
            &every_shape(),
            pose,
        );
        planes[..count as usize].to_vec()
    }

    #[test]
    fn touches_a_box() {
        let (world, body, shape) = world_with_box(0.5);
        let mover = pill(v(-0.3, 0.6, 0.0), v(0.3, 0.6, 0.0), 0.2);
        let planes = touch(&world, body, &mover, TRANSFORM_IDENTITY, 4);
        assert_eq!(planes.len(), 1);
        assert_eq!(planes[0].shape_id, shape);
        let plane = planes[0].result.plane;
        assert!(is_normalized(plane.normal));
        assert!(plane.normal.y > r(0.99));
        near(plane.offset, r(0.1), r(1e-4));
    }

    #[test]
    fn finds_nothing_above_a_box() {
        let (world, body, _) = world_with_box(0.5);
        let mover = pill(v(-0.3, 5.0, 0.0), v(0.3, 5.0, 0.0), 0.2);
        assert!(touch(&world, body, &mover, TRANSFORM_IDENTITY, 4).is_empty());
    }

    #[test]
    fn gets_its_plane_in_world_directions() {
        let (world, body, _) = world_with_box(0.5);
        let mover = pill(v(-0.3, 0.0, 0.6), v(0.3, 0.0, 0.6), 0.2);
        let pose = Transform::new(VEC3_ZERO, quarter_turn(VEC3_AXIS_X));
        let planes = touch(&world, body, &mover, pose, 4);
        assert_eq!(planes.len(), 1);
        let plane = planes[0].result.plane;
        assert!(is_normalized(plane.normal));
        assert!(plane.normal.z > r(0.99));
        near(plane.offset, r(0.1), r(1e-4));
    }

    #[test]
    fn writes_no_more_planes_than_fit() {
        let (mut world, body, _) = world_with_ball(v(-0.4, 0.6, 0.0), 0.5);
        let right = ball(v(0.4, 0.6, 0.0), 0.5);
        create_sphere_shape(&mut world, body, &ShapeDef::default(), &right);
        let mover = pill(v(-1.0, 0.0, 0.0), v(1.0, 0.0, 0.0), 0.2);
        assert_eq!(touch(&world, body, &mover, TRANSFORM_IDENTITY, 1).len(), 1);
        assert_eq!(touch(&world, body, &mover, TRANSFORM_IDENTITY, 4).len(), 2);
    }

    #[test]
    fn reports_material_zero_for_convex_shapes() {
        let (mut world, body, _) = world_with_ball(v(0.0, 0.5, 0.0), 0.5);
        let def = ShapeDef::default();
        let half = fix!(0.5);
        let hull = make_transformed_box_hull(half, half, half, placed(v(5.0, 0.0, 0.0)));
        create_hull_shape(&mut world, body, &def, &hull.base);
        let capsule = pill(v(9.0, 0.0, 0.0), v(11.0, 0.0, 0.0), 0.3);
        create_capsule_shape(&mut world, body, &def, &capsule);
        for (x, y) in [(0.0, 1.15), (5.0, 0.65), (10.0, 0.45)] {
            let mover = pill(v(x, y, 0.0), v(x, y + 0.2, 0.0), 0.2);
            let planes = touch(&world, body, &mover, TRANSFORM_IDENTITY, 4);
            assert_eq!(planes.len(), 1);
            assert!(shape_is_valid(&world, planes[0].shape_id));
            assert!(planes[0].result.plane.normal.y > r(0.99));
            assert_eq!(planes[0].result.material_index, 0);
            assert_eq!(planes[0].result.child_index, 0);
        }
    }

    #[test]
    fn skips_meshes() {
        let (mut world, body) = world_with_body();
        let mesh = two_material_mesh();
        create_mesh_shape(&mut world, body, &ShapeDef::default(), &mesh, VEC3_ONE);
        let planes = touch(&world, body, &mover_over(-2.0), TRANSFORM_IDENTITY, 4);
        assert!(planes.is_empty());
    }
}

mod body_time_of_impact {
    use super::*;
    use tickora_solver::body::BodyToiResult;

    fn sweep(
        world: &World,
        body: BodyId,
        origin: Vec3,
        translation: Vec3,
        poses: [Transform; 2],
    ) -> BodyToiResult {
        body_time_of_impact_mover(
            world,
            body,
            origin,
            &pill(VEC3_ZERO, v(0.0, 1.0, 0.0), 0.25),
            translation,
            &every_shape(),
            poses[0],
            poses[1],
        )
    }

    fn assert_free(result: BodyToiResult) {
        assert_eq!(result.fraction, ONE);
        assert_eq!(result.shape_id, NULL_SHAPE_ID);
    }

    #[test]
    fn stops_at_a_box() {
        let (world, body, shape) = world_with_box(0.5);
        let pose = placed(v(5.0, 0.0, 0.0));
        let result = sweep(&world, body, POS_ZERO, v(10.0, 0.0, 0.0), [pose; 2]);
        near(result.fraction, r(0.425), r(0.01));
        assert!(is_normalized(result.normal));
        near(result.normal.x, -ONE, r(0.001));
        assert_eq!(result.shape_id, shape);
    }

    #[test]
    fn passes_beside_a_box() {
        let (world, body, _) = world_with_box(0.5);
        let pose = placed(v(5.0, 0.0, 0.0));
        assert_free(sweep(&world, body, POS_ZERO, v(0.0, 10.0, 0.0), [pose; 2]));
    }

    #[test]
    fn ignores_what_it_starts_in() {
        let (world, body, _) = world_with_box(0.5);
        let still = [TRANSFORM_IDENTITY; 2];
        assert_free(sweep(&world, body, POS_ZERO, v(10.0, 0.0, 0.0), still));
    }

    #[test]
    fn stops_at_the_closest_shape_in_any_order() {
        let near_ball = ball(v(5.0, 0.0, 0.0), 0.5);
        let far_ball = ball(v(9.0, 0.0, 0.0), 0.5);
        let def = ShapeDef::default();
        let fractions = [true, false].map(|near_first| {
            let (mut world, body) = world_with_body();
            let shapes = if near_first {
                [&near_ball, &far_ball]
            } else {
                [&far_ball, &near_ball]
            }
            .map(|sphere| create_sphere_shape(&mut world, body, &def, sphere));
            let still = [TRANSFORM_IDENTITY; 2];
            let result = sweep(&world, body, POS_ZERO, v(10.0, 0.0, 0.0), still);
            assert_eq!(result.shape_id, shapes[if near_first { 0 } else { 1 }]);
            result.fraction
        });
        near(fractions[0], r(0.425), r(0.01));
        near(fractions[1], fractions[0], r(0.0001));
    }

    #[test]
    fn keeps_a_hit_after_a_miss() {
        let (mut world, body, _) = world_with_ball(v(5.0, 0.0, 20.0), 0.5);
        let on_path = ball(v(5.0, 0.0, 0.0), 0.5);
        let wanted = create_sphere_shape(&mut world, body, &ShapeDef::default(), &on_path);
        let still = [TRANSFORM_IDENTITY; 2];
        let result = sweep(&world, body, POS_ZERO, v(10.0, 0.0, 0.0), still);
        near(result.fraction, r(0.425), r(0.01));
        assert_eq!(result.shape_id, wanted);
    }

    #[test]
    fn is_reached_by_a_turning_bar() {
        let (mut world, body) = world_with_body();
        let bar = make_box_hull(r(2.0), r(0.25), r(0.25));
        create_hull_shape(&mut world, body, &ShapeDef::default(), &bar.base);
        let origin = v(0.0, 0.0, 2.1);
        let start = TRANSFORM_IDENTITY;
        let end = Transform::new(VEC3_ZERO, quarter_turn(VEC3_AXIS_Y));
        let turning = sweep(&world, body, origin, VEC3_ZERO, [start, end]);
        assert!(Real::ZERO < turning.fraction && turning.fraction < ONE);
        assert_free(sweep(&world, body, origin, VEC3_ZERO, [start; 2]));
    }

    #[test]
    fn is_the_same_far_from_the_origin() {
        let (world, body, _) = world_with_box(0.5);
        let pose = placed(offset_pos(far_away(), v(5.0, 0.0, 0.0)));
        let result = sweep(&world, body, far_away(), v(10.0, 0.0, 0.0), [pose; 2]);
        near(result.fraction, r(0.425), r(0.01));
        near(result.normal.x, -ONE, r(0.001));
        near(result.point.x - far_away().x, r(4.4), r(0.5));
    }
}

fn mover_over(x: f64) -> Capsule {
    pill(v(x, 0.15, 0.0), v(x, 0.35, 0.0), 0.2)
}

fn planes_touched(world: &World, origin: Vec3, mover: &Capsule) -> Vec<PlaneResult> {
    let mut touched = Vec::new();
    world_collide_mover(world, origin, mover, &every_shape(), |_, planes| {
        touched.extend_from_slice(planes);
        true
    });
    touched
}

#[test]
fn a_mover_on_a_mesh_gets_the_material_of_the_triangle() {
    let (mut world, body) = world_with_body();
    let mesh = two_material_mesh();
    let def = made_of(&[material(0.25, 1), material(0.75, 2)]);
    create_mesh_shape(&mut world, body, &def, &mesh, VEC3_ONE);
    step(&mut world, 1);
    let baked = get_mesh_material_indices(&mesh);
    for (x, wanted) in [(-2.0, 0), (2.0, 1)] {
        let planes = planes_touched(&world, POS_ZERO, &mover_over(x));
        assert_eq!(planes.len(), 1);
        assert!(planes[0].plane.normal.y > r(0.99));
        near(planes[0].plane.offset, r(0.05), EIGHT_STEPS);
        small(planes[0].point.y, EIGHT_STEPS);
        assert_eq!(planes[0].material_index, wanted);
        assert_eq!(baked[planes[0].triangle_index as usize], wanted as u8);
    }
}

#[test]
fn a_mover_on_a_mesh_never_gets_a_material_the_shape_lacks() {
    let (mut world, body) = world_with_body();
    let mesh = two_material_mesh();
    let shape = create_mesh_shape(&mut world, body, &ShapeDef::default(), &mesh, VEC3_ONE);
    assert_eq!(shape_get_mesh_material_count(&world, shape), 1);
    step(&mut world, 1);
    let planes = planes_touched(&world, POS_ZERO, &mover_over(2.0));
    assert_eq!(planes.len(), 1);
    assert_eq!(planes[0].material_index, 0);
}

const SLIDER: u64 = 1;
const WALL: u64 = 2;
const LOOSE: u64 = 3;

struct Row {
    world: World,
    shapes: [ShapeId; 3],
}

impl Row {
    fn name(&self, shape: ShapeId) -> u64 {
        1 + self.shapes.iter().position(|&id| id == shape).unwrap() as u64
    }
}

fn row_of_balls(origin: Vec3) -> Row {
    let mut world = world_without_gravity();
    let kinds = [
        (BodyType::Kinematic, 5.0, SLIDER),
        (BodyType::Static, 10.0, WALL),
        (BodyType::Dynamic, 15.0, LOOSE),
    ];
    let shapes = kinds.map(|(type_, x, id)| {
        let body = create_body(
            &mut world,
            &BodyDef {
                type_,
                position: offset_pos(origin, v(x, 0.0, 0.0)),
                ..BodyDef::default()
            },
        );
        let def = ShapeDef {
            filter: Filter {
                category_bits: 1 << id,
                ..Filter::default()
            },
            ..made_of(&[material(0.5, id)])
        };
        create_sphere_shape(&mut world, body, &def, &ball(VEC3_ZERO, 1.0))
    });
    step(&mut world, 1);
    Row { world, shapes }
}

fn along() -> Vec3 {
    v(20.0, 0.0, 0.0)
}

fn materials_hit(row: &Row, answer: impl Fn(Real) -> Real) -> Vec<u64> {
    let mut hits = Vec::new();
    world_cast_ray(
        &row.world,
        POS_ZERO,
        along(),
        &every_shape(),
        |shape, point, normal, fraction, material, _, _| {
            assert_eq!(row.name(shape), material);
            let x = r(5.0) * Real::from_int(material as i64) - ONE;
            near(point.x, x, r(1e-3));
            near(fraction, x / r(20.0), EIGHT_STEPS);
            near(normal.x, -ONE, EIGHT_STEPS);
            hits.push(material);
            answer(fraction)
        },
    );
    hits
}

#[test]
fn the_answer_of_the_caller_steers_a_world_ray() {
    let row = row_of_balls(POS_ZERO);
    assert_eq!(materials_hit(&row, |_| ONE), [WALL, SLIDER, LOOSE]);
    assert_eq!(materials_hit(&row, |_| -ONE), [WALL, SLIDER, LOOSE]);
    assert_eq!(materials_hit(&row, |fraction| fraction), [WALL, SLIDER]);
    assert_eq!(materials_hit(&row, |_| Real::ZERO), [WALL]);
}

#[test]
fn the_closest_world_ray_hit_is_reported_in_full() {
    let row = row_of_balls(POS_ZERO);
    let hit = world_cast_ray_closest(&row.world, POS_ZERO, along(), &every_shape());
    assert!(hit.hit);
    assert_eq!(hit.shape_id, row.shapes[0]);
    assert_eq!(hit.user_material_id, SLIDER);
    near(hit.fraction, r(0.2), EIGHT_STEPS);
    near_vec(hit.point, v(4.0, 0.0, 0.0), r(1e-3));
    assert!(hit.leaf_visits >= 2 && hit.node_visits > 0);
}

#[test]
fn the_closest_world_ray_hit_leaves_out_the_shape_around_the_start() {
    let row = row_of_balls(POS_ZERO);
    let inside = v(5.0, 0.0, 0.0);
    let hit = world_cast_ray_closest(&row.world, inside, along(), &every_shape());
    assert_eq!(hit.shape_id, row.shapes[1]);
    near(hit.fraction, r(0.2), EIGHT_STEPS);
}

#[test]
fn a_world_query_only_sees_the_categories_it_asks_for() {
    let row = row_of_balls(POS_ZERO);
    let seen = |filter: &QueryFilter| {
        let ray = world_cast_ray_closest(&row.world, POS_ZERO, along(), filter);
        let mut boxed = Vec::new();
        let everywhere = Aabb {
            lower_bound: v(-30.0, -30.0, -30.0),
            upper_bound: v(30.0, 30.0, 30.0),
        };
        world_overlap_aabb(&row.world, everywhere, filter, |shape| {
            boxed.push(row.name(shape));
            true
        });
        (ray.user_material_id, boxed)
    };
    let only_loose = QueryFilter {
        mask_bits: 1 << LOOSE,
        ..QueryFilter::default()
    };
    assert_eq!(seen(&only_loose), (LOOSE, vec![LOOSE]));
    assert_eq!(seen(&every_shape()), (SLIDER, vec![WALL, SLIDER, LOOSE]));
}

#[test]
fn a_shape_hides_from_the_queries_its_mask_leaves_out() {
    let (mut world, body) = world_with_body();
    let def = ShapeDef {
        filter: Filter {
            mask_bits: 2,
            ..Filter::default()
        },
        ..ShapeDef::default()
    };
    create_sphere_shape(&mut world, body, &def, &ball(v(5.0, 0.0, 0.0), 1.0));
    step(&mut world, 1);
    for (category_bits, wanted) in [(1, false), (2, true)] {
        let filter = QueryFilter {
            category_bits,
            ..QueryFilter::default()
        };
        let hit = world_cast_ray_closest(&world, POS_ZERO, along(), &filter);
        assert_eq!(hit.hit, wanted);
        let free = world_cast_mover(&world, POS_ZERO, &standing_mover(), along(), &filter, None);
        assert_eq!(free < ONE, wanted);
    }
}

#[test]
fn an_overlap_stops_when_the_caller_has_enough() {
    let (mut world, body) = world_with_body();
    for x in 0..8 {
        let sphere = ball(v(x as f64, 0.0, 0.0), 1.0);
        create_sphere_shape(&mut world, body, &ShapeDef::default(), &sphere);
    }
    step(&mut world, 1);
    let everywhere = Aabb {
        lower_bound: v(-30.0, -30.0, -30.0),
        upper_bound: v(30.0, 30.0, 30.0),
    };
    let count = |enough: i32| {
        let mut hits = 0;
        let mut visit = |_| {
            hits += 1;
            hits < enough
        };
        let stats = world_overlap_aabb(&world, everywhere, &every_shape(), &mut visit);
        assert_ne!(stats, TreeStats::default());
        let by_box = hits;
        hits = 0;
        let mut visit = |_| {
            hits += 1;
            hits < enough
        };
        let big = point_proxy(20.0);
        world_overlap_shape(&world, POS_ZERO, &big, &every_shape(), &mut visit);
        (by_box, hits)
    };
    assert_eq!(count(3), (3, 3));
    assert_eq!(count(100), (8, 8));
}

#[test]
fn an_overlap_looks_at_the_shape_and_not_only_at_its_box() {
    let row = row_of_balls(POS_ZERO);
    let corner = v(10.9, 0.9, 0.0);
    let reach = r(0.1);
    let around = Aabb {
        lower_bound: corner - Vec3::new(reach, reach, reach),
        upper_bound: corner + Vec3::new(reach, reach, reach),
    };
    let mut boxed = 0;
    world_overlap_aabb(&row.world, around, &every_shape(), |_| {
        boxed += 1;
        true
    });
    assert_eq!(boxed, 1);
    assert_eq!(count_overlaps(&row.world, corner, &point_proxy(0.1)), 0);
    assert_eq!(count_overlaps(&row.world, corner, &point_proxy(0.3)), 1);
}

#[test]
fn a_shape_cast_finds_the_balls_in_its_way() {
    let row = row_of_balls(POS_ZERO);
    let hits = |answer: fn(Real) -> Real| {
        let mut hits = Vec::new();
        world_cast_shape(
            &row.world,
            POS_ZERO,
            &point_proxy(0.5),
            along(),
            &every_shape(),
            |shape, point, normal, fraction, material, _, _| {
                assert_eq!(row.name(shape), material);
                let x = r(5.0) * Real::from_int(material as i64) - ONE;
                near(fraction, (x - r(0.5)) / r(20.0), r(1e-3));
                near(point.x, x, r(1e-2));
                near(normal.x, -ONE, r(1e-3));
                hits.push(material);
                answer(fraction)
            },
        );
        hits
    };
    assert_eq!(hits(|_| ONE), [WALL, SLIDER, LOOSE]);
    assert_eq!(hits(|fraction| fraction), [WALL, SLIDER]);
    assert_eq!(hits(|_| Real::ZERO), [WALL]);
}

fn standing_mover() -> Capsule {
    pill(VEC3_ZERO, v(0.0, 1.0, 0.0), 0.25)
}

#[test]
fn a_mover_cast_stops_before_the_first_ball_it_may_touch() {
    let row = row_of_balls(POS_ZERO);
    let mover = standing_mover();
    let filter = every_shape();
    let cast = |origin, skipped: &[u64]| {
        let mut touches = |shape| !skipped.contains(&row.name(shape));
        world_cast_mover(
            &row.world,
            origin,
            &mover,
            along(),
            &filter,
            Some(&mut touches),
        )
    };
    let unfiltered = world_cast_mover(&row.world, POS_ZERO, &mover, along(), &filter, None);
    near(unfiltered, r(3.75 / 20.0), r(2e-3));
    assert_eq!(cast(POS_ZERO, &[]), unfiltered);
    near(cast(POS_ZERO, &[SLIDER]), r(8.75 / 20.0), r(2e-3));
    assert_eq!(cast(POS_ZERO, &[SLIDER, WALL, LOOSE]), ONE);
    near(cast(v(5.0, 0.0, 0.0), &[]), r(3.75 / 20.0), r(2e-3));
}

#[test]
fn world_queries_are_the_same_far_from_the_origin() {
    let here = row_of_balls(POS_ZERO);
    let there = row_of_balls(far_away());
    let filter = every_shape();
    let origin = v(0.0, 0.3, -0.2);
    let far_origin = offset_pos(far_away(), origin);
    let first = world_cast_ray_closest(&here.world, origin, along(), &filter);
    let second = world_cast_ray_closest(&there.world, far_origin, along(), &filter);
    assert!(first.hit && second.hit);
    assert_eq!(second.fraction, first.fraction);
    assert_eq!(second.normal, first.normal);
    assert_eq!(second.point, offset_pos(far_away(), first.point));
    let mover = standing_mover();
    let sweep = |world, origin| world_cast_mover(world, origin, &mover, along(), &filter, None);
    assert_eq!(sweep(&there.world, far_origin), sweep(&here.world, origin));
    let beside = v(3.9, 0.0, 0.0);
    let near_planes = planes_touched(&here.world, beside, &mover);
    assert_eq!(near_planes.len(), 1);
    let far_beside = offset_pos(far_away(), beside);
    assert_eq!(
        planes_touched(&there.world, far_beside, &mover),
        near_planes
    );
}

#[test]
fn a_ray_on_a_height_field_gets_the_material_of_the_cell() {
    let (mut world, body) = world_with_body();
    let field = create_height_field(&HeightFieldDef {
        heights: vec![Real::ZERO; 9],
        material_indices: vec![0, 1, 1, 0],
        scale: VEC3_ONE,
        count_x: 3,
        count_z: 3,
        global_minimum_height: -ONE,
        global_maximum_height: ONE,
        clockwise_winding: false,
    });
    let def = made_of(&[material(0.25, 10), material(0.75, 20)]);
    create_height_field_shape(&mut world, body, &def, &field);
    step(&mut world, 1);
    let down = v(0.0, -4.0, 0.0);
    for (x, z, wanted) in [
        (0.3, 0.4, 10),
        (1.3, 0.4, 20),
        (0.3, 1.4, 20),
        (1.3, 1.4, 10),
    ] {
        let hit = world_cast_ray_closest(&world, v(x, 2.0, z), down, &every_shape());
        assert!(hit.hit);
        assert_eq!(hit.user_material_id, wanted);
        near(hit.fraction, r(0.5), EIGHT_STEPS);
    }
}

#[test]
fn a_ray_on_a_mesh_gets_the_material_of_the_triangle() {
    let (mut world, body) = world_with_body();
    let def = made_of(&[material(0.25, 10), material(0.75, 20)]);
    create_mesh_shape(&mut world, body, &def, &two_material_mesh(), VEC3_ONE);
    step(&mut world, 1);
    for (x, wanted) in [(-2.0, 10), (2.0, 20)] {
        let hit = world_cast_ray_closest(&world, v(x, 2.0, 0.0), v(0.0, -4.0, 0.0), &every_shape());
        assert_eq!(hit.user_material_id, wanted);
    }
}

fn random_vec(state: &mut u64, reach: f64) -> Vec3 {
    let reach = r(reach).raw();
    let mut next = || Real::from_raw(random_raw(state, -reach, reach));
    Vec3::new(next(), next(), next())
}

fn crowded_world(state: &mut u64) -> (World, Vec<(BodyId, ShapeId)>) {
    let mut world = world_without_gravity();
    let types = [BodyType::Static, BodyType::Kinematic, BodyType::Dynamic];
    let shapes = (0..90)
        .map(|index| {
            let axis = [VEC3_AXIS_X, VEC3_AXIS_Y, VEC3_AXIS_Z][index / 3 % 3];
            let angle = Real::from_raw(random_raw(state, -PI.raw(), PI.raw()));
            let turned = make_quat_from_axis_angle(axis, angle);
            let body = create_body(
                &mut world,
                &BodyDef {
                    type_: types[index % 3],
                    position: random_vec(state, 12.0),
                    rotation: normalize_quat(turned),
                    ..BodyDef::default()
                },
            );
            let def = ShapeDef::default();
            let shape = match xorshift(state) % 3 {
                0 => create_sphere_shape(&mut world, body, &def, &ball(VEC3_ZERO, 1.0)),
                1 => {
                    let capsule = pill(v(-1.0, 0.0, 0.0), v(1.0, 0.5, 0.0), 0.5);
                    create_capsule_shape(&mut world, body, &def, &capsule)
                }
                _ => {
                    let hull = make_box_hull(r(1.5), r(0.5), r(0.75));
                    create_hull_shape(&mut world, body, &def, &hull.base)
                }
            };
            (body, shape)
        })
        .collect();
    (world, shapes)
}

#[test]
fn world_queries_find_what_asking_every_shape_finds() {
    let mut state = SEED;
    let (world, shapes) = crowded_world(&mut state);
    let filter = every_shape();
    let proxy = point_proxy(0.75);
    let (mut rays_that_hit, mut shapes_overlapped) = (0, 0);
    for _ in 0..600 {
        let origin = random_vec(&mut state, 15.0);
        let ray = random_vec(&mut state, 15.0);
        let closest = shapes
            .iter()
            .map(|&(_, shape)| shape_ray_cast(&world, shape, origin, ray))
            .filter(|hit| hit.hit && hit.fraction > Real::ZERO)
            .map(|hit| hit.fraction)
            .min();
        let found = world_cast_ray_closest(&world, origin, ray, &filter);
        assert_eq!(found.hit.then_some(found.fraction), closest);
        rays_that_hit += found.hit as i32;

        let mut wanted: Vec<i32> = shapes
            .iter()
            .filter(|&&(body, _)| {
                let pose = body_get_transform(&world, body);
                body_overlap_shape(&world, body, origin, &proxy, &filter, pose)
            })
            .map(|&(_, shape)| shape.index1)
            .collect();
        let mut overlapped = Vec::new();
        world_overlap_shape(&world, origin, &proxy, &filter, |shape| {
            overlapped.push(shape.index1);
            true
        });
        wanted.sort();
        overlapped.sort();
        assert_eq!(overlapped, wanted);
        shapes_overlapped += wanted.len();
    }
    assert!(rays_that_hit > 60, "{rays_that_hit}");
    assert!(shapes_overlapped > 40, "{shapes_overlapped}");
}
