mod common;

use common::{SEED, from_f64, random_raw, to_f64};
use tickora_solver::constants::MAX_SHAPE_CAST_POINTS;
use tickora_solver::core::NULL_INDEX;
use tickora_solver::distance::{
    CastOutput, DistanceInput, ShapeProxy, SimplexCache, make_proxy, shape_distance,
};
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, PlaneResult, RayCastInput, ShapeCastInput};
use tickora_solver::math_functions::{
    Aabb, QUAT_IDENTITY, TRANSFORM_IDENTITY, Transform, VEC3_AXIS_Y, VEC3_ONE, VEC3_ZERO, Vec3,
    aabb_contains, add, cross, inv_transform_point, is_sane_aabb, make_aabb,
    make_quat_from_axis_angle, min, sub, transform_point,
};
use tickora_solver::mesh::{
    ALL_CONCAVE_EDGES, ALL_FLAT_EDGES, CONCAVE_EDGE1, CONCAVE_EDGE2, CONCAVE_EDGE3, FLAT_EDGE1,
    FLAT_EDGE2, FLAT_EDGE3, INVERSE_CONCAVE_EDGE1, INVERSE_CONCAVE_EDGE2, INVERSE_CONCAVE_EDGE3,
    Mesh, MeshData, MeshDef, MeshNode, collide_mover_and_mesh, compute_mesh_aabb,
    convert_bytes_to_mesh, create_box_mesh, create_grid_mesh, create_hollow_box_mesh, create_mesh,
    create_platform_mesh, create_torus_mesh, create_wave_mesh, destroy_mesh, get_height,
    get_mesh_flags, get_mesh_material_indices, get_mesh_nodes, get_mesh_triangle,
    get_mesh_triangles, get_mesh_vertices, is_valid_mesh, overlap_mesh, query_mesh, ray_cast_mesh,
    shape_cast_mesh,
};
use tickora_solver::real::Real;

const ZERO: Real = Real::ZERO;
const ONE: Real = Real::ONE;
const STEP: Real = Real::from_raw(1);
const VALLEY_INDICES: [i32; 12] = [0, 3, 1, 3, 4, 1, 1, 4, 2, 4, 5, 2];
const FAT_STRIDE: usize = 40;

fn metres(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Real::from_int(x), Real::from_int(y), Real::from_int(z))
}

fn steps(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Real::from_raw(x), Real::from_raw(y), Real::from_raw(z))
}

fn random_point(state: &mut u64, reach: i64) -> Vec3 {
    steps(
        random_raw(state, -reach, reach),
        random_raw(state, -reach, reach),
        random_raw(state, -reach, reach),
    )
}

fn valley_vertices() -> Vec<Vec3> {
    vec![
        metres(-1, 1, -1),
        metres(0, 0, -1),
        metres(1, 1, -1),
        metres(-1, 1, 1),
        metres(0, 0, 1),
        metres(1, 1, 1),
    ]
}

fn valley_def() -> MeshDef {
    MeshDef {
        vertices: valley_vertices(),
        stride: 24,
        indices: VALLEY_INDICES.to_vec(),
        identify_edges: true,
        ..Default::default()
    }
}

fn packed(vertices: &[Vec3], stride: usize) -> Vec<u8> {
    let mut bytes = vec![0xA5; vertices.len() * stride];
    for (vertex, slot) in vertices.iter().zip(bytes.chunks_mut(stride)) {
        for (value, place) in [vertex.x, vertex.y, vertex.z]
            .iter()
            .zip(slot.chunks_mut(8))
        {
            place.copy_from_slice(&value.raw().to_ne_bytes());
        }
    }
    bytes
}

fn fat_def(vertices: &[Vec3], indices: &[i32]) -> MeshDef {
    MeshDef {
        vertices: Vec::new(),
        vertex_bytes: packed(vertices, FAT_STRIDE),
        stride: FAT_STRIDE,
        indices: indices.to_vec(),
        ..valley_def()
    }
}

fn reversed(indices: &[i32]) -> Vec<i32> {
    indices
        .chunks(3)
        .flat_map(|corner| [corner[0], corner[2], corner[1]])
        .collect()
}

fn mesh_of(def: &MeshDef) -> MeshData {
    create_mesh(def, None).unwrap()
}

fn match_exactly(a: &MeshData, b: &MeshData) -> bool {
    a.byte_count == b.byte_count && a.hash == b.hash && a.to_bytes() == b.to_bytes()
}

fn upward(a: Vec3, b: Vec3, c: Vec3) -> bool {
    cross(sub(b, a), sub(c, a)).y > ZERO
}

fn faces_up(mesh: &MeshData) -> bool {
    let vertices = get_mesh_vertices(mesh);
    get_mesh_triangles(mesh).iter().all(|triangle| {
        upward(
            vertices[triangle.index1 as usize],
            vertices[triangle.index2 as usize],
            vertices[triangle.index3 as usize],
        )
    })
}

fn has_concave_edge(mesh: &MeshData) -> bool {
    get_mesh_flags(mesh)
        .iter()
        .any(|&flags| flags as i32 & ALL_CONCAVE_EDGES != 0)
}

fn plate() -> MeshData {
    mesh_of(&MeshDef {
        vertices: vec![
            metres(-2, 0, -2),
            metres(2, 0, -2),
            metres(2, 0, 2),
            metres(-2, 0, 2),
        ],
        indices: vec![0, 3, 1, 1, 3, 2],
        ..Default::default()
    })
}

fn two_material_mesh() -> MeshData {
    mesh_of(&MeshDef {
        vertices: vec![
            metres(-3, 0, -1),
            metres(-2, 0, 1),
            metres(-1, 0, -1),
            metres(1, 0, -1),
            metres(2, 0, 1),
            metres(3, 0, -1),
        ],
        stride: 24,
        indices: vec![0, 1, 2, 3, 4, 5],
        material_indices: vec![0, 1],
        ..Default::default()
    })
}

fn factory_meshes() -> Vec<MeshData> {
    let center = metres(1, 2, 3);
    let extent = Vec3::new(fix!(0.5), fix!(1.0), fix!(1.5));
    vec![
        create_grid_mesh(4, 4, ONE, 2, true).unwrap(),
        create_wave_mesh(4, 4, ONE, fix!(0.5), ONE, ONE).unwrap(),
        create_wave_mesh(12, 9, ONE, fix!(0.7), fix!(0.13), fix!(0.21)).unwrap(),
        create_torus_mesh(8, 6, fix!(2.0), fix!(0.5)).unwrap(),
        create_box_mesh(center, extent, true).unwrap(),
        create_hollow_box_mesh(center, extent).unwrap(),
        create_platform_mesh(center, fix!(2.0), ONE, fix!(2.0)).unwrap(),
    ]
}

fn test_scales() -> Vec<Vec3> {
    vec![
        VEC3_ONE,
        metres(1, 1, -1),
        Vec3::new(fix!(0.01), fix!(0.01), fix!(0.01)),
        Vec3::new(fix!(0.01), fix!(0.01), fix!(-0.01)),
        Vec3::new(fix!(-0.02), fix!(0.01), fix!(-0.05)),
        Vec3::new(fix!(2.0), fix!(-0.5), fix!(1.5)),
    ]
}

fn everywhere() -> Aabb {
    Aabb {
        lower_bound: metres(-1000, -1000, -1000),
        upper_bound: metres(1000, 1000, 1000),
    }
}

fn single_triangle(mesh: &Mesh<'_>, index: i32) -> MeshData {
    mesh_of(&MeshDef {
        vertices: get_mesh_triangle(mesh, index).vertices.to_vec(),
        indices: vec![0, 1, 2],
        ..Default::default()
    })
}

fn sphere_at(point: Vec3, radius: Real) -> ShapeProxy {
    make_proxy(&[point], radius)
}

#[test]
fn dense_vertices_are_kept_as_given() {
    let mesh = mesh_of(&valley_def());
    assert_eq!((mesh.vertex_count, mesh.triangle_count), (6, 4));
    assert_eq!(mesh.degenerate_count, 0);
    assert_eq!(get_mesh_vertices(&mesh), valley_vertices());
    assert!(faces_up(&mesh));
    assert!(has_concave_edge(&mesh));
    destroy_mesh(mesh);
}

#[test]
fn no_stride_means_packed_vertices() {
    let zero = MeshDef {
        stride: 0,
        ..valley_def()
    };
    assert!(match_exactly(&mesh_of(&valley_def()), &mesh_of(&zero)));
}

#[test]
fn wide_vertices_give_the_same_mesh() {
    let fat = mesh_of(&fat_def(&valley_vertices(), &VALLEY_INDICES));
    assert_eq!(get_mesh_vertices(&fat), valley_vertices());
    assert!(faces_up(&fat));
    assert!(match_exactly(&mesh_of(&valley_def()), &fat));
}

#[test]
fn a_bad_stride_is_refused() {
    let with_stride = |stride: usize, spacing: usize| MeshDef {
        vertices: Vec::new(),
        vertex_bytes: packed(&valley_vertices(), spacing),
        stride,
        ..valley_def()
    };
    let aligned = mesh_of(&with_stride(64, 64));
    assert_eq!(get_mesh_vertices(&aligned), valley_vertices());
    assert!(faces_up(&aligned));
    for stride in [28, 16, 8192] {
        assert!(create_mesh(&with_stride(stride, stride.max(24)), None).is_none());
    }
}

#[test]
fn welding_reads_through_the_stride() {
    let mut vertices = valley_vertices();
    vertices.extend([vertices[1], vertices[4]]);
    let mut indices = VALLEY_INDICES;
    indices[6] = 6;
    indices[7] = 7;
    indices[9] = 7;
    let mesh = mesh_of(&MeshDef {
        weld_vertices: true,
        weld_tolerance: fix!(0.01),
        ..fat_def(&vertices, &indices)
    });
    assert_eq!((mesh.vertex_count, mesh.triangle_count), (6, 4));
    assert_eq!(get_mesh_vertices(&mesh), valley_vertices());
    assert!(faces_up(&mesh));
    assert!(has_concave_edge(&mesh));
}

#[test]
fn welding_reaches_exactly_its_tolerance() {
    let tolerance = Real::from_raw(655);
    let base = [
        metres(0, 0, 0),
        metres(-1, 0, 0),
        metres(0, 0, -1),
        metres(-7, 3, 5),
    ];
    for (axis, distance) in (0..3).flat_map(|axis| [655, 656].map(|distance| (axis, distance))) {
        for sign in [1, -1] {
            for origin in base {
                let mut near = [0; 3];
                near[axis] = sign * distance;
                let near = add(origin, steps(near[0], near[1], near[2]));
                let far = add(origin, metres(3, 1, 0));
                let mesh = mesh_of(&MeshDef {
                    vertices: vec![origin, far, add(origin, metres(1, 5, 2)), near],
                    indices: vec![0, 1, 2, 3, 2, 1],
                    weld_vertices: true,
                    weld_tolerance: tolerance,
                    ..Default::default()
                });
                assert_eq!(mesh.vertex_count, if distance == 655 { 3 } else { 4 });
                assert_eq!(get_mesh_vertices(&mesh)[0], origin);
            }
        }
    }
}

#[test]
fn clockwise_input_gives_the_same_mesh() {
    let clockwise = MeshDef {
        indices: reversed(&VALLEY_INDICES),
        clock_wise_winding: true,
        ..valley_def()
    };
    let mesh = mesh_of(&clockwise);
    assert!(faces_up(&mesh));
    assert!(has_concave_edge(&mesh));
    assert!(match_exactly(&mesh_of(&valley_def()), &mesh));
}

#[test]
fn clockwise_input_without_the_flag_is_inside_out() {
    let mesh = mesh_of(&MeshDef {
        indices: reversed(&VALLEY_INDICES),
        ..valley_def()
    });
    assert!(!faces_up(&mesh));
}

#[test]
fn winding_stride_and_welding_work_together() {
    let weld = |def: MeshDef| {
        mesh_of(&MeshDef {
            weld_vertices: true,
            weld_tolerance: fix!(0.01),
            ..def
        })
    };
    let clockwise = weld(MeshDef {
        clock_wise_winding: true,
        ..fat_def(&valley_vertices(), &reversed(&VALLEY_INDICES))
    });
    assert!(faces_up(&clockwise));
    assert!(match_exactly(&weld(valley_def()), &clockwise));
}

#[test]
fn flat_triangles_are_reported() {
    let def = MeshDef {
        vertices: vec![
            metres(0, 0, 0),
            metres(1, 0, 0),
            metres(1, 0, 1),
            metres(0, 0, 1),
            metres(2, 0, 0),
            metres(3, 0, 0),
        ],
        indices: vec![0, 2, 1, 1, 4, 5, 0, 3, 2, 0, 4, 5],
        ..Default::default()
    };
    let mut reported = [-1; 2];
    let mesh = create_mesh(&def, Some(&mut reported)).unwrap();
    assert_eq!((mesh.degenerate_count, mesh.triangle_count), (2, 2));
    assert_eq!(reported, [1, 3]);

    let mut short = [-1; 1];
    let mesh = create_mesh(&def, Some(&mut short)).unwrap();
    assert_eq!(mesh.degenerate_count, 2);
    assert_eq!(short, [1]);
}

#[test]
fn a_triangle_closed_by_welding_is_dropped() {
    let mut vertices = valley_vertices();
    vertices.push(add(vertices[0], steps(3, 0, 0)));
    let mut indices = VALLEY_INDICES.to_vec();
    indices.extend([0, 6, 3]);
    let mesh = mesh_of(&MeshDef {
        vertices,
        indices,
        weld_vertices: true,
        weld_tolerance: fix!(0.01),
        ..valley_def()
    });
    assert_eq!((mesh.triangle_count, mesh.degenerate_count), (4, 0));
    assert!(match_exactly(&mesh, &mesh_of(&valley_def())));
}

#[test]
fn a_mesh_without_area_is_refused() {
    let flat = MeshDef {
        vertices: vec![metres(0, 0, 0), metres(1, 0, 0), metres(2, 0, 0)],
        indices: vec![0, 1, 2],
        ..Default::default()
    };
    assert!(create_mesh(&flat, None).is_none());
}

#[test]
fn a_broken_definition_gives_no_mesh() {
    let changes: [fn(&mut MeshDef); 7] = [
        |def| def.indices[4] = 6,
        |def| def.indices[4] = -1,
        |def| def.indices.clear(),
        |def| def.indices.truncate(2),
        |def| def.vertices.truncate(2),
        |def| def.material_indices = vec![0; 3],
        |def| def.vertices[0].x = fix!(100001.0),
    ];
    for change in changes {
        let mut def = valley_def();
        change(&mut def);
        assert!(create_mesh(&def, None).is_none());
    }
}

#[test]
fn a_scale_never_turns_the_surface_around() {
    let data = mesh_of(&valley_def());
    for scale in test_scales()[..5].iter().copied() {
        let mut seen = Vec::new();
        query_mesh(&Mesh::new(&data, scale), everywhere(), |a, b, c, index| {
            assert!(upward(a, b, c));
            seen.push(index);
            true
        });
        assert_eq!(seen, [0, 1, 2, 3]);
    }
}

#[test]
fn a_small_mirrored_scale_swaps_corners_and_edges() {
    let data = mesh_of(&valley_def());
    let plain = Mesh::with_unit_scale(&data);
    let mirrored = Mesh::new(&data, metres(1, 1, -1));
    let small = Mesh::new(&data, Vec3::new(fix!(0.01), fix!(0.01), fix!(-0.01)));
    for index in 0..data.triangle_count {
        let source = get_mesh_triangles(&data)[index as usize];
        let large = get_mesh_triangle(&mirrored, index);
        let small = get_mesh_triangle(&small, index);
        let plain = get_mesh_triangle(&plain, index);
        assert_eq!((plain.i1, plain.i2, plain.i3), {
            (source.index1, source.index2, source.index3)
        });
        assert_eq!((large.i2, large.i3), (source.index3, source.index2));
        assert_eq!((small.i2, small.i3), (large.i2, large.i3));
        assert_eq!(small.flags, large.flags);
        let flags = get_mesh_flags(&data)[index as usize] as i32;
        assert_eq!(plain.flags, flags);
        assert_eq!(large.flags, flags >> 4 & ALL_CONCAVE_EDGES);
        let [a, b, c] = large.vertices;
        assert!(upward(a, b, c));
    }
}

#[test]
fn a_scale_of_zero_is_neither_way_round() {
    let data = mesh_of(&valley_def());
    let source = get_mesh_triangles(&data)[0];
    let flat = Mesh::new(&data, metres(1, 0, -1));
    let triangle = get_mesh_triangle(&flat, 0);
    assert_eq!((triangle.i2, triangle.i3), (source.index2, source.index3));
}

#[test]
fn a_cast_from_behind_passes() {
    let plate = plate();
    let mesh = Mesh::with_unit_scale(&plate);
    let hits = |start: Vec3, translation: Vec3| {
        let input = ShapeCastInput {
            proxy: sphere_at(start, fix!(0.1)),
            translation,
            max_fraction: ONE,
            can_encroach: false,
        };
        shape_cast_mesh(&mesh, &input).hit
    };
    assert!(hits(metres(0, 1, 0), metres(0, -2, 0)));
    assert!(!hits(metres(0, -1, 0), metres(0, 2, 0)));
    assert!(!hits(metres(0, -1, 0), Vec3::new(ZERO, fix!(0.1), ZERO)));
}

#[test]
fn a_ray_from_behind_passes() {
    let plate = plate();
    for (scale, height) in [(VEC3_ONE, 1), (metres(1, -1, 1), -1)] {
        let mesh = Mesh::new(&plate, scale);
        let cast = |y: i64| {
            let input = RayCastInput {
                origin: Vec3::new(fix!(0.5), Real::from_int(y), fix!(0.25)),
                translation: metres(0, -2 * y, 0),
                max_fraction: ONE,
            };
            ray_cast_mesh(&mesh, &input)
        };
        let front = cast(height);
        assert!(front.hit);
        assert_eq!(front.fraction, fix!(0.5));
        assert_eq!(front.normal, metres(0, height, 0));
        assert_eq!(front.point, Vec3::new(fix!(0.5), ZERO, fix!(0.25)));
        assert!(!cast(-height).hit);
    }
}

#[test]
fn the_built_in_meshes_are_sound() {
    for mesh in factory_meshes() {
        assert!(mesh.vertex_count >= 3 && mesh.triangle_count >= 1);
        assert!(is_sane_aabb(mesh.bounds));
        assert!(is_valid_mesh(Some(&mesh)));
        assert_eq!(mesh.bounds, make_aabb(get_mesh_vertices(&mesh), ZERO));
        assert_eq!(get_mesh_nodes(&mesh)[0].aabb(), mesh.bounds);
        assert_eq!(
            mesh.bounds,
            compute_mesh_aabb(&mesh, TRANSFORM_IDENTITY, VEC3_ONE)
        );
    }
}

#[test]
fn surface_areas_are_right() {
    let grid = create_grid_mesh(5, 3, fix!(2.0), 0, true).unwrap();
    assert_eq!(grid.surface_area, fix!(60.0));
    let cube = create_box_mesh(VEC3_ZERO, metres(1, 2, 3), true).unwrap();
    assert_eq!(cube.surface_area, fix!(88.0));
}

#[test]
fn every_leaf_holds_its_triangles_in_order() {
    for mesh in factory_meshes() {
        let mut next = 0;
        for node in get_mesh_nodes(&mesh).iter().filter(|node| node.is_leaf()) {
            assert_eq!(node.triangle_offset, next);
            assert!((1..=8).contains(&node.triangle_count()));
            next += node.triangle_count();
        }
        assert_eq!(next as i32, mesh.triangle_count);
        assert_eq!(mesh.node_count as usize, get_mesh_nodes(&mesh).len());
        assert_eq!(mesh.tree_height, get_height(&mesh) + 1);
    }
}

#[test]
fn materials_stay_with_their_triangles() {
    let mesh = create_grid_mesh(7, 5, ONE, 6, false).unwrap();
    assert_eq!(mesh.material_count, 6);
    let vertices = get_mesh_vertices(&mesh);
    let mut cells = Vec::new();
    for (triangle, &material) in get_mesh_triangles(&mesh)
        .iter()
        .zip(get_mesh_material_indices(&mesh))
    {
        let corner = min(
            vertices[triangle.index1 as usize],
            vertices[triangle.index3 as usize],
        );
        let column = (corner.x + fix!(3.5)).round_to_int();
        let row = (corner.z + fix!(2.5)).round_to_int();
        let cell = 5 * column + row;
        assert_eq!(material as i32, cell % 6);
        cells.push(cell);
    }
    cells.sort_unstable();
    let expected: Vec<i32> = (0..35).flat_map(|cell| [cell, cell]).collect();
    assert_eq!(cells, expected);
}

fn stacked_triangles(count: i32, median: bool) -> MeshData {
    let vertices = vec![metres(0, 0, 0), metres(0, 0, 1), metres(1, 0, 0)];
    mesh_of(&MeshDef {
        vertices,
        indices: (0..count).flat_map(|_| [0, 1, 2]).collect(),
        material_indices: (0..count as u8).collect(),
        use_median_split: median,
        ..Default::default()
    })
}

#[test]
fn triangles_in_one_place_are_halved() {
    for (count, leaves) in [
        (4, vec![4]),
        (8, vec![8]),
        (9, vec![4, 5]),
        (17, vec![8, 4, 5]),
    ] {
        let mesh = stacked_triangles(count, false);
        let sizes: Vec<u32> = get_mesh_nodes(&mesh)
            .iter()
            .filter(|node| node.is_leaf())
            .map(MeshNode::triangle_count)
            .collect();
        assert_eq!(sizes, leaves);
        let materials: Vec<u8> = (0..count as u8).collect();
        assert_eq!(get_mesh_material_indices(&mesh), materials);
    }
    let median = stacked_triangles(8, true);
    assert_eq!(get_mesh_nodes(&median).len(), 3);
    assert!(is_valid_mesh(Some(&median)));
}

#[test]
fn a_broken_mesh_is_not_valid() {
    let whole = create_wave_mesh(4, 4, ONE, fix!(0.5), fix!(0.1), fix!(0.2)).unwrap();
    assert!(is_valid_mesh(Some(&whole)));
    assert!(!is_valid_mesh(None));
    let leaf = whole.nodes.iter().position(MeshNode::is_leaf).unwrap();
    let changes: [&dyn Fn(&mut MeshData); 10] = [
        &|mesh| mesh.version += 1,
        &|mesh| mesh.byte_count = 127,
        &|mesh| mesh.nodes[0].lower_bound.x += STEP,
        &|mesh| mesh.nodes[1].upper_bound.z = metres(9, 9, 9).z,
        &|mesh| mesh.nodes[leaf].upper_bound.y -= fix!(0.4),
        &|mesh| mesh.nodes[leaf].triangle_offset = 1000,
        &|mesh| mesh.nodes[0].data &= 3,
        &|mesh| mesh.nodes[0].data |= 1 << 30,
        &|mesh| mesh.triangles[0].index2 = -1,
        &|mesh| mesh.triangles[0].index2 = 25,
    ];
    for (number, change) in changes.iter().enumerate() {
        let mut mesh = whole.clone();
        change(&mut mesh);
        assert!(!is_valid_mesh(Some(&mesh)), "change {number}");
    }
}

#[test]
fn a_torn_file_gives_no_mesh() {
    let mesh = create_wave_mesh(3, 3, ONE, fix!(0.5), fix!(0.1), fix!(0.2)).unwrap();
    let bytes = mesh.to_bytes();
    assert!(match_exactly(&MeshData::from_bytes(&bytes).unwrap(), &mesh));
    for length in [0, 127, 128, bytes.len() - 1] {
        assert!(convert_bytes_to_mesh(&bytes[..length]).is_none());
    }
    for place in [0, 80, 84, 88, 92, 96, 100, 104, 112, 116] {
        let mut torn = bytes.clone();
        torn[place + 3] ^= 0x7F;
        assert!(convert_bytes_to_mesh(&torn).is_none(), "byte {place}");
    }
}

fn edge_bits(flags: i32, edge: usize) -> i32 {
    flags & [FLAT_EDGE1, FLAT_EDGE2, FLAT_EDGE3][edge]
}

fn edge_flags(mesh: &MeshData) -> Vec<(Vec3, i32)> {
    let vertices = get_mesh_vertices(mesh);
    let mut found = Vec::new();
    for (triangle, &flags) in get_mesh_triangles(mesh).iter().zip(get_mesh_flags(mesh)) {
        let corners = [triangle.index1, triangle.index2, triangle.index3];
        for edge in 0..3 {
            let from = vertices[corners[edge] as usize];
            let to = vertices[corners[(edge + 1) % 3] as usize];
            let bits = edge_bits(flags as i32, edge) >> edge;
            found.push((sub(to, from), bits));
        }
    }
    found
}

fn is_along_an_axis(edge: Vec3) -> bool {
    [edge.x, edge.y, edge.z]
        .iter()
        .filter(|&&part| part != ZERO)
        .count()
        == 1
}

#[test]
fn edges_are_marked_by_the_way_they_fold() {
    let half = metres(1, 2, 3);
    let solid = create_box_mesh(metres(5, 0, -4), half, true).unwrap();
    let hollow = create_hollow_box_mesh(metres(5, 0, -4), half).unwrap();
    for (mesh, folded) in [(&solid, INVERSE_CONCAVE_EDGE1), (&hollow, CONCAVE_EDGE1)] {
        let edges = edge_flags(mesh);
        assert_eq!(edges.len(), 36);
        for (edge, bits) in edges {
            let expected = if is_along_an_axis(edge) {
                folded
            } else {
                FLAT_EDGE1
            };
            assert_eq!(bits, expected);
        }
    }
    let unmarked = create_box_mesh(VEC3_ZERO, half, false).unwrap();
    assert!(get_mesh_flags(&unmarked).iter().all(|&flags| flags == 0));
}

#[test]
fn a_flat_floor_has_flat_seams_and_a_bare_rim() {
    let mesh = create_grid_mesh(3, 3, ONE, 0, true).unwrap();
    let edges = edge_flags(&mesh);
    let bare = edges.iter().filter(|(_, bits)| *bits == 0).count();
    let flat = edges.iter().filter(|(_, bits)| *bits == FLAT_EDGE1).count();
    assert_eq!((bare, flat), (12, 42));
    let inner = get_mesh_flags(&mesh)
        .iter()
        .filter(|&&flags| flags as i32 == ALL_FLAT_EDGES)
        .count();
    assert!(inner > 0);
}

fn folded_pair(rise: f64) -> i32 {
    let mesh = mesh_of(&MeshDef {
        vertices: vec![
            metres(0, 0, 0),
            metres(0, 0, 1),
            Vec3::new(ONE, from_f64(rise), ZERO),
            metres(-1, 0, 0),
        ],
        indices: vec![0, 1, 2, 0, 3, 1],
        identify_edges: true,
        ..Default::default()
    });
    let triangle = get_mesh_triangles(&mesh)
        .iter()
        .position(|triangle| triangle.index3 == 2)
        .unwrap();
    edge_bits(get_mesh_flags(&mesh)[triangle] as i32, 0)
}

#[test]
fn a_fold_under_five_degrees_is_flat() {
    let slope = |degrees: f64| degrees.to_radians().tan();
    assert_eq!(folded_pair(slope(4.9)), FLAT_EDGE1);
    assert_eq!(folded_pair(slope(5.2)), CONCAVE_EDGE1);
    assert_eq!(folded_pair(-slope(4.9)), FLAT_EDGE1);
    assert_eq!(folded_pair(-slope(5.2)), INVERSE_CONCAVE_EDGE1);
}

#[test]
fn an_edge_of_three_triangles_is_not_marked() {
    let mesh = mesh_of(&MeshDef {
        vertices: vec![
            metres(0, 0, 0),
            metres(0, 0, 1),
            metres(1, 0, 0),
            metres(-1, 0, 0),
            metres(0, 1, 0),
        ],
        indices: vec![0, 1, 2, 0, 3, 1, 0, 1, 4],
        identify_edges: true,
        ..Default::default()
    });
    assert!(get_mesh_flags(&mesh).iter().all(|&flags| flags == 0));
}

#[test]
fn mirrored_flags_name_the_same_places() {
    let pairs = [
        (INVERSE_CONCAVE_EDGE1, CONCAVE_EDGE1),
        (INVERSE_CONCAVE_EDGE2, CONCAVE_EDGE2),
        (INVERSE_CONCAVE_EDGE3, CONCAVE_EDGE3),
    ];
    let mut data = mesh_of(&valley_def());
    for (inverse, plain) in pairs {
        data.flags[0] = inverse as u8;
        let mirrored = Mesh::new(&data, metres(-1, 1, 1));
        assert_eq!(get_mesh_triangle(&mirrored, 0).flags, plain);
        data.flags[0] = plain as u8;
        let mirrored = Mesh::new(&data, metres(-1, 1, 1));
        assert_eq!(get_mesh_triangle(&mirrored, 0).flags, 0);
    }
}

fn nearest_ray_hit(mesh: &Mesh<'_>, input: &RayCastInput) -> CastOutput {
    let mut best = CastOutput {
        fraction: input.max_fraction,
        triangle_index: NULL_INDEX,
        ..Default::default()
    };
    for index in 0..mesh.data.triangle_count {
        let single = single_triangle(mesh, index);
        let output = ray_cast_mesh(&Mesh::with_unit_scale(&single), input);
        if output.hit && output.fraction < best.fraction {
            best = output;
            best.triangle_index = index;
        }
    }
    best
}

#[test]
fn rays_find_the_nearest_of_all_triangles() {
    let mut state = SEED;
    let mut hits = 0;
    for data in factory_meshes() {
        for scale in [VEC3_ONE, metres(1, 1, -1), metres(-2, 3, -1)] {
            let mesh = Mesh::new(&data, scale);
            for _ in 0..400 {
                let origin = random_point(&mut state, 8 << 16);
                let target = random_point(&mut state, 5 << 16);
                let input = RayCastInput {
                    origin,
                    translation: sub(target, origin),
                    max_fraction: ONE,
                };
                let output = ray_cast_mesh(&mesh, &input);
                let expected = nearest_ray_hit(&mesh, &input);
                assert_eq!(output.hit, expected.hit);
                assert_eq!(output.fraction, expected.fraction);
                hits += output.hit as i32;
                if output.hit {
                    let single = single_triangle(&mesh, output.triangle_index);
                    let again = ray_cast_mesh(&Mesh::with_unit_scale(&single), &input);
                    assert_eq!(again.fraction, output.fraction);
                    assert_eq!(again.normal, output.normal);
                    assert_eq!(again.point, output.point);
                    let materials = get_mesh_material_indices(&data);
                    let material = materials[output.triangle_index as usize] as i32;
                    assert_eq!(output.material_index, material);
                }
            }
        }
    }
    assert!(hits > 600, "{hits}");
}

#[test]
fn no_ray_falls_through_a_seam() {
    let data = create_wave_mesh(8, 8, ONE, fix!(0.5), fix!(0.1), fix!(0.2)).unwrap();
    let mesh = Mesh::with_unit_scale(&data);
    for column in -15..=15 {
        for row in -15..=15 {
            let input = RayCastInput {
                origin: Vec3::new(
                    Real::from_int(column) * fix!(0.25),
                    fix!(5.0),
                    Real::from_int(row) * fix!(0.25),
                ),
                translation: metres(0, -10, 0),
                max_fraction: ONE,
            };
            assert!(ray_cast_mesh(&mesh, &input).hit, "{column} {row}");
        }
    }
}

#[test]
fn a_ray_stops_at_its_longest_reach() {
    let plate = plate();
    let mesh = Mesh::with_unit_scale(&plate);
    let cast = |max_fraction: Real| {
        let input = RayCastInput {
            origin: metres(1, 1, 0),
            translation: metres(0, -4, 0),
            max_fraction,
        };
        ray_cast_mesh(&mesh, &input)
    };
    assert_eq!(cast(ONE).fraction, fix!(0.25));
    assert!(cast(fix!(0.25) + STEP).hit);
    let short = cast(fix!(0.25));
    assert!(!short.hit);
    assert_eq!(short.fraction, fix!(0.25));
    assert_eq!(short.triangle_index, NULL_INDEX);
}

#[test]
fn casts_find_the_nearest_of_all_triangles() {
    let mut state = SEED;
    let mut hits = 0;
    let mut worst = 0.0f64;
    for data in factory_meshes() {
        for scale in [VEC3_ONE, metres(1, -1, 1)] {
            let mesh = Mesh::new(&data, scale);
            for _ in 0..200 {
                let start = random_point(&mut state, 8 << 16);
                let points = [
                    start,
                    add(start, random_point(&mut state, 1 << 15)),
                    add(start, random_point(&mut state, 1 << 15)),
                ];
                let input = ShapeCastInput {
                    proxy: make_proxy(&points, fix!(0.1)),
                    translation: sub(random_point(&mut state, 4 << 16), start),
                    max_fraction: ONE,
                    can_encroach: false,
                };
                let output = shape_cast_mesh(&mesh, &input);
                let nearest = (0..data.triangle_count)
                    .map(|index| single_triangle(&mesh, index))
                    .map(|single| shape_cast_mesh(&Mesh::with_unit_scale(&single), &input))
                    .filter(|output| output.hit)
                    .map(|output| output.fraction)
                    .min();
                assert_eq!(output.hit, nearest.is_some());
                if let Some(nearest) = nearest {
                    hits += 1;
                    worst = worst.max((to_f64(output.fraction) - to_f64(nearest)).abs());
                }
            }
        }
    }
    assert!(hits > 300, "{hits}");
    assert!(worst < 0.0005, "{worst}");
}

#[test]
fn a_cast_ball_stops_on_a_scaled_floor() {
    let plate = plate();
    for (scale, side) in [
        (VEC3_ONE, 1),
        (metres(1, -1, 1), -1),
        (Vec3::new(fix!(0.01), fix!(0.01), fix!(0.01)), 1),
        (Vec3::new(fix!(-0.01), fix!(-0.01), fix!(-0.01)), -1),
    ] {
        let mesh = Mesh::new(&plate, scale);
        let input = ShapeCastInput {
            proxy: sphere_at(metres(0, side, 0), fix!(0.25)),
            translation: metres(0, -2 * side, 0),
            max_fraction: ONE,
            can_encroach: false,
        };
        let output = shape_cast_mesh(&mesh, &input);
        assert!(output.hit);
        assert!((to_f64(output.fraction) - 0.375).abs() < 0.004);
        assert!(to_f64(output.point.y).abs() < 0.01);
        assert!(to_f64(output.normal.y) * side as f64 > 0.99);
    }
}

#[test]
fn a_cast_ball_catches_the_rim_of_a_shrunk_floor() {
    let plate = plate();
    for part in [fix!(0.25), fix!(-0.25)] {
        let mesh = Mesh::new(&plate, Vec3::new(part, fix!(0.25), part));
        let hits = |x: Real| {
            let input = ShapeCastInput {
                proxy: sphere_at(Vec3::new(x, ONE, ZERO), fix!(0.25)),
                translation: metres(0, -2, 0),
                max_fraction: ONE,
                can_encroach: false,
            };
            shape_cast_mesh(&mesh, &input).hit
        };
        for side in [ONE, -ONE] {
            assert!(hits(side * fix!(0.6)));
            assert!(!hits(side * fix!(0.8)));
        }
    }
}

fn is_near_a_triangle(mesh: &Mesh<'_>, transform: Transform, proxy: &ShapeProxy) -> Real {
    let points: Vec<Vec3> = proxy.points[..proxy.count as usize]
        .iter()
        .map(|&point| inv_transform_point(transform, point))
        .collect();
    (0..mesh.data.triangle_count)
        .map(|index| {
            let input = DistanceInput {
                proxy_a: make_proxy(&get_mesh_triangle(mesh, index).vertices, ZERO),
                proxy_b: make_proxy(&points, proxy.radius),
                transform: TRANSFORM_IDENTITY,
                use_radii: true,
            };
            shape_distance(&input, &mut SimplexCache::default(), None).distance
        })
        .min()
        .unwrap()
}

#[test]
fn overlaps_agree_with_the_distance_to_every_triangle() {
    let mut state = SEED;
    let mut counts = [0; 2];
    let turned = Transform {
        p: metres(1, -2, 3),
        q: make_quat_from_axis_angle(VEC3_AXIS_Y, fix!(0.7)),
    };
    for data in factory_meshes() {
        for scale in [VEC3_ONE, metres(-1, 1, 1), metres(2, 1, -1)] {
            let mesh = Mesh::new(&data, scale);
            for transform in [TRANSFORM_IDENTITY, turned] {
                for _ in 0..150 {
                    let start = random_point(&mut state, 4 << 16);
                    let end = add(start, random_point(&mut state, 1 << 16));
                    let points = [start, end].map(|point| transform_point(transform, point));
                    let proxy = make_proxy(&points, fix!(0.2));
                    let overlaps = overlap_mesh(&mesh, transform, &proxy);
                    let nearest = is_near_a_triangle(&mesh, transform, &proxy);
                    assert_eq!(overlaps, nearest < fix!(0.1) * fix!(0.005));
                    counts[overlaps as usize] += 1;
                }
            }
        }
    }
    assert!(counts.iter().all(|&count| count > 200), "{counts:?}");
}

#[test]
fn an_overlap_ends_half_a_millimetre_from_a_slope() {
    let data = mesh_of(&valley_def());
    let mesh = Mesh::with_unit_scale(&data);
    let radius = 6554;
    let overlaps = |gap: i64| {
        let height = ((radius + gap) as f64 * std::f64::consts::SQRT_2).round() as i64;
        let point = add(
            Vec3::new(fix!(-0.5), fix!(0.5), fix!(0.25)),
            steps(0, height, 0),
        );
        overlap_mesh(
            &mesh,
            TRANSFORM_IDENTITY,
            &sphere_at(point, Real::from_raw(radius)),
        )
    };
    assert!(overlaps(20));
    assert!(!overlaps(50));
}

#[test]
fn a_proxy_of_many_points_overlaps() {
    let plate = plate();
    let mesh = Mesh::with_unit_scale(&plate);
    let points: Vec<Vec3> = (0..MAX_SHAPE_CAST_POINTS as i64)
        .map(|number| steps(number * 100, 5000 - number, number * 50))
        .collect();
    assert!(!overlap_mesh(
        &mesh,
        TRANSFORM_IDENTITY,
        &make_proxy(&points, ZERO)
    ));
    assert!(overlap_mesh(
        &mesh,
        TRANSFORM_IDENTITY,
        &make_proxy(&points, Real::from_raw(5000))
    ));
}

#[test]
fn a_query_names_each_near_triangle_once_and_in_order() {
    let mut state = SEED;
    let mut found = 0;
    for data in factory_meshes() {
        for scale in test_scales() {
            let mesh = Mesh::new(&data, scale);
            for _ in 0..20 {
                let reach = |value: Real| (4 * value.raw().abs()).max(64);
                let corner = |state: &mut u64| {
                    steps(
                        random_raw(state, -reach(scale.x), reach(scale.x)),
                        random_raw(state, -reach(scale.y), reach(scale.y)),
                        random_raw(state, -reach(scale.z), reach(scale.z)),
                    )
                };
                let bounds = make_aabb(&[corner(&mut state), corner(&mut state)], ZERO);
                let mut seen = Vec::new();
                query_mesh(&mesh, bounds, |a, b, c, index| {
                    assert_eq!([a, b, c], get_mesh_triangle(&mesh, index).vertices);
                    seen.push(index);
                    true
                });
                assert!(seen.windows(2).all(|pair| pair[0] < pair[1]));
                found += seen.len();
                for index in 0..data.triangle_count {
                    let inside = get_mesh_triangle(&mesh, index)
                        .vertices
                        .iter()
                        .any(|&corner| is_well_inside(bounds, corner));
                    assert!(!inside || seen.contains(&index));
                }
            }
        }
    }
    assert!(found > 2000, "{found}");
}

fn is_well_inside(bounds: Aabb, point: Vec3) -> bool {
    let margin = steps(4, 4, 4);
    let around = Aabb {
        lower_bound: sub(point, margin),
        upper_bound: add(point, margin),
    };
    aabb_contains(bounds, around)
}

#[test]
fn a_query_stops_when_told() {
    let data = create_grid_mesh(6, 6, ONE, 0, false).unwrap();
    let mut calls = 0;
    query_mesh(&Mesh::with_unit_scale(&data), everywhere(), |_, _, _, _| {
        calls += 1;
        calls < 7
    });
    assert_eq!(calls, 7);
}

#[test]
fn bounds_hold_the_mirrored_and_turned_mesh() {
    let mut state = SEED;
    for data in factory_meshes() {
        for scale in test_scales() {
            let transform = Transform {
                p: random_point(&mut state, 9 << 16),
                q: make_quat_from_axis_angle(
                    VEC3_AXIS_Y,
                    Real::from_raw(random_raw(&mut state, -200_000, 200_000)),
                ),
            };
            let bounds = compute_mesh_aabb(&data, transform, scale);
            let loose = Aabb {
                lower_bound: sub(bounds.lower_bound, steps(4, 4, 4)),
                upper_bound: add(bounds.upper_bound, steps(4, 4, 4)),
            };
            for index in 0..data.triangle_count {
                for corner in get_mesh_triangle(&Mesh::new(&data, scale), index).vertices {
                    let corner = transform_point(transform, corner);
                    assert!(aabb_contains(loose, make_aabb(&[corner], ZERO)));
                }
            }
            let still = Transform {
                p: VEC3_ZERO,
                q: QUAT_IDENTITY,
            };
            let size = compute_mesh_aabb(&data, still, scale);
            assert!(size.lower_bound.x <= size.upper_bound.x);
            assert!(size.lower_bound.y <= size.upper_bound.y);
            assert!(size.lower_bound.z <= size.upper_bound.z);
        }
    }
}

fn upright(x: Real, low: Real, high: Real, radius: Real) -> Capsule {
    Capsule {
        center1: Vec3::new(x, low, ZERO),
        center2: Vec3::new(x, high, ZERO),
        radius,
    }
}

fn planes_at(mesh: &Mesh<'_>, mover: &Capsule, capacity: usize) -> Vec<PlaneResult> {
    let mut planes = vec![PlaneResult::default(); capacity];
    let count = collide_mover_and_mesh(&mut planes, mesh, mover);
    planes.truncate(count as usize);
    planes
}

#[test]
fn a_mover_only_meets_the_front() {
    let plate = plate();
    let mesh = Mesh::with_unit_scale(&plate);
    let count = |y: Real| {
        let mover = upright(ZERO, y - fix!(0.05), y + fix!(0.05), fix!(0.25));
        planes_at(&mesh, &mover, 8).len()
    };
    assert!(count(fix!(0.2)) > 0);
    assert_eq!(count(fix!(-0.2)), 0);
    assert_eq!(count(fix!(-3.0)), 0);
    assert_eq!(count(fix!(3.0)), 0);
}

#[test]
fn a_mover_meets_the_front_of_a_scaled_mesh() {
    let data = two_material_mesh();
    let above = upright(fix!(-2.0), fix!(0.15), fix!(0.35), fix!(0.2));
    let below = upright(fix!(-2.0), fix!(-0.35), fix!(-0.15), fix!(0.2));
    for (scale, material) in [(VEC3_ONE, 0), (metres(-1, 1, 1), 1)] {
        let mesh = Mesh::new(&data, scale);
        let planes = planes_at(&mesh, &above, 4);
        assert_eq!(planes.len(), 1);
        assert!(planes[0].plane.normal.y > fix!(0.99));
        assert_eq!(planes[0].child_index, 0);
        assert_eq!(planes[0].material_index, material);
        let baked = get_mesh_material_indices(&data)[planes[0].triangle_index as usize];
        assert_eq!(baked as i32, material);
        let depth = (planes[0].plane.offset - fix!(0.05)).abs();
        assert!(depth <= Real::from_raw(8));
        assert!(planes_at(&mesh, &below, 4).is_empty());
    }
}

#[test]
fn a_mover_meets_the_front_at_a_tiny_scale() {
    let data = create_box_mesh(VEC3_ZERO, metres(200, 200, 200), true).unwrap();
    let beside = upright(ZERO, fix!(2.15), fix!(2.35), fix!(0.2));
    for sign in [fix!(0.01), fix!(-0.01)] {
        let mesh = Mesh::new(&data, Vec3::new(sign, sign, sign));
        let planes = planes_at(&mesh, &beside, 8);
        assert!(!planes.is_empty());
        for result in planes {
            assert!(result.plane.normal.y > fix!(0.99));
        }
    }
}

#[test]
fn a_mover_never_gets_more_planes_than_it_asks_for() {
    let data = create_grid_mesh(8, 8, fix!(0.25), 0, false).unwrap();
    let mesh = Mesh::with_unit_scale(&data);
    let mover = upright(ZERO, fix!(0.2), fix!(0.4), fix!(0.45));
    let all = planes_at(&mesh, &mover, 200);
    assert!((9..200).contains(&all.len()), "{}", all.len());
    for capacity in [0, 1, 5] {
        let some = planes_at(&mesh, &mover, capacity);
        assert_eq!(some.len(), capacity);
        for (some, all) in some.iter().zip(&all) {
            assert_eq!(some.triangle_index, all.triangle_index);
        }
    }
}

#[test]
fn different_meshes_have_different_hashes() {
    let mut hashes = Vec::new();
    for x in 2..=10 {
        for z in 2..=10 {
            hashes.push(create_grid_mesh(x, z, ONE, 1, false).unwrap().hash);
        }
    }
    for radial in 3..=12 {
        for tubular in 3..=12 {
            let torus = create_torus_mesh(radial, tubular, ONE, fix!(0.25)).unwrap();
            hashes.push(torus.hash);
        }
    }
    assert!(!hashes.contains(&0));
    let count = hashes.len();
    hashes.sort_unstable();
    hashes.dedup();
    assert_eq!((count, hashes.len()), (181, 181));
}

#[test]
fn every_build_makes_the_same_meshes() {
    let hashes: Vec<u64> = factory_meshes().iter().map(|mesh| mesh.hash).collect();
    assert_eq!(
        hashes,
        [
            1015807058086218682,
            5658585138191813080,
            966072009847474136,
            32933160701731274,
            10089044412803177908,
            4707613628500195435,
            10209250848075920895
        ]
    );
}
