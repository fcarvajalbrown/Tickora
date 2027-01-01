use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_project::{Hundredths, Object, ObjectId, Value};
use tickora_render::MeshInstance;
use tickora_render::math::{Mat4, Vec3};
use tickora_shapes::{Shape, Shapes};

use crate::objects;
use crate::ray::{Ray, along};
use crate::view::{Part, Source, part, part_among};

const FEELERS: [[f64; 2]; 5] = [
    [0.0, 0.0],
    [-1.0, -1.0],
    [-1.0, 1.0],
    [1.0, -1.0],
    [1.0, 1.0],
];
const WALL_CM: f64 = 10.0;
const FEELERS_WITHIN: f64 = 0.8;
const LEAST_FALL_CM: f64 = 0.005;
const FLOOR_SLACK_CM: f64 = 0.001;

fn area_size(object: &Object, source: Source) -> Option<Vec3> {
    if !matches!(
        object.base_kind(source.kinds),
        "area"
            | "checkpoint"
            | "decal"
            | "echo_zone"
            | "exit"
            | "hiding_spot"
            | "light_box"
            | "no_go_area"
            | "particles"
            | "trigger"
            | "stick_area"
            | "water"
            | "zoom_area"
    ) {
        return None;
    }
    match object.get(source.kinds, "size")? {
        Value::Vector([width, height, depth]) if object.base_kind(source.kinds) == "decal" => {
            Some([*height, *width, *depth].map(Hundredths::to_f64))
        }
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

fn where_he_climbs(object: &Object, source: Source) -> Option<(Vec3, Vec3)> {
    if !matches!(object.base_kind(source.kinds), "ladder" | "ledge") {
        return None;
    }
    let long = |name: &str| match object.get(source.kinds, name) {
        Some(Value::Fixed(long)) => Some(long.to_f64()),
        _ => None,
    };
    let (half, height) = (long("width")? / 2.0, long("height")?);
    let depth = long("depth").unwrap_or(WALL_CM);
    Some(([-WALL_CM, -half, 0.0], [depth, half, height]))
}

fn placed(model: &Mat4, [x, y, z]: Vec3) -> Vec3 {
    let [x, y, z, _] = model.apply([x, y, z, 1.0]);
    [x, y, z]
}

pub fn corners(object: &Object, source: Source) -> Option<[Vec3; 8]> {
    if let Some(shape) = Shape::of(object, source.kinds) {
        let [length, width, height] = shape.size.map(Hundredths::to_f64);
        let low = [-length / 2.0, -width / 2.0, 0.0];
        let axes = objects::turn(object).axes();
        let around = box_corners(low, [length / 2.0, width / 2.0, height]);
        return Some(around.map(|corner| {
            (0..3).fold(objects::place(object), |at, axis| {
                along(at, axes[axis], corner[axis])
            })
        }));
    }
    let around = area_size(object, source).map(|size| {
        let half = size.map(|side| side / 2.0);
        (half.map(|side| -side), half)
    });
    let around = around.or_else(|| where_he_climbs(object, source));
    if let Some((low, high)) = around {
        let axes = objects::turn(object).axes();
        return Some(box_corners(low, high).map(|corner| {
            (0..3).fold(objects::place(object), |at, axis| {
                along(at, axes[axis], corner[axis])
            })
        }));
    }
    if let Ok(Part::Mesh(instance)) = part(object, source) {
        return corners_of(&instance);
    }
    let added = source.added.meshes_of(object.id());
    let around: Vec<Vec3> = added.iter().filter_map(corners_of).flatten().collect();
    extent(&around).map(|(low, high)| box_corners(low, high))
}

pub(crate) fn corners_of(instance: &MeshInstance) -> Option<[Vec3; 8]> {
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

struct Floor<'a> {
    id: &'a ObjectId,
    instance: MeshInstance,
    bounds: ([f32; 3], [f32; 3]),
    low: Vec3,
    high: Vec3,
}

impl Floor<'_> {
    fn may_be_below(&self, down: &Ray) -> bool {
        let within = |axis: usize| {
            let at = down.from[axis];
            at >= self.low[axis] - FLOOR_SLACK_CM && at <= self.high[axis] + FLOOR_SLACK_CM
        };
        within(0) && within(1) && self.low[2] <= down.from[2] + FLOOR_SLACK_CM
    }

    fn below(&self, down: &Ray) -> Option<f64> {
        let inside = down.seen_from(&self.instance);
        let near = inside.meets_box(self.bounds, 0.0);
        near.then(|| inside.meets_mesh(&self.instance.mesh, 0.0))
            .flatten()
    }

    fn sink(&mut self, by: f64) {
        self.instance.location[2] -= by;
        self.low[2] -= by;
        self.high[2] -= by;
    }
}

fn fall_onto(floors: &[Floor], id: &ObjectId, (low, high): (Vec3, Vec3)) -> Option<f64> {
    let middle = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
    let reach = [0, 1].map(|axis| (high[axis] - low[axis]) / 2.0 * FEELERS_WITHIN);
    let met = FEELERS.iter().filter_map(|[x, y]| {
        let down = Ray {
            from: [
                middle[0] + x * reach[0],
                middle[1] + y * reach[1],
                middle[2],
            ],
            step: [0.0, 0.0, -1.0],
        };
        let mut below: Vec<&Floor> = floors
            .iter()
            .filter(|floor| floor.id != id && floor.may_be_below(&down))
            .collect();
        below.sort_by(|one, other| other.high[2].total_cmp(&one.high[2]));
        below.into_iter().fold(None, |nearest: Option<f64>, floor| {
            let too_low =
                nearest.is_some_and(|fall| floor.high[2] + FLOOR_SLACK_CM < down.from[2] - fall);
            let found = (!too_low).then(|| floor.below(&down)).flatten();
            match (nearest, found) {
                (Some(one), Some(other)) => Some(one.min(other)),
                (one, other) => one.or(other),
            }
        })
    });
    let fall = met.min_by(f64::total_cmp)? - (middle[2] - low[2]);
    Some(if fall.abs() < LEAST_FALL_CM {
        0.0
    } else {
        fall
    })
}

impl<'a> Source<'a> {
    pub fn extent(&self, id: &ObjectId) -> Option<(Vec3, Vec3)> {
        extent(&points(self.level.object(id)?, *self))
    }

    fn floors(&self) -> Vec<Floor<'a>> {
        let shapes = Shapes::read(self.level, self.kinds);
        let mut known = BTreeMap::new();
        self.level
            .objects()
            .filter(|object| !self.hidden.contains(object.id()))
            .flat_map(|object| {
                let own = match part_among(object, *self, &shapes) {
                    Ok(Part::Mesh(instance)) => Some(instance),
                    _ => None,
                };
                let added = self.added.meshes_of(object.id()).iter().cloned();
                let all = own.into_iter().chain(added);
                all.map(|instance| (object.id(), instance))
            })
            .filter_map(|(id, instance)| {
                let bounds = *known
                    .entry(Arc::as_ptr(&instance.mesh))
                    .or_insert_with(|| instance.mesh.bounds());
                let bounds = bounds?;
                let model = instance.model();
                let corners = box_corners(bounds.0.map(f64::from), bounds.1.map(f64::from));
                let (low, high) = extent(&corners.map(|corner| placed(&model, corner)))?;
                Some(Floor {
                    id,
                    instance,
                    bounds,
                    low,
                    high,
                })
            })
            .collect()
    }

    pub fn fall(&self, id: &ObjectId) -> Option<f64> {
        fall_onto(&self.floors(), id, self.extent(id)?)
    }

    pub fn dropped(&self, ids: &[ObjectId]) -> Vec<(ObjectId, [Hundredths; 3])> {
        let mut floors = self.floors();
        let which: BTreeMap<&ObjectId, usize> = floors
            .iter()
            .enumerate()
            .map(|(at, floor)| (floor.id, at))
            .collect();
        let mut from_below: Vec<_> = ids
            .iter()
            .filter_map(|id| Some((self.level.object(id)?, self.extent(id)?)))
            .collect();
        from_below.sort_by(|(_, one), (_, other)| one.0[2].total_cmp(&other.0[2]));
        let mut dropped = Vec::with_capacity(from_below.len());
        for (object, extent) in from_below {
            let id = object.id();
            let Some(fall) = fall_onto(&floors, id, extent) else {
                continue;
            };
            let mut at = object.at;
            let before = at[2].to_f64();
            at[2] = Hundredths::nearest(before - fall).unwrap_or(at[2]);
            if let Some(floor) = which.get(id) {
                floors[*floor].sink(before - at[2].to_f64());
            }
            dropped.push((id.clone(), at));
        }
        dropped
    }
}
