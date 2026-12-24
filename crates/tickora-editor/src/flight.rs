use tickora_render::PerspectiveCamera;

pub const FIRST_SPEED: f64 = 300.0;
const SLOWEST: f64 = 10.0;
const FASTEST: f64 = 20_000.0;
const STEEPEST_DEGREES: f64 = 89.0;
const DEGREES_A_COUNT: f64 = 0.2;
const DOUBLED_AFTER_POINTS: f64 = 160.0;
const CENTIMETRES_A_POINT: f64 = 1.5;
const EDGE_OF_THE_WORLD: f64 = 1e7;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub forward: f64,
    pub right: f64,
    pub up: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlyCamera {
    pub camera: PerspectiveCamera,
    pub speed: f64,
}

impl FlyCamera {
    pub fn new(camera: PerspectiveCamera) -> FlyCamera {
        FlyCamera {
            camera,
            speed: FIRST_SPEED,
        }
    }

    pub fn turn(&mut self, [right, down]: [f64; 2]) {
        if right == 0.0 && down == 0.0 {
            return;
        }
        let rotation = &mut self.camera.rotation;
        rotation.yaw = (rotation.yaw + right * DEGREES_A_COUNT).rem_euclid(360.0);
        rotation.pitch =
            (rotation.pitch - down * DEGREES_A_COUNT).clamp(-STEEPEST_DEGREES, STEEPEST_DEGREES);
    }

    pub fn fly(&mut self, push: Push, seconds: f64) {
        let [forward, right, _] = self.camera.rotation.axes();
        let mut way = [0, 1, 2].map(|axis| forward[axis] * push.forward + right[axis] * push.right);
        way[2] += push.up;
        let length = way.iter().map(|part| part * part).sum::<f64>().sqrt();
        if length > f64::EPSILON {
            self.go(way.map(|part| part / length), self.speed * seconds);
        }
    }

    pub fn roll_wheel(&mut self, points: f64) {
        let [forward, _, _] = self.camera.rotation.axes();
        self.go(forward, points * CENTIMETRES_A_POINT);
    }

    pub fn change_speed(&mut self, points: f64) {
        let factor = (points / DOUBLED_AFTER_POINTS).exp2();
        self.speed = (self.speed * factor).clamp(SLOWEST, FASTEST);
    }

    fn go(&mut self, way: [f64; 3], distance: f64) {
        for (place, part) in self.camera.location.iter_mut().zip(way) {
            *place = (*place + part * distance).clamp(-EDGE_OF_THE_WORLD, EDGE_OF_THE_WORLD);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_render::Rotator;

    fn at(pitch: f64, yaw: f64) -> FlyCamera {
        let turn = Rotator::new(pitch, yaw, 0.0);
        FlyCamera::new(PerspectiveCamera::new([0.0; 3], turn, 90.0).unwrap())
    }

    fn near(camera: &FlyCamera, place: [f64; 3]) {
        let found = camera.camera.location;
        let close = found.iter().zip(place).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(close, "{found:?} is not {place:?}");
    }

    #[test]
    fn it_flies_where_it_looks_and_rises_straight_up() {
        let ahead = Push {
            forward: 1.0,
            ..Push::default()
        };
        let mut level = at(0.0, 90.0);
        level.fly(ahead, 2.0);
        near(&level, [0.0, 600.0, 0.0]);
        let mut climbing = at(30.0, 0.0);
        climbing.fly(ahead, 1.0);
        near(&climbing, [300.0 * 0.75f64.sqrt(), 0.0, 150.0]);
        let mut rising = at(-60.0, 0.0);
        let up = Push {
            up: 1.0,
            ..Push::default()
        };
        rising.fly(up, 1.0);
        near(&rising, [0.0, 0.0, 300.0]);
    }

    #[test]
    fn two_keys_are_not_faster_than_one_and_opposite_keys_stand_still() {
        let mut camera = at(0.0, 0.0);
        let aslant = Push {
            forward: 1.0,
            right: 1.0,
            up: 0.0,
        };
        camera.fly(aslant, 1.0);
        let side = 300.0 * 0.5f64.sqrt();
        near(&camera, [side, side, 0.0]);
        camera.fly(Push::default(), 1.0);
        near(&camera, [side, side, 0.0]);
    }

    #[test]
    fn the_mouse_turns_right_and_up_and_stops_before_it_turns_over() {
        let mut camera = at(0.0, 350.0);
        camera.turn([100.0, -50.0]);
        let rotation = camera.camera.rotation;
        assert!((rotation.yaw - 10.0).abs() < 1e-9 && (rotation.pitch - 10.0).abs() < 1e-9);
        camera.turn([0.0, -1e6]);
        assert_eq!(camera.camera.rotation.pitch, STEEPEST_DEGREES);
        camera.turn([0.0, 1e6]);
        assert_eq!(camera.camera.rotation.pitch, -STEEPEST_DEGREES);
    }

    #[test]
    fn the_wheel_changes_the_speed_within_its_limits() {
        let mut camera = at(0.0, 0.0);
        camera.change_speed(DOUBLED_AFTER_POINTS);
        assert!((camera.speed - 2.0 * FIRST_SPEED).abs() < 1e-9);
        camera.change_speed(-1e6);
        assert_eq!(camera.speed, SLOWEST);
        camera.change_speed(1e6);
        assert_eq!(camera.speed, FASTEST);
        camera.fly(
            Push {
                forward: 1.0,
                ..Push::default()
            },
            1e9,
        );
        near(&camera, [EDGE_OF_THE_WORLD, 0.0, 0.0]);
    }
}
