use crate::camera::{NEAR_PLANE, PerspectiveCamera};
use crate::math::{Mat4, Vec3};
use crate::mirror::{Face, Seen};

pub const MOST_WATERS: usize = 8;
const NEAREST_TO_THE_EYE_CM: f64 = NEAR_PLANE * 1.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    pub middle: Vec3,
    pub yaw: f64,
    pub half: [f64; 2],
    pub deep: f64,
    pub color: [f32; 3],
    pub clear_to: f64,
    pub waves: f64,
    pub reflects: bool,
}

impl Water {
    pub(crate) fn check(&self) -> Result<(), String> {
        let numbers = self.middle.into_iter().chain(self.half).chain([
            self.yaw,
            self.deep,
            self.clear_to,
            self.waves,
        ]);
        let colors = self.color.into_iter().map(f64::from);
        if numbers.chain(colors).any(|number| !number.is_finite()) {
            return Err("water values must be finite".to_string());
        }
        if self.half.iter().any(|half| *half <= 0.0) || self.clear_to <= 0.0 {
            return Err("water must have a size and clear_to above 0".to_string());
        }
        Ok(())
    }

    fn turned(&self) -> (f64, f64) {
        self.yaw.to_radians().sin_cos()
    }

    pub(crate) fn corners(&self) -> [Vec3; 4] {
        let (sin, cos) = self.turned();
        [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[ahead, aside]| {
            let (x, y) = (ahead * self.half[0], aside * self.half[1]);
            [
                self.middle[0] + cos * x - sin * y,
                self.middle[1] + sin * x + cos * y,
                self.middle[2],
            ]
        })
    }

    pub(crate) fn holds(&self, [x, y, z]: Vec3) -> bool {
        let (sin, cos) = self.turned();
        let (x, y) = (x - self.middle[0], y - self.middle[1]);
        let (ahead, aside) = (cos * x + sin * y, cos * y - sin * x);
        z < self.middle[2]
            && z > self.middle[2] - self.deep
            && ahead.abs() < self.half[0]
            && aside.abs() < self.half[1]
    }

    pub(crate) fn out_of_the_eye(&self, eye: Vec3) -> Water {
        let [x, y, z] = self.middle;
        Water {
            middle: [x, y, z.min(eye[2] - NEAREST_TO_THE_EYE_CM)],
            ..*self
        }
    }

    pub(crate) fn seen(&self, camera: &PerspectiveCamera, projection: &Mat4) -> Option<Seen> {
        Face::level(self.corners()).seen(&Mat4::IDENTITY, camera, projection)
    }

    pub(crate) fn bytes(&self, seconds: f64, mirrored: Option<[f64; 4]>) -> Vec<u8> {
        let (sin, cos) = self.turned();
        let [x, y, z] = self.middle;
        let [red, green, blue] = self.color.map(f64::from);
        let is_mirrored = f64::from(u8::from(mirrored.is_some()));
        let rows = [
            [x, y, z, self.deep],
            [self.half[0], self.half[1], sin, cos],
            [red, green, blue, self.clear_to],
            [self.waves, seconds, is_mirrored, 0.0],
            mirrored.unwrap_or_default(),
        ];
        let numbers = rows.into_iter().flatten();
        numbers
            .flat_map(|number| (number as f32).to_le_bytes())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> Water {
        Water {
            middle: [100.0, 50.0, 10.0],
            yaw: 90.0,
            half: [200.0, 40.0],
            deep: 150.0,
            color: [0.1; 3],
            clear_to: 100.0,
            waves: 1.0,
            reflects: true,
        }
    }

    #[test]
    fn a_turned_pool_holds_what_lies_along_its_own_sides() {
        assert!(pool().holds([100.0, 240.0, 0.0]));
        assert!(!pool().holds([240.0, 50.0, 0.0]));
        assert!(!pool().holds([100.0, 50.0, 11.0]));
        assert!(!pool().holds([100.0, 50.0, -141.0]));
    }

    #[test]
    fn a_surface_just_under_the_eye_is_drawn_lower_and_no_other() {
        let drawn = |eye: f64| pool().out_of_the_eye([0.0, 0.0, eye]).middle[2];
        assert_eq!(drawn(100.0), 10.0);
        assert_eq!(drawn(12.0), 1.0);
    }

    #[test]
    fn water_without_a_size_is_refused() {
        assert!(pool().check().is_ok());
        let flat = Water {
            half: [0.0, 10.0],
            ..pool()
        };
        assert!(flat.check().is_err());
        let unclear = Water {
            clear_to: f64::NAN,
            ..pool()
        };
        assert!(unclear.check().is_err());
    }
}
