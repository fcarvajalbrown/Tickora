use tickora_solver::constants::MAX_POINTS_PER_TRIANGLE;
use tickora_solver::distance::{DistanceInput, SimplexCache, make_proxy, shape_distance};
use tickora_solver::dynamic_tree::{DEFAULT_CATEGORY_BITS, DynamicTree};
use tickora_solver::fix;
use tickora_solver::geometry::{SurfaceMaterial, default_surface_material};
use tickora_solver::height_field::{
    HEIGHT_FIELD_HOLE, HeightFieldDef, convert_bytes_to_height_field, create_height_field,
    create_wave as create_wave_field, dump_height_data, load_height_field,
};
use tickora_solver::hull::{
    convert_bytes_to_hull, create_cylinder, create_hull, create_rock, find_hull_support_vertex,
    is_valid_hull, make_box_hull, make_transformed_box_hull,
};
use tickora_solver::manifold::{LocalManifold, SatCache, collide_hulls};
use tickora_solver::math_functions::{Aabb, QUAT_IDENTITY, Quat, Transform, VEC3_ZERO, Vec3};
use tickora_solver::mesh::{
    MeshDef, convert_bytes_to_mesh, create_box_mesh, create_mesh, create_wave_mesh, is_valid_mesh,
};
use tickora_solver::real::Real;

fn vec3(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Real::from_int(x), Real::from_int(y), Real::from_int(z))
}

fn box_points() -> Vec<Vec3> {
    let mut points = Vec::new();
    for x in [-1, 1] {
        for y in [-2, 2] {
            for z in [-3, 3] {
                points.push(vec3(x, y, z));
            }
        }
    }
    points
}

fn is_near(separation: Real, wanted: Real) -> bool {
    (separation - wanted).abs() <= fix!(0.001)
}

#[test]
fn a_box_hull_survives_its_bytes() {
    let hull = make_box_hull(fix!(1.0), fix!(2.0), fix!(3.0));
    assert!(is_valid_hull(&hull.base));
    assert_eq!(hull.to_bytes(), hull.base.to_bytes());
    assert_eq!(hull.base.byte_count, 720);
    let copy = convert_bytes_to_hull(&hull.to_bytes()).unwrap();
    assert!(is_valid_hull(&copy));
    assert_eq!(copy.to_bytes(), hull.to_bytes());
    assert_eq!(copy.points, hull.box_points);
    assert_eq!(copy.planes, hull.box_planes);
    assert_eq!(copy.volume, hull.base.volume);
    assert_eq!(copy.central_inertia, hull.base.central_inertia);
}

#[test]
fn a_hull_built_from_points_has_the_corners_of_the_box() {
    let hull = create_hull(&box_points(), 128).unwrap();
    assert_eq!(
        (hull.vertex_count, hull.edge_count, hull.face_count),
        (8, 24, 6)
    );
    assert!(box_points().iter().all(|point| hull.points.contains(point)));
    assert!((hull.volume - fix!(48.0)).abs() <= fix!(0.01));
    let copy = convert_bytes_to_hull(&hull.to_bytes()).unwrap();
    assert_eq!(copy.to_bytes(), hull.to_bytes());
}

#[test]
fn hull_corners_follow_the_order_of_the_list_in_the_source() {
    let points = [vec3(0, 0, 0), vec3(9, 0, 0), vec3(0, 5, 0), vec3(0, 0, 3)];
    let hull = create_hull(&points, 128).unwrap();
    assert_eq!(hull.points, [points[2], points[1], points[3], points[0]]);
}

#[test]
fn the_support_vertex_is_the_corner_towards_the_direction() {
    let hull = make_box_hull(fix!(1.0), fix!(2.0), fix!(3.0));
    for (index, &corner) in hull.box_points.iter().enumerate() {
        assert_eq!(find_hull_support_vertex(&hull.base, corner), index as i32);
    }
}

#[test]
fn a_hull_drops_points_inside_it() {
    let mut points = vec![VEC3_ZERO, vec3(0, 1, 2)];
    points.extend(box_points());
    let hull = create_hull(&points, 128).unwrap();
    assert_eq!(hull.vertex_count, 8);
}

#[test]
fn round_hulls_merge_their_faces() {
    let cylinder = create_cylinder(fix!(2.0), fix!(0.5), fix!(0.0), 12).unwrap();
    assert!(is_valid_hull(&cylinder));
    assert_eq!((cylinder.vertex_count, cylinder.face_count), (24, 14));
    assert!(is_valid_hull(&create_rock(fix!(1.0)).unwrap()));
}

#[test]
fn a_mesh_survives_its_bytes() {
    let mesh = create_wave_mesh(8, 8, fix!(1.0), fix!(0.5), fix!(0.1), fix!(0.2)).unwrap();
    assert!(is_valid_mesh(Some(&mesh)));
    let copy = convert_bytes_to_mesh(&mesh.to_bytes()).unwrap();
    assert_eq!(copy.to_bytes(), mesh.to_bytes());
    assert_eq!(copy.nodes, mesh.nodes);
    assert_eq!(copy.vertices, mesh.vertices);
    assert_eq!(copy.bounds, mesh.bounds);
    assert_eq!(copy.surface_area, mesh.surface_area);
}

#[test]
fn strided_vertices_give_the_same_mesh() {
    let source = create_box_mesh(VEC3_ZERO, vec3(1, 2, 3), true).unwrap();
    let indices: Vec<i32> = source
        .triangles
        .iter()
        .flat_map(|triangle| [triangle.index1, triangle.index2, triangle.index3])
        .collect();
    let plain = MeshDef {
        vertices: source.vertices.clone(),
        indices,
        ..Default::default()
    };
    let mut vertex_bytes = Vec::new();
    for vertex in &source.vertices {
        for value in [vertex.x, vertex.y, vertex.z, Real::ONE] {
            vertex_bytes.extend_from_slice(&value.raw().to_ne_bytes());
        }
    }
    let strided = MeshDef {
        vertices: Vec::new(),
        vertex_bytes,
        stride: 32,
        ..plain.clone()
    };
    let plain = create_mesh(&plain, None).unwrap();
    assert_eq!(
        create_mesh(&strided, None).unwrap().to_bytes(),
        plain.to_bytes()
    );
}

#[test]
fn a_height_field_survives_its_bytes() {
    let scale = Vec3::new(fix!(0.5), fix!(1.0), fix!(0.25));
    let field = create_wave_field(9, 7, scale, fix!(0.1), fix!(0.2), true);
    let copy = convert_bytes_to_height_field(&field.to_bytes()).unwrap();
    assert_eq!(copy.to_bytes(), field.to_bytes());
    assert_eq!(
        (copy.column_count, copy.row_count),
        (field.column_count, field.row_count)
    );
    assert_eq!((copy.aabb, copy.scale), (field.aabb, field.scale));
    assert_eq!(copy.height_scale, field.height_scale);
    assert_eq!(copy.compressed_heights, field.compressed_heights);
}

#[test]
fn a_height_field_definition_survives_its_text_file() {
    let definition = HeightFieldDef {
        heights: [-131072, -1, 0, 1, 7, 65535, 65536, 98765, 131072]
            .map(Real::from_raw)
            .to_vec(),
        material_indices: vec![0, 3, HEIGHT_FIELD_HOLE, 1],
        scale: Vec3::new(fix!(0.3), fix!(1.0), fix!(2.7)),
        count_x: 3,
        count_z: 3,
        global_minimum_height: fix!(-2.0),
        global_maximum_height: fix!(2.0),
        clockwise_winding: true,
    };
    let path = std::env::temp_dir().join(format!("tickora_heights_{}.txt", std::process::id()));
    dump_height_data(&definition, &path);
    let text = std::fs::read_to_string(&path).unwrap();
    let loaded = load_height_field(&path);
    std::fs::remove_file(&path).unwrap();
    assert!(text.contains("\n-0.000015259\n"));
    assert!(text.contains("\n1.507034302\n"));
    assert_eq!(
        loaded.unwrap().to_bytes(),
        create_height_field(&definition).to_bytes()
    );
}

#[test]
fn a_tree_survives_its_bytes() {
    let mut tree = DynamicTree::new(16);
    for index in 0..40 {
        let corner = vec3(index % 7, index % 5, index);
        let bounds = Aabb {
            lower_bound: corner,
            upper_bound: corner + vec3(1, 1, 1),
        };
        tree.create_proxy(bounds, DEFAULT_CATEGORY_BITS, index as u64);
    }
    tree.rebuild(true);
    tree.validate();
    let bytes = tree.save_to_bytes().unwrap();
    let copy = DynamicTree::load_from_bytes(&bytes, Real::ONE);
    copy.validate();
    assert_eq!(copy.proxy_count(), 40);
    assert_eq!(copy.root_bounds(), tree.root_bounds());
    assert_eq!(copy.save_to_bytes().unwrap(), bytes);
}

#[test]
fn a_surface_material_survives_its_bytes() {
    let material = SurfaceMaterial {
        restitution: fix!(0.25),
        rolling_resistance: fix!(0.5),
        tangent_velocity: vec3(1, -2, 3),
        user_material_id: u64::MAX - 5,
        custom_color: 0xABCDEF,
        ..default_surface_material()
    };
    assert_eq!(SurfaceMaterial::from_bytes(&material.to_bytes()), material);
}

#[test]
fn two_boxes_apart_keep_their_distance() {
    let points = box_points();
    let input = DistanceInput {
        proxy_a: make_proxy(&points, fix!(0.0)),
        proxy_b: make_proxy(&points, fix!(0.0)),
        transform: Transform::new(vec3(5, 0, 0), QUAT_IDENTITY),
        use_radii: false,
    };
    let output = shape_distance(&input, &mut SimplexCache::default(), None);
    assert!(is_near(output.distance, fix!(3.0)));
}

#[test]
fn a_box_on_a_box_touches_at_four_corners() {
    let lower = make_box_hull(fix!(2.0), fix!(0.5), fix!(2.0));
    let upper = make_box_hull(fix!(0.5), fix!(0.5), fix!(0.5));
    let place = Transform::new(Vec3::new(fix!(0.25), fix!(0.99), fix!(0.0)), QUAT_IDENTITY);
    let mut manifold = LocalManifold::default();
    collide_hulls(
        &mut manifold,
        MAX_POINTS_PER_TRIANGLE as i32,
        &lower.base,
        &upper.base,
        place,
        &mut SatCache::default(),
    );
    assert_eq!(manifold.point_count, 4);
    assert_eq!(manifold.normal, vec3(0, 1, 0));
    for point in &manifold.points[..4] {
        assert!(is_near(point.separation, fix!(-0.01)));
    }
}

#[test]
fn crossed_edges_touch_at_one_point() {
    let half = Real::HALF;
    let cosine = fix!(0.92387953);
    let sine = fix!(0.38268343);
    let turned_box = |axis: Vec3| {
        let turn = Transform::new(VEC3_ZERO, Quat::new(sine * axis, cosine));
        make_transformed_box_hull(half, half, half, turn)
    };
    let turned = turned_box(vec3(0, 0, 1));
    let other = turned_box(vec3(1, 0, 0));
    let mut manifold = LocalManifold::default();
    collide_hulls(
        &mut manifold,
        MAX_POINTS_PER_TRIANGLE as i32,
        &turned.base,
        &other.base,
        Transform::new(Vec3::new(fix!(0.0), fix!(1.4), fix!(0.0)), QUAT_IDENTITY),
        &mut SatCache::default(),
    );
    assert_eq!(manifold.point_count, 1);
    assert!((manifold.normal.y - Real::ONE).abs() <= fix!(0.001));
    assert!(is_near(manifold.points[0].separation, fix!(-0.01421356)));
}
