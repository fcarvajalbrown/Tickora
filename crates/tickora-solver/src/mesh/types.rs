use crate::math_functions::{Aabb, VEC3_ONE, Vec3};
use crate::real::Real;

pub const MESH_VERSION: u64 = 0x71E4C2D5380BA96F;

pub const MESH_DATA_SIZE: usize = 128;

pub const MESH_BYTE_COUNT_OFFSET: usize = 116;

pub const MESH_NODE_SIZE: usize = 64;

pub const MESH_TRIANGLE_SIZE: usize = 12;

pub const LEAF_NODE: u32 = 3;

pub const MESH_STACK_SIZE: usize = 256;

pub const CONCAVE_EDGE1: i32 = 0x01;
pub const CONCAVE_EDGE2: i32 = 0x02;
pub const CONCAVE_EDGE3: i32 = 0x04;
pub const INVERSE_CONCAVE_EDGE1: i32 = 0x10;
pub const INVERSE_CONCAVE_EDGE2: i32 = 0x20;
pub const INVERSE_CONCAVE_EDGE3: i32 = 0x40;
pub const ALL_CONCAVE_EDGES: i32 = CONCAVE_EDGE1 | CONCAVE_EDGE2 | CONCAVE_EDGE3;
pub const FLAT_EDGE1: i32 = CONCAVE_EDGE1 | INVERSE_CONCAVE_EDGE1;
pub const FLAT_EDGE2: i32 = CONCAVE_EDGE2 | INVERSE_CONCAVE_EDGE2;
pub const FLAT_EDGE3: i32 = CONCAVE_EDGE3 | INVERSE_CONCAVE_EDGE3;
pub const ALL_FLAT_EDGES: i32 = FLAT_EDGE1 | FLAT_EDGE2 | FLAT_EDGE3;

#[derive(Debug, Clone, Default)]
pub struct MeshDef {
    pub vertices: Vec<Vec3>,
    pub stride: usize,
    pub vertex_bytes: Vec<u8>,
    pub indices: Vec<i32>,
    pub material_indices: Vec<u8>,
    pub weld_tolerance: Real,
    pub weld_vertices: bool,
    pub use_median_split: bool,
    pub identify_edges: bool,
    pub clock_wise_winding: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C)]
pub struct MeshTriangle {
    pub index1: i32,
    pub index2: i32,
    pub index3: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[repr(C)]
pub struct MeshNode {
    pub lower_bound: Vec3,
    pub data: u32,
    pub upper_bound: Vec3,
    pub triangle_offset: u32,
}

impl MeshNode {
    #[inline]
    pub fn is_leaf(&self) -> bool {
        (self.data & 0x3) == LEAF_NODE
    }

    #[inline]
    pub fn axis(&self) -> u32 {
        self.data & 0x3
    }

    #[inline]
    pub fn child_offset(&self) -> u32 {
        self.data >> 2
    }

    #[inline]
    pub fn triangle_count(&self) -> u32 {
        self.data >> 2
    }

    #[inline]
    pub fn store_leaf(aabb: Aabb, triangle_count: i32, triangle_offset: i32) -> Self {
        debug_assert!(triangle_count >= 0);
        Self {
            lower_bound: aabb.lower_bound,
            data: LEAF_NODE | ((triangle_count as u32) << 2),
            upper_bound: aabb.upper_bound,
            triangle_offset: triangle_offset as u32,
        }
    }

    #[inline]
    pub fn store_internal(aabb: Aabb, axis: i32, child_offset: i32) -> Self {
        debug_assert!((0..3).contains(&axis));
        debug_assert!(child_offset > 1);
        Self {
            lower_bound: aabb.lower_bound,
            data: (axis as u32) | ((child_offset as u32) << 2),
            upper_bound: aabb.upper_bound,
            triangle_offset: 0,
        }
    }

    #[inline]
    pub fn aabb(&self) -> Aabb {
        Aabb {
            lower_bound: self.lower_bound,
            upper_bound: self.upper_bound,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MeshData {
    pub version: u64,
    pub hash: u64,
    pub bounds: Aabb,
    pub surface_area: Real,
    pub tree_height: i32,
    pub degenerate_count: i32,
    pub node_offset: i32,
    pub node_count: i32,
    pub vertex_offset: i32,
    pub vertex_count: i32,
    pub triangle_offset: i32,
    pub triangle_count: i32,
    pub material_offset: i32,
    pub material_count: i32,
    pub flags_offset: i32,
    pub byte_count: i32,
    pub padding: [i32; 2],
    pub nodes: Vec<MeshNode>,
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<MeshTriangle>,
    pub material_indices: Vec<u8>,
    pub flags: Vec<u8>,
}

impl Default for MeshData {
    fn default() -> Self {
        Self {
            version: MESH_VERSION,
            hash: 0,
            byte_count: 0,
            bounds: Aabb::default(),
            surface_area: fix!(0.0),
            tree_height: 0,
            degenerate_count: 0,
            node_offset: 0,
            node_count: 0,
            vertex_offset: 0,
            vertex_count: 0,
            triangle_offset: 0,
            triangle_count: 0,
            material_offset: 0,
            material_count: 0,
            flags_offset: 0,
            padding: [0; 2],
            nodes: Vec::new(),
            vertices: Vec::new(),
            triangles: Vec::new(),
            material_indices: Vec::new(),
            flags: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Mesh<'a> {
    pub data: &'a MeshData,
    pub scale: Vec3,
}

pub(super) fn is_scale_reflected(scale: Vec3) -> bool {
    let factors = [scale.x, scale.y, scale.z];
    let negative = factors.iter().filter(|&&factor| factor < fix!(0.0));
    negative.count() % 2 == 1 && factors.iter().all(|&factor| factor != fix!(0.0))
}

pub(super) fn is_scale_counter_clockwise(scale: Vec3) -> bool {
    let factors = [scale.x, scale.y, scale.z];
    factors.iter().all(|&factor| factor != fix!(0.0)) && !is_scale_reflected(scale)
}

impl<'a> Mesh<'a> {
    pub fn new(data: &'a MeshData, scale: Vec3) -> Self {
        Self { data, scale }
    }

    pub fn with_unit_scale(data: &'a MeshData) -> Self {
        Self {
            data,
            scale: VEC3_ONE,
        }
    }
}

pub fn get_mesh_nodes(mesh: &MeshData) -> &[MeshNode] {
    &mesh.nodes
}

pub fn get_mesh_vertices(mesh: &MeshData) -> &[Vec3] {
    &mesh.vertices
}

pub fn get_mesh_triangles(mesh: &MeshData) -> &[MeshTriangle] {
    &mesh.triangles
}

pub fn get_mesh_material_indices(mesh: &MeshData) -> &[u8] {
    &mesh.material_indices
}

pub fn get_mesh_flags(mesh: &MeshData) -> &[u8] {
    &mesh.flags
}

fn write_u64_le(buf: &mut Vec<u8>, v: u64) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn read_u64_le(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_i32_le(buf: &[u8], off: usize) -> i32 {
    read_u32_le(buf, off) as i32
}

fn read_real_le(buf: &[u8], off: usize) -> Real {
    Real::from_raw(read_u64_le(buf, off) as i64)
}

fn read_vec3_at(buf: &[u8], off: usize) -> Vec3 {
    Vec3 {
        x: read_real_le(buf, off),
        y: read_real_le(buf, off + 8),
        z: read_real_le(buf, off + 16),
    }
}

fn read_aabb_at(buf: &[u8], off: usize) -> Aabb {
    Aabb {
        lower_bound: read_vec3_at(buf, off),
        upper_bound: read_vec3_at(buf, off + 24),
    }
}

fn section_offset(offset: i32, count: usize, stride: usize, len: usize) -> Option<usize> {
    if offset < 0 {
        return None;
    }
    let start = offset as usize;
    if start.checked_add(count.checked_mul(stride)?)? > len {
        return None;
    }
    Some(start)
}

pub fn convert_bytes_to_mesh(bytes: &[u8]) -> Option<MeshData> {
    if bytes.len() < MESH_DATA_SIZE {
        return None;
    }
    let version = read_u64_le(bytes, 0);
    if version != MESH_VERSION {
        return None;
    }
    let hash = read_u64_le(bytes, 8);
    let byte_count = read_i32_le(bytes, MESH_BYTE_COUNT_OFFSET);
    if byte_count < MESH_DATA_SIZE as i32 || bytes.len() != byte_count as usize {
        return None;
    }
    let bounds = read_aabb_at(bytes, 16);
    let surface_area = read_real_le(bytes, 64);
    let tree_height = read_i32_le(bytes, 72);
    let degenerate_count = read_i32_le(bytes, 76);
    let node_offset = read_i32_le(bytes, 80);
    let node_count = read_i32_le(bytes, 84);
    let vertex_offset = read_i32_le(bytes, 88);
    let vertex_count = read_i32_le(bytes, 92);
    let triangle_offset = read_i32_le(bytes, 96);
    let triangle_count = read_i32_le(bytes, 100);
    let material_offset = read_i32_le(bytes, 104);
    let material_count = read_i32_le(bytes, 108);
    let flags_offset = read_i32_le(bytes, 112);
    let padding = [read_i32_le(bytes, 120), read_i32_le(bytes, 124)];

    if node_count < 0 || vertex_count < 0 || triangle_count < 0 || material_count < 0 {
        return None;
    }
    let nc = node_count as usize;
    let vc = vertex_count as usize;
    let tc = triangle_count as usize;

    let noff = section_offset(node_offset, nc, MESH_NODE_SIZE, bytes.len())?;
    let mut nodes = Vec::with_capacity(nc);
    for i in 0..nc {
        let o = noff + i * MESH_NODE_SIZE;
        nodes.push(MeshNode {
            lower_bound: read_vec3_at(bytes, o),
            data: read_u32_le(bytes, o + 24),
            upper_bound: read_vec3_at(bytes, o + 32),
            triangle_offset: read_u32_le(bytes, o + 56),
        });
    }

    let voff = section_offset(vertex_offset, vc, 24, bytes.len())?;
    let mut vertices = Vec::with_capacity(vc);
    for i in 0..vc {
        vertices.push(read_vec3_at(bytes, voff + i * 24));
    }

    let toff = section_offset(triangle_offset, tc, MESH_TRIANGLE_SIZE, bytes.len())?;
    let mut triangles = Vec::with_capacity(tc);
    for i in 0..tc {
        let o = toff + i * MESH_TRIANGLE_SIZE;
        triangles.push(MeshTriangle {
            index1: read_i32_le(bytes, o),
            index2: read_i32_le(bytes, o + 4),
            index3: read_i32_le(bytes, o + 8),
        });
    }

    let moff = section_offset(material_offset, tc, 1, bytes.len())?;
    let material_indices = bytes[moff..moff + tc].to_vec();

    let foff = section_offset(flags_offset, tc, 1, bytes.len())?;
    let flags = bytes[foff..foff + tc].to_vec();

    Some(MeshData {
        version,
        hash,
        byte_count,
        bounds,
        surface_area,
        tree_height,
        degenerate_count,
        node_offset,
        node_count,
        vertex_offset,
        vertex_count,
        triangle_offset,
        triangle_count,
        material_offset,
        material_count,
        flags_offset,
        padding,
        nodes,
        vertices,
        triangles,
        material_indices,
        flags,
    })
}

fn write_u32_le(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn write_i32_le(buf: &mut Vec<u8>, v: i32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn write_real_le(buf: &mut Vec<u8>, v: Real) {
    buf.extend_from_slice(&v.raw().to_le_bytes());
}

fn write_vec3(buf: &mut Vec<u8>, v: Vec3) {
    write_real_le(buf, v.x);
    write_real_le(buf, v.y);
    write_real_le(buf, v.z);
}

fn write_aabb(buf: &mut Vec<u8>, a: Aabb) {
    write_vec3(buf, a.lower_bound);
    write_vec3(buf, a.upper_bound);
}

fn pad_to(buf: &mut Vec<u8>, len: usize) {
    if buf.len() < len {
        buf.resize(len, 0);
    }
}

fn write_header(buf: &mut Vec<u8>, m: &MeshData, hash_override: Option<u64>) {
    write_u64_le(buf, m.version);
    write_u64_le(buf, hash_override.unwrap_or(m.hash));
    write_aabb(buf, m.bounds);
    write_real_le(buf, m.surface_area);
    write_i32_le(buf, m.tree_height);
    write_i32_le(buf, m.degenerate_count);
    write_i32_le(buf, m.node_offset);
    write_i32_le(buf, m.node_count);
    write_i32_le(buf, m.vertex_offset);
    write_i32_le(buf, m.vertex_count);
    write_i32_le(buf, m.triangle_offset);
    write_i32_le(buf, m.triangle_count);
    write_i32_le(buf, m.material_offset);
    write_i32_le(buf, m.material_count);
    write_i32_le(buf, m.flags_offset);
    debug_assert_eq!(buf.len(), MESH_BYTE_COUNT_OFFSET);
    write_i32_le(buf, m.byte_count);
    write_i32_le(buf, m.padding[0]);
    write_i32_le(buf, m.padding[1]);
    debug_assert_eq!(buf.len(), MESH_DATA_SIZE);
}

fn write_node(buf: &mut Vec<u8>, n: &MeshNode) {
    write_vec3(buf, n.lower_bound);
    write_u32_le(buf, n.data);
    write_u32_le(buf, 0);
    write_vec3(buf, n.upper_bound);
    write_u32_le(buf, n.triangle_offset);
    write_u32_le(buf, 0);
}

impl MeshData {
    pub fn from_bytes(bytes: &[u8]) -> Option<MeshData> {
        convert_bytes_to_mesh(bytes)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_bytes_with_hash(self.hash)
    }

    pub fn to_bytes_with_hash(&self, hash: u64) -> Vec<u8> {
        let mut buf = Vec::with_capacity(self.byte_count as usize);
        write_header(&mut buf, self, Some(hash));
        pad_to(&mut buf, self.node_offset as usize);
        for n in &self.nodes {
            write_node(&mut buf, n);
        }
        pad_to(&mut buf, self.vertex_offset as usize);
        for v in &self.vertices {
            write_vec3(&mut buf, *v);
        }
        pad_to(&mut buf, self.triangle_offset as usize);
        for t in &self.triangles {
            write_i32_le(&mut buf, t.index1);
            write_i32_le(&mut buf, t.index2);
            write_i32_le(&mut buf, t.index3);
        }
        pad_to(&mut buf, self.material_offset as usize);
        buf.extend_from_slice(&self.material_indices);
        pad_to(&mut buf, self.flags_offset as usize);
        buf.extend_from_slice(&self.flags);
        pad_to(&mut buf, self.byte_count as usize);
        debug_assert_eq!(buf.len(), self.byte_count as usize);
        buf
    }
}
