use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_project::{Object, ObjectId};
use tickora_render::camera::NEAR_PLANE;
use tickora_render::math::Vec3;
use tickora_render::{Mesh, MeshInstance};

use crate::lens::Lens;
use crate::ray::{along, dot};

const MARK_SHARE_OF_WIDTH: f64 = 0.03;
const LEAST_MARK_PIXELS: f64 = 12.0;
const BALL_SLACK: f64 = 1.0001;

type Corners = ([f32; 3], [f32; 3]);

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub id: ObjectId,
    pub kind: String,
    pub base: String,
    pub centre: [f64; 2],
    pub side: f64,
    pub depth: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub id: ObjectId,
    pub depth: f64,
    pub point: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub depth: f64,
    pub point: Vec3,
    pub normal: Vec3,
}

impl Mark {
    pub(crate) fn new(lens: &Lens, object: &Object, base: &str, place: Vec3) -> Option<Mark> {
        let seen = lens.see(place)?;
        let side = (f64::from(lens.width) * MARK_SHARE_OF_WIDTH).max(LEAST_MARK_PIXELS);
        let on_picture = |at: f64, size: u32| at > -side / 2.0 && at < f64::from(size) + side / 2.0;
        (on_picture(seen.at[0], lens.width) && on_picture(seen.at[1], lens.height)).then(|| Mark {
            id: object.id().clone(),
            kind: object.kind().to_string(),
            base: base.to_string(),
            centre: seen.at,
            side,
            depth: seen.depth,
        })
    }

    pub fn covers(&self, pixel: [f64; 2]) -> bool {
        self.centre
            .into_iter()
            .zip(pixel)
            .all(|(centre, at)| (at - centre).abs() <= self.side / 2.0)
    }

    fn front(&self, lens: &Lens) -> f64 {
        let half = lens.centimetres_per_pixel(self.depth) * self.side / 2.0;
        (self.depth - half).max(NEAR_PLANE)
    }
}

pub(crate) fn unhidden<'a>(
    lens: &Lens,
    meshes: &[MeshInstance],
    marks: Vec<&'a Mark>,
) -> Vec<&'a Mark> {
    let mut bounds: BTreeMap<*const Mesh, Option<Corners>> = BTreeMap::new();
    let around: Vec<_> = meshes
        .iter()
        .filter_map(|instance| {
            let mesh = &instance.mesh;
            let bounds = bounds
                .entry(Arc::as_ptr(mesh))
                .or_insert_with(|| mesh.bounds());
            let (low, high) = (*bounds)?;
            let half = |of: fn(f64, f64) -> f64| {
                [0, 1, 2].map(|axis| of(f64::from(high[axis]), f64::from(low[axis])) / 2.0)
            };
            let [x, y, z] = half(|high, low| high + low);
            let [x, y, z, _] = instance.model().apply([x, y, z, 1.0]);
            let out = half(|high, low| high - low);
            let radius = dot(out, out).sqrt() * instance.scale.abs() * BALL_SLACK;
            Some((instance, (low, high), [x, y, z], radius))
        })
        .collect();
    let mut marks = marks;
    marks.retain(|mark| {
        let ray = lens.ray(mark.centre);
        let front = mark.front(lens);
        !around.iter().any(|(instance, bounds, centre, radius)| {
            ray.meets_ball_before(*centre, *radius, front) && {
                let ray = ray.seen_from(instance);
                ray.meets_box(*bounds, NEAR_PLANE)
                    && ray.meets_mesh_before(&instance.mesh, NEAR_PLANE, front)
            }
        })
    });
    marks
}

pub(crate) fn under<'a>(
    lens: &Lens,
    pixel: [f64; 2],
    meshes: impl Iterator<Item = (&'a ObjectId, &'a MeshInstance)>,
    marks: &[Mark],
) -> Vec<Hit> {
    let ray = lens.ray(pixel);
    let hit = |id: &ObjectId, depth: f64| Hit {
        id: id.clone(),
        depth,
        point: ray.at(depth),
    };
    let mut bounds: BTreeMap<*const Mesh, Option<Corners>> = BTreeMap::new();
    let mut hits: Vec<Hit> = marks
        .iter()
        .filter(|mark| mark.covers(pixel))
        .map(|mark| hit(&mark.id, mark.front(lens)))
        .collect();
    for (id, instance) in meshes {
        let mesh = &instance.mesh;
        let around = bounds
            .entry(Arc::as_ptr(mesh))
            .or_insert_with(|| mesh.bounds());
        let ray = ray.seen_from(instance);
        let near = around.is_some_and(|around| ray.meets_box(around, NEAR_PLANE));
        if let Some(depth) = near.then(|| ray.meets_mesh(mesh, NEAR_PLANE)).flatten() {
            hits.push(hit(id, depth));
        }
    }
    hits.sort_by(|a, b| a.depth.total_cmp(&b.depth).then_with(|| a.id.cmp(&b.id)));
    hits
}

pub(crate) fn material<'a>(
    lens: &Lens,
    pixel: [f64; 2],
    meshes: impl Iterator<Item = &'a MeshInstance>,
) -> Option<String> {
    let ray = lens.ray(pixel);
    let met = meshes.filter_map(|instance| {
        ray.seen_from(instance)
            .meets_part(&instance.mesh, NEAR_PLANE)
    });
    let nearest = met.min_by(|(one, _), (other, _)| one.total_cmp(other));
    nearest.map(|(_, name)| name.to_string())
}

pub(crate) fn surface<'a>(
    lens: &Lens,
    pixel: [f64; 2],
    meshes: impl Iterator<Item = &'a MeshInstance>,
) -> Option<Surface> {
    let ray = lens.ray(pixel);
    let mut bounds: BTreeMap<*const Mesh, Option<Corners>> = BTreeMap::new();
    let mut nearest: Option<Surface> = None;
    for instance in meshes {
        let mesh = &instance.mesh;
        let around = bounds
            .entry(Arc::as_ptr(mesh))
            .or_insert_with(|| mesh.bounds());
        let inside = ray.seen_from(instance);
        if !around.is_some_and(|around| inside.meets_box(around, NEAR_PLANE)) {
            continue;
        }
        let Some((depth, side)) = inside.meets_side(mesh, NEAR_PLANE) else {
            continue;
        };
        if nearest.is_some_and(|nearest| nearest.depth <= depth) {
            continue;
        }
        let axes = instance.rotation.axes();
        let normal = (0..3).fold([0.0; 3], |sum, axis| along(sum, axes[axis], side[axis]));
        let towards_the_eye = -dot(normal, ray.step).signum();
        let length = dot(normal, normal).sqrt();
        nearest = Some(Surface {
            depth,
            point: ray.at(depth),
            normal: normal.map(|part| part * towards_the_eye / length),
        });
    }
    nearest
}
