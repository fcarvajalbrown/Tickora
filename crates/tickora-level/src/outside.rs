use tickora_project::{Kinds, Level};
use tickora_render::camera::{DEFAULT_FOV, NEAR_PLANE};
use tickora_render::math::Vec3;
use tickora_render::{PerspectiveCamera, Rotator};

use crate::lens::Lens;
use crate::objects;
use crate::ray::{along, dot, minus};
use crate::shape;
use crate::view::Source;

const LEAST_DISTANCE_CM: f64 = 300.0;
const EYE_HEIGHT_CM: f64 = 170.0;
const ROOM_AT_THE_EDGES: f64 = 1.05;

fn filled(source: Source) -> Vec<Vec3> {
    let seen = source.level.objects();
    let seen = seen.filter(|object| !source.hidden.contains(object.id()));
    seen.flat_map(|object| {
        let around = shape::corners(object, source);
        std::iter::once(objects::place(object)).chain(around.into_iter().flatten())
    })
    .collect()
}

pub fn start_camera(level: &Level, kinds: &Kinds) -> Option<PerspectiveCamera> {
    let start = level
        .objects()
        .find(|object| object.base_kind(kinds) == "start")?;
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
        size: [u32; 2],
    ) -> Result<Lens, String> {
        Lens::framing(source, rotation, fov, size, LEAST_DISTANCE_CM)
    }

    pub fn framing(
        source: Source,
        rotation: Rotator,
        fov: f64,
        [width, height]: [u32; 2],
        closest: f64,
    ) -> Result<Lens, String> {
        let camera = PerspectiveCamera::new([0.0; 3], rotation, fov)?;
        let mut lens = Lens::new(camera, width, height);
        let (low, high) = shape::extent(&filled(source)).unwrap_or_default();
        let middle = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
        let [forward, right, up] = rotation.axes();
        let [sideways, upwards] = lens.slopes();
        let away = shape::box_corners(low, high)
            .into_iter()
            .map(|corner| {
                let from_middle = minus(corner, middle);
                let depth = (dot(from_middle, right).abs() / sideways)
                    .max(dot(from_middle, up).abs() / upwards)
                    .max(NEAR_PLANE);
                depth * ROOM_AT_THE_EDGES - dot(from_middle, forward)
            })
            .fold(closest, f64::max);
        lens.camera.location = along(middle, forward, -away);
        Ok(lens)
    }
}
