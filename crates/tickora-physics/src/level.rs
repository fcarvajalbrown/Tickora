use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_solver::geometry::RayCastInput;
use tickora_solver::math_functions::{Vec3, cross, distance, length, normalize};
use tickora_solver::mesh::{
    Mesh, MeshData, MeshDef, MeshTriangle, create_mesh, is_valid_mesh, ray_cast_mesh,
};
use tickora_solver::real::Real;

use crate::error::PhysicsError;
use crate::material::{CollisionProfile, PhysicalMaterial};
use crate::shape::{Placed, Placement, Shape};
use crate::turn::Rotation;
use crate::units::{metres, to_metres};

const MAGIC: &[u8; 4] = b"TKC0";
const WELD: Real = Real::from_raw(33);
const SMALLEST_DOUBLE_AREA: Real = Real::from_raw(4);
const THIN_WALL_CM: i32 = 5;
const SKIN: Real = Real::from_raw(200);
const MOST_MATERIALS: usize = 256;
const MANY_TRIANGLES: usize = 30_000;
const FURTHEST_CM: i32 = 10_000_000;
const FAR: &str = "has a corner more than 100 km away";

pub type Triangle = [Location; 3];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub triangles: Vec<Triangle>,
    pub both_sides: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Form {
    Triangles(Vec<Triangle>),
    BothSides(Vec<Triangle>),
    Copy {
        of: Arc<Model>,
        place: Placement,
        scale: Fx,
    },
    Solid(Shape, Placement),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelPart {
    pub name: String,
    pub form: Form,
    pub material: PhysicalMaterial,
    pub profile: CollisionProfile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelWarning {
    pub part: String,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub(crate) struct LevelMesh {
    pub profile: CollisionProfile,
    pub data: MeshData,
    pub parts: Vec<u32>,
}

#[derive(Clone, Debug)]
pub(crate) struct LevelSolid {
    pub part: u32,
    pub material: u8,
    pub profile: CollisionProfile,
    pub shape: Shape,
    pub place: Placement,
}

#[derive(Clone, Debug)]
pub(crate) struct LevelCopy {
    pub part: u32,
    pub material: u8,
    pub profile: CollisionProfile,
    pub model: u32,
    pub place: Placement,
    pub scale: Fx,
}

#[derive(Clone, Debug, Default)]
pub struct CollisionLevel {
    pub(crate) parts: Vec<String>,
    pub(crate) materials: Vec<PhysicalMaterial>,
    pub(crate) meshes: Vec<LevelMesh>,
    pub(crate) solids: Vec<LevelSolid>,
    pub(crate) models: Vec<Arc<MeshData>>,
    pub(crate) copies: Vec<LevelCopy>,
}

#[derive(Clone, Debug, Default)]
pub struct Built {
    pub level: CollisionLevel,
    pub faults: Vec<LevelWarning>,
    pub warnings: Vec<LevelWarning>,
}

impl fmt::Display for LevelWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.part, self.reason)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    Front,
    Back,
}

#[derive(Default)]
struct Corners {
    points: Vec<Vec3>,
    cells: BTreeMap<(Side, [i64; 3]), Vec<i32>>,
}

impl Corners {
    fn cell(point: Vec3) -> [i64; 3] {
        [point.x, point.y, point.z].map(|part| part.raw().div_euclid(WELD.raw()))
    }

    fn near(&self, side: Side, point: Vec3) -> Option<i32> {
        let [x, y, z] = Corners::cell(point);
        let around =
            (-1..=1).flat_map(|i| (-1..=1).flat_map(move |j| (-1..=1).map(move |k| (i, j, k))));
        around
            .filter_map(|(i, j, k)| self.cells.get(&(side, [x + i, y + j, z + k])))
            .flatten()
            .copied()
            .filter(|index| distance(self.points[*index as usize], point) <= WELD)
            .min()
    }

    fn index(&mut self, side: Side, point: Vec3) -> i32 {
        self.near(side, point).unwrap_or_else(|| {
            let index = self.points.len() as i32;
            self.points.push(point);
            self.cells
                .entry((side, Corners::cell(point)))
                .or_default()
                .push(index);
            index
        })
    }
}

#[derive(Default)]
struct Gathered {
    corners: Corners,
    indices: Vec<i32>,
    materials: Vec<u8>,
    parts: Vec<u32>,
}

impl Gathered {
    fn add_all(
        &mut self,
        triangles: &[Triangle],
        both_sides: bool,
        part: u32,
        material: u8,
    ) -> usize {
        let mut lost = 0;
        for triangle in triangles {
            if !self.add(Side::Front, triangle, part, material) {
                lost += 1;
            } else if both_sides {
                let [a, b, c] = *triangle;
                self.add(Side::Back, &[a, c, b], part, material);
            }
        }
        lost
    }

    fn add(&mut self, side: Side, triangle: &Triangle, part: u32, material: u8) -> bool {
        let points = triangle.map(metres);
        let kept = points.map(|point| self.corners.index(side, point));
        let [a, b, c] = kept.map(|index| self.corners.points[index as usize]);
        if length(cross(b - a, c - a)) < SMALLEST_DOUBLE_AREA {
            return false;
        }
        self.indices.extend(kept);
        self.materials.push(material);
        self.parts.push(part);
        true
    }

    fn build(self, profile: CollisionProfile) -> Option<LevelMesh> {
        let mut owners: BTreeMap<[i32; 3], Vec<u32>> = BTreeMap::new();
        for (corners, part) in self.indices.chunks_exact(3).zip(&self.parts) {
            let key = [corners[0], corners[1], corners[2]];
            owners.entry(key).or_default().push(*part);
        }
        for same in owners.values_mut() {
            same.sort_unstable_by(|one, other| other.cmp(one));
        }
        let data = create_mesh(
            &MeshDef {
                vertices: self.corners.points,
                indices: self.indices,
                material_indices: self.materials,
                identify_edges: true,
                ..MeshDef::default()
            },
            None,
        )?;
        let parts = data
            .triangles
            .iter()
            .map(|triangle| {
                let key = [triangle.index1, triangle.index2, triangle.index3];
                owners.get_mut(&key)?.pop()
            })
            .collect::<Option<Vec<u32>>>()?;
        Some(LevelMesh {
            profile,
            data,
            parts,
        })
    }
}

impl LevelMesh {
    fn thin_places(&self, depth: Fx) -> BTreeMap<u32, usize> {
        let mesh = Mesh::with_unit_scale(&self.data);
        let depth = to_metres(depth);
        let mut thin = BTreeMap::new();
        for (triangle, part) in self.data.triangles.iter().zip(&self.parts) {
            let [a, b, c] = [triangle.index1, triangle.index2, triangle.index3]
                .map(|index| self.data.vertices[index as usize]);
            let normal = normalize(cross(b - a, c - a));
            let third = |sum: Real| sum / Real::from_int(3);
            let middle = Vec3 {
                x: third(a.x + b.x + c.x),
                y: third(a.y + b.y + c.y),
                z: third(a.z + b.z + c.z),
            };
            let met = ray_cast_mesh(
                &mesh,
                &RayCastInput {
                    origin: middle - normal * depth,
                    translation: normal * (depth - SKIN),
                    max_fraction: Real::ONE,
                },
            );
            let same = met.hit
                && usize::try_from(met.triangle_index)
                    .is_ok_and(|index| self.parts.get(index) == Some(part));
            if same {
                *thin.entry(*part).or_default() += 1;
            }
        }
        thin
    }
}

#[derive(Default)]
struct Models {
    known: Vec<(Arc<Model>, u32)>,
    thin: Vec<(u32, usize)>,
}

impl Models {
    fn index(
        &mut self,
        model: &Arc<Model>,
        part: u32,
        scale: Fx,
        built: &mut Vec<Arc<MeshData>>,
    ) -> Result<(u32, usize), String> {
        let known = self.known.iter().find(|(one, _)| Arc::ptr_eq(one, model));
        if let Some((_, index)) = known {
            return Ok((*index, 0));
        }
        let mut gathered = Gathered::default();
        let lost = gathered.add_all(&model.triangles, model.both_sides, 0, 0);
        let mesh = gathered
            .build(CollisionProfile::BLOCK_ALL)
            .ok_or("has no triangle with an area, so nothing can touch it")?;
        let depth = Fx::from_int(THIN_WALL_CM) / scale;
        let thin = mesh.thin_places(depth);
        self.thin
            .extend(thin.into_values().map(|places| (part, places)));
        let index = u32::try_from(built.len()).map_err(|_| "is one model too many")?;
        built.push(Arc::new(mesh.data));
        self.known.push((Arc::clone(model), index));
        Ok((index, lost))
    }
}

fn layer(mesh: &MeshData, triangle: &MeshTriangle, at: Vec3) -> i32 {
    let corners = [triangle.index1, triangle.index2, triangle.index3].map(|index| {
        let corner = mesh.vertices[index as usize] - at;
        [corner.x, corner.y, corner.z].map(|part| i128::from(part.raw()))
    });
    let [a, b, c] = corners;
    let over = [(a, b), (b, c), (c, a)].into_iter().filter(|(from, to)| {
        let (low, high) = if from[1] <= to[1] {
            (from, to)
        } else {
            (to, from)
        };
        low[1] <= 0 && high[1] > 0 && low[0] * high[1] - low[1] * high[0] > 0
    });
    if over.count() % 2 == 0 {
        return 0;
    }
    let edge = |to: [i128; 3]| [0, 1, 2].map(|axis| to[axis] - a[axis]);
    let (e, f) = (edge(b), edge(c));
    let normal = [
        e[1] * f[2] - e[2] * f[1],
        e[2] * f[0] - e[0] * f[2],
        e[0] * f[1] - e[1] * f[0],
    ];
    let away: i128 = (0..3).map(|axis| normal[axis] * a[axis]).sum();
    let up = normal[2].signum();
    if away.signum() * up > 0 { up as i32 } else { 0 }
}

fn larger(at: &Location, scale: Fx) -> Location {
    Location::new(at.x * scale, at.y * scale, at.z * scale)
}

fn has_area(triangle: &Triangle) -> bool {
    let [a, b, c] = triangle.map(metres);
    length(cross(b - a, c - a)) >= SMALLEST_DOUBLE_AREA
}

fn is_far(at: &Location) -> bool {
    let far = Fx::from_int(FURTHEST_CM);
    [at.x, at.y, at.z].iter().any(|part| part.abs() > far)
}

impl CollisionLevel {
    pub fn build(parts: &[LevelPart]) -> Built {
        let mut built = Built::default();
        let mut gathered: BTreeMap<CollisionProfile, Gathered> = BTreeMap::new();
        let mut models = Models::default();
        for part in parts {
            let index = built.level.parts.len();
            match built.level.add(part, &mut gathered, &mut models) {
                Ok(0) => {}
                Ok(lost) => built.warnings.push(LevelWarning {
                    part: part.name.clone(),
                    reason: format!("{lost} triangles have no area and are left out"),
                }),
                Err(reason) => {
                    built.level.parts.truncate(index);
                    built.faults.push(LevelWarning {
                        part: part.name.clone(),
                        reason,
                    });
                }
            }
        }
        let whole = |reason: String| LevelWarning {
            part: "the level".to_string(),
            reason,
        };
        let copied = |copy: &LevelCopy| built.level.models[copy.model as usize].triangles.len();
        let count: usize = gathered.values().map(|mesh| mesh.parts.len()).sum();
        let count = count + built.level.copies.iter().map(copied).sum::<usize>();
        if count > MANY_TRIANGLES {
            built.warnings.push(whole(format!(
                "has {count} collision triangles; over {MANY_TRIANGLES} a game may slow down"
            )));
        }
        for (profile, mesh) in gathered {
            if mesh.parts.is_empty() {
                continue;
            }
            let Some(mesh) = mesh.build(profile) else {
                let reason = "its triangles make no mesh".to_string();
                built.faults.push(whole(reason));
                continue;
            };
            for (part, places) in mesh.thin_places(Fx::from_int(THIN_WALL_CM)) {
                built.warnings.push(built.level.thin(part, places));
            }
            built.level.meshes.push(mesh);
        }
        for (part, places) in models.thin {
            built.warnings.push(built.level.thin(part, places));
        }
        built
    }

    fn thin(&self, part: u32, places: usize) -> LevelWarning {
        LevelWarning {
            part: self.parts[part as usize].clone(),
            reason: format!(
                "is thinner than {THIN_WALL_CM} cm in {places} places; fast things may pass through"
            ),
        }
    }

    fn add(
        &mut self,
        part: &LevelPart,
        gathered: &mut BTreeMap<CollisionProfile, Gathered>,
        models: &mut Models,
    ) -> Result<usize, String> {
        if let Some(reason) = part.material.fault() {
            return Err(reason.to_string());
        }
        let index = u32::try_from(self.parts.len()).map_err(|_| "is one part too many")?;
        match &part.form {
            Form::Solid(shape, place) => {
                let whole = Placed::from(shape.clone());
                if let Some(reason) = whole.fault().or_else(|| place.fault()) {
                    return Err(reason.to_string());
                }
                if whole.geometry().is_none() {
                    return Err("has a shape without a volume".to_string());
                }
            }
            Form::Triangles(triangles) | Form::BothSides(triangles) => {
                if triangles.iter().flatten().any(is_far) {
                    return Err(FAR.to_string());
                }
                if !triangles.iter().any(has_area) {
                    return Err("has no triangle with an area, so nothing can touch it".to_string());
                }
            }
            Form::Copy { of, place, scale } => {
                if *scale <= Fx::ZERO {
                    return Err("has no size".to_string());
                }
                if let Some(reason) = place.fault() {
                    return Err(reason.to_string());
                }
                if of
                    .triangles
                    .iter()
                    .flatten()
                    .any(|at| is_far(&larger(at, *scale)))
                {
                    return Err(FAR.to_string());
                }
            }
        }
        let copied = match &part.form {
            Form::Copy { of, scale, .. } => {
                Some(models.index(of, index, *scale, &mut self.models)?)
            }
            _ => None,
        };
        let material = self
            .material(&part.material)
            .ok_or("needs one material too many; a level holds at most 256 different ones")?;
        self.parts.push(part.name.clone());
        Ok(match &part.form {
            Form::Solid(shape, place) => {
                self.solids.push(LevelSolid {
                    part: index,
                    material,
                    profile: part.profile,
                    shape: shape.clone(),
                    place: *place,
                });
                0
            }
            Form::Triangles(triangles) | Form::BothSides(triangles) => {
                let both = matches!(part.form, Form::BothSides(_));
                let mesh = gathered.entry(part.profile).or_default();
                mesh.add_all(triangles, both, index, material)
            }
            Form::Copy { place, scale, .. } => {
                let (model, lost) = copied.unwrap_or_default();
                self.copies.push(LevelCopy {
                    part: index,
                    material,
                    profile: part.profile,
                    model,
                    place: *place,
                    scale: *scale,
                });
                lost
            }
        })
    }

    fn material(&mut self, material: &PhysicalMaterial) -> Option<u8> {
        let known = self.materials.iter().position(|one| one == material);
        let index = known.unwrap_or(self.materials.len());
        if index == MOST_MATERIALS {
            return None;
        }
        if known.is_none() {
            self.materials.push(material.clone());
        }
        u8::try_from(index).ok()
    }

    pub fn inside(&self, at: Location) -> Option<&str> {
        let mut layers: BTreeMap<u32, i32> = BTreeMap::new();
        for mesh in &self.meshes {
            for (triangle, part) in mesh.data.triangles.iter().zip(&mesh.parts) {
                *layers.entry(*part).or_default() += layer(&mesh.data, triangle, metres(at));
            }
        }
        for copy in &self.copies {
            let away = Location::new(
                at.x - copy.place.at.x,
                at.y - copy.place.at.y,
                at.z - copy.place.at.z,
            );
            let axes = copy.place.turn.axes();
            let along =
                |axis: Location| (away.x * axis.x + away.y * axis.y + away.z * axis.z) / copy.scale;
            let near = Location::new(along(axes.forward), along(axes.right), along(axes.up));
            let model = &self.models[copy.model as usize];
            let over = |triangle| layer(model, triangle, metres(near));
            *layers.entry(copy.part).or_default() += model.triangles.iter().map(over).sum::<i32>();
        }
        let (part, _) = layers.into_iter().find(|(_, layers)| *layers > 0)?;
        self.parts.get(part as usize).map(String::as_str)
    }

    pub fn part_names(&self) -> &[String] {
        &self.parts
    }

    pub fn triangle_count(&self) -> usize {
        let meshes = self.meshes.iter().map(|mesh| mesh.parts.len());
        let models = self.models.iter().map(|model| model.triangles.len());
        meshes.chain(models).sum()
    }

    pub fn solid_count(&self) -> usize {
        self.solids.len()
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Writer::default();
        out.bytes.extend(MAGIC);
        out.count(self.parts.len());
        for part in &self.parts {
            out.text(part);
        }
        out.count(self.materials.len());
        for material in &self.materials {
            out.text(&material.name);
            out.text(&material.surface);
            for value in [material.friction, material.restitution, material.density] {
                out.fx(value);
            }
        }
        out.count(self.meshes.len());
        for mesh in &self.meshes {
            out.bytes.push(mesh.profile.bits());
            out.count(mesh.parts.len());
            for part in &mesh.parts {
                out.bytes.extend(part.to_le_bytes());
            }
            out.block(&mesh.data.to_bytes());
        }
        out.count(self.solids.len());
        for solid in &self.solids {
            out.bytes.extend(solid.part.to_le_bytes());
            out.bytes.push(solid.material);
            out.bytes.push(solid.profile.bits());
            out.shape(&solid.shape);
            out.place(&solid.place);
        }
        if !self.copies.is_empty() {
            out.count(self.models.len());
            for model in &self.models {
                out.block(&model.to_bytes());
            }
            out.count(self.copies.len());
            for copy in &self.copies {
                out.bytes.extend(copy.part.to_le_bytes());
                out.bytes.push(copy.material);
                out.bytes.push(copy.profile.bits());
                out.bytes.extend(copy.model.to_le_bytes());
                out.fx(copy.scale);
                out.place(&copy.place);
            }
        }
        let sum = checksum(&out.bytes);
        out.bytes.extend(sum.to_le_bytes());
        out.bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<CollisionLevel, PhysicsError> {
        let fault = |reason: &str| PhysicsError::File(reason.to_string());
        if !bytes.starts_with(MAGIC) {
            return Err(fault(
                "is not a collision file of this version; build it again",
            ));
        }
        let broken = || fault("is damaged; build it again");
        let (body, sum) = bytes.split_last_chunk::<8>().ok_or_else(broken)?;
        if checksum(body) != u64::from_le_bytes(*sum) {
            return Err(broken());
        }
        let mut reader = Reader {
            rest: &body[MAGIC.len()..],
        };
        reader
            .level()
            .filter(|level| reader.rest.is_empty() && level.is_sound())
            .ok_or_else(broken)
    }

    fn is_sound(&self) -> bool {
        let is_part = |part: &u32| (*part as usize) < self.parts.len();
        let is_material = |material: &u8| usize::from(*material) < self.materials.len();
        self.materials.iter().all(|one| one.fault().is_none())
            && self.meshes.iter().all(|mesh| {
                !mesh.data.nodes.is_empty()
                    && is_valid_mesh(Some(&mesh.data))
                    && mesh.parts.len() == mesh.data.triangles.len()
                    && mesh.parts.iter().all(is_part)
                    && mesh.data.material_indices.iter().all(is_material)
            })
            && self.solids.iter().all(|solid| {
                is_part(&solid.part)
                    && is_material(&solid.material)
                    && Placed::from(solid.shape.clone()).fault().is_none()
                    && solid.place.fault().is_none()
            })
            && self.models.iter().all(|model| {
                !model.nodes.is_empty()
                    && is_valid_mesh(Some(model))
                    && model.material_indices.iter().all(|index| *index == 0)
            })
            && self.copies.iter().all(|copy| {
                is_part(&copy.part)
                    && is_material(&copy.material)
                    && (copy.model as usize) < self.models.len()
                    && copy.scale > Fx::ZERO
                    && copy.place.fault().is_none()
            })
    }

    pub fn fingerprint(&self) -> u64 {
        checksum(&self.to_bytes())
    }
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write_bytes(bytes);
    hasher.finish()
}

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn count(&mut self, count: usize) {
        self.bytes.extend((count as u32).to_le_bytes());
    }

    fn block(&mut self, bytes: &[u8]) {
        self.count(bytes.len());
        self.bytes.extend(bytes);
    }

    fn text(&mut self, text: &str) {
        self.block(text.as_bytes());
    }

    fn fx(&mut self, value: Fx) {
        self.bytes.extend(value.raw().to_le_bytes());
    }

    fn location(&mut self, at: Location) {
        for value in [at.x, at.y, at.z] {
            self.fx(value);
        }
    }

    fn place(&mut self, place: &Placement) {
        self.location(place.at);
        let turn = place.turn;
        for value in [turn.x, turn.y, turn.z, turn.w] {
            self.fx(value);
        }
    }

    fn shape(&mut self, shape: &Shape) {
        match shape {
            Shape::Sphere { radius } => {
                self.bytes.push(0);
                self.fx(*radius);
            }
            Shape::Capsule {
                radius,
                half_height,
            } => {
                self.bytes.push(1);
                self.fx(*radius);
                self.fx(*half_height);
            }
            Shape::Box { half } => {
                self.bytes.push(2);
                self.location(*half);
            }
            Shape::Convex { points } => {
                self.bytes.push(3);
                self.count(points.len());
                for point in points {
                    self.location(*point);
                }
            }
            Shape::Cylinder {
                radius,
                half_height,
            } => {
                self.bytes.push(4);
                self.fx(*radius);
                self.fx(*half_height);
            }
        }
    }
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.rest.split_at_checked(count)?;
        self.rest = rest;
        Some(taken)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn block(&mut self) -> Option<&'a [u8]> {
        let count = self.word()? as usize;
        self.take(count)
    }

    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.block()?.to_vec()).ok()
    }

    fn fx(&mut self) -> Option<Fx> {
        Some(Fx::from_raw(i64::from_le_bytes(
            self.take(8)?.try_into().ok()?,
        )))
    }

    fn location(&mut self) -> Option<Location> {
        Some(Location::new(self.fx()?, self.fx()?, self.fx()?))
    }

    fn many<T>(&mut self, mut one: impl FnMut(&mut Reader<'a>) -> Option<T>) -> Option<Vec<T>> {
        let count = self.word()?;
        let mut all = Vec::new();
        for _ in 0..count {
            all.push(one(self)?);
        }
        Some(all)
    }

    fn shape(&mut self) -> Option<Shape> {
        Some(match self.byte()? {
            0 => Shape::Sphere { radius: self.fx()? },
            1 => Shape::Capsule {
                radius: self.fx()?,
                half_height: self.fx()?,
            },
            2 => Shape::Box {
                half: self.location()?,
            },
            3 => Shape::Convex {
                points: self.many(Reader::location)?,
            },
            4 => Shape::Cylinder {
                radius: self.fx()?,
                half_height: self.fx()?,
            },
            _ => return None,
        })
    }

    fn material(&mut self) -> Option<PhysicalMaterial> {
        Some(PhysicalMaterial {
            name: self.text()?,
            surface: self.text()?,
            friction: self.fx()?,
            restitution: self.fx()?,
            density: self.fx()?,
        })
    }

    fn mesh(&mut self) -> Option<LevelMesh> {
        Some(LevelMesh {
            profile: CollisionProfile::from_bits(self.byte()?)?,
            parts: self.many(Reader::word)?,
            data: MeshData::from_bytes(self.block()?)?,
        })
    }

    fn solid(&mut self) -> Option<LevelSolid> {
        Some(LevelSolid {
            part: self.word()?,
            material: self.byte()?,
            profile: CollisionProfile::from_bits(self.byte()?)?,
            shape: self.shape()?,
            place: self.place()?,
        })
    }

    fn place(&mut self) -> Option<Placement> {
        Some(Placement {
            at: self.location()?,
            turn: Rotation {
                x: self.fx()?,
                y: self.fx()?,
                z: self.fx()?,
                w: self.fx()?,
            },
        })
    }

    fn model(&mut self) -> Option<Arc<MeshData>> {
        MeshData::from_bytes(self.block()?).map(Arc::new)
    }

    fn copy(&mut self) -> Option<LevelCopy> {
        Some(LevelCopy {
            part: self.word()?,
            material: self.byte()?,
            profile: CollisionProfile::from_bits(self.byte()?)?,
            model: self.word()?,
            scale: self.fx()?,
            place: self.place()?,
        })
    }

    fn level(&mut self) -> Option<CollisionLevel> {
        let mut level = CollisionLevel {
            parts: self.many(Reader::text)?,
            materials: self.many(Reader::material)?,
            meshes: self.many(Reader::mesh)?,
            solids: self.many(Reader::solid)?,
            ..CollisionLevel::default()
        };
        if !self.rest.is_empty() {
            level.models = self.many(Reader::model)?;
            level.copies = self.many(Reader::copy)?;
        }
        Some(level)
    }
}
