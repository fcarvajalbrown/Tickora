use crate::camera::Rotator;
use crate::math::Vec3;
use crate::portable::sin_cos_degrees;
use crate::scene3::{MAX_LIGHTS, MAX_SPOTS, Scene3};

pub const DEFAULT_FADE_CM: f64 = 20.0;
const LEAST_FADE_CM: f64 = 0.1;
const BOX_FLOATS: usize = 16;
pub const LAMP_BOX_BYTES_SIZE: usize = 16 + (MAX_LIGHTS + MAX_SPOTS) * BOX_FLOATS * 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LampBox {
    pub middle: Vec3,
    pub size: Vec3,
    pub yaw: f64,
    pub fade: f64,
}

impl LampBox {
    pub fn new(middle: Vec3, size: Vec3) -> Self {
        LampBox {
            middle,
            size,
            yaw: 0.0,
            fade: DEFAULT_FADE_CM,
        }
    }

    pub fn between(low: Vec3, high: Vec3) -> Self {
        LampBox::new(
            [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0),
            [0, 1, 2].map(|axis| high[axis] - low[axis]),
        )
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        let place = self.middle.iter().chain([&self.yaw]);
        if place.into_iter().any(|value| !value.is_finite()) {
            return Err("lamp box middle and yaw must be finite".to_string());
        }
        if !self.size.iter().all(|side| side.is_finite() && *side > 0.0) {
            return Err("lamp box size must be finite and above 0".to_string());
        }
        if !(self.fade.is_finite() && self.fade >= 0.0) {
            return Err("lamp box fade must be finite and at least 0".to_string());
        }
        Ok(())
    }

    fn axes(&self) -> [Vec3; 3] {
        Rotator::new(0.0, self.yaw, 0.0).axes_with(sin_cos_degrees)
    }

    pub fn corners(&self) -> [Vec3; 8] {
        let axes = self.axes();
        std::array::from_fn(|corner| {
            (0..3).fold(self.middle, |at, axis| {
                let half = self.size[axis] / 2.0;
                let along = if corner >> axis & 1 == 0 { -half } else { half };
                [0, 1, 2].map(|part| at[part] + axes[axis][part] * along)
            })
        })
    }

    fn fades(&self) -> Vec3 {
        self.size
            .map(|side| self.fade.min(side / 2.0).max(LEAST_FADE_CM))
    }

    pub fn share(&self, point: Vec3) -> f64 {
        let (axes, fades) = (self.axes(), self.fades());
        (0..3).fold(1.0, |share, axis| {
            let away: f64 = (0..3)
                .map(|part| axes[axis][part] * (point[part] - self.middle[part]))
                .sum();
            let inside = (self.size[axis] / 2.0 - away.abs()) / fades[axis];
            let inside = inside.clamp(0.0, 1.0);
            share * inside * inside * (3.0 - 2.0 * inside)
        })
    }

    fn floats(&self) -> [f32; BOX_FLOATS] {
        let (axes, fades) = (self.axes(), self.fades());
        let mut floats = [0.0; BOX_FLOATS];
        for axis in 0..3 {
            let row = axes[axis].map(|part| part / fades[axis]);
            let from: f64 = (0..3).map(|part| row[part] * self.middle[part]).sum();
            for part in 0..3 {
                floats[axis * 4 + part] = row[part] as f32;
            }
            floats[axis * 4 + 3] = -from as f32;
            floats[12 + axis] = (self.size[axis] / 2.0 / fades[axis]) as f32;
        }
        floats
    }
}

impl Scene3 {
    pub fn has_lamp_boxes(&self) -> bool {
        let mut points = self.lights.iter().map(|light| light.kept_in);
        let mut spots = self.spots.iter().map(|spot| spot.kept_in);
        points.any(|it| it.is_some()) || spots.any(|it| it.is_some())
    }

    pub(crate) fn without_lamp_boxes(&self) -> Scene3 {
        let mut scene = self.clone();
        for light in &mut scene.lights {
            light.kept_in = None;
        }
        for spot in &mut scene.spots {
            spot.kept_in = None;
        }
        scene
    }

    pub(crate) fn with_lamps_seen(&self, is_seen: impl Fn(&LampBox) -> bool) -> Option<Scene3> {
        let stays = |kept_in: &Option<LampBox>| kept_in.as_ref().is_none_or(&is_seen);
        let all_stay = self.lights.iter().all(|light| stays(&light.kept_in))
            && self.spots.iter().all(|spot| stays(&spot.kept_in));
        (!all_stay).then(|| {
            let mut scene = self.clone();
            scene.lights.retain(|light| stays(&light.kept_in));
            scene.spots.retain(|spot| stays(&spot.kept_in));
            scene
        })
    }

    pub fn lamp_box_bytes(&self) -> Vec<u8> {
        let mut boxed = 0_u32;
        let mut floats = vec![0.0_f32; (MAX_LIGHTS + MAX_SPOTS) * BOX_FLOATS];
        let points = self.lights.iter().map(|light| light.kept_in).enumerate();
        let spots = self.spots.iter().map(|spot| spot.kept_in);
        let spots = (MAX_LIGHTS..).zip(spots);
        for (slot, lamp_box) in points.take(MAX_LIGHTS).chain(spots.take(MAX_SPOTS)) {
            let Some(lamp_box) = lamp_box else {
                continue;
            };
            boxed |= 1 << slot;
            let start = slot * BOX_FLOATS;
            floats[start..start + BOX_FLOATS].copy_from_slice(&lamp_box.floats());
        }
        let head = [boxed, 0, 0, 0].into_iter().flat_map(u32::to_le_bytes);
        head.chain(floats.into_iter().flat_map(f32::to_le_bytes))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turned() -> LampBox {
        LampBox {
            yaw: 30.0,
            fade: 25.0,
            ..LampBox::new([400.0, -300.0, 150.0], [600.0, 200.0, 300.0])
        }
    }

    #[test]
    fn light_is_whole_inside_gone_at_the_face_and_half_in_the_middle_of_the_fade() {
        let room = LampBox::between([0.0, 0.0, 0.0], [600.0, 400.0, 300.0]);
        assert_eq!(room.share([300.0, 200.0, 150.0]), 1.0);
        assert_eq!(room.share([20.0, 200.0, 150.0]), 1.0);
        assert!((room.share([10.0, 200.0, 150.0]) - 0.5).abs() < 1e-12);
        for outside in [
            [0.0, 200.0, 150.0],
            [-1.0, 200.0, 150.0],
            [300.0, 401.0, 150.0],
            [300.0, 200.0, 300.0],
        ] {
            assert_eq!(room.share(outside), 0.0, "{outside:?}");
        }
    }

    #[test]
    fn a_fade_wider_than_the_box_still_leaves_the_middle_whole() {
        let mut slab = LampBox::new([0.0; 3], [500.0, 500.0, 40.0]);
        slab.fade = 300.0;
        assert_eq!(slab.share([0.0; 3]), 1.0);
        assert!((slab.share([0.0, 0.0, 10.0]) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn a_turned_box_has_its_corners_on_its_faces() {
        let turned = turned();
        for corner in turned.corners() {
            let inward = |by: f64| {
                let middle = turned.middle;
                [0, 1, 2].map(|part| corner[part] + (middle[part] - corner[part]) * by)
            };
            assert!(turned.share(corner) < 1e-12);
            assert!(turned.share(inward(0.05)) > 0.0);
            assert_eq!(turned.share(inward(-0.01)), 0.0);
        }
    }

    #[test]
    fn the_numbers_for_the_card_give_the_same_share() {
        let turned = turned();
        let floats = turned.floats().map(f64::from);
        for step in 0..500 {
            let spread = |by: i32, reach: f64| (f64::from(step * by % 101) / 50.0 - 1.0) * reach;
            let point = [
                400.0 + spread(7, 380.0),
                -300.0 + spread(13, 320.0),
                150.0 + spread(29, 170.0),
            ];
            let share = (0..3).fold(1.0, |share, axis| {
                let row = &floats[axis * 4..axis * 4 + 4];
                let away = row[0] * point[0] + row[1] * point[1] + row[2] * point[2] + row[3];
                let inside = (floats[12 + axis] - away.abs()).clamp(0.0, 1.0);
                share * inside * inside * (3.0 - 2.0 * inside)
            });
            assert!((share - turned.share(point)).abs() < 1e-4, "{point:?}");
        }
    }

    #[test]
    fn bad_numbers_are_refused() {
        assert!(turned().check().is_ok());
        let bad = |change: fn(&mut LampBox)| {
            let mut lamp_box = turned();
            change(&mut lamp_box);
            assert!(lamp_box.check().is_err(), "{lamp_box:?}");
        };
        bad(|it| it.middle[1] = f64::NAN);
        bad(|it| it.yaw = f64::INFINITY);
        bad(|it| it.size[2] = 0.0);
        bad(|it| it.fade = -1.0);
    }
}
