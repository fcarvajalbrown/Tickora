use tickora_project::{Hundredths, Object, ObjectId, Value};
use tickora_render::MeshInstance;
use tickora_render::math::{Mat4, Vec3};

use crate::objects;
use crate::ray::{Ray, along};
use crate::view::{Part, Source, part};

const FEELERS: [[f64; 2]; 5] = [
    [0.0, 0.0],
    [-1.0, -1.0],
    [-1.0, 1.0],
    [1.0, -1.0],
    [1.0, 1.0],
];
const FEELERS_WITHIN: f64 = 0.8;
const LEAST_FALL_CM: f64 = 0.005;

fn area_size(object: &Object, source: Source) -> Option<Vec3> {
    if object.kind() != "area" {
        return None;
    }
    match object.get(source.kinds, "size")? {
        Value::Vector(size) => Some(size.map(Hundredths::to_f64)),
        _ => None,
    }
}

pub(crate) fn box_corners(low: Vec3, high: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|corner| {
        [0, 1, 2].map(|axis| {
            if corner >> axis & 1 == 0 {
                low[axis]
            } else {
                high[axis]
            }
        })
    })
}

fn placed(model: &Mat4, [x, y, z]: Vec3) -> Vec3 {
    let [x, y, z, _] = model.apply([x, y, z, 1.0]);
    [x, y, z]
}

pub fn corners(object: &Object, source: Source) -> Option<[Vec3; 8]> {
    if let Some(size) = area_size(object, source) {
        let axes = objects::turn(object).axes();
        let half = size.map(|side| side / 2.0);
        return Some(box_corners(half.map(|side| -side), half).map(|corner| {
            (0..3).fold(objects::place(object), |at, axis| {
                along(at, axes[axis], corner[axis])
            })
        }));
    }
    let Ok(Part::Mesh(instance)) = part(object, source) else {
        return None;
    };
    let (low, high) = instance.mesh.bounds()?;
    let around = box_corners(low.map(f64::from), high.map(f64::from));
    let model = instance.model();
    Some(around.map(|corner| placed(&model, corner)))
}

fn points(object: &Object, source: Source) -> Vec<Vec3> {
    if let Ok(Part::Mesh(instance)) = part(object, source) {
        let model = instance.model();
        let parts = instance.mesh.primitives.iter();
        let points = parts.flat_map(|part| &part.positions);
        return points
            .map(|point| placed(&model, point.map(f64::from)))
            .collect();
    }
    corners(object, source).map_or_else(|| vec![objects::place(object)], Vec::from)
}

pub(crate) fn extent(points: &[Vec3]) -> Option<(Vec3, Vec3)> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(low, high), point| {
        (
            [0, 1, 2].map(|axis| low[axis].min(point[axis])),
            [0, 1, 2].map(|axis| high[axis].max(point[axis])),
        )
    }))
}

impl Source<'_> {
    pub fn extent(&self, id: &ObjectId) -> Option<(Vec3, Vec3)> {
        extent(&points(self.level.object(id)?, *self))
    }

    pub fn fall(&self, id: &ObjectId) -> Option<f64> {
        let (low, high) = self.extent(id)?;
        let middle = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
        let reach = [0, 1].map(|axis| (high[axis] - low[axis]) / 2.0 * FEELERS_WITHIN);
        let floors: Vec<MeshInstance> = self
            .level
            .objects()
            .filter(|other| other.id() != id && !self.hidden.contains(other.id()))
            .filter_map(|other| match part(other, *self) {
                Ok(Part::Mesh(instance)) => Some(instance),
                _ => None,
            })
            .collect();
        let met = FEELERS.iter().filter_map(|[x, y]| {
            let down = Ray {
                from: [
                    middle[0] + x * reach[0],
                    middle[1] + y * reach[1],
                    middle[2],
                ],
                step: [0.0, 0.0, -1.0],
            };
            floors
                .iter()
                .filter_map(|floor| below(&down, floor))
                .min_by(f64::total_cmp)
        });
        let fall = met.min_by(f64::total_cmp)? - (middle[2] - low[2]);
        Some(if fall.abs() < LEAST_FALL_CM {
            0.0
        } else {
            fall
        })
    }
}

fn below(down: &Ray, floor: &MeshInstance) -> Option<f64> {
    let inside = down.seen_from(floor);
    let near = inside.meets_box(floor.mesh.bounds()?, 0.0);
    near.then(|| inside.meets_mesh(&floor.mesh, 0.0)).flatten()
}
