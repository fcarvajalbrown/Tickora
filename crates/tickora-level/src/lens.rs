use tickora_render::camera::NEAR_PLANE;
use tickora_render::math::Vec3;
use tickora_render::{LampBox, PerspectiveCamera};

use crate::ray::{Ray, along, dot, minus};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    pub camera: PerspectiveCamera,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub at: [f64; 2],
    pub depth: f64,
}

impl Lens {
    pub fn new(camera: PerspectiveCamera, width: u32, height: u32) -> Lens {
        Lens {
            camera,
            width: width.max(1),
            height: height.max(1),
        }
    }

    pub(crate) fn slopes(&self) -> [f64; 2] {
        let sideways = (self.camera.fov.to_radians() / 2.0).tan();
        [
            sideways,
            sideways * f64::from(self.height) / f64::from(self.width),
        ]
    }

    pub fn centimetres_per_pixel(&self, depth: f64) -> f64 {
        2.0 * self.slopes()[0] * depth / f64::from(self.width)
    }

    pub fn see(&self, point: Vec3) -> Option<Seen> {
        let [forward, right, up] = self.camera.rotation.axes();
        let from_eye = minus(point, self.camera.location);
        let depth = dot(from_eye, forward);
        if depth < NEAR_PLANE {
            return None;
        }
        let [sideways, upwards] = self.slopes();
        let across = dot(from_eye, right) / (depth * sideways);
        let above = dot(from_eye, up) / (depth * upwards);
        Some(Seen {
            at: [
                (across + 1.0) / 2.0 * f64::from(self.width),
                (1.0 - above) / 2.0 * f64::from(self.height),
            ],
            depth,
        })
    }

    pub fn ray(&self, [x, y]: [f64; 2]) -> Ray {
        let [forward, right, up] = self.camera.rotation.axes();
        let [sideways, upwards] = self.slopes();
        let across = (x / f64::from(self.width) * 2.0 - 1.0) * sideways;
        let above = (1.0 - y / f64::from(self.height) * 2.0) * upwards;
        Ray {
            from: self.camera.location,
            step: along(along(forward, right, across), up, above),
        }
    }

    pub fn may_see_corners(&self, corners: &[Vec3]) -> bool {
        let [forward, right, up] = self.camera.rotation.axes();
        let [sideways, upwards] = self.slopes();
        let from_eye = |corner: &Vec3| minus(*corner, self.camera.location);
        let is_ahead = |corner: &Vec3| dot(from_eye(corner), forward) >= NEAR_PLANE;
        let is_within = |axis: Vec3, slope: f64, corner: &Vec3| {
            let away = from_eye(corner);
            dot(away, axis) <= dot(away, forward) * slope
        };
        let sides = [
            (right, sideways),
            (right.map(|part| -part), sideways),
            (up, upwards),
            (up.map(|part| -part), upwards),
        ];
        corners.iter().any(is_ahead)
            && sides
                .into_iter()
                .all(|(axis, slope)| corners.iter().any(|corner| is_within(axis, slope, corner)))
    }

    pub fn may_see_light_kept_in(&self, kept_in: Option<&LampBox>) -> bool {
        kept_in.is_none_or(|lamp_box| self.may_see_corners(&lamp_box.corners()))
    }

    pub fn may_see_ball(&self, centre: Vec3, radius: f64) -> bool {
        let [forward, right, up] = self.camera.rotation.axes();
        let from_eye = minus(centre, self.camera.location);
        let depth = dot(from_eye, forward);
        let [sideways, upwards] = self.slopes();
        depth + radius >= NEAR_PLANE
            && [(right, sideways), (up, upwards)]
                .into_iter()
                .all(|(axis, slope)| {
                    let beside = dot(from_eye, axis).abs();
                    beside - depth * slope <= radius * slope.hypot(1.0)
                })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_render::Rotator;

    fn lens() -> Lens {
        let turn = Rotator::new(-20.0, 35.0, 10.0);
        let camera = PerspectiveCamera::new([50.0, -30.0, 170.0], turn, 80.0).unwrap();
        Lens::new(camera, 320, 180)
    }

    #[test]
    fn a_point_is_seen_where_the_renderer_draws_it() {
        let lens = lens();
        let matrix = lens.camera.view_projection(lens.width, lens.height);
        for point in [[400.0, 200.0, 20.0], [300.0, 260.0, 100.0]] {
            let clip = matrix.apply([point[0], point[1], point[2], 1.0]);
            let seen = lens.see(point).unwrap();
            let x = (clip[0] / clip[3] + 1.0) * 160.0;
            let y = (1.0 - clip[1] / clip[3]) * 90.0;
            assert!((seen.at[0] - x).abs() < 1e-9 && (seen.at[1] - y).abs() < 1e-9);
            assert!((seen.depth - clip[3]).abs() < 1e-9);
        }
        assert_eq!(lens.see([-400.0, -200.0, 170.0]), None);
    }

    #[test]
    fn the_ray_through_a_pixel_meets_what_is_seen_there() {
        let lens = lens();
        for pixel in [[0.5, 0.5], [160.0, 90.0], [300.25, 12.5]] {
            let ray = lens.ray(pixel);
            let seen = lens.see(ray.at(250.0)).unwrap();
            assert!((seen.at[0] - pixel[0]).abs() < 1e-9);
            assert!((seen.at[1] - pixel[1]).abs() < 1e-9);
            assert!((seen.depth - 250.0).abs() < 1e-9);
        }
    }

    #[test]
    fn a_ball_is_left_out_only_when_no_part_of_it_can_be_seen() {
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let lens = Lens::new(camera, 200, 100);
        assert!(lens.may_see_ball([100.0, 0.0, 0.0], 1.0));
        assert!(lens.may_see_ball([-50.0, 0.0, 0.0], 70.0));
        assert!(!lens.may_see_ball([-50.0, 0.0, 0.0], 40.0));
        assert!(lens.may_see_ball([100.0, 110.0, 0.0], 8.0));
        assert!(!lens.may_see_ball([100.0, 110.0, 0.0], 7.0));
        assert!(lens.may_see_ball([100.0, 0.0, 60.0], 9.0));
        assert!(!lens.may_see_ball([100.0, 0.0, -60.0], 8.0));
    }
}
