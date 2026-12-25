#![allow(dead_code)]

use tickora_solver::body::{
    body_get_angular_velocity, body_get_contact_data, body_get_linear_velocity, body_get_mass_data,
    body_get_position, body_get_rotation, body_is_awake, create_body,
};
use tickora_solver::constants::MAX_MANIFOLD_POINTS;
use tickora_solver::distance::{
    DistanceInput, ShapeCastPairInput, ShapeProxy, SimplexCache, Sweep, ToiInput, make_proxy,
    shape_cast, shape_distance, time_of_impact,
};
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, MassData, Sphere, SurfaceMaterial, compute_hull_mass};
use tickora_solver::height_field::{HeightFieldData, HeightFieldDef, create_height_field};
use tickora_solver::hull::{
    HullData, clone_and_transform_hull, create_cone, create_cylinder, create_hull, create_rock,
    make_scaled_box_hull, make_transformed_box_hull,
};
use tickora_solver::id::BodyId;
use tickora_solver::joint::{
    create_distance_joint, create_filter_joint, create_motor_joint, create_parallel_joint,
    create_prismatic_joint, create_revolute_joint, create_spherical_joint, create_weld_joint,
};
use tickora_solver::manifold::{
    LocalManifold, SatCache, collide_capsule_and_sphere, collide_capsules,
    collide_hull_and_capsule, collide_hull_and_sphere, collide_hulls, collide_spheres,
    collide_triangle_and_capsule, collide_triangle_and_hull, collide_triangle_and_sphere,
};
use tickora_solver::math_functions::{Matrix3, Quat, Transform, Vec3};
use tickora_solver::mesh::{
    MeshData, MeshDef, create_box_mesh, create_grid_mesh, create_mesh, create_wave_mesh,
};
use tickora_solver::real::Real;
use tickora_solver::shape::{
    create_capsule_shape, create_height_field_shape, create_hull_shape, create_mesh_shape,
    create_sphere_shape,
};
use tickora_solver::types::{
    BodyDef, BodyType, DistanceJointDef, FilterJointDef, JointDef, MotorJointDef, ParallelJointDef,
    PrismaticJointDef, RevoluteJointDef, ShapeDef, SphericalJointDef, WeldJointDef, WorldDef,
};
use tickora_solver::world::{World, world_enable_warm_starting};

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const CONTACT_CAPACITY: usize = 1024;
const TRIANGLE_POINTS: i32 = 32;

pub struct Input<'a> {
    words: std::str::SplitAsciiWhitespace<'a>,
}

impl<'a> Input<'a> {
    pub fn new(text: &'a str) -> Input<'a> {
        Input {
            words: text.split_ascii_whitespace(),
        }
    }

    pub fn whole(&mut self) -> i64 {
        let word = self.words.next().expect("input ends too early");
        word.parse().expect("input holds a word that is no number")
    }

    fn count(&mut self) -> usize {
        self.whole() as usize
    }

    fn small(&mut self) -> i32 {
        self.whole() as i32
    }

    fn flag(&mut self) -> bool {
        self.whole() != 0
    }

    fn real(&mut self) -> Real {
        Real::from_raw(self.whole())
    }

    fn vector(&mut self) -> Vec3 {
        let x = self.real();
        let y = self.real();
        let z = self.real();
        Vec3::new(x, y, z)
    }

    fn turn(&mut self) -> Quat {
        let v = self.vector();
        Quat::new(v, self.real())
    }

    fn place(&mut self) -> Transform {
        let p = self.vector();
        Transform { p, q: self.turn() }
    }

    fn points(&mut self, count: usize) -> Vec<Vec3> {
        (0..count).map(|_| self.vector()).collect()
    }

    fn proxy(&mut self) -> ShapeProxy {
        let count = self.count();
        let radius = self.real();
        make_proxy(&self.points(count), radius)
    }

    fn sweep(&mut self) -> Sweep {
        Sweep {
            local_center: self.vector(),
            c1: self.vector(),
            c2: self.vector(),
            q1: self.turn(),
            q2: self.turn(),
        }
    }
}

#[derive(Default)]
struct Line(Vec<i64>);

impl Line {
    fn whole(&mut self, value: i64) {
        self.0.push(value);
    }

    fn real(&mut self, value: Real) {
        self.whole(value.raw());
    }

    fn vector(&mut self, value: Vec3) {
        self.real(value.x);
        self.real(value.y);
        self.real(value.z);
    }

    fn turn(&mut self, value: Quat) {
        self.vector(value.v);
        self.real(value.s);
    }

    fn matrix(&mut self, value: Matrix3) {
        self.vector(value.cx);
        self.vector(value.cy);
        self.vector(value.cz);
    }

    fn mass(&mut self, value: MassData) {
        self.real(value.mass);
        self.vector(value.center);
        self.matrix(value.inertia);
    }

    fn cache(&mut self, cache: &SimplexCache) {
        self.real(cache.metric);
        self.whole(cache.count as i64);
        for indices in [cache.index_a, cache.index_b] {
            for (place, index) in indices.into_iter().enumerate() {
                let used = place < cache.count as usize;
                self.whole(if used { index as i64 } else { 0 });
            }
        }
    }

    fn sat(&mut self, cache: &SatCache) {
        self.real(cache.separation);
        self.whole(cache.type_ as i64);
        self.whole(cache.index_a as i64);
        self.whole(cache.index_b as i64);
    }

    fn manifold_points(&mut self, manifold: &LocalManifold) {
        for point in &manifold.points[..manifold.point_count as usize] {
            self.vector(point.point);
            self.real(point.separation);
            self.whole(point.pair.owner1 as i64);
            self.whole(point.pair.index1 as i64);
            self.whole(point.pair.owner2 as i64);
            self.whole(point.pair.index2 as i64);
        }
    }
}

struct Hash(u64);

impl Hash {
    fn whole(&mut self, value: i64) {
        for byte in value.to_le_bytes() {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(FNV_PRIME);
        }
    }

    fn vector(&mut self, value: Vec3) {
        for part in [value.x, value.y, value.z] {
            self.whole(part.raw());
        }
    }
}

enum Shape {
    Sphere(Sphere),
    Capsule(Capsule),
    Hull(Option<HullData>),
    Mesh(Option<MeshData>),
    Field(HeightFieldData),
}

impl Shape {
    fn usable(&self) -> bool {
        match self {
            Shape::Sphere(_) | Shape::Capsule(_) => true,
            Shape::Hull(hull) => hull.is_some(),
            Shape::Mesh(_) | Shape::Field(_) => false,
        }
    }
}

fn read_shape(input: &mut Input) -> Shape {
    match input.whole() {
        0 => Shape::Sphere(Sphere {
            center: input.vector(),
            radius: input.real(),
        }),
        1 => Shape::Capsule(Capsule {
            center1: input.vector(),
            center2: input.vector(),
            radius: input.real(),
        }),
        2 => {
            let half = input.vector();
            let place = input.place();
            let hull = make_transformed_box_hull(half.x, half.y, half.z, place);
            Shape::Hull(Some(hull.base))
        }
        3 => {
            let count = input.count();
            let most = input.small();
            Shape::Hull(create_hull(&input.points(count), most))
        }
        4 => {
            let height = input.real();
            let radius = input.real();
            let offset = input.real();
            Shape::Hull(create_cylinder(height, radius, offset, input.small()))
        }
        5 => {
            let height = input.real();
            let radius1 = input.real();
            let radius2 = input.real();
            Shape::Hull(create_cone(height, radius1, radius2, input.small()))
        }
        6 => Shape::Hull(create_rock(input.real())),
        7 => {
            let half = input.vector();
            let place = input.place();
            Shape::Hull(Some(make_scaled_box_hull(half, place, input.vector()).base))
        }
        8 => {
            let count = input.count();
            let most = input.small();
            let points = input.points(count);
            let place = input.place();
            let scale = input.vector();
            let original = create_hull(&points, most);
            Shape::Hull(original.and_then(|hull| clone_and_transform_hull(&hull, place, scale)))
        }
        9 => {
            let x_count = input.small();
            let z_count = input.small();
            let cell = input.real();
            Shape::Mesh(create_grid_mesh(x_count, z_count, cell, 1, input.flag()))
        }
        10 => {
            let x_count = input.small();
            let z_count = input.small();
            let cell = input.real();
            let amplitude = input.real();
            let rows = input.real();
            let columns = input.real();
            Shape::Mesh(create_wave_mesh(
                x_count, z_count, cell, amplitude, rows, columns,
            ))
        }
        11 => {
            let center = input.vector();
            let extent = input.vector();
            Shape::Mesh(create_box_mesh(center, extent, input.flag()))
        }
        12 => {
            let vertex_count = input.count();
            let triangle_count = input.count();
            let def = MeshDef {
                weld_vertices: input.flag(),
                weld_tolerance: input.real(),
                use_median_split: input.flag(),
                identify_edges: input.flag(),
                vertices: input.points(vertex_count),
                indices: (0..3 * triangle_count).map(|_| input.small()).collect(),
                ..MeshDef::default()
            };
            Shape::Mesh(create_mesh(&def, None))
        }
        13 => {
            let count_x = input.small();
            let count_z = input.small();
            let cells = (count_x - 1) * (count_z - 1);
            let def = HeightFieldDef {
                count_x,
                count_z,
                scale: input.vector(),
                global_minimum_height: input.real(),
                global_maximum_height: input.real(),
                clockwise_winding: input.flag(),
                heights: (0..count_x * count_z).map(|_| input.real()).collect(),
                material_indices: (0..cells).map(|_| input.whole() as u8).collect(),
            };
            Shape::Field(create_height_field(&def))
        }
        kind => panic!("unknown shape kind {kind}"),
    }
}

fn run_distance(input: &mut Input, line: &mut Line) {
    let proxy_a = input.proxy();
    let proxy_b = input.proxy();
    let use_radii = input.flag();
    let mut cache = SimplexCache::default();
    for _ in 0..2 {
        let question = DistanceInput {
            proxy_a,
            proxy_b,
            transform: input.place(),
            use_radii,
        };
        let output = shape_distance(&question, &mut cache, None);
        line.vector(output.point_a);
        line.vector(output.point_b);
        line.vector(output.normal);
        line.real(output.distance);
        line.whole(output.iterations as i64);
        line.cache(&cache);
    }
}

fn run_cast(input: &mut Input, line: &mut Line) {
    let output = shape_cast(&ShapeCastPairInput {
        proxy_a: input.proxy(),
        proxy_b: input.proxy(),
        transform: input.place(),
        translation_b: input.vector(),
        max_fraction: input.real(),
        can_encroach: input.flag(),
    });
    line.whole(output.hit as i64);
    line.real(output.fraction);
    line.vector(output.normal);
    line.vector(output.point);
    line.whole(output.iterations as i64);
}

fn run_toi(input: &mut Input, line: &mut Line) {
    let output = time_of_impact(&ToiInput {
        proxy_a: input.proxy(),
        proxy_b: input.proxy(),
        sweep_a: input.sweep(),
        sweep_b: input.sweep(),
        max_fraction: input.real(),
    });
    line.whole(output.state as i64);
    line.real(output.fraction);
    line.real(output.distance);
    line.vector(output.point);
    line.vector(output.normal);
    line.whole(output.distance_iterations as i64);
    line.whole(output.push_back_iterations as i64);
    line.whole(output.root_iterations as i64);
    line.whole(output.used_fallback as i64);
}

fn run_hull(input: &mut Input, line: &mut Line) {
    let Shape::Hull(hull) = read_shape(input) else {
        panic!("the hull suite holds a shape that is no hull");
    };
    line.whole(hull.is_some() as i64);
    let Some(hull) = hull else {
        return;
    };
    line.whole(hull.vertex_count as i64);
    line.whole(hull.edge_count as i64);
    line.whole(hull.face_count as i64);
    line.real(hull.surface_area);
    line.real(hull.volume);
    line.real(hull.inner_radius);
    line.vector(hull.center);
    line.matrix(hull.central_inertia);
    line.vector(hull.aabb.lower_bound);
    line.vector(hull.aabb.upper_bound);
    for (point, vertex) in hull.points.iter().zip(&hull.vertices) {
        line.vector(*point);
        line.whole(vertex.edge as i64);
    }
    for edge in &hull.edges {
        line.whole(edge.next as i64);
        line.whole(edge.twin as i64);
        line.whole(edge.origin as i64);
        line.whole(edge.face as i64);
    }
    for (face, plane) in hull.faces.iter().zip(&hull.planes) {
        line.whole(face.edge as i64);
        line.vector(plane.normal);
        line.real(plane.offset);
    }
    line.mass(compute_hull_mass(&hull, fix!(1000.0)));
    line.whole(hull.hash as i64);
}

fn run_manifold(input: &mut Input, line: &mut Line) {
    let a = read_shape(input);
    let b = read_shape(input);
    let places = [input.place(), input.place()];
    let usable = a.usable() && b.usable();
    line.whole(usable as i64);
    if !usable {
        return;
    }
    let mut simplex = SimplexCache::default();
    let mut sat = SatCache::default();
    let capacity = MAX_MANIFOLD_POINTS as i32;
    for place in places {
        let mut manifold = LocalManifold::default();
        match (&a, &b) {
            (Shape::Sphere(a), Shape::Sphere(b)) => {
                collide_spheres(&mut manifold, capacity, a, b, place);
            }
            (Shape::Capsule(a), Shape::Sphere(b)) => {
                collide_capsule_and_sphere(&mut manifold, capacity, a, b, place);
            }
            (Shape::Capsule(a), Shape::Capsule(b)) => {
                collide_capsules(&mut manifold, capacity, a, b, place);
            }
            (Shape::Hull(Some(a)), Shape::Sphere(b)) => {
                collide_hull_and_sphere(&mut manifold, capacity, a, b, place, &mut simplex);
            }
            (Shape::Hull(Some(a)), Shape::Capsule(b)) => {
                collide_hull_and_capsule(&mut manifold, capacity, a, b, place, &mut simplex);
            }
            (Shape::Hull(Some(a)), Shape::Hull(Some(b))) => {
                collide_hulls(&mut manifold, capacity, a, b, place, &mut sat);
            }
            _ => panic!("the two shapes are in the wrong order"),
        }
        line.whole(manifold.point_count as i64);
        if manifold.point_count > 0 {
            line.vector(manifold.normal);
        }
        line.manifold_points(&manifold);
        line.cache(&simplex);
        line.sat(&sat);
    }
}

fn run_triangle(input: &mut Input, line: &mut Line) {
    let b = read_shape(input);
    let flags = input.small();
    line.whole(b.usable() as i64);
    let mut simplex = SimplexCache::default();
    let mut sat = SatCache::default();
    for _ in 0..2 {
        let corners = [input.vector(), input.vector(), input.vector()];
        if !b.usable() {
            continue;
        }
        let mut manifold = LocalManifold::default();
        let capacity = TRIANGLE_POINTS;
        match &b {
            Shape::Sphere(b) => collide_triangle_and_sphere(&mut manifold, capacity, &corners, b),
            Shape::Capsule(b) => {
                collide_triangle_and_capsule(&mut manifold, capacity, &corners, b, &mut simplex);
            }
            Shape::Hull(Some(b)) => {
                let [v1, v2, v3] = corners;
                collide_triangle_and_hull(
                    &mut manifold,
                    capacity,
                    v1,
                    v2,
                    v3,
                    flags,
                    b,
                    &mut sat,
                    true,
                );
            }
            _ => panic!("the triangle suite holds a mesh"),
        }
        line.whole(manifold.point_count as i64);
        if manifold.point_count > 0 {
            line.vector(manifold.normal);
            line.vector(manifold.triangle_normal);
            line.real(manifold.squared_distance);
            line.whole(manifold.feature as i64);
        }
        line.manifold_points(&manifold);
        line.cache(&simplex);
        line.sat(&sat);
    }
}

fn run_level(input: &mut Input, line: &mut Line) {
    match read_shape(input) {
        Shape::Mesh(Some(mesh)) => {
            line.whole(1);
            line.whole(mesh.vertex_count as i64);
            line.whole(mesh.triangle_count as i64);
            line.whole(mesh.node_count as i64);
            line.whole(mesh.tree_height as i64);
            line.whole(mesh.degenerate_count as i64);
            line.real(mesh.surface_area);
            line.whole(mesh.hash as i64);
        }
        Shape::Field(field) => {
            line.whole(2);
            line.whole(field.column_count as i64);
            line.whole(field.row_count as i64);
            line.real(field.min_height);
            line.real(field.max_height);
            line.real(field.height_scale);
            line.vector(field.aabb.lower_bound);
            line.vector(field.aabb.upper_bound);
            line.whole(field.hash as i64);
        }
        _ => line.whole(0),
    }
}

fn read_joint(input: &mut Input, world: &mut World, bodies: &[BodyId]) {
    let kind = input.whole();
    let base = JointDef {
        body_id_a: bodies[input.count()],
        body_id_b: bodies[input.count()],
        local_frame_a: input.place(),
        local_frame_b: input.place(),
        collide_connected: input.flag(),
        ..FilterJointDef::default().base
    };
    match kind {
        0 => {
            let def = DistanceJointDef {
                base,
                length: input.real(),
                enable_spring: input.flag(),
                lower_spring_force: input.real(),
                upper_spring_force: input.real(),
                hertz: input.real(),
                damping_ratio: input.real(),
                enable_limit: input.flag(),
                min_length: input.real(),
                max_length: input.real(),
                enable_motor: input.flag(),
                max_motor_force: input.real(),
                motor_speed: input.real(),
            };
            create_distance_joint(world, &def);
        }
        1 => {
            let def = MotorJointDef {
                base,
                linear_velocity: input.vector(),
                max_velocity_force: input.real(),
                angular_velocity: input.vector(),
                max_velocity_torque: input.real(),
                linear_hertz: input.real(),
                linear_damping_ratio: input.real(),
                max_spring_force: input.real(),
                angular_hertz: input.real(),
                angular_damping_ratio: input.real(),
                max_spring_torque: input.real(),
            };
            create_motor_joint(world, &def);
        }
        2 => {
            let def = ParallelJointDef {
                base,
                hertz: input.real(),
                damping_ratio: input.real(),
                max_torque: input.real(),
            };
            create_parallel_joint(world, &def);
        }
        3 => {
            let def = PrismaticJointDef {
                base,
                enable_spring: input.flag(),
                hertz: input.real(),
                damping_ratio: input.real(),
                target_translation: input.real(),
                enable_limit: input.flag(),
                lower_translation: input.real(),
                upper_translation: input.real(),
                enable_motor: input.flag(),
                max_motor_force: input.real(),
                motor_speed: input.real(),
            };
            create_prismatic_joint(world, &def);
        }
        4 => {
            let def = RevoluteJointDef {
                base,
                target_angle: input.real(),
                enable_spring: input.flag(),
                hertz: input.real(),
                damping_ratio: input.real(),
                enable_limit: input.flag(),
                lower_angle: input.real(),
                upper_angle: input.real(),
                enable_motor: input.flag(),
                max_motor_torque: input.real(),
                motor_speed: input.real(),
            };
            create_revolute_joint(world, &def);
        }
        5 => {
            let def = SphericalJointDef {
                base,
                enable_spring: input.flag(),
                hertz: input.real(),
                damping_ratio: input.real(),
                target_rotation: input.turn(),
                enable_cone_limit: input.flag(),
                cone_angle: input.real(),
                enable_twist_limit: input.flag(),
                lower_twist_angle: input.real(),
                upper_twist_angle: input.real(),
                enable_motor: input.flag(),
                max_motor_torque: input.real(),
                motor_velocity: input.vector(),
            };
            create_spherical_joint(world, &def);
        }
        6 => {
            let def = WeldJointDef {
                base,
                linear_hertz: input.real(),
                angular_hertz: input.real(),
                linear_damping_ratio: input.real(),
                angular_damping_ratio: input.real(),
            };
            create_weld_joint(world, &def);
        }
        7 => {
            create_filter_joint(world, &FilterJointDef { base });
        }
        _ => panic!("unknown joint kind {kind}"),
    }
}

fn hash_world(world: &World, bodies: &[BodyId]) -> i64 {
    let mut hash = Hash(FNV_OFFSET);
    for &body in bodies {
        hash.vector(body_get_position(world, body));
        let turn = body_get_rotation(world, body);
        hash.vector(turn.v);
        hash.whole(turn.s.raw());
        hash.vector(body_get_linear_velocity(world, body));
        hash.vector(body_get_angular_velocity(world, body));
        hash.whole(body_is_awake(world, body) as i64);
    }
    hash.0 as i64
}

fn hash_masses(world: &World, bodies: &[BodyId]) -> i64 {
    let mut hash = Hash(FNV_OFFSET);
    for &body in bodies {
        let mass = body_get_mass_data(world, body);
        hash.whole(mass.mass.raw());
        hash.vector(mass.center);
        hash.vector(mass.inertia.cx);
        hash.vector(mass.inertia.cy);
        hash.vector(mass.inertia.cz);
    }
    hash.0 as i64
}

fn put_world(line: &mut Line, world: &World, bodies: &[BodyId]) {
    for &body in bodies {
        line.mass(body_get_mass_data(world, body));
        line.vector(body_get_position(world, body));
        line.turn(body_get_rotation(world, body));
        line.vector(body_get_linear_velocity(world, body));
        line.vector(body_get_angular_velocity(world, body));
        line.whole(body_is_awake(world, body) as i64);
    }
}

fn put_contacts(line: &mut Line, world: &World, bodies: &[BodyId]) {
    for (place, &body) in bodies.iter().enumerate() {
        for contact in body_get_contact_data(world, body, CONTACT_CAPACITY) {
            for (part, manifold) in contact.manifolds.iter().enumerate() {
                for point in &manifold.points[..manifold.point_count as usize] {
                    line.whole(place as i64);
                    line.whole(contact.shape_id_a.index1 as i64);
                    line.whole(contact.shape_id_b.index1 as i64);
                    line.whole(part as i64);
                    line.vector(manifold.normal);
                    line.vector(manifold.friction_impulse);
                    line.vector(manifold.rolling_impulse);
                    line.real(manifold.twist_impulse);
                    line.vector(point.anchor_a);
                    line.vector(point.anchor_b);
                    line.real(point.separation);
                    line.real(point.normal_impulse);
                    line.whole(point.feature_id as i64);
                    line.whole(point.triangle_index as i64);
                }
            }
        }
    }
}

fn read_body(input: &mut Input, world: &mut World) -> BodyId {
    let type_ = match input.whole() {
        0 => BodyType::Static,
        1 => BodyType::Kinematic,
        _ => BodyType::Dynamic,
    };
    let def = BodyDef {
        type_,
        position: input.vector(),
        rotation: input.turn(),
        linear_velocity: input.vector(),
        angular_velocity: input.vector(),
        linear_damping: input.real(),
        angular_damping: input.real(),
        is_bullet: input.flag(),
        ..BodyDef::default()
    };
    create_body(world, &def)
}

fn read_body_shape(input: &mut Input, world: &mut World, bodies: &[BodyId]) {
    let body = bodies[input.count()];
    let def = ShapeDef {
        density: input.real(),
        base_material: SurfaceMaterial {
            friction: input.real(),
            restitution: input.real(),
            rolling_resistance: input.real(),
            tangent_velocity: input.vector(),
            ..SurfaceMaterial::default()
        },
        ..ShapeDef::default()
    };
    match read_shape(input) {
        Shape::Sphere(sphere) => {
            create_sphere_shape(world, body, &def, &sphere);
        }
        Shape::Capsule(capsule) => {
            create_capsule_shape(world, body, &def, &capsule);
        }
        Shape::Hull(Some(hull)) => {
            create_hull_shape(world, body, &def, &hull);
        }
        Shape::Mesh(Some(mesh)) => {
            let one = Vec3::new(fix!(1.0), fix!(1.0), fix!(1.0));
            create_mesh_shape(world, body, &def, &mesh, one);
        }
        Shape::Field(field) => {
            create_height_field_shape(world, body, &def, &field);
        }
        Shape::Hull(None) | Shape::Mesh(None) => {}
    }
}

fn run_world(input: &mut Input, line: &mut Line) {
    let trace_tick = input.whole();
    let def = WorldDef {
        gravity: input.vector(),
        enable_sleep: input.flag(),
        enable_continuous: input.flag(),
        enable_restitution_propagation: input.flag(),
        ..WorldDef::default()
    };
    let warm = input.flag();
    let time_step = input.real();
    let sub_steps = input.small();
    let ticks = input.whole();
    let body_count = input.count();
    let shape_count = input.count();
    let joint_count = input.count();

    let mut world = World::new(&def);
    world_enable_warm_starting(&mut world, warm);
    let bodies: Vec<BodyId> = (0..body_count)
        .map(|_| read_body(input, &mut world))
        .collect();
    for _ in 0..shape_count {
        read_body_shape(input, &mut world, &bodies);
    }
    for _ in 0..joint_count {
        read_joint(input, &mut world, &bodies);
    }

    let traced = trace_tick >= 0;
    if !traced {
        line.whole(hash_masses(&world, &bodies));
    }
    let last = if traced { ticks.min(trace_tick) } else { ticks };
    for _ in 0..last {
        world.step(time_step, sub_steps);
        if !traced {
            line.whole(hash_world(&world, &bodies));
        }
    }
    put_world(line, &world, &bodies);
    if traced {
        put_contacts(line, &world, &bodies);
    }
}

pub fn run_case(input: &mut Input) -> Vec<i64> {
    let mut line = Line::default();
    match input.whole() {
        1 => run_distance(input, &mut line),
        2 => run_cast(input, &mut line),
        3 => run_toi(input, &mut line),
        4 => run_hull(input, &mut line),
        5 => run_manifold(input, &mut line),
        6 => run_triangle(input, &mut line),
        7 => run_level(input, &mut line),
        8 => run_world(input, &mut line),
        suite => panic!("unknown suite {suite}"),
    }
    line.0
}

pub fn hash_of(values: &[i64]) -> u64 {
    let mut hash = Hash(FNV_OFFSET);
    for &value in values {
        hash.whole(value);
    }
    hash.0
}
