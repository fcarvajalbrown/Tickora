use crate::math_functions::{Aabb, MAT3_ZERO, Matrix3, Plane, VEC3_ZERO, Vec3};
use crate::real::Real;

pub const HULL_VERSION: u64 = 0x5C0B7E41A9D3F218;

pub const HULL_DATA_SIZE: usize = 224;

pub const HULL_BYTE_COUNT_OFFSET: usize = 216;

pub const BOX_HULL_SIZE: usize = 720;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C)]
pub struct HullVertex {
    pub edge: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C)]
pub struct HullHalfEdge {
    pub next: u8,
    pub twin: u8,
    pub origin: u8,
    pub face: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(C)]
pub struct HullFace {
    pub edge: u8,
}

#[derive(Debug, Clone)]
pub struct HullData {
    pub version: u64,
    pub hash: u64,
    pub aabb: Aabb,
    pub surface_area: Real,
    pub volume: Real,
    pub inner_radius: Real,
    pub center: Vec3,
    pub central_inertia: Matrix3,
    pub vertex_count: i32,
    pub vertex_offset: i32,
    pub point_offset: i32,
    pub edge_count: i32,
    pub edge_offset: i32,
    pub face_count: i32,
    pub plane_offset: i32,
    pub face_offset: i32,
    pub byte_count: i32,
    pub vertices: Vec<HullVertex>,
    pub points: Vec<Vec3>,
    pub edges: Vec<HullHalfEdge>,
    pub faces: Vec<HullFace>,
    pub planes: Vec<Plane>,
}

impl Default for HullData {
    fn default() -> Self {
        Self {
            version: HULL_VERSION,
            hash: 0,
            aabb: Aabb::default(),
            surface_area: fix!(0.0),
            volume: fix!(0.0),
            inner_radius: fix!(0.0),
            center: VEC3_ZERO,
            central_inertia: MAT3_ZERO,
            vertex_count: 0,
            vertex_offset: 0,
            point_offset: 0,
            edge_count: 0,
            edge_offset: 0,
            face_count: 0,
            plane_offset: 0,
            face_offset: 0,
            byte_count: 0,
            vertices: Vec::new(),
            points: Vec::new(),
            edges: Vec::new(),
            faces: Vec::new(),
            planes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BoxHull {
    pub base: HullData,
    pub box_vertices: [HullVertex; 8],
    pub box_points: [Vec3; 8],
    pub box_edges: [HullHalfEdge; 24],
    pub box_planes: [Plane; 6],
    pub box_faces: [HullFace; 6],
    pub padding: [u8; 2],
}

impl BoxHull {
    pub fn as_hull_data(&self) -> HullDataView<'_> {
        HullDataView {
            header: &self.base,
            vertices: &self.box_vertices,
            points: &self.box_points,
            edges: &self.box_edges,
            faces: &self.box_faces,
            planes: &self.box_planes,
        }
    }

    pub fn sync_base_arrays(&mut self) {
        self.base.vertices = self.box_vertices.to_vec();
        self.base.points = self.box_points.to_vec();
        self.base.edges = self.box_edges.to_vec();
        self.base.faces = self.box_faces.to_vec();
        self.base.planes = self.box_planes.to_vec();
    }
}

pub struct HullDataView<'a> {
    pub header: &'a HullData,
    pub vertices: &'a [HullVertex],
    pub points: &'a [Vec3],
    pub edges: &'a [HullHalfEdge],
    pub faces: &'a [HullFace],
    pub planes: &'a [Plane],
}

pub fn get_hull_vertices(hull: &HullData) -> &[HullVertex] {
    &hull.vertices[..hull.vertex_count as usize]
}

pub fn get_hull_points(hull: &HullData) -> &[Vec3] {
    &hull.points[..hull.vertex_count as usize]
}

pub fn get_hull_edges(hull: &HullData) -> &[HullHalfEdge] {
    &hull.edges[..hull.edge_count as usize]
}

pub fn get_hull_faces(hull: &HullData) -> &[HullFace] {
    &hull.faces[..hull.face_count as usize]
}

pub fn get_hull_planes(hull: &HullData) -> &[Plane] {
    &hull.planes[..hull.face_count as usize]
}

fn write_i32_le(buf: &mut Vec<u8>, v: i32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn write_real_le(buf: &mut Vec<u8>, v: Real) {
    buf.extend_from_slice(&v.raw().to_le_bytes());
}

fn write_u64_le(buf: &mut Vec<u8>, v: u64) {
    buf.extend_from_slice(&v.to_le_bytes());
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

fn write_matrix3(buf: &mut Vec<u8>, m: Matrix3) {
    write_vec3(buf, m.cx);
    write_vec3(buf, m.cy);
    write_vec3(buf, m.cz);
}

fn write_plane(buf: &mut Vec<u8>, p: Plane) {
    write_vec3(buf, p.normal);
    write_real_le(buf, p.offset);
}

fn write_header(buf: &mut Vec<u8>, h: &HullData, hash_override: Option<u64>) {
    write_u64_le(buf, h.version);
    write_u64_le(buf, hash_override.unwrap_or(h.hash));
    write_aabb(buf, h.aabb);
    write_real_le(buf, h.surface_area);
    write_real_le(buf, h.volume);
    write_real_le(buf, h.inner_radius);
    write_vec3(buf, h.center);
    write_matrix3(buf, h.central_inertia);
    write_i32_le(buf, h.vertex_count);
    write_i32_le(buf, h.vertex_offset);
    write_i32_le(buf, h.point_offset);
    write_i32_le(buf, h.edge_count);
    write_i32_le(buf, h.edge_offset);
    write_i32_le(buf, h.face_count);
    write_i32_le(buf, h.face_offset);
    write_i32_le(buf, h.plane_offset);
    debug_assert_eq!(buf.len(), HULL_BYTE_COUNT_OFFSET);
    write_i32_le(buf, h.byte_count);
    write_i32_le(buf, 0);
    debug_assert_eq!(buf.len(), HULL_DATA_SIZE);
}

fn pad_to(buf: &mut Vec<u8>, len: usize) {
    if buf.len() < len {
        buf.resize(len, 0);
    }
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(buf[off..off + 4].try_into().unwrap())
}

fn read_i32_le(buf: &[u8], off: usize) -> i32 {
    read_u32_le(buf, off) as i32
}

fn read_u64_le(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes(buf[off..off + 8].try_into().unwrap())
}

fn read_real_le(buf: &[u8], off: usize) -> Real {
    Real::from_raw(read_u64_le(buf, off) as i64)
}

fn read_vec3(buf: &[u8], off: usize) -> Vec3 {
    Vec3 {
        x: read_real_le(buf, off),
        y: read_real_le(buf, off + 8),
        z: read_real_le(buf, off + 16),
    }
}

fn read_aabb(buf: &[u8], off: usize) -> Aabb {
    Aabb {
        lower_bound: read_vec3(buf, off),
        upper_bound: read_vec3(buf, off + 24),
    }
}

fn read_matrix3(buf: &[u8], off: usize) -> Matrix3 {
    Matrix3 {
        cx: read_vec3(buf, off),
        cy: read_vec3(buf, off + 24),
        cz: read_vec3(buf, off + 48),
    }
}

fn read_plane(buf: &[u8], off: usize) -> Plane {
    Plane {
        normal: read_vec3(buf, off),
        offset: read_real_le(buf, off + 24),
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

pub fn convert_bytes_to_hull(bytes: &[u8]) -> Option<HullData> {
    if bytes.len() < HULL_DATA_SIZE {
        return None;
    }
    let version = read_u64_le(bytes, 0);
    if version != HULL_VERSION {
        return None;
    }
    let byte_count = read_i32_le(bytes, HULL_BYTE_COUNT_OFFSET);
    if byte_count < HULL_DATA_SIZE as i32 || bytes.len() != byte_count as usize {
        return None;
    }
    let hash = read_u64_le(bytes, 8);
    let aabb = read_aabb(bytes, 16);
    let surface_area = read_real_le(bytes, 64);
    let volume = read_real_le(bytes, 72);
    let inner_radius = read_real_le(bytes, 80);
    let center = read_vec3(bytes, 88);
    let central_inertia = read_matrix3(bytes, 112);
    let vertex_count = read_i32_le(bytes, 184);
    let vertex_offset = read_i32_le(bytes, 188);
    let point_offset = read_i32_le(bytes, 192);
    let edge_count = read_i32_le(bytes, 196);
    let edge_offset = read_i32_le(bytes, 200);
    let face_count = read_i32_le(bytes, 204);
    let face_offset = read_i32_le(bytes, 208);
    let plane_offset = read_i32_le(bytes, 212);

    if vertex_count < 0 || edge_count < 0 || face_count < 0 {
        return None;
    }
    let vc = vertex_count as usize;
    let ec = edge_count as usize;
    let fc = face_count as usize;

    let voff = section_offset(vertex_offset, vc, 1, bytes.len())?;
    let mut vertices = Vec::with_capacity(vc);
    for i in 0..vc {
        vertices.push(HullVertex {
            edge: bytes[voff + i],
        });
    }

    let poff = section_offset(point_offset, vc, 24, bytes.len())?;
    let mut points = Vec::with_capacity(vc);
    for i in 0..vc {
        points.push(read_vec3(bytes, poff + i * 24));
    }

    let eoff = section_offset(edge_offset, ec, 4, bytes.len())?;
    let mut edges = Vec::with_capacity(ec);
    for i in 0..ec {
        let o = eoff + i * 4;
        edges.push(HullHalfEdge {
            next: bytes[o],
            twin: bytes[o + 1],
            origin: bytes[o + 2],
            face: bytes[o + 3],
        });
    }

    let foff = section_offset(face_offset, fc, 1, bytes.len())?;
    let mut faces = Vec::with_capacity(fc);
    for i in 0..fc {
        faces.push(HullFace {
            edge: bytes[foff + i],
        });
    }

    let ploff = section_offset(plane_offset, fc, 32, bytes.len())?;
    let mut planes = Vec::with_capacity(fc);
    for i in 0..fc {
        planes.push(read_plane(bytes, ploff + i * 32));
    }

    Some(HullData {
        version,
        hash,
        aabb,
        surface_area,
        volume,
        inner_radius,
        center,
        central_inertia,
        vertex_count,
        vertex_offset,
        point_offset,
        edge_count,
        edge_offset,
        face_count,
        plane_offset,
        face_offset,
        byte_count,
        vertices,
        points,
        edges,
        faces,
        planes,
    })
}

impl HullData {
    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_bytes_with_hash(self.hash)
    }

    pub fn to_bytes_with_hash(&self, hash: u64) -> Vec<u8> {
        let mut buf = Vec::with_capacity(self.byte_count as usize);
        write_header(&mut buf, self, Some(hash));
        pad_to(&mut buf, self.vertex_offset as usize);
        for v in &self.vertices {
            buf.push(v.edge);
        }
        pad_to(&mut buf, self.point_offset as usize);
        for p in &self.points {
            write_vec3(&mut buf, *p);
        }
        pad_to(&mut buf, self.edge_offset as usize);
        for e in &self.edges {
            buf.push(e.next);
            buf.push(e.twin);
            buf.push(e.origin);
            buf.push(e.face);
        }
        pad_to(&mut buf, self.face_offset as usize);
        for f in &self.faces {
            buf.push(f.edge);
        }
        pad_to(&mut buf, self.plane_offset as usize);
        for p in &self.planes {
            write_plane(&mut buf, *p);
        }
        pad_to(&mut buf, self.byte_count as usize);
        debug_assert_eq!(buf.len(), self.byte_count as usize);
        buf
    }
}

impl BoxHull {
    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_bytes_with_hash(self.base.hash)
    }

    pub fn to_bytes_with_hash(&self, hash: u64) -> Vec<u8> {
        let mut buf = Vec::with_capacity(BOX_HULL_SIZE);
        write_header(&mut buf, &self.base, Some(hash));
        for v in &self.box_vertices {
            buf.push(v.edge);
        }
        for p in &self.box_points {
            write_vec3(&mut buf, *p);
        }
        for e in &self.box_edges {
            buf.push(e.next);
            buf.push(e.twin);
            buf.push(e.origin);
            buf.push(e.face);
        }
        for f in &self.box_faces {
            buf.push(f.edge);
        }
        buf.extend_from_slice(&self.padding);
        for p in &self.box_planes {
            write_plane(&mut buf, *p);
        }
        debug_assert_eq!(buf.len(), BOX_HULL_SIZE);
        buf
    }
}
