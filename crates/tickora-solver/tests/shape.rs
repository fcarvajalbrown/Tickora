mod common;
#[path = "common/shapes.rs"]
mod shapes;

use common::scene::{add_body, add_box, at, step};
use common::to_f64;
use shapes::{
    EIGHT_STEPS, ball, made_of, material, near, near_distance, near_vec, pill, placed,
    quarter_turn, r, small, two_material_mesh, v, world_with_body, world_without_gravity,
};
use tickora_solver::body::{self, body_get_mass, body_get_position, body_is_awake, create_body};
use tickora_solver::constants::{self};
use tickora_solver::distance::{CastOutput, Sweep, ToiState};
use tickora_solver::fix;
use tickora_solver::geometry::{self, Capsule, MassData, RayCastInput, ShapeType, SurfaceMaterial};
use tickora_solver::height_field::{HeightFieldData, HeightFieldDef, create_height_field};
use tickora_solver::hull::{self, create_hull, make_box_hull, make_transformed_box_hull};
use tickora_solver::id::{BodyId, ShapeId};
use tickora_solver::math_functions::{
    Aabb, Matrix3, QUAT_IDENTITY, Quat, TRANSFORM_IDENTITY, Transform, VEC3_AXIS_X, VEC3_AXIS_Y,
    VEC3_AXIS_Z, VEC3_ONE, VEC3_ZERO, Vec3, compute_quat_between_unit_vectors, distance, length,
    make_quat_from_axis_angle, mul_add, rotate_vector,
};
use tickora_solver::mesh::create_box_mesh;
use tickora_solver::real::Real;
use tickora_solver::shape::{
    Shape, ShapeGeometry, collide_mover, compute_shape_aabb, compute_shape_extent,
    compute_shape_mass, compute_swept_shape_aabb, create_capsule_shape, create_height_field_shape,
    create_hull_shape, create_mesh_shape, create_sphere_shape, create_transformed_hull_shape,
    destroy_shape, get_shape, get_shape_centroid, get_shape_projected_area, make_shape_proxy,
    overlap_shape, ray_cast_shape, shape_apply_wind, shape_are_contact_events_enabled,
    shape_are_hit_events_enabled, shape_are_pre_solve_events_enabled,
    shape_are_sensor_events_enabled, shape_cast_shape, shape_compute_mass_data,
    shape_enable_contact_events, shape_enable_hit_events, shape_enable_pre_solve_events,
    shape_enable_sensor_events, shape_get_aabb, shape_get_body, shape_get_capsule,
    shape_get_closest_point, shape_get_contact_capacity, shape_get_contact_data, shape_get_density,
    shape_get_filter, shape_get_friction, shape_get_height_field, shape_get_hull, shape_get_mesh,
    shape_get_mesh_surface_material, shape_get_name, shape_get_restitution, shape_get_sphere,
    shape_get_surface_material, shape_get_type, shape_get_user_data, shape_get_world,
    shape_is_sensor, shape_is_valid, shape_ray_cast, shape_set_capsule, shape_set_density,
    shape_set_filter, shape_set_friction, shape_set_hull, shape_set_mesh, shape_set_mesh_material,
    shape_set_name, shape_set_restitution, shape_set_sphere, shape_set_surface_material,
    shape_set_user_data, shape_time_of_impact, should_query_collide, should_shapes_collide,
};
use tickora_solver::trig::{PI, cos, sin};
use tickora_solver::types::{BodyDef, BodyType, Filter, QueryFilter, ShapeDef, WorldDef};
use tickora_solver::world::World;

const ONE: Real = fix!(1.0);
const TWO_STEPS: Real = Real::from_raw(2);

fn test_capsule() -> Capsule {
    pill(v(-1.0, 0.0, 0.0), v(1.0, 0.0, 0.0), 1.0)
}

fn unit_box() -> tickora_solver::hull::BoxHull {
    make_box_hull(ONE, ONE, ONE)
}

fn stored(world: &World, shape: ShapeId) -> &Shape {
    &world.shapes[get_shape(world, shape) as usize]
}

fn shape_of(geometry: ShapeGeometry) -> Shape {
    Shape {
        geometry,
        density: ONE,
        ..Shape::default()
    }
}

fn hull_shape(half: Vec3) -> Shape {
    let hull = make_box_hull(half.x, half.y, half.z).base;
    shape_of(ShapeGeometry::Hull(hull.into()))
}

fn near_matrix(value: Matrix3, wanted: Matrix3, tolerance: Real) {
    near_vec(value.cx, wanted.cx, tolerance);
    near_vec(value.cy, wanted.cy, tolerance);
    near_vec(value.cz, wanted.cz, tolerance);
}

fn near_diagonal(value: Matrix3, wanted: Real, tolerance: Real) {
    near(value.cx.x, wanted, tolerance);
    near(value.cy.y, wanted, tolerance);
    near(value.cz.z, wanted, tolerance);
}

mod mass {
    use super::*;

    #[test]
    fn of_a_ball_and_a_cube() {
        let ball_mass = geometry::compute_sphere_mass(&ball(v(1.0, 0.0, 0.0), 1.0), ONE);
        let wanted = fix!(4.0) / fix!(3.0) * PI;
        near(ball_mass.mass, wanted, EIGHT_STEPS);
        assert_eq!(ball_mass.center, v(1.0, 0.0, 0.0));
        let inertia = fix!(2.0) / fix!(5.0) * wanted;
        near_diagonal(ball_mass.inertia, inertia, EIGHT_STEPS);

        let cube = hull::compute_hull_mass(&unit_box().base, ONE);
        near(cube.mass, fix!(8.0), EIGHT_STEPS);
        near_vec(cube.center, VEC3_ZERO, EIGHT_STEPS);
        let inertia = fix!(8.0) * fix!(8.0) / fix!(12.0);
        near_diagonal(cube.inertia, inertia, TWO_STEPS);
    }

    fn assert_same_box(half: Vec3, pose: Transform, turned_half: Vec3) {
        let moved = make_transformed_box_hull(half.x, half.y, half.z, pose);
        let plain = make_box_hull(turned_half.x, turned_half.y, turned_half.z);
        let moved_mass = hull::compute_hull_mass(&moved.base, ONE);
        let plain_mass = hull::compute_hull_mass(&plain.base, ONE);
        near(moved_mass.mass, plain_mass.mass, EIGHT_STEPS);
        near_vec(moved_mass.center, pose.p, EIGHT_STEPS);
        near_matrix(
            moved.base.central_inertia,
            plain.base.central_inertia,
            EIGHT_STEPS,
        );
    }

    #[test]
    fn of_a_box_moves_and_turns_with_it() {
        let offset = v(0.4, -0.7, 0.1);
        let turn = compute_quat_between_unit_vectors(VEC3_AXIS_Y, VEC3_AXIS_Z);
        let half = v(0.25, 0.5, 0.3);
        let turned_half = v(0.25, 0.3, 0.5);
        assert_same_box(half, placed(offset), half);
        assert_same_box(half, Transform::new(VEC3_ZERO, turn), turned_half);
        assert_same_box(half, Transform::new(offset, turn), turned_half);
    }

    fn points_on_the_capsule(capsule: &Capsule) -> Vec<Vec3> {
        let across = 4;
        let between = PI / fix!(3.0);
        let mut points = Vec::new();
        let mut angle1 = -fix!(0.5) * PI;
        for end in [ONE, -ONE] {
            for _ in 0..across {
                let ring = capsule.radius * sin(angle1);
                let mut angle2 = -fix!(0.5) * PI;
                for _ in 0..across {
                    points.push(Vec3::new(
                        end + capsule.radius * cos(angle1),
                        ring * cos(angle2),
                        ring * sin(angle2),
                    ));
                    angle2 += between;
                }
                angle1 += between;
            }
            angle1 = fix!(0.5) * PI;
        }
        points
    }

    #[test]
    fn of_a_capsule_is_between_a_hull_inside_and_a_box_around() {
        let capsule = test_capsule();
        let mass = geometry::compute_capsule_mass(&capsule, ONE);
        let half_length = fix!(0.5) * distance(capsule.center1, capsule.center2);
        let around = make_box_hull(capsule.radius + half_length, capsule.radius, capsule.radius);
        let upper = hull::compute_hull_mass(&around.base, ONE);
        let inside = create_hull(&points_on_the_capsule(&capsule), 32).unwrap();
        let lower = hull::compute_hull_mass(&inside, ONE);
        assert!(lower.mass < mass.mass && mass.mass < upper.mass);
        let diagonal = |mass: &MassData| [mass.inertia.cx.x, mass.inertia.cy.y, mass.inertia.cz.z];
        for axis in 0..3 {
            assert!(diagonal(&lower)[axis] < diagonal(&mass)[axis]);
            assert!(diagonal(&mass)[axis] < diagonal(&upper)[axis]);
        }
    }

    #[test]
    fn of_a_shape_follows_its_density() {
        let (mut world, _) = world_with_body();
        let body = add_body(&mut world, BodyType::Dynamic, VEC3_ZERO);
        let def = ShapeDef {
            density: ONE,
            ..ShapeDef::default()
        };
        let hull = unit_box().base;
        let shape = create_hull_shape(&mut world, body, &def, &hull);
        near(body_get_mass(&world, body), fix!(8.0), EIGHT_STEPS);
        shape_set_density(&mut world, shape, fix!(2.0), false);
        assert_eq!(shape_get_density(&world, shape), fix!(2.0));
        near(body_get_mass(&world, body), fix!(8.0), EIGHT_STEPS);
        shape_set_density(&mut world, shape, fix!(3.0), true);
        near(body_get_mass(&world, body), fix!(24.0), EIGHT_STEPS);
        assert_eq!(
            shape_compute_mass_data(&world, shape),
            hull::compute_hull_mass(&hull, fix!(3.0))
        );
    }
}

fn assert_box(value: Aabb, lower: Vec3, upper: Vec3, tolerance: Real) {
    near_vec(value.lower_bound, lower, tolerance);
    near_vec(value.upper_bound, upper, tolerance);
}

#[test]
fn boxes_fit_around_the_shapes() {
    let sphere = ball(v(1.0, 0.0, 0.0), 1.0);
    let capsule = test_capsule();
    let hull = unit_box().base;
    let still = TRANSFORM_IDENTITY;
    let around_ball = (v(0.0, -1.0, -1.0), v(2.0, 1.0, 1.0));
    let around_capsule = (v(-2.0, -1.0, -1.0), v(2.0, 1.0, 1.0));
    let around_box = (v(-1.0, -1.0, -1.0), v(1.0, 1.0, 1.0));
    let fits = |value, wanted: (Vec3, Vec3)| assert_box(value, wanted.0, wanted.1, EIGHT_STEPS);
    fits(geometry::compute_sphere_aabb(&sphere, still), around_ball);
    fits(
        geometry::compute_capsule_aabb(&capsule, still),
        around_capsule,
    );
    fits(hull::compute_hull_aabb(&hull, still), around_box);
    let shapes = [
        (ShapeGeometry::Sphere(sphere), around_ball),
        (ShapeGeometry::Capsule(capsule), around_capsule),
        (ShapeGeometry::Hull(hull.into()), around_box),
    ];
    for (geometry, wanted) in shapes {
        fits(compute_shape_aabb(&shape_of(geometry), still), wanted);
    }
}

#[test]
fn a_moving_body_gets_a_wider_box_than_a_static_one() {
    let mut world = world_without_gravity();
    let near_by = constants::speculative_distance();
    for (type_, radius, margin) in [
        (BodyType::Static, 0.2, near_by),
        (BodyType::Dynamic, 0.2, fix!(0.125) * r(0.2)),
        (BodyType::Dynamic, 4.0, constants::max_aabb_margin()),
    ] {
        let body = add_body(&mut world, type_, v(3.0, 0.0, 0.0));
        let sphere = ball(VEC3_ZERO, radius);
        let shape = create_sphere_shape(&mut world, body, &ShapeDef::default(), &sphere);
        let index = get_shape(&world, shape) as usize;
        let tight = r(radius) + near_by;
        let around = shape_get_aabb(&world, shape);
        near(around.upper_bound.x, r(3.0) + tight, EIGHT_STEPS);
        near(around.lower_bound.y, -tight, EIGHT_STEPS);
        let wide = world.fat_aabbs[index];
        near(wide.upper_bound.x, r(3.0) + tight + margin, EIGHT_STEPS);
        near(wide.lower_bound.y, -tight - margin, EIGHT_STEPS);
    }
}

fn assert_hit(hit: CastOutput, fraction: f64) {
    assert!(hit.hit);
    near_vec(hit.normal, v(-1.0, 0.0, 0.0), EIGHT_STEPS);
    near(hit.fraction, r(fraction), EIGHT_STEPS);
}

#[test]
fn a_ray_hits_each_shape() {
    let input = RayCastInput {
        origin: v(-4.0, 0.0, 0.0),
        translation: v(8.0, 0.0, 0.0),
        max_fraction: ONE,
    };
    let sphere = ball(v(1.0, 0.0, 0.0), 1.0);
    let hull = unit_box().base;
    assert_hit(geometry::ray_cast_sphere(&sphere, &input), 0.5);
    assert_hit(geometry::ray_cast_capsule(&test_capsule(), &input), 0.25);
    assert_hit(hull::ray_cast_hull(&hull, &input), 0.375);
    let shapes = [
        (ShapeGeometry::Sphere(sphere), 0.5),
        (ShapeGeometry::Capsule(test_capsule()), 0.25),
        (ShapeGeometry::Hull(hull.into()), 0.375),
    ];
    for (geometry, fraction) in shapes {
        let shape = shape_of(geometry);
        assert_hit(ray_cast_shape(&shape, TRANSFORM_IDENTITY, &input), fraction);
    }
}

#[test]
fn a_ray_from_inside_reports_its_start() {
    let sphere = ball(VEC3_ZERO, 1.0);
    let capsule = pill(v(-1.0, 0.0, 0.0), v(1.0, 0.0, 0.0), 0.5);
    let hull = unit_box().base;
    let shapes = [
        (
            ShapeGeometry::Sphere(sphere),
            v(0.2, 0.0, 0.0),
            v(3.0, 0.0, 0.0),
        ),
        (ShapeGeometry::Capsule(capsule), VEC3_ZERO, v(0.0, 3.0, 0.0)),
        (
            ShapeGeometry::Hull(hull.into()),
            v(0.3, 0.2, 0.1),
            v(3.0, 0.0, 0.0),
        ),
    ];
    for (geometry, inside, outside) in shapes {
        let shape = shape_of(geometry);
        let cast = |origin, translation| {
            let input = RayCastInput {
                origin,
                translation,
                max_fraction: ONE,
            };
            ray_cast_shape(&shape, TRANSFORM_IDENTITY, &input)
        };
        for translation in [v(8.0, 0.0, 0.0), VEC3_ZERO] {
            let hit = cast(inside, translation);
            assert!(hit.hit);
            assert_eq!(hit.fraction, Real::ZERO);
            assert_eq!(hit.normal, VEC3_ZERO);
            near_distance(hit.point, inside, EIGHT_STEPS);
        }
        assert!(!cast(outside, VEC3_ZERO).hit);
    }
}

fn dynamic_ball(world: &mut World, def: &ShapeDef) -> (BodyId, ShapeId) {
    let body = add_body(world, BodyType::Dynamic, VEC3_ZERO);
    let shape = create_sphere_shape(world, body, def, &ball(VEC3_ZERO, 0.5));
    (body, shape)
}

#[test]
fn a_shape_keeps_its_name() {
    let mut world = World::new(&WorldDef::default());
    let (_, shape) = dynamic_ball(&mut world, &ShapeDef::default());
    assert_eq!(shape_get_name(&world, shape), "");
    let def = ShapeDef {
        name: "box".to_string(),
        ..ShapeDef::default()
    };
    let (_, named) = dynamic_ball(&mut world, &def);
    assert_eq!(shape_get_name(&world, named), "box");
    for name in ["wheel", "abcdefghijklmnopqrstuvwxyz", ""] {
        shape_set_name(&mut world, shape, name);
        assert_eq!(shape_get_name(&world, shape), name);
    }
    assert_eq!(shape_get_name(&world, named), "box");
}

#[test]
fn each_event_switch_moves_only_itself() {
    let mut world = World::new(&WorldDef::default());
    let def = ShapeDef {
        enable_sensor_events: true,
        enable_contact_events: true,
        enable_hit_events: true,
        enable_pre_solve_events: true,
        ..ShapeDef::default()
    };
    let (_, shape) = dynamic_ball(&mut world, &def);
    let switches = |world: &World| {
        [
            shape_are_sensor_events_enabled(world, shape),
            shape_are_contact_events_enabled(world, shape),
            shape_are_hit_events_enabled(world, shape),
            shape_are_pre_solve_events_enabled(world, shape),
        ]
    };
    assert_eq!(switches(&world), [true, true, true, true]);
    shape_enable_sensor_events(&mut world, shape, false);
    assert_eq!(switches(&world), [false, true, true, true]);
    shape_enable_sensor_events(&mut world, shape, true);
    shape_enable_hit_events(&mut world, shape, false);
    assert_eq!(switches(&world), [true, true, false, true]);
    shape_enable_contact_events(&mut world, shape, false);
    shape_enable_pre_solve_events(&mut world, shape, false);
    assert_eq!(switches(&world), [true, false, false, false]);
}

#[test]
fn materials_are_stored_as_given() {
    let (mut world, body) = world_with_body();
    let single = SurfaceMaterial {
        restitution: r(0.1),
        ..material(0.3, 7)
    };
    let pair = [material(0.5, 10), material(0.5, 11)];
    let sphere = ball(v(1.0, 0.0, 0.0), 1.0);
    let one = create_sphere_shape(&mut world, body, &made_of(&[single]), &sphere);
    let two = create_capsule_shape(&mut world, body, &made_of(&pair), &test_capsule());
    let bytes = |materials: &[SurfaceMaterial]| -> Vec<_> {
        materials
            .iter()
            .map(|material| material.to_bytes())
            .collect()
    };
    assert!(stored(&world, one).materials.is_empty());
    assert_eq!(stored(&world, one).material_count(), 1);
    assert_eq!(
        bytes(stored(&world, one).shape_materials()),
        bytes(&[single])
    );
    assert_eq!(bytes(&stored(&world, two).materials), bytes(&pair));

    let changed = SurfaceMaterial {
        restitution: r(0.2),
        ..material(0.6, 20)
    };
    shape_set_surface_material(&mut world, one, changed);
    assert_eq!(shape_get_surface_material(&world, one), changed);
    shape_set_mesh_material(&mut world, two, changed, 1);
    assert_eq!(shape_get_mesh_surface_material(&world, two, 0), pair[0]);
    assert_eq!(shape_get_mesh_surface_material(&world, two, 1), changed);
    assert_eq!(
        bytes(stored(&world, two).shape_materials()),
        bytes(&[pair[0], changed])
    );

    shape_set_friction(&mut world, two, r(0.9));
    shape_set_restitution(&mut world, two, r(0.4));
    assert_eq!(shape_get_friction(&world, two), r(0.9));
    assert_eq!(shape_get_restitution(&world, two), r(0.4));
    assert_eq!(stored(&world, two).get_material(0).friction, r(0.9));
    assert_eq!(shape_get_mesh_surface_material(&world, two, 1), changed);
}

fn flat_field(material_indices: Vec<u8>) -> HeightFieldData {
    create_height_field(&HeightFieldDef {
        heights: vec![Real::ZERO; 9],
        material_indices,
        scale: VEC3_ONE,
        count_x: 3,
        count_z: 3,
        global_minimum_height: -ONE,
        global_maximum_height: ONE,
        clockwise_winding: false,
    })
}

#[test]
fn a_triangle_names_the_material_of_its_mesh_or_height_field() {
    let (mut world, body) = world_with_body();
    let def = made_of(&[material(0.5, 10), material(0.5, 20)]);
    let mesh = two_material_mesh();
    let on_mesh = create_mesh_shape(&mut world, body, &def, &mesh, VEC3_ONE);
    for (triangle, &index) in mesh.material_indices.iter().enumerate() {
        let wanted = 10 + 10 * index as u64;
        let shape = stored(&world, on_mesh);
        assert_eq!(shape.get_shape_user_material_id(triangle as i32), wanted);
    }
    let field = flat_field(vec![0, 1, 1, 0]);
    let on_field = create_height_field_shape(&mut world, body, &def, &field);
    let ids: Vec<u64> = (0..8)
        .map(|triangle| stored(&world, on_field).get_shape_user_material_id(triangle))
        .collect();
    assert_eq!(ids, [10, 10, 20, 20, 20, 20, 10, 10]);
}

fn same_place<T>(first: &T, second: *const T) -> bool {
    std::ptr::eq(first, second)
}

#[test]
fn equal_hulls_share_one_copy() {
    let mut world = World::new(&WorldDef::default());
    let def = ShapeDef::default();
    let half = v(0.5, 0.5, 0.5);
    let bodies = [(); 4].map(|_| add_body(&mut world, BodyType::Dynamic, VEC3_ZERO));
    let hull = make_box_hull(half.x, half.y, half.z).base;
    let first = create_hull_shape(&mut world, bodies[0], &def, &hull);
    let second = create_hull_shape(&mut world, bodies[1], &def, &hull);
    let shared: *const _ = shape_get_hull(&world, first).unwrap();
    assert!(same_place(shape_get_hull(&world, second).unwrap(), shared));
    assert!(!same_place(&hull, shared));

    let same = make_box_hull(half.x, half.y, half.z).base;
    let third = create_hull_shape(&mut world, bodies[2], &def, &same);
    assert!(same_place(shape_get_hull(&world, third).unwrap(), shared));
    destroy_shape(&mut world, third, true);

    let small_hull = make_box_hull(r(0.3), r(0.3), r(0.3)).base;
    let fourth = create_hull_shape(&mut world, bodies[3], &def, &small_hull);
    let own: *const _ = shape_get_hull(&world, fourth).unwrap();
    let copy = shape_get_hull(&world, fourth).unwrap().clone();
    shape_set_hull(&mut world, fourth, &copy);
    assert!(same_place(shape_get_hull(&world, fourth).unwrap(), own));
    assert_eq!(world.hull_database.len(), 2);
    destroy_shape(&mut world, fourth, true);
    assert_eq!(world.hull_database.len(), 1);

    destroy_shape(&mut world, first, true);
    assert!(same_place(shape_get_hull(&world, second).unwrap(), shared));
    destroy_shape(&mut world, second, true);
    assert!(world.hull_database.is_empty());
}

#[test]
fn a_transformed_hull_is_baked_into_its_own_shape() {
    let (mut world, body) = world_with_body();
    let def = ShapeDef::default();
    let hull = make_box_hull(r(0.25), r(0.5), r(0.75)).base;
    let pose = Transform::new(v(2.0, 3.0, 4.0), quarter_turn(VEC3_AXIS_Z));
    let scale = v(2.0, 1.0, 1.0);
    let add =
        |world: &mut World| create_transformed_hull_shape(world, body, &def, &hull, pose, scale);
    let first = add(&mut world);
    let second = add(&mut world);
    assert!(shape_is_valid(&world, first));
    assert_eq!(world.hull_database.len(), 1);
    let baked = shape_get_hull(&world, first).unwrap();
    assert!(same_place(shape_get_hull(&world, second).unwrap(), baked));
    let corners = hull::get_hull_points(baked);
    assert_eq!(corners.len(), 8);
    for &corner in corners {
        let from_center = corner - pose.p;
        near(from_center.x.abs(), r(0.5), EIGHT_STEPS);
        near(from_center.y.abs(), r(0.5), EIGHT_STEPS);
        near(from_center.z.abs(), r(0.75), EIGHT_STEPS);
    }
    near_vec(get_shape_centroid(stored(&world, first)), pose.p, r(1e-3));
    destroy_shape(&mut world, first, true);
    destroy_shape(&mut world, second, true);
    assert!(world.hull_database.is_empty());
}

mod shapes_without_a_hash {
    use super::*;

    fn all_refused() -> bool {
        let (mut world, body) = world_with_body();
        let def = ShapeDef::default();
        let mut hull = unit_box().base;
        hull.hash = 0;
        let mut mesh = two_material_mesh();
        mesh.hash = 0;
        let mut field = flat_field(vec![0; 4]);
        field.hash = 0;
        let shapes = [
            create_hull_shape(&mut world, body, &def, &hull),
            create_transformed_hull_shape(
                &mut world,
                body,
                &def,
                &hull,
                TRANSFORM_IDENTITY,
                VEC3_ONE,
            ),
            create_mesh_shape(&mut world, body, &def, &mesh, VEC3_ONE),
            create_height_field_shape(&mut world, body, &def, &field),
        ];
        shapes.iter().all(|&shape| !shape_is_valid(&world, shape))
    }

    #[test]
    #[cfg_attr(debug_assertions, should_panic(expected = "hash != 0"))]
    fn are_refused() {
        assert!(all_refused());
    }
}

#[test]
fn a_moving_body_takes_no_height_field() {
    let mut world = World::new(&WorldDef::default());
    let body = add_body(&mut world, BodyType::Dynamic, VEC3_ZERO);
    let field = flat_field(vec![0; 4]);
    let shape = create_height_field_shape(&mut world, body, &ShapeDef::default(), &field);
    assert!(!shape_is_valid(&world, shape));
}

#[test]
fn a_short_capsule_becomes_a_ball() {
    let (mut world, body) = world_with_body();
    let def = ShapeDef::default();
    let half_slop = fix!(0.5) * constants::linear_slop();
    let short = Capsule {
        center1: Vec3::new(-half_slop, ONE, Real::ZERO),
        center2: Vec3::new(half_slop, ONE, Real::ZERO),
        radius: r(0.4),
    };
    let shape = create_capsule_shape(&mut world, body, &def, &short);
    assert_eq!(shape_get_type(&world, shape), ShapeType::Sphere);
    let sphere = shape_get_sphere(&world, shape);
    assert_eq!(sphere, ball(v(0.0, 1.0, 0.0), 0.4));
}

#[test]
fn an_old_id_stays_invalid_when_its_place_is_used_again() {
    let (mut world, body) = world_with_body();
    let def = ShapeDef {
        user_data: 77,
        ..ShapeDef::default()
    };
    let sphere = ball(VEC3_ZERO, 1.0);
    let old = create_sphere_shape(&mut world, body, &def, &sphere);
    assert_eq!(shape_get_body(&world, old), body);
    assert_eq!(shape_get_world(&world, old).index1, old.world0 + 1);
    assert_eq!(shape_get_user_data(&world, old), 77);
    shape_set_user_data(&mut world, old, 78);
    assert_eq!(shape_get_user_data(&world, old), 78);
    assert!(!shape_is_sensor(&world, old));
    destroy_shape(&mut world, old, true);
    assert!(!shape_is_valid(&world, old));
    let new = create_sphere_shape(&mut world, body, &def, &sphere);
    assert_eq!(new.index1, old.index1);
    assert!(shape_is_valid(&world, new) && !shape_is_valid(&world, old));
}

#[test]
fn a_new_geometry_replaces_the_old_one_with_its_box_and_hull() {
    let (mut world, body) = world_with_body();
    let hull = unit_box().base;
    let shape = create_hull_shape(&mut world, body, &ShapeDef::default(), &hull);
    let top = |world: &World| {
        shape_get_aabb(world, shape).upper_bound.y - constants::speculative_distance()
    };
    near(top(&world), ONE, EIGHT_STEPS);

    let sphere = ball(VEC3_ZERO, 2.0);
    shape_set_sphere(&mut world, shape, &sphere);
    assert_eq!(shape_get_sphere(&world, shape), sphere);
    assert!(world.hull_database.is_empty());
    near(top(&world), r(2.0), EIGHT_STEPS);

    let capsule = pill(VEC3_ZERO, v(0.0, 3.0, 0.0), 0.25);
    shape_set_capsule(&mut world, shape, &capsule);
    assert_eq!(shape_get_capsule(&world, shape), capsule);
    near(top(&world), r(3.25), EIGHT_STEPS);

    shape_set_hull(&mut world, shape, &hull);
    assert_eq!(shape_get_type(&world, shape), ShapeType::Hull);
    near(top(&world), ONE, EIGHT_STEPS);

    let mesh = create_box_mesh(VEC3_ZERO, v(1.0, 2.0, 3.0), true).unwrap();
    shape_set_mesh(&mut world, shape, &mesh, v(1.0, 2.5, 1.0));
    assert!(world.hull_database.is_empty());
    let kept = shape_get_mesh(&world, shape).unwrap();
    assert_eq!(kept.data.hash, mesh.hash);
    assert_eq!(kept.scale, v(1.0, 2.5, 1.0));
    near(top(&world), r(5.0), EIGHT_STEPS);

    let field = flat_field(vec![0; 4]);
    let field_shape = create_height_field_shape(&mut world, body, &ShapeDef::default(), &field);
    let kept = shape_get_height_field(&world, field_shape).unwrap();
    assert_eq!(kept.hash, field.hash);
}

fn ball_on_a_floor() -> (World, ShapeId, BodyId, ShapeId) {
    let mut world = World::new(&WorldDef::default());
    let def = ShapeDef::default();
    let below = at(Real::ZERO, -ONE, Real::ZERO);
    let half = v(10.0, 1.0, 10.0);
    let (_, floor) = add_box(&mut world, BodyType::Static, below, half, &def);
    let body = add_body(&mut world, BodyType::Dynamic, v(0.0, 0.5, 0.0));
    let shape = create_sphere_shape(&mut world, body, &def, &ball(VEC3_ZERO, 0.5));
    step(&mut world, 5);
    (world, floor, body, shape)
}

#[test]
fn contact_data_tells_what_touches_a_shape() {
    let (mut world, floor, body, shape) = ball_on_a_floor();
    let apart = create_sphere_shape(
        &mut world,
        body,
        &ShapeDef::default(),
        &ball(v(0.0, 3.0, 0.0), 0.5),
    );
    step(&mut world, 1);
    assert!(shape_get_contact_capacity(&world, shape) >= 1);
    let contacts = shape_get_contact_data(&world, shape, 8);
    assert_eq!(contacts.len(), 1);
    let ids = [contacts[0].shape_id_a, contacts[0].shape_id_b];
    assert!(ids.contains(&floor) && ids.contains(&shape));
    let up = contacts[0].manifolds[0].normal.y.abs();
    near(up, ONE, EIGHT_STEPS);
    assert!(shape_get_contact_data(&world, shape, 0).is_empty());
    assert!(shape_get_contact_data(&world, apart, 8).is_empty());
}

#[test]
fn a_changed_shape_forgets_its_contacts_and_finds_new_ones() {
    let (mut world, _, body, shape) = ball_on_a_floor();
    let touching = |world: &World| shape_get_contact_data(world, shape, 8).len();
    assert_eq!(touching(&world), 1);
    shape_set_sphere(&mut world, shape, &ball(VEC3_ZERO, 0.25));
    assert_eq!(touching(&world), 0);
    step(&mut world, 60);
    assert_eq!(touching(&world), 1);
    near(body_get_position(&world, body).y, r(0.25), r(0.01));
}

#[test]
fn a_new_filter_drops_the_contact_at_once_or_later() {
    for at_once in [true, false] {
        let (mut world, _, body, shape) = ball_on_a_floor();
        let nothing = Filter {
            mask_bits: 0,
            ..Filter::default()
        };
        shape_set_filter(&mut world, shape, nothing, at_once);
        assert_eq!(shape_get_filter(&world, shape), nothing);
        let left = shape_get_contact_data(&world, shape, 8).len();
        assert_eq!(left, !at_once as usize);
        step(&mut world, 30);
        let fell = body_get_position(&world, body).y < Real::ZERO;
        assert_eq!(fell, at_once);
    }
}

#[test]
fn a_new_category_is_seen_by_the_queries() {
    let (mut world, body) = world_with_body();
    let of_category = |category_bits| Filter {
        category_bits,
        ..Filter::default()
    };
    let def = ShapeDef {
        filter: of_category(1),
        ..ShapeDef::default()
    };
    let shape = create_sphere_shape(&mut world, body, &def, &ball(VEC3_ZERO, 0.5));
    step(&mut world, 1);
    shape_set_filter(&mut world, shape, of_category(2), true);
    let query = QueryFilter {
        mask_bits: 2,
        ..QueryFilter::default()
    };
    let down = v(0.0, -4.0, 0.0);
    let hit = tickora_solver::world::world_cast_ray_closest(&world, v(0.0, 3.0, 0.0), down, &query);
    assert_eq!(hit.shape_id, shape);
}

#[test]
fn groups_come_before_masks() {
    let filter = |category_bits, mask_bits, group_index| Filter {
        category_bits,
        mask_bits,
        group_index,
    };
    assert!(should_shapes_collide(filter(1, 2, 0), filter(2, 1, 0)));
    assert!(!should_shapes_collide(filter(1, 2, 0), filter(2, 4, 0)));
    assert!(!should_shapes_collide(filter(1, 4, 0), filter(2, 1, 0)));
    assert!(should_shapes_collide(filter(1, 0, 3), filter(2, 0, 3)));
    assert!(!should_shapes_collide(filter(1, 2, -3), filter(2, 1, -3)));
    assert!(should_shapes_collide(filter(1, 2, 3), filter(2, 1, -3)));
    let asks = |category_bits, mask_bits| QueryFilter {
        category_bits,
        mask_bits,
        ..QueryFilter::default()
    };
    assert!(should_query_collide(&filter(1, 2, 0), &asks(2, 1)));
    assert!(!should_query_collide(&filter(1, 2, 0), &asks(4, 1)));
    assert!(!should_query_collide(&filter(1, 2, 0), &asks(2, 4)));
}

#[test]
fn the_closest_point_and_a_ray_follow_the_body() {
    let (mut world, body) = world_with_body();
    let sphere = ball(v(2.0, 0.0, 0.0), 0.5);
    let shape = create_sphere_shape(&mut world, body, &ShapeDef::default(), &sphere);
    body::body_set_transform(
        &mut world,
        body,
        v(0.0, 0.0, 7.0),
        quarter_turn(VEC3_AXIS_Z),
    );
    let point = shape_get_closest_point(&world, shape, v(0.0, 9.0, 7.0));
    near_vec(point, v(0.0, 2.5, 7.0), r(1e-3));
    let hit = shape_ray_cast(&world, shape, v(0.0, 9.0, 7.0), v(0.0, -10.0, 0.0));
    assert!(hit.hit);
    near(hit.fraction, r(0.65), r(1e-3));
    near_vec(hit.point, v(0.0, 2.5, 7.0), r(1e-3));
    near_vec(hit.normal, VEC3_AXIS_Y, r(1e-3));
}

#[test]
fn extents_and_centers_of_every_kind() {
    let from = v(1.0, 0.0, 0.0);
    let extent = |shape: &Shape| compute_shape_extent(shape, from);
    let sphere = shape_of(ShapeGeometry::Sphere(ball(v(3.0, 0.0, -1.0), 0.5)));
    near(extent(&sphere).min_extent, r(0.5), EIGHT_STEPS);
    near_vec(extent(&sphere).max_extent, v(2.5, 0.5, 1.5), EIGHT_STEPS);
    let capsule = shape_of(ShapeGeometry::Capsule(pill(
        v(-3.0, 0.0, 0.0),
        v(2.0, 1.0, 0.0),
        0.5,
    )));
    near(extent(&capsule).min_extent, r(0.5), EIGHT_STEPS);
    near_vec(extent(&capsule).max_extent, v(4.5, 1.5, 0.5), EIGHT_STEPS);
    near_vec(get_shape_centroid(&capsule), v(-0.5, 0.5, 0.0), EIGHT_STEPS);
    let hull = hull_shape(v(1.0, 2.0, 3.0));
    near_vec(extent(&hull).max_extent, v(2.0, 2.0, 3.0), EIGHT_STEPS);
    let mesh = create_box_mesh(v(5.0, 0.0, 0.0), v(1.0, 2.0, 3.0), true).unwrap();
    let mesh = shape_of(ShapeGeometry::Mesh {
        data: mesh.into(),
        scale: VEC3_ONE,
    });
    near_vec(get_shape_centroid(&mesh), v(5.0, 0.0, 0.0), EIGHT_STEPS);
    near_vec(extent(&mesh).max_extent, v(5.0, 2.0, 3.0), EIGHT_STEPS);
    assert_eq!(compute_shape_mass(&mesh), MassData::default());
    let field = shape_of(ShapeGeometry::HeightField(flat_field(vec![0; 4]).into()));
    let center = get_shape_centroid(&field);
    near(center.x, ONE, r(0.01));
    near(center.z, ONE, r(0.01));
}

#[test]
fn the_area_seen_along_a_direction() {
    let sphere = shape_of(ShapeGeometry::Sphere(ball(VEC3_ZERO, 2.0)));
    near(
        get_shape_projected_area(&sphere, VEC3_AXIS_X),
        fix!(4.0) * PI,
        EIGHT_STEPS,
    );
    let capsule = shape_of(ShapeGeometry::Capsule(test_capsule()));
    near(
        get_shape_projected_area(&capsule, VEC3_AXIS_X),
        PI,
        EIGHT_STEPS,
    );
    near(
        get_shape_projected_area(&capsule, VEC3_AXIS_Y),
        PI + fix!(4.0),
        EIGHT_STEPS,
    );
    let hull = hull_shape(v(1.0, 2.0, 3.0));
    near(
        get_shape_projected_area(&hull, VEC3_AXIS_X),
        fix!(24.0),
        EIGHT_STEPS,
    );
    near(
        get_shape_projected_area(&hull, VEC3_AXIS_Z),
        fix!(8.0),
        EIGHT_STEPS,
    );
}

fn slide(from: Vec3, to: Vec3) -> Sweep {
    Sweep {
        local_center: VEC3_ZERO,
        c1: from,
        c2: to,
        q1: QUAT_IDENTITY,
        q2: QUAT_IDENTITY,
    }
}

#[test]
fn a_swept_box_covers_the_way_up_to_the_time() {
    let way = slide(VEC3_ZERO, v(10.0, 0.0, 0.0));
    let capsule = pill(v(-1.0, 0.0, 0.0), v(1.0, 0.0, 0.0), 0.5);
    for (shape, x, y) in [
        (
            shape_of(ShapeGeometry::Sphere(ball(VEC3_ZERO, 0.5))),
            0.5,
            0.5,
        ),
        (shape_of(ShapeGeometry::Capsule(capsule)), 1.5, 0.5),
        (hull_shape(v(1.0, 2.0, 0.5)), 1.0, 2.0),
    ] {
        let swept = compute_swept_shape_aabb(&shape, &way, fix!(0.5));
        assert_box(swept, v(-x, -y, -0.5), v(5.0 + x, y, 0.5), EIGHT_STEPS);
    }
}

#[test]
fn a_fast_ball_reaches_every_kind_of_wall_in_time() {
    let bullet = shape_of(ShapeGeometry::Sphere(ball(VEC3_ZERO, 0.25)));
    let floor = create_box_mesh(v(0.0, -1.0, 0.0), v(4.0, 1.0, 4.0), true).unwrap();
    let still = slide(VEC3_ZERO, VEC3_ZERO);
    let walls = [
        hull_shape(v(4.0, 0.001, 4.0)),
        shape_of(ShapeGeometry::Mesh {
            data: floor.into(),
            scale: VEC3_ONE,
        }),
        shape_of(ShapeGeometry::HeightField(flat_field(vec![0; 4]).into())),
    ];
    for wall in &walls {
        let hit =
            |from, to, limit| shape_time_of_impact(wall, &bullet, &still, &slide(from, to), limit);
        let down = hit(v(0.7, 5.0, 0.6), v(0.7, -5.0, 0.6), ONE);
        assert_eq!(down.state, ToiState::Hit);
        near(down.fraction, r(0.475), r(2e-3));
        near(down.normal.y.abs(), ONE, r(1e-3));
        let short = hit(v(0.7, 5.0, 0.6), v(0.7, -5.0, 0.6), r(0.25));
        assert_ne!(short.state, ToiState::Hit);
        let beside = hit(v(20.0, 5.0, 0.0), v(20.0, -5.0, 0.0), ONE);
        assert_ne!(beside.state, ToiState::Hit);
    }
}

#[test]
fn a_sunken_cube_falls_back_to_its_center_and_the_back_of_a_mesh_is_open() {
    let half = v(0.5, 0.5, 0.5);
    let floor = create_box_mesh(v(0.0, -1.0, 0.0), v(4.0, 1.0, 4.0), true).unwrap();
    let floor = shape_of(ShapeGeometry::Mesh {
        data: floor.into(),
        scale: VEC3_ONE,
    });
    let cube = hull_shape(half);
    let still = slide(VEC3_ZERO, VEC3_ZERO);
    let sink = slide(v(0.0, 0.45, 0.0), v(0.0, -3.55, 0.0));
    let output = shape_time_of_impact(&floor, &cube, &still, &sink, ONE);
    assert_eq!(output.state, ToiState::Hit);
    assert!(output.used_fallback);
    assert!(output.fraction > Real::ZERO && output.fraction < r(0.1));

    let sheet = shape_of(ShapeGeometry::Mesh {
        data: two_material_mesh().into(),
        scale: VEC3_ONE,
    });
    let bullet = shape_of(ShapeGeometry::Sphere(ball(VEC3_ZERO, 0.25)));
    let from_below = slide(v(-2.0, -3.0, 0.0), v(-2.0, -0.1, 0.0));
    let missed = shape_time_of_impact(&sheet, &bullet, &still, &from_below, ONE);
    assert_ne!(missed.state, ToiState::Hit);
    let from_above = slide(v(-2.0, 3.0, 0.0), v(-2.0, -3.0, 0.0));
    let hit = shape_time_of_impact(&sheet, &bullet, &still, &from_above, ONE);
    near(hit.fraction, r(2.75 / 6.0), r(2e-3));
}

#[test]
fn every_kind_answers_the_shape_queries_in_a_moved_frame() {
    use tickora_solver::distance::make_proxy;
    use tickora_solver::geometry::{PlaneResult, ShapeCastInput};
    let floor = create_box_mesh(v(1.0, -1.0, 1.0), v(1.0, 1.0, 1.0), true).unwrap();
    let hull = make_transformed_box_hull(ONE, ONE, ONE, placed(v(1.0, -1.0, 1.0))).base;
    let shapes = [
        ShapeGeometry::Sphere(ball(v(1.0, -1.0, 1.0), 1.0)),
        ShapeGeometry::Capsule(pill(v(0.0, -1.0, 1.0), v(2.0, -1.0, 1.0), 1.0)),
        ShapeGeometry::Hull(hull.into()),
        ShapeGeometry::Mesh {
            data: floor.into(),
            scale: VEC3_ONE,
        },
        ShapeGeometry::HeightField(flat_field(vec![0; 4]).into()),
    ]
    .map(shape_of);
    let pose = Transform::new(v(5.0, 6.0, 7.0), quarter_turn(VEC3_AXIS_X));
    let to_world = |x, y, z| mul_add(pose.p, ONE, rotate_vector(pose.q, v(x, y, z)));
    let outward = rotate_vector(pose.q, VEC3_AXIS_Y);
    for shape in &shapes {
        let start = to_world(1.1, 2.0, 0.9);
        let inward = rotate_vector(pose.q, v(0.0, -4.0, 0.0));
        let ray = RayCastInput {
            origin: start,
            translation: inward,
            max_fraction: ONE,
        };
        let hit = ray_cast_shape(shape, pose, &ray);
        assert!(hit.hit);
        near(hit.fraction, r(0.5), r(0.01));
        near_distance(hit.point, to_world(1.1, 0.0, 0.9), r(0.02));
        near_distance(hit.normal, outward, r(0.2));

        let cast = ShapeCastInput {
            proxy: make_proxy(&[start], r(0.5)),
            translation: inward,
            max_fraction: ONE,
            can_encroach: false,
        };
        let hit = shape_cast_shape(shape, pose, &cast);
        assert!(hit.hit);
        near(hit.fraction, r(0.375), r(0.01));
        near_distance(hit.normal, outward, r(0.2));

        let touching = make_proxy(&[to_world(1.0, 0.4, 1.0)], r(0.5));
        let apart = make_proxy(&[to_world(1.0, 0.6, 1.0)], r(0.5));
        assert!(overlap_shape(shape, pose, &touching));
        assert!(!overlap_shape(shape, pose, &apart));

        let mut planes = [PlaneResult::default(); 8];
        let mover = Capsule {
            center1: to_world(1.0, 0.4, 1.0),
            center2: to_world(1.0, 1.4, 1.0),
            radius: r(0.5),
        };
        let count = collide_mover(&mut planes, shape, pose, &mover);
        assert!(count >= 1);
        near(planes[0].plane.offset, r(0.1), r(0.01));
        near_distance(planes[0].plane.normal, outward, r(0.01));
        let depth = match shape.shape_type() {
            ShapeType::Sphere | ShapeType::Capsule => -1.0,
            _ => 0.0,
        };
        near_distance(planes[0].point, to_world(1.0, depth, 1.0), r(0.01));
        assert_eq!(collide_mover(&mut [], shape, pose, &mover), 0);
    }
}

#[test]
fn a_proxy_holds_the_points_of_the_shape() {
    let capsule = test_capsule();
    let proxy = make_shape_proxy(&shape_of(ShapeGeometry::Capsule(capsule)));
    assert_eq!((proxy.count, proxy.radius), (2, ONE));
    assert_eq!(proxy.points[..2], [capsule.center1, capsule.center2]);
    let sphere = make_shape_proxy(&shape_of(ShapeGeometry::Sphere(ball(VEC3_AXIS_X, 0.5))));
    assert_eq!((sphere.count, sphere.radius), (1, r(0.5)));
    assert_eq!(sphere.points[0], VEC3_AXIS_X);
    let hull = make_shape_proxy(&hull_shape(VEC3_ONE));
    assert_eq!((hull.count, hull.radius), (8, Real::ZERO));
}

mod wind {
    use super::*;

    type Triple = [f64; 3];

    struct Breeze {
        wind: Triple,
        drag: f64,
        lift: f64,
        max_speed: f64,
    }

    const BREEZE: Breeze = Breeze {
        wind: [12.0, 3.0, -4.0],
        drag: 0.8,
        lift: 0.5,
        max_speed: 9.0,
    };

    const VELOCITY: Triple = [1.0, 2.0, 0.5];
    const AIR_DENSITY: f64 = 1.225;

    fn dot(a: Triple, b: Triple) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    fn cross(a: Triple, b: Triple) -> Triple {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn plus(a: Triple, scale: f64, b: Triple) -> Triple {
        [
            a[0] + scale * b[0],
            a[1] + scale * b[1],
            a[2] + scale * b[2],
        ]
    }

    fn triple(value: Vec3) -> Triple {
        [to_f64(value.x), to_f64(value.y), to_f64(value.z)]
    }

    fn vector(value: Triple) -> Vec3 {
        v(value[0], value[1], value[2])
    }

    fn flow(breeze: &Breeze) -> (Triple, f64) {
        let relative = plus(breeze.wind, -breeze.drag, VELOCITY);
        let speed = dot(relative, relative).sqrt();
        let direction = plus([0.0; 3], 1.0 / speed, relative);
        let speed = speed.min(breeze.max_speed);
        (direction, 0.5 * AIR_DENSITY * speed * speed)
    }

    fn push(breeze: &Breeze, normal: Triple, area: f64) -> Triple {
        let (direction, pressure) = flow(breeze);
        let lifted = cross(cross(normal, direction), direction);
        let along = plus(direction, breeze.lift, lifted);
        plus([0.0; 3], pressure * area, along)
    }

    fn turn() -> Quat {
        make_quat_from_axis_angle(VEC3_AXIS_Z, r(0.6))
    }

    fn blow(geometry: ShapeGeometry, breeze: &Breeze) -> (Triple, Triple) {
        let mut world = world_without_gravity();
        let body = create_body(
            &mut world,
            &BodyDef {
                type_: BodyType::Dynamic,
                position: v(100.0, 0.0, 0.0),
                rotation: turn(),
                linear_velocity: vector(VELOCITY),
                ..BodyDef::default()
            },
        );
        let def = ShapeDef::default();
        let anchor = ball(VEC3_ZERO, 1.0);
        create_sphere_shape(&mut world, body, &def, &anchor);
        let light = ShapeDef {
            density: Real::ZERO,
            ..ShapeDef::default()
        };
        let shape = match &geometry {
            ShapeGeometry::Sphere(sphere) => create_sphere_shape(&mut world, body, &light, sphere),
            ShapeGeometry::Capsule(capsule) => {
                create_capsule_shape(&mut world, body, &light, capsule)
            }
            ShapeGeometry::Hull(hull) => create_hull_shape(&mut world, body, &light, hull),
            _ => unreachable!(),
        };
        let (drag, lift) = (r(breeze.drag), r(breeze.lift));
        let (wind, max_speed) = (vector(breeze.wind), r(breeze.max_speed));
        shape_apply_wind(&mut world, shape, wind, drag, lift, max_speed, true);
        let sim = body::get_body_sim(&world, body::get_body_full_id(&world, body));
        (triple(sim.force), triple(sim.torque))
    }

    fn assert_blown(value: (Triple, Triple), force: Triple, torque: Triple) {
        let tolerance = r(0.05);
        near_vec(vector(value.0), vector(force), tolerance);
        near_vec(vector(value.1), vector(torque), tolerance);
        assert!(dot(force, force).sqrt() > 10.0);
    }

    fn turned(local: Triple) -> Triple {
        triple(rotate_vector(turn(), vector(local)))
    }

    #[test]
    fn drags_a_ball() {
        let (direction, pressure) = flow(&BREEZE);
        let area = std::f64::consts::PI * 0.5 * 0.5;
        let force = plus([0.0; 3], pressure * area, direction);
        let lever = turned([1.5, 0.0, 1.0]);
        let sphere = ball(v(1.5, 0.0, 1.0), 0.5);
        let blown = blow(ShapeGeometry::Sphere(sphere), &BREEZE);
        assert_blown(blown, force, cross(lever, force));
    }

    #[test]
    fn drags_and_lifts_a_capsule() {
        let (direction, _) = flow(&BREEZE);
        let axis = turned([0.0, 1.0, 0.0]);
        let around = plus(plus([0.0; 3], dot(direction, axis), axis), -1.0, direction);
        let across = cross(axis, direction);
        let length_across = 2.0 * dot(across, across).sqrt();
        let area = std::f64::consts::PI * 0.25 + 2.0 * 0.5 * length_across;
        let force = push(&BREEZE, around, area);
        let lever = plus(turned([1.0, 0.0, 0.0]), 0.5, around);
        let capsule = pill(v(1.0, -1.0, 0.0), v(1.0, 1.0, 0.0), 0.5);
        let blown = blow(ShapeGeometry::Capsule(capsule), &BREEZE);
        assert_blown(blown, force, cross(lever, force));
    }

    #[test]
    fn pushes_the_faces_of_a_box_that_look_into_it() {
        let half = [0.5, 1.0, 1.5];
        let (direction, _) = flow(&BREEZE);
        let (mut force, mut torque) = ([0.0; 3], [0.0; 3]);
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                let mut local = [0.0; 3];
                local[axis] = side;
                let normal = turned(local);
                let facing = -dot(normal, direction);
                if facing > 0.0 {
                    let face = 4.0 * half[(axis + 1) % 3] * half[(axis + 2) % 3];
                    let face_force = push(&BREEZE, normal, face * facing);
                    let lever = plus([0.0; 3], half[axis], normal);
                    force = plus(force, 1.0, face_force);
                    torque = plus(torque, 1.0, cross(lever, face_force));
                }
            }
        }
        let hull = make_box_hull(r(half[0]), r(half[1]), r(half[2])).base;
        let blown = blow(ShapeGeometry::Hull(hull.into()), &BREEZE);
        assert_blown(blown, force, torque);
    }

    #[test]
    fn wakes_a_sleeper_only_when_asked() {
        let mut world = world_without_gravity();
        let (body, shape) = dynamic_ball(&mut world, &ShapeDef::default());
        step(&mut world, 1);
        body::body_set_awake(&mut world, body, false);
        let mut blow = |wake| {
            let wind = v(10.0, 0.0, 0.0);
            shape_apply_wind(&mut world, shape, wind, ONE, Real::ZERO, r(100.0), wake);
            let index = body::get_body_full_id(&world, body);
            let force = body::get_body_sim(&world, index).force;
            (body_is_awake(&world, body), length(force) > ONE)
        };
        assert_eq!(blow(false), (false, false));
        assert_eq!(blow(true), (true, true));
    }

    #[test]
    fn leaves_static_bodies_and_meshes_alone() {
        let (mut world, body) = world_with_body();
        let def = ShapeDef::default();
        let fixed = create_sphere_shape(&mut world, body, &def, &ball(VEC3_ZERO, 1.0));
        let mover = add_body(&mut world, BodyType::Dynamic, VEC3_ZERO);
        let mesh = two_material_mesh();
        let sheet = create_mesh_shape(&mut world, mover, &def, &mesh, VEC3_ONE);
        for (body, shape) in [(body, fixed), (mover, sheet)] {
            let wind = v(10.0, 0.0, 0.0);
            shape_apply_wind(&mut world, shape, wind, ONE, ONE, r(100.0), true);
            let index = body::get_body_full_id(&world, body);
            small(length(body::get_body_sim(&world, index).force), Real::ZERO);
        }
    }
}
