use super::builder_pool::{HULL_MAX_COUNT, HullBuilder, SENTINEL, compute_hull_work_sizes};
use super::types::{HULL_DATA_SIZE, HULL_VERSION, HullData, HullFace, HullHalfEdge, HullVertex};
use super::validate::is_valid_hull;
use crate::constants::{MAX_HULL_EDGES, MAX_HULL_FACES, MAX_HULL_VERTICES};
use crate::core::{NULL_INDEX, hash64_non_zero};
use crate::math_functions::{
    Matrix3, PI, Transform, VEC3_ZERO, Vec3, add, align_up8, clamp_int, compute_cos_sin, cos,
    cross, length, make_matrix_from_quat, make_plane_from_normal_and_point, max, min, mul, mul_mv,
    mul_sv, plane_separation, safe_scale, scalar_triple_product, sin, steiner, sub, sub_mm,
};
use crate::real::Real;

fn update_hull_bounds(hull: &mut HullData) {
    let points = &hull.points;
    let vertex_count = hull.vertex_count as usize;
    debug_assert!(vertex_count > 0);
    let mut bounds = crate::math_functions::Aabb {
        lower_bound: points[0],
        upper_bound: points[0],
    };
    for i in 1..vertex_count {
        let p = points[i];
        bounds.lower_bound = min(bounds.lower_bound, p);
        bounds.upper_bound = max(bounds.upper_bound, p);
    }
    hull.aabb = bounds;
}

fn divide(v: Vec3, divisor: Real) -> Vec3 {
    Vec3 {
        x: v.x / divisor,
        y: v.y / divisor,
        z: v.z / divisor,
    }
}

fn update_hull_bulk_properties(hull: &mut HullData) -> bool {
    let points = &hull.points;
    let faces = &hull.faces;
    let edges = &hull.edges;
    let planes = &hull.planes;

    let mut area = fix!(0.0);
    let mut volume = fix!(0.0);
    let mut center = VEC3_ZERO;
    let origin = points[0];

    let mut xx = fix!(0.0);
    let mut xy = fix!(0.0);
    let mut yy = fix!(0.0);
    let mut xz = fix!(0.0);
    let mut zz = fix!(0.0);
    let mut yz = fix!(0.0);

    let face_count = hull.face_count as usize;
    for face_index in 0..face_count {
        let face = faces[face_index];
        let edge1_i = face.edge as usize;
        let edge2_i = edges[edge1_i].next as usize;
        let mut edge3 = edges[edge2_i].next as usize;

        debug_assert!(edge1_i != edge3);
        debug_assert!((edges[edge1_i].origin as i32) < hull.vertex_count);

        let v1 = sub(points[edges[edge1_i].origin as usize], origin);
        let mut edge2 = edge2_i;

        loop {
            debug_assert!((edges[edge2].origin as i32) < hull.vertex_count);
            debug_assert!((edges[edge3].origin as i32) < hull.vertex_count);

            let v2 = sub(points[edges[edge2].origin as usize], origin);
            let v3 = sub(points[edges[edge3].origin as usize], origin);

            area += length(cross(sub(v2, v1), sub(v3, v1)));

            let det = scalar_triple_product(v1, v2, v3);
            volume += det;

            let v4 = add(v1, add(v2, v3));
            center = add(center, mul_sv(det, v4));

            xx += det * (v1.x * v1.x + v2.x * v2.x + v3.x * v3.x + v4.x * v4.x);
            yy += det * (v1.y * v1.y + v2.y * v2.y + v3.y * v3.y + v4.y * v4.y);
            zz += det * (v1.z * v1.z + v2.z * v2.z + v3.z * v3.z + v4.z * v4.z);
            xy += det * (v1.x * v1.y + v2.x * v2.y + v3.x * v3.y + v4.x * v4.y);
            xz += det * (v1.x * v1.z + v2.x * v2.z + v3.x * v3.z + v4.x * v4.z);
            yz += det * (v1.y * v1.z + v2.y * v2.z + v3.y * v3.z + v4.y * v4.z);

            edge2 = edge3;
            edge3 = edges[edge3].next as usize;
            if edge1_i == edge3 {
                break;
            }
        }
    }

    let local_center = if volume > fix!(0.0) {
        divide(mul_sv(fix!(0.25), center), volume)
    } else {
        VEC3_ZERO
    };
    center = add(local_center, origin);

    let mut radius = Real::MAX;
    for face_index in 0..face_count {
        let plane = planes[face_index];
        let distance = plane_separation(plane, center);
        radius = crate::math_functions::min_float(radius, -distance);
    }

    let mut inertia = crate::math_functions::MAT3_ZERO;
    inertia.cx.x = yy + zz;
    inertia.cy.x = -xy;
    inertia.cz.x = -xz;
    inertia.cx.y = -xy;
    inertia.cy.y = xx + zz;
    inertia.cz.y = -yz;
    inertia.cx.z = -xz;
    inertia.cy.z = -yz;
    inertia.cz.z = xx + yy;

    let mass = volume / fix!(6.0);
    let scaled_inertia = Matrix3 {
        cx: divide(inertia.cx, fix!(120.0)),
        cy: divide(inertia.cy, fix!(120.0)),
        cz: divide(inertia.cz, fix!(120.0)),
    };
    let central_inertia = sub_mm(scaled_inertia, steiner(mass, local_center));

    hull.center = center;
    hull.central_inertia = central_inertia;
    hull.volume = mass;
    hull.surface_area = fix!(0.5) * area;
    hull.inner_radius = radius;

    mass > fix!(0.0) && volume > fix!(0.0) && area > fix!(0.0) && radius > fix!(0.0)
}

fn finalize_hash(hull: &mut HullData) {
    hull.hash = 0;
    let bytes = hull.to_bytes_with_hash(0);
    hull.hash = hash64_non_zero(&bytes);
}

pub fn create_hull(points: &[Vec3], max_vertex_count: i32) -> Option<HullData> {
    let point_count = points.len() as i32;
    if point_count < 4 {
        return None;
    }

    let origin = points[0];
    let clamped_max_count = clamp_int(max_vertex_count, 4, MAX_HULL_VERTICES);
    let sizes = compute_hull_work_sizes(point_count, clamped_max_count);
    let mut builder = HullBuilder::new(&sizes);
    let mut shifted_points = vec![VEC3_ZERO; point_count as usize];

    if !builder.construct(points, clamped_max_count, origin, &mut shifted_points) {
        return None;
    }

    let max_half_edge_count = 2 * MAX_HULL_EDGES;
    if builder.final_vertex_count > MAX_HULL_VERTICES
        || builder.final_face_count > MAX_HULL_FACES
        || builder.final_half_edge_count > max_half_edge_count
    {
        return None;
    }

    let mut temp_vertices = Vec::with_capacity(HULL_MAX_COUNT as usize);
    let mut vertex_count = 0i32;
    let mut node = builder.vertex_list.next;
    while node != SENTINEL {
        debug_assert!(vertex_count < HULL_MAX_COUNT);
        builder.vertices[node as usize].final_index = vertex_count;
        temp_vertices.push(node);
        vertex_count += 1;
        node = builder.vertices[node as usize].link.next;
    }

    let mut temp_faces = Vec::with_capacity(HULL_MAX_COUNT as usize);
    let mut temp_edges = vec![0i32; HULL_MAX_COUNT as usize];
    let mut face_count = 0i32;
    let mut edge_count = 0i32;

    let mut face_node = builder.face_list.next;
    while face_node != SENTINEL {
        debug_assert!(face_count < HULL_MAX_COUNT);
        let face = face_node;
        builder.faces[face as usize].final_index = face_count;
        temp_faces.push(face);
        face_count += 1;

        let start = builder.faces[face as usize].edge;
        let mut edge = start;
        loop {
            if builder.edges[edge as usize].final_index < 0 {
                debug_assert!(edge_count + 1 < HULL_MAX_COUNT);
                builder.edges[edge as usize].final_index = edge_count;
                temp_edges[edge_count as usize] = edge;
                edge_count += 1;
                let twin = builder.edges[edge as usize].twin;
                builder.edges[twin as usize].final_index = edge_count;
                temp_edges[edge_count as usize] = twin;
                edge_count += 1;
            }
            edge = builder.edges[edge as usize].next;
            if edge == start {
                break;
            }
        }

        face_node = builder.faces[face as usize].link.next;
    }

    let mut byte_count = align_up8(HULL_DATA_SIZE);
    let vertex_offset = byte_count as i32;
    byte_count += align_up8(vertex_count as usize * core::mem::size_of::<HullVertex>());
    let point_offset = byte_count as i32;
    byte_count += align_up8(vertex_count as usize * core::mem::size_of::<Vec3>());
    let edge_offset = byte_count as i32;
    byte_count += align_up8(edge_count as usize * core::mem::size_of::<HullHalfEdge>());
    let face_offset = byte_count as i32;
    byte_count += align_up8(face_count as usize * core::mem::size_of::<HullFace>());
    let plane_offset = byte_count as i32;
    byte_count +=
        align_up8(face_count as usize * core::mem::size_of::<crate::math_functions::Plane>());

    let mut hull = HullData {
        version: HULL_VERSION,
        byte_count: byte_count as i32,
        hash: 0,
        aabb: Default::default(),
        surface_area: fix!(0.0),
        volume: fix!(0.0),
        inner_radius: fix!(0.0),
        center: VEC3_ZERO,
        central_inertia: crate::math_functions::MAT3_ZERO,
        vertex_count,
        vertex_offset,
        point_offset,
        edge_count,
        edge_offset,
        face_count,
        plane_offset,
        face_offset,
        vertices: vec![HullVertex { edge: 0 }; vertex_count as usize],
        points: vec![VEC3_ZERO; vertex_count as usize],
        edges: vec![HullHalfEdge::default(); edge_count as usize],
        faces: vec![HullFace { edge: 0 }; face_count as usize],
        planes: vec![
            crate::math_functions::Plane {
                normal: VEC3_ZERO,
                offset: fix!(0.0),
            };
            face_count as usize
        ],
    };

    for index in 0..vertex_count as usize {
        hull.vertices[index].edge = 0;
        let p = builder.vertices[temp_vertices[index] as usize].position;
        hull.points[index] = p;
    }

    for index in 0..edge_count as usize {
        let edge = temp_edges[index];
        let e = &builder.edges[edge as usize];
        hull.edges[index] = HullHalfEdge {
            next: builder.edges[e.next as usize].final_index as u8,
            twin: builder.edges[e.twin as usize].final_index as u8,
            face: builder.faces[e.face as usize].final_index as u8,
            origin: builder.vertices[e.origin as usize].final_index as u8,
        };
        hull.vertices[builder.vertices[e.origin as usize].final_index as usize].edge = index as u8;
    }

    for index in 0..face_count as usize {
        let face = temp_faces[index];
        hull.faces[index].edge =
            builder.edges[builder.faces[face as usize].edge as usize].final_index as u8;
        hull.planes[index] = builder.faces[face as usize].plane;
    }

    update_hull_bounds(&mut hull);
    if !update_hull_bulk_properties(&mut hull) {
        return None;
    }
    if !is_valid_hull(&hull) {
        return None;
    }

    finalize_hash(&mut hull);
    Some(hull)
}

pub fn clone_hull(hull: &HullData) -> Option<HullData> {
    if !is_valid_hull(hull) {
        return None;
    }
    Some(hull.clone())
}

fn is_reflected(scale: Vec3) -> bool {
    let factors = [scale.x, scale.y, scale.z];
    let negative = factors.iter().filter(|&&factor| factor < fix!(0.0));
    negative.count() % 2 == 1 && factors.iter().all(|&factor| factor != fix!(0.0))
}

pub fn clone_and_transform_hull(
    original: &HullData,
    transform: Transform,
    scale: Vec3,
) -> Option<HullData> {
    if !is_valid_hull(original) {
        return None;
    }

    let mut hull = original.clone();

    let safe_scale = safe_scale(scale);

    let face_count = hull.face_count as usize;
    let vertex_count = hull.vertex_count as usize;

    if is_reflected(safe_scale) {
        for i in 0..face_count {
            let start_edge_index = hull.faces[i].edge as i32;
            let mut current_edge_index = start_edge_index;
            let mut prev_edge_index: i32 = NULL_INDEX;

            loop {
                let edge_next = hull.edges[current_edge_index as usize].next as i32;
                if edge_next == start_edge_index {
                    prev_edge_index = current_edge_index;
                    break;
                }
                current_edge_index = edge_next;
                if current_edge_index == start_edge_index {
                    break;
                }
            }

            debug_assert!(prev_edge_index != NULL_INDEX);

            current_edge_index = start_edge_index;

            loop {
                let next_index = hull.edges[current_edge_index as usize].next as i32;
                let twin = hull.edges[current_edge_index as usize].twin as i32;
                hull.edges[current_edge_index as usize].next = prev_edge_index as u8;

                if current_edge_index < twin {
                    let a = hull.edges[current_edge_index as usize].origin;
                    let b = hull.edges[twin as usize].origin;
                    hull.edges[current_edge_index as usize].origin = b;
                    hull.edges[twin as usize].origin = a;
                }

                prev_edge_index = current_edge_index;
                current_edge_index = next_index;
                if current_edge_index == start_edge_index {
                    break;
                }
            }
        }

        for i in 0..vertex_count {
            let edge = hull.vertices[i].edge;
            hull.vertices[i].edge = hull.edges[edge as usize].twin;
        }
    }

    let matrix = make_matrix_from_quat(transform.q);
    for i in 0..vertex_count {
        let p = add(mul_mv(matrix, mul(safe_scale, hull.points[i])), transform.p);
        hull.points[i] = p;
    }
    for i in 0..face_count {
        let mut count = 0i32;
        let mut centroid = VEC3_ZERO;
        let mut normal = VEC3_ZERO;

        let start_edge_index = hull.faces[i].edge;
        let mut current_edge_index = start_edge_index;

        debug_assert!(hull.edges[start_edge_index as usize].face as usize == i);
        debug_assert!((hull.edges[start_edge_index as usize].origin as i32) < hull.vertex_count);

        let origin = hull.points[hull.edges[start_edge_index as usize].origin as usize];

        loop {
            let edge = hull.edges[current_edge_index as usize];
            let twin = hull.edges[edge.twin as usize];
            debug_assert!(twin.twin == current_edge_index);

            let v1 = sub(hull.points[edge.origin as usize], origin);
            let v2 = sub(hull.points[twin.origin as usize], origin);

            count += 1;
            centroid = add(centroid, v1);
            normal.x += (v1.y - v2.y) * (v1.z + v2.z);
            normal.y += (v1.z - v2.z) * (v1.x + v2.x);
            normal.z += (v1.x - v2.x) * (v1.y + v2.y);

            current_edge_index = edge.next;
            if current_edge_index == start_edge_index {
                break;
            }
        }

        debug_assert!(count > 0);
        centroid = mul_sv(fix!(1.0) / Real::from_int(count as i64), centroid);
        centroid = add(centroid, origin);

        let area = length(normal);
        normal = mul_sv(fix!(1.0) / area, normal);

        hull.planes[i] = make_plane_from_normal_and_point(normal, centroid);
    }
    update_hull_bounds(&mut hull);
    if !update_hull_bulk_properties(&mut hull) {
        return None;
    }

    finalize_hash(&mut hull);

    debug_assert!(is_valid_hull(&hull));

    Some(hull)
}

pub fn destroy_hull(_hull: HullData) {}

pub fn create_cylinder(height: Real, radius: Real, y_offset: Real, sides: i32) -> Option<HullData> {
    debug_assert!(height > fix!(0.0));
    debug_assert!(radius > fix!(0.0));
    debug_assert!((3..=32).contains(&sides));

    let point_count = 2 * sides;
    let mut points = Vec::with_capacity(point_count as usize);
    let mut alpha = fix!(0.0);
    let delta_alpha = fix!(2.0) * PI / Real::from_int(sides as i64);

    for _ in 0..sides {
        let sin_alpha = sin(alpha);
        let cos_alpha = cos(alpha);
        points.push(Vec3 {
            x: radius * cos_alpha,
            y: y_offset,
            z: radius * sin_alpha,
        });
        points.push(Vec3 {
            x: radius * cos_alpha,
            y: y_offset + height,
            z: radius * sin_alpha,
        });
        alpha += delta_alpha;
    }

    let hull = create_hull(&points, point_count)?;
    debug_assert!(hull.vertex_count == point_count);
    debug_assert!(hull.edge_count == 6 * sides);
    debug_assert!(hull.face_count == sides + 2);
    Some(hull)
}

pub fn create_cone(height: Real, radius1: Real, radius2: Real, slices: i32) -> Option<HullData> {
    debug_assert!(height > fix!(0.0));
    debug_assert!(radius1 > fix!(0.0));
    debug_assert!(radius2 > fix!(0.0));
    debug_assert!((4..=32).contains(&slices));

    let point_count = 2 * slices;
    let mut points = Vec::with_capacity(point_count as usize);
    let mut alpha = fix!(0.0);
    let delta_alpha = fix!(2.0) * PI / Real::from_int(slices as i64);

    for _ in 0..slices {
        let sin_alpha = sin(alpha);
        let cos_alpha = cos(alpha);
        points.push(Vec3 {
            x: radius1 * cos_alpha,
            y: fix!(0.0),
            z: radius1 * sin_alpha,
        });
        points.push(Vec3 {
            x: radius2 * cos_alpha,
            y: height,
            z: radius2 * sin_alpha,
        });
        alpha += delta_alpha;
    }

    let hull = create_hull(&points, point_count)?;
    debug_assert!(hull.vertex_count == point_count);
    debug_assert!(hull.edge_count == 6 * slices);
    debug_assert!(hull.face_count == slices + 2);
    Some(hull)
}

pub fn create_rock(radius: Real) -> Option<HullData> {
    let point_count = 10;
    let phi = (fix!(1.0) + fix!(5.0).sqrt()) / fix!(2.0);
    let theta = fix!(2.0) * PI / phi;
    let mut cs = crate::math_functions::CosSin {
        cosine: fix!(1.0),
        sine: fix!(0.0),
    };
    let delta_cs = compute_cos_sin(theta);
    let mut points = [VEC3_ZERO; 10];

    for i in 0..point_count {
        let z = fix!(1.0)
            - (fix!(2.0) * Real::from_int(i as i64) + fix!(1.0))
                / Real::from_int(point_count as i64);
        let radius_xy = (fix!(1.0) - z * z).sqrt();
        points[i] = Vec3 {
            x: radius * radius_xy * cs.cosine,
            y: radius * radius_xy * cs.sine,
            z: radius * z,
        };
        let cs0 = cs;
        cs.cosine = delta_cs.cosine * cs0.cosine - delta_cs.sine * cs0.sine;
        cs.sine = delta_cs.sine * cs0.cosine + delta_cs.cosine * cs0.sine;
    }

    create_hull(&points, point_count as i32)
}

fn next_complex_hull_random(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(2147001325).wrapping_add(715136305);
    *state
}

fn complex_hull_random_fixed(state: &mut u32) -> Real {
    let raw = (next_complex_hull_random(state) & 0xffff) as i64;
    Real::from_raw(raw * 65536 / 65535 - 32768)
}

fn complex_hull_random_direction(state: &mut u32) -> Vec3 {
    let mut point;
    loop {
        let x = complex_hull_random_fixed(state);
        let y = complex_hull_random_fixed(state);
        let z = complex_hull_random_fixed(state);
        point = Vec3 { x, y, z };
        let length_squared = crate::math_functions::dot(point, point);
        if length_squared <= fix!(0.25) {
            break;
        }
    }

    crate::math_functions::normalize(point)
}

pub fn create_complex_hull(radius: Real) -> Option<HullData> {
    create_complex_hull_seeded(radius, 42)
}

pub fn create_complex_hull_seeded(radius: Real, seed: u32) -> Option<HullData> {
    const POINT_COUNT: usize = 32;

    let mut points = [VEC3_ZERO; POINT_COUNT];
    let mut state = seed;
    for point in points.iter_mut() {
        *point = mul_sv(radius, complex_hull_random_direction(&mut state));
    }

    create_hull(&points, POINT_COUNT as i32)
}
