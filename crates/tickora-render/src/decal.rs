use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::camera::Rotator;
use crate::look_numbers::{DECAL_LIFT_CM, DECAL_TRIANGLES};
use crate::math::{Mat4, Vec3};
use crate::mesh::{Mesh, Primitive};

pub use crate::surface::bumps_picture_name;

pub const TURNED_AWAY: f64 = 0.17;
const MOST_CELLS: u32 = 64;
const FADES_OVER: f64 = 0.33;
const DEPTH_FADES_OVER: f64 = 0.1;
const CORNER_VALUES: usize = 22;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Paints {
    #[default]
    Darkens,
    Covers,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecalLook {
    pub paints: Paints,
    pub opacity: f32,
    pub cells: [u32; 2],
    pub bumps: f32,
}

impl DecalLook {
    pub fn read(members: &Map<String, Value>, bumps: f32) -> Result<Option<DecalLook>, String> {
        if members.get("drawn").and_then(Value::as_str) != Some("decal") {
            return Ok(None);
        }
        let paints = match members.get("paints").map(Value::as_str) {
            None | Some(Some("darkens")) => Paints::Darkens,
            Some(Some("covers")) => Paints::Covers,
            Some(_) => return Err("\"paints\" should be \"darkens\" or \"covers\"".to_string()),
        };
        let opacity = match members.get("opacity").map(Value::as_f64) {
            None => 1.0,
            Some(Some(share)) if (0.0..=1.0).contains(&share) => share as f32,
            Some(_) => return Err("\"opacity\" should be a number from 0 to 1".to_string()),
        };
        let cells = match members.get("cells") {
            None => [1, 1],
            Some(told) => cells(told).ok_or_else(|| {
                format!(
                    "\"cells\" should be two whole numbers from 1 to {MOST_CELLS}: columns, rows"
                )
            })?,
        };
        Ok(Some(DecalLook {
            paints,
            opacity,
            cells,
            bumps,
        }))
    }
}

fn cells(told: &Value) -> Option<[u32; 2]> {
    let [columns, rows] = told.as_array()?.as_slice() else {
        return None;
    };
    let side = |value: &Value| {
        let side = u32::try_from(value.as_u64()?).ok()?;
        (1..=MOST_CELLS).contains(&side).then_some(side)
    };
    Some([side(columns)?, side(rows)?])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecalBox {
    pub centre: Vec3,
    pub rotation: Rotator,
    pub size: [f64; 3],
}

impl DecalBox {
    pub fn across_up_off(&self) -> [Vec3; 3] {
        let [forward, right, up] = self.rotation.axes();
        [right, forward, up]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stain {
    pub bounds: DecalBox,
    pub material: Arc<str>,
    pub paints: Paints,
    pub cell: [f64; 4],
    pub color: [f32; 3],
    pub opacity: f32,
    pub bumps: f32,
    pub order: i16,
    pub onto: Option<Arc<[String]>>,
}

impl Stain {
    pub fn new(material: &str, paints: Paints, bounds: DecalBox) -> Stain {
        Stain {
            bounds,
            material: Arc::from(material),
            paints,
            cell: WHOLE,
            color: [1.0; 3],
            opacity: 1.0,
            bumps: 1.0,
            order: 0,
            onto: None,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        let sizes = self.bounds.size;
        if sizes.iter().any(|side| !(side.is_finite() && *side > 0.0)) {
            return Err("the size of a decal should be above 0 on every side".to_string());
        }
        let places = self.bounds.centre.iter().chain(&self.cell);
        if places.into_iter().any(|value| !value.is_finite()) {
            return Err("the place and the cell of a decal should be finite".to_string());
        }
        let shares = self.color.iter().chain([&self.opacity]);
        if shares.into_iter().any(|share| !(0.0..=1.0).contains(share)) {
            return Err("the color and the opacity of a decal should be from 0 to 1".to_string());
        }
        if !(self.bumps.is_finite() && self.bumps >= 0.0) {
            return Err("the bumps of a decal should be at least 0".to_string());
        }
        Ok(())
    }

    fn takes(&self, primitive: &Primitive) -> bool {
        self.onto
            .as_ref()
            .is_none_or(|names| names.contains(&primitive.material))
    }
}

pub const WHOLE: [f64; 4] = [0.0, 0.0, 1.0, 1.0];

pub fn cell_of([columns, rows]: [u32; 2], cell: u32) -> [f64; 4] {
    let (columns, rows) = (columns.max(1), rows.max(1));
    let cell = cell % (columns * rows);
    let (wide, high) = (1.0 / f64::from(columns), 1.0 / f64::from(rows));
    [
        f64::from(cell % columns) * wide,
        f64::from(cell / columns) * high,
        wide,
        high,
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub wall_uv: [f32; 2],
    pub stain_uv: [f32; 2],
    pub wall_tangent: [f32; 4],
    pub stain_tangent: [f32; 3],
    pub color: [f32; 4],
    pub wall_paint: [u8; 4],
}

impl Corner {
    fn bits(&self) -> [u32; CORNER_VALUES] {
        let mut bits = [0; CORNER_VALUES];
        bits[CORNER_VALUES - 1] = u32::from_le_bytes(self.wall_paint);
        let values = self
            .position
            .iter()
            .chain(&self.normal)
            .chain(&self.wall_uv)
            .chain(&self.stain_uv)
            .chain(&self.wall_tangent)
            .chain(&self.stain_tangent)
            .chain(&self.color);
        for (slot, value) in bits.iter_mut().zip(values) {
            *slot = value.to_bits();
        }
        bits
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub order: i16,
    pub material: Arc<str>,
    pub paints: Paints,
    pub bumps: f32,
    pub primitive: usize,
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    on: Vec<(Arc<Mesh>, Vec<Cut>)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reached {
    pub triangles: usize,
    pub left_out: usize,
}

impl Reached {
    pub fn and(self, other: Reached) -> Reached {
        Reached {
            triangles: self.triangles + other.triangles,
            left_out: self.left_out + other.left_out,
        }
    }
}

impl Marks {
    pub fn cut(
        meshes: &[Arc<Mesh>],
        placed: &Mat4,
        stains: &[Stain],
    ) -> (Option<Marks>, Vec<Reached>) {
        let mut reached = vec![Reached::default(); stains.len()];
        let mut on = Vec::with_capacity(meshes.len());
        for (level, mesh) in meshes.iter().enumerate() {
            let (cuts, found) = cut(mesh, placed, stains);
            if level == 0 {
                reached = found;
            }
            on.push((mesh.clone(), cuts));
        }
        let bare = on.iter().all(|(_, cuts)| cuts.is_empty());
        ((!bare).then_some(Marks { on }), reached)
    }

    pub fn of(&self, mesh: &Arc<Mesh>) -> Option<(usize, &[Cut])> {
        self.on
            .iter()
            .position(|(known, _)| Arc::ptr_eq(known, mesh))
            .map(|level| (level, self.on[level].1.as_slice()))
    }

    pub fn levels(&self) -> impl Iterator<Item = &[Cut]> {
        self.on.iter().map(|(_, cuts)| cuts.as_slice())
    }
}

const PLACE: usize = 0;
const POSITION: usize = 3;
const NORMAL: usize = 6;
const UV: usize = 9;
const TANGENT: usize = 11;
const PAINT: usize = 14;
const VALUES: usize = 18;

type Point = [f64; VALUES];

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: Vec3) -> Vec3 {
    let length = dot(v, v).sqrt();
    if length > 0.0 {
        v.map(|part| part / length)
    } else {
        v
    }
}

fn three(point: &Point, first: usize) -> Vec3 {
    [point[first], point[first + 1], point[first + 2]]
}

fn between(from: &Point, to: &Point, share: f64) -> Point {
    std::array::from_fn(|at| from[at] + (to[at] - from[at]) * share)
}

pub(crate) fn clip(polygon: &[Point], axis: usize, limit: f64, above: bool, out: &mut Vec<Point>) {
    out.clear();
    let inside = |point: &Point| {
        if above {
            point[PLACE + axis] - limit
        } else {
            limit - point[PLACE + axis]
        }
    };
    for (index, point) in polygon.iter().enumerate() {
        let next = &polygon[(index + 1) % polygon.len()];
        let (here, there) = (inside(point), inside(next));
        if here >= 0.0 {
            out.push(*point);
        }
        if (here >= 0.0) != (there >= 0.0) {
            let mut met = if here >= 0.0 {
                between(point, next, here / (here - there))
            } else {
                between(next, point, there / (there - here))
            };
            met[PLACE + axis] = limit;
            out.push(met);
        }
    }
}

struct Projector {
    rows: [[f64; 4]; 3],
    axes: [Vec3; 3],
    lift: f64,
}

impl Projector {
    fn of(bounds: &DecalBox, placed: &Mat4) -> Projector {
        let rows = placed.rows();
        let world = bounds.across_up_off();
        let turned = |direction: Vec3| {
            [0, 1, 2].map(|column| (0..3).map(|row| direction[row] * rows[row][column]).sum())
        };
        let scale = dot(turned(world[2]), turned(world[2])).sqrt();
        let rows = [0, 1, 2].map(|axis| {
            let [x, y, z]: Vec3 = turned(world[axis]);
            let moved: f64 = (0..3)
                .map(|row| world[axis][row] * (rows[row][3] - bounds.centre[row]))
                .sum();
            [x, y, z, moved].map(|value| value / bounds.size[axis])
        });
        Projector {
            rows,
            axes: world.map(|axis| unit(turned(axis))),
            lift: if scale > 0.0 {
                DECAL_LIFT_CM / scale
            } else {
                0.0
            },
        }
    }

    fn place(&self, point: [f32; 3]) -> Vec3 {
        let [x, y, z] = point.map(f64::from);
        self.rows
            .map(|row| row[0] * x + row[1] * y + row[2] * z + row[3] + 0.5)
    }
}

fn outside(places: [&Vec3; 3]) -> bool {
    (0..3).any(|axis| {
        places.iter().all(|place| place[axis] < 0.0) || places.iter().all(|place| place[axis] > 1.0)
    })
}

fn facing(primitive: &Primitive, triangle: [usize; 3]) -> Vec3 {
    let [a, b, c] = triangle.map(|at| primitive.positions[at].map(f64::from));
    let edge = |to: Vec3| [0, 1, 2].map(|axis| to[axis] - a[axis]);
    let face = unit(cross(edge(b), edge(c)));
    let mean = triangle.iter().fold([0.0; 3], |sum: Vec3, &at| {
        [0, 1, 2].map(|axis| sum[axis] + f64::from(primitive.normals[at][axis]))
    });
    if dot(face, mean) < 0.0 {
        face.map(|part| -part)
    } else {
        face
    }
}

fn point(primitive: &Primitive, at: usize, place: Vec3) -> Point {
    let mut point = [0.0; VALUES];
    let tangent = primitive
        .normal_map
        .as_ref()
        .map_or([0.0; 4], |map| map.tangents[at]);
    let values = primitive.positions[at]
        .iter()
        .chain(&primitive.normals[at])
        .chain(&primitive.uvs[at])
        .chain(&tangent[..3])
        .copied()
        .chain(primitive.color_at(at).map(f32::from));
    point[..3].copy_from_slice(&place);
    for (slot, value) in point[POSITION..].iter_mut().zip(values) {
        *slot = f64::from(value);
    }
    point
}

pub fn fade(facing: f64) -> f64 {
    ((facing - TURNED_AWAY) / FADES_OVER).clamp(0.0, 1.0)
}

fn depth_fade(depth: f64) -> f64 {
    (depth.min(1.0 - depth) / DEPTH_FADES_OVER).clamp(0.0, 1.0)
}

fn corner(stain: &Stain, projector: &Projector, point: &Point, hand: f32) -> Corner {
    let normal = unit(three(point, NORMAL));
    let [across, _, off] = projector.axes;
    let lean = dot(across, normal);
    let along = unit([0, 1, 2].map(|axis| across[axis] - normal[axis] * lean));
    let [left, top, wide, high] = stain.cell;
    let position: Vec3 =
        [0, 1, 2].map(|axis| point[POSITION + axis] + normal[axis] * projector.lift);
    let [red, green, blue] = stain.color;
    let seen = fade(dot(off, normal)) * depth_fade(point[PLACE + 2]);
    let opacity = (f64::from(stain.opacity) * seen) as f32;
    let [x, y, z] = three(point, TANGENT).map(|value| value as f32);
    Corner {
        position: position.map(|value| value as f32),
        normal: normal.map(|value| value as f32),
        wall_uv: [point[UV] as f32, point[UV + 1] as f32],
        stain_uv: [
            (left + point[PLACE] * wide) as f32,
            (top + (1.0 - point[PLACE + 1]) * high) as f32,
        ],
        wall_tangent: [x, y, z, hand],
        stain_tangent: along.map(|value| value as f32),
        color: [red, green, blue, opacity],
        wall_paint: [0, 1, 2, 3].map(|part| point[PAINT + part].round() as u8),
    }
}

#[derive(Default)]
struct Piece {
    corners: Vec<Corner>,
    indices: Vec<u32>,
    known: HashMap<[u32; CORNER_VALUES], u32>,
}

impl Piece {
    fn add(&mut self, corner: Corner) {
        let next = self.corners.len() as u32;
        let index = *self.known.entry(corner.bits()).or_insert(next);
        if index == next {
            self.corners.push(corner);
        }
        self.indices.push(index);
    }
}

fn cut_one(
    primitive: &Primitive,
    stain: &Stain,
    projector: &Projector,
    room: &mut usize,
    piece: &mut Piece,
) -> Reached {
    let mut reached = Reached::default();
    let places: Vec<Vec3> = primitive
        .positions
        .iter()
        .map(|position| projector.place(*position))
        .collect();
    let (mut polygon, mut clipped) = (Vec::with_capacity(9), Vec::with_capacity(9));
    for triangle in primitive.indices.chunks_exact(3) {
        let triangle = [triangle[0], triangle[1], triangle[2]].map(|index| index as usize);
        if outside(triangle.map(|at| &places[at])) {
            continue;
        }
        if dot(projector.axes[2], facing(primitive, triangle)) <= TURNED_AWAY {
            continue;
        }
        polygon.clear();
        polygon.extend(triangle.map(|at| point(primitive, at, places[at])));
        for axis in 0..3 {
            for (limit, above) in [(0.0, true), (1.0, false)] {
                clip(&polygon, axis, limit, above, &mut clipped);
                std::mem::swap(&mut polygon, &mut clipped);
            }
        }
        if polygon.len() < 3 {
            continue;
        }
        let pieces = polygon.len() - 2;
        if pieces > *room {
            reached.left_out += pieces;
            continue;
        }
        *room -= pieces;
        reached.triangles += pieces;
        let hand = primitive
            .normal_map
            .as_ref()
            .map_or(1.0, |map| map.tangents[triangle[0]][3]);
        for at in 1..polygon.len() - 1 {
            for point in [&polygon[0], &polygon[at], &polygon[at + 1]] {
                piece.add(corner(stain, projector, point, hand));
            }
        }
    }
    reached
}

type Layer = (i16, Arc<str>, Paints, u32, usize);

pub fn cut(on: &Mesh, placed: &Mat4, stains: &[Stain]) -> (Vec<Cut>, Vec<Reached>) {
    let mut pieces: BTreeMap<Layer, Piece> = BTreeMap::new();
    let mut reached = vec![Reached::default(); stains.len()];
    for (stain, reached) in stains.iter().zip(&mut reached) {
        if stain.check().is_err() {
            continue;
        }
        let projector = Projector::of(&stain.bounds, placed);
        let mut room = DECAL_TRIANGLES;
        for (number, primitive) in on.primitives.iter().enumerate() {
            if !stain.takes(primitive) {
                continue;
            }
            let layer = (
                stain.order,
                stain.material.clone(),
                stain.paints,
                stain.bumps.to_bits(),
                number,
            );
            let piece = pieces.entry(layer).or_default();
            *reached = reached.and(cut_one(primitive, stain, &projector, &mut room, piece));
        }
    }
    let cuts = pieces
        .into_iter()
        .filter(|(_, piece)| !piece.indices.is_empty())
        .map(|((order, material, paints, bumps, primitive), piece)| Cut {
            order,
            material,
            paints,
            bumps: f32::from_bits(bumps),
            primitive,
            corners: piece.corners,
            indices: piece.indices,
        })
        .collect();
    (cuts, reached)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MeshInstance;

    const FACING_THE_ORIGIN: Rotator = Rotator {
        pitch: 90.0,
        yaw: 0.0,
        roll: 0.0,
    };

    fn panel(corners: [Vec3; 4], normal: Vec3, steps: u32, out: &mut Primitive) {
        let first = out.positions.len() as u32;
        for row in 0..=steps {
            for column in 0..=steps {
                let (u, v) = (
                    f64::from(column) / f64::from(steps),
                    f64::from(row) / f64::from(steps),
                );
                let [a, b, c, d] = corners;
                out.positions.push([0, 1, 2].map(|axis| {
                    let low = a[axis] + (b[axis] - a[axis]) * u;
                    let high = d[axis] + (c[axis] - d[axis]) * u;
                    (low + (high - low) * v) as f32
                }));
                out.normals.push(normal.map(|part| part as f32));
                out.uvs.push([u as f32, v as f32]);
            }
        }
        let row = steps + 1;
        for at in (0..steps).flat_map(|r| (0..steps).map(move |c| first + r * row + c)) {
            out.indices
                .extend([at, at + 1, at + row, at + 1, at + row + 1, at + row]);
        }
    }

    fn crate_of(half: f64, steps: u32) -> Mesh {
        let mut primitive = Primitive {
            material: "crate".to_string(),
            base_color: [1.0; 4],
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            colors: Vec::new(),
            indices: Vec::new(),
            normal_map: None,
        };
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                let (across, up) = ((axis + 1) % 3, (axis + 2) % 3);
                let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(a, b)| {
                    let mut corner = [0.0; 3];
                    corner[axis] = side * half;
                    corner[across] = a * half;
                    corner[up] = b * half;
                    corner
                });
                let mut normal = [0.0; 3];
                normal[axis] = side;
                panel(corners, normal, steps, &mut primitive);
            }
        }
        Mesh {
            name: "crate".to_string(),
            primitives: vec![primitive],
        }
    }

    fn stain(centre: Vec3, size: [f64; 3]) -> Stain {
        let bounds = DecalBox {
            centre,
            rotation: FACING_THE_ORIGIN,
            size,
        };
        Stain::new("soot", Paints::Darkens, bounds)
    }

    fn area(cuts: &[Cut]) -> f64 {
        let mut sum = 0.0;
        for cut in cuts {
            for triangle in cut.indices.chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|at| cut.corners[triangle[at] as usize].position.map(f64::from));
                let edge = |to: Vec3| [0, 1, 2].map(|axis| to[axis] - a[axis]);
                let face = cross(edge(b), edge(c));
                sum += dot(face, face).sqrt() / 2.0;
            }
        }
        sum
    }

    fn placed(at: Vec3) -> Mat4 {
        MeshInstance::new(Arc::new(crate_of(1.0, 1)), at).model()
    }

    #[test]
    fn a_stain_fills_its_box_on_a_face_and_nothing_else() {
        let mesh = crate_of(100.0, 7);
        let there = placed([300.0, 0.0, 0.0]);
        let whole = stain([200.0, 13.0, -7.0], [90.0, 50.0, 30.0]);
        let (cuts, reached) = cut(&mesh, &there, &[whole]);
        assert!((area(&cuts) - 90.0 * 50.0).abs() < 4.5, "{}", area(&cuts));
        assert_eq!(reached[0].left_out, 0);
        for corner in &cuts[0].corners {
            assert_eq!(corner.normal, [-1.0, 0.0, 0.0]);
            assert!((corner.position[0] + 101.0).abs() < 1e-3);
        }
        let over = stain([200.0, 100.0, 0.0], [90.0, 50.0, 60.0]);
        let (cuts, _) = cut(&mesh, &there, &[over]);
        assert!((area(&cuts) - 45.0 * 50.0).abs() < 2.3, "{}", area(&cuts));
    }

    #[test]
    fn a_stain_reaches_as_deep_as_half_its_box() {
        let mesh = crate_of(100.0, 7);
        let there = placed([300.0, 0.0, 0.0]);
        for (away, reaches) in [(0.0, true), (40.0, true), (60.0, false)] {
            let one = stain([200.0 - away, 0.0, 0.0], [60.0, 60.0, 100.0]);
            let (cuts, reached) = cut(&mesh, &there, &[one]);
            assert_eq!(!cuts.is_empty(), reaches, "{away}");
            assert_eq!(reached[0].triangles > 0, reaches, "{away}");
            for corner in cuts.iter().flat_map(|cut| &cut.corners) {
                assert_eq!(corner.color[3], 1.0, "{away}");
            }
        }
    }

    #[test]
    fn a_turned_and_scaled_thing_takes_the_same_stain() {
        let mesh = Arc::new(crate_of(100.0, 7));
        for (scale, yaw) in [(1.0, 0.0), (2.0, 90.0), (0.5, 180.0), (-1.0, 90.0)] {
            let mut instance = MeshInstance::new(mesh.clone(), [300.0, 40.0, 5.0]);
            instance.scale = scale;
            instance.rotation = Rotator::new(0.0, yaw, 0.0);
            let front = 300.0 - 100.0 * f64::abs(scale);
            let one = stain([front, 40.0, 5.0], [40.0, 30.0, 20.0]);
            let (cuts, _) = cut(&mesh, &instance.model(), &[one]);
            let there = area(&cuts) * scale * scale;
            assert!((there - 1200.0).abs() < 1.2, "{scale} {yaw}: {there}");
            for corner in &cuts[0].corners {
                let [x, y, z] = corner.position.map(f64::from);
                let world = instance.model().apply([x, y, z, 1.0]);
                assert!((world[0] - (front - 1.0)).abs() < 1e-3, "{scale} {yaw}");
            }
        }
    }

    #[test]
    fn a_cell_of_the_sheet_is_counted_from_the_left_then_down() {
        assert_eq!(cell_of([4, 2], 0), [0.0, 0.0, 0.25, 0.5]);
        assert_eq!(cell_of([4, 2], 6), [0.5, 0.5, 0.25, 0.5]);
        assert_eq!(cell_of([0, 0], 3), WHOLE);
        let mut one = stain([200.0, 0.0, 0.0], [60.0, 40.0, 30.0]);
        one.cell = cell_of([4, 2], 6);
        let (cuts, _) = cut(&crate_of(100.0, 7), &placed([300.0, 0.0, 0.0]), &[one]);
        for corner in &cuts[0].corners {
            let [_, y, z] = corner.position.map(f64::from);
            let [u, v] = corner.stain_uv.map(f64::from);
            assert!((u - (0.5 + 0.25 * (y / 60.0 + 0.5))).abs() < 1e-5);
            assert!((v - (0.5 + 0.5 * (0.5 - z / 40.0))).abs() < 1e-5);
        }
    }

    #[test]
    fn too_many_triangles_are_left_out_and_counted() {
        let mesh = crate_of(100.0, 60);
        let there = placed([300.0, 0.0, 0.0]);
        let one = stain([200.0, 0.0, 0.0], [180.0, 180.0, 30.0]);
        let (cuts, reached) = cut(&mesh, &there, &[one]);
        let drawn: usize = cuts.iter().map(|cut| cut.indices.len() / 3).sum();
        assert_eq!(drawn, reached[0].triangles);
        assert!(drawn <= DECAL_TRIANGLES);
        assert!(reached[0].left_out > 1_000);
    }

    #[test]
    fn a_stain_thins_out_as_it_bends_away_and_names_what_it_lies_on() {
        assert_eq!(fade(0.17), 0.0);
        assert!(fade(0.5) > 0.999);
        assert!((fade(0.335) - 0.5).abs() < 1e-9);
        let mut one = stain([200.0, 0.0, 0.0], [60.0, 40.0, 30.0]);
        one.onto = Some(Arc::from(["wood".to_string()]));
        let there = placed([300.0, 0.0, 0.0]);
        assert!(
            cut(&crate_of(100.0, 7), &there, std::slice::from_ref(&one))
                .0
                .is_empty()
        );
        one.onto = Some(Arc::from(["wood".to_string(), "crate".to_string()]));
        assert_eq!(cut(&crate_of(100.0, 7), &there, &[one]).0.len(), 1);
    }

    #[test]
    fn a_material_file_says_how_a_decal_paints() {
        let read = |text: &str| {
            let head = r#"{"format": "tickora-material", "version": 0"#;
            crate::MaterialFile::parse(&format!("{head}{text}}}"))
        };
        let file = read(
            r#", "drawn": "decal", "paints": "covers", "opacity": 0.5, "cells": [4, 2], "bumps": 2, "rough": 0.15"#,
        )
        .unwrap();
        let look = DecalLook {
            paints: Paints::Covers,
            opacity: 0.5,
            cells: [4, 2],
            bumps: 2.0,
        };
        assert_eq!(file.decal(), Ok(Some(look)));
        assert_eq!(file.material().rough, 0.15);
        assert!(file.notes().is_empty());
        assert_eq!(read("").unwrap().decal(), Ok(None));
        let plain = read(r#", "drawn": "decal""#).unwrap().decal().unwrap();
        assert_eq!(plain.unwrap().paints, Paints::Darkens);
        for wrong in [
            r#""paints": "glows""#,
            r#""opacity": 2"#,
            r#""cells": [0, 2]"#,
            r#""cells": 4"#,
        ] {
            assert!(read(&format!(r#", "drawn": "decal", {wrong}"#)).is_err());
        }
    }

    #[test]
    fn a_broken_stain_is_refused() {
        let good = stain([0.0; 3], [1.0; 3]);
        assert!(good.check().is_ok());
        let mut flat = good.clone();
        flat.bounds.size[2] = 0.0;
        let mut bright = good.clone();
        bright.color = [2.0, 1.0, 1.0];
        let mut lost = good.clone();
        lost.bounds.centre[0] = f64::NAN;
        let mut rough = good;
        rough.bumps = -1.0;
        for broken in [flat, bright, lost, rough] {
            assert!(broken.check().is_err());
        }
    }
}
