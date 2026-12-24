use egui::Key;
use tickora_level::dot;
use tickora_render::PerspectiveCamera;

pub const FIRST_SPEED: f64 = 300.0;
const SLOWEST: f64 = 10.0;
const FASTEST: f64 = 20_000.0;
const STEEPEST_DEGREES: f64 = 89.0;
const DEGREES_A_COUNT: f64 = 0.2;
const DOUBLED_AFTER_POINTS: f64 = 160.0;
const WHEEL_NEARER_BY_E_AFTER_POINTS: f64 = 300.0;
const NEARER_BY_E_AFTER_POINTS: f64 = 200.0;
const CLOSEST_TO_A_PIVOT: f64 = 10.0;
const EDGE_OF_THE_WORLD: f64 = 1e7;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub forward: f64,
    pub right: f64,
    pub up: f64,
}

const fn push(forward: f64, right: f64, up: f64) -> Push {
    Push { forward, right, up }
}

pub const KEYS: [(Key, Push, &str); 6] = [
    (Key::W, push(1.0, 0.0, 0.0), "Fly forward"),
    (Key::S, push(-1.0, 0.0, 0.0), "Fly back"),
    (Key::A, push(0.0, -1.0, 0.0), "Fly left"),
    (Key::D, push(0.0, 1.0, 0.0), "Fly right"),
    (Key::E, push(0.0, 0.0, 1.0), "Rise"),
    (Key::Q, push(0.0, 0.0, -1.0), "Sink"),
];

impl Push {
    pub fn held(is_down: impl Fn(Key) -> bool) -> Push {
        let held = KEYS.into_iter().filter(|(key, ..)| is_down(*key));
        held.fold(Push::default(), |sum, (_, push, _)| Push {
            forward: sum.forward + push.forward,
            right: sum.right + push.right,
            up: sum.up + push.up,
        })
    }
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

    pub fn roll_wheel(&mut self, points: f64, distance: f64) {
        let [forward, _, _] = self.camera.rotation.axes();
        let share = 1.0 - (-points.abs() / WHEEL_NEARER_BY_E_AFTER_POINTS).exp();
        self.go(forward, distance * share * points.signum());
    }

    pub fn walk(&mut self, [right, down]: [f64; 2], centimetres_a_point: f64) {
        self.turn([right, 0.0]);
        let yaw = self.camera.rotation.yaw.to_radians();
        self.go([yaw.cos(), yaw.sin(), 0.0], -down * centimetres_a_point);
    }

    pub fn pan(&mut self, [right, down]: [f64; 2], centimetres_a_point: f64) {
        let [_, to_the_right, up] = self.camera.rotation.axes();
        self.go(to_the_right, right * centimetres_a_point);
        self.go(up, -down * centimetres_a_point);
    }

    pub fn orbit(&mut self, moved: [f64; 2], pivot: [f64; 3]) {
        let from = self.camera.location;
        let to_pivot = [0, 1, 2].map(|axis| pivot[axis] - from[axis]);
        let seen = self.camera.rotation.axes().map(|axis| dot(axis, to_pivot));
        self.turn(moved);
        self.camera.location = pivot;
        for (axis, distance) in self.camera.rotation.axes().into_iter().zip(seen) {
            self.go(axis, -distance);
        }
    }

    pub fn dolly(&mut self, [right, down]: [f64; 2], pivot: [f64; 3]) {
        let from = self.camera.location;
        let to_pivot = [0, 1, 2].map(|axis| pivot[axis] - from[axis]);
        let distance = dot(to_pivot, to_pivot).sqrt();
        let nearer = (right - down) / NEARER_BY_E_AFTER_POINTS;
        let wanted = (distance * (-nearer).exp()).max(CLOSEST_TO_A_PIVOT.min(distance));
        if distance > f64::EPSILON {
            self.go(to_pivot.map(|part| part / distance), distance - wanted);
        }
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
    fn orbiting_keeps_the_pivot_in_its_place_in_the_picture() {
        let mut camera = at(-10.0, 30.0);
        let pivot = [300.0, 90.0, 40.0];
        let seen = |camera: &FlyCamera| {
            let from = camera.camera.location;
            let there = [0, 1, 2].map(|axis| pivot[axis] - from[axis]);
            camera.camera.rotation.axes().map(|axis| dot(axis, there))
        };
        let before = seen(&camera);
        camera.orbit([120.0, 45.0], pivot);
        let after = seen(&camera);
        assert!((0..3).all(|axis| (before[axis] - after[axis]).abs() < 1e-6));
        assert!(camera.camera.location[2] > 0.0, "it rises when pulled down");
        assert!((camera.camera.rotation.yaw - 54.0).abs() < 1e-9);
    }

    #[test]
    fn nearing_a_pivot_never_passes_it() {
        let mut camera = at(0.0, 0.0);
        let pivot = [400.0, 0.0, 0.0];
        camera.dolly([NEARER_BY_E_AFTER_POINTS, 0.0], pivot);
        near(&camera, [400.0 * (1.0 - (-1.0f64).exp()), 0.0, 0.0]);
        camera.dolly([1e6, 0.0], pivot);
        near(&camera, [400.0 - CLOSEST_TO_A_PIVOT, 0.0, 0.0]);
    }

    #[test]
    fn walking_stays_level_and_panning_goes_across_the_picture() {
        let mut camera = at(-60.0, 90.0);
        camera.walk([0.0, -10.0], 3.0);
        near(&camera, [0.0, 30.0, 0.0]);
        let mut camera = at(0.0, 0.0);
        camera.pan([10.0, -5.0], 2.0);
        near(&camera, [0.0, 20.0, 10.0]);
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
