use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_project::{Hundredths, Level, Object, Value};
use tickora_render::camera::{DEFAULT_FOV, NEAR_PLANE};
use tickora_render::math::Vec3;
use tickora_render::{Mesh, PerspectiveCamera, Rotator};

use crate::lens::Lens;
use crate::objects;
use crate::ray::{along, dot, minus};
use crate::view::{Part, Source, part};

const LEAST_DISTANCE_CM: f64 = 300.0;
const EYE_HEIGHT_CM: f64 = 170.0;
const ROOM_AT_THE_EDGES: f64 = 1.05;

type Corners = (Vec3, Vec3);

fn corners((low, high): Corners) -> impl Iterator<Item = Vec3> {
    (0..8).map(move |corner| {
        [0, 1, 2].map(|axis| {
            if corner >> axis & 1 == 0 {
                low[axis]
            } else {
                high[axis]
            }
        })
    })
}

fn area_size(object: &Object, source: Source) -> Option<Vec3> {
    if object.kind() != "area" {
        return None;
    }
    match object.get(source.kinds, "size")? {
        Value::Vector(size) => Some(size.map(Hundredths::to_f64)),
        _ => None,
    }
}

fn filled(source: Source) -> Vec<Vec3> {
    let mut known: BTreeMap<*const Mesh, Option<Corners>> = BTreeMap::new();
    let mut points = Vec::new();
    for object in source.level.objects() {
        if source.hidden.contains(object.id()) {
            continue;
        }
        let place = objects::place(object);
        points.push(place);
        if let Some(size) = area_size(object, source) {
            let half = size.map(|side| side / 2.0);
            let around = (minus(place, half), along(place, half, 1.0));
            points.extend(corners(around));
        }
        let Ok(Part::Mesh(instance)) = part(object, source) else {
            continue;
        };
        let bounds = known.entry(Arc::as_ptr(&instance.mesh)).or_insert_with(|| {
            let (low, high) = instance.mesh.bounds()?;
            Some((low.map(f64::from), high.map(f64::from)))
        });
        if let Some(bounds) = *bounds {
            let model = instance.model();
            points.extend(corners(bounds).map(|[x, y, z]| {
                let [x, y, z, _] = model.apply([x, y, z, 1.0]);
                [x, y, z]
            }));
        }
    }
    points
}

fn box_around(points: &[Vec3]) -> Option<Corners> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(low, high), point| {
        (
            [0, 1, 2].map(|axis| low[axis].min(point[axis])),
            [0, 1, 2].map(|axis| high[axis].max(point[axis])),
        )
    }))
}

pub fn start_camera(level: &Level) -> Option<PerspectiveCamera> {
    let start = level.objects().find(|object| object.kind() == "start")?;
    let [x, y, z] = objects::place(start);
    Some(PerspectiveCamera {
        location: [x, y, z + EYE_HEIGHT_CM],
        rotation: objects::turn(start),
        fov: DEFAULT_FOV,
    })
}

impl Lens {
    pub fn from_outside(
        source: Source,
        rotation: Rotator,
        fov: f64,
        [width, height]: [u32; 2],
    ) -> Result<Lens, String> {
        let camera = PerspectiveCamera::new([0.0; 3], rotation, fov)?;
        let mut lens = Lens::new(camera, width, height);
        let (low, high) = box_around(&filled(source)).unwrap_or_default();
        let middle = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
        let [forward, right, up] = rotation.axes();
        let [sideways, upwards] = lens.slopes();
        let away = corners((low, high))
            .map(|corner| {
                let from_middle = minus(corner, middle);
                let depth = (dot(from_middle, right).abs() / sideways)
                    .max(dot(from_middle, up).abs() / upwards)
                    .max(NEAR_PLANE);
                depth * ROOM_AT_THE_EDGES - dot(from_middle, forward)
            })
            .fold(LEAST_DISTANCE_CM, f64::max);
        lens.camera.location = along(middle, forward, -away);
        Ok(lens)
    }
}
