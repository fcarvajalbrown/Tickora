use std::time::Duration;

use winit::event::MouseScrollDelta;
use winit::keyboard::KeyCode;

use crate::pad::Stick;

pub const HUNDREDTHS_PER_COUNT: f64 = 5.0;
const LOOK_LIMIT: f64 = 36_000.0;
const LONGEST_FRAME: f64 = 0.1;

pub fn bound<K: Copy>(bindings: &[(KeyCode, K)], code: KeyCode) -> Option<K> {
    bindings
        .iter()
        .find(|(bound, _)| *bound == code)
        .map(|&(_, key)| key)
}

#[derive(Clone, Debug)]
pub struct Held<K>(Vec<K>);

impl<K> Default for Held<K> {
    fn default() -> Self {
        Held(Vec::new())
    }
}

impl<K: Copy + PartialEq> Held<K> {
    pub fn is_down(&self, key: K) -> bool {
        self.0.contains(&key)
    }

    pub fn last(&self) -> Option<K> {
        self.0.last().copied()
    }

    pub fn press(&mut self, key: K) {
        if !self.is_down(key) {
            self.0.push(key);
        }
    }

    pub fn release(&mut self, key: K) {
        self.0.retain(|held| *held != key);
    }

    pub fn set(&mut self, key: K, down: bool) {
        if down {
            self.press(key);
        } else {
            self.release(key);
        }
    }

    pub fn release_all(&mut self) {
        self.0.clear();
    }

    pub fn axis(&self, plus: K, minus: K) -> i8 {
        i8::from(self.is_down(plus)) - i8::from(self.is_down(minus))
    }
}

#[derive(Clone, Debug)]
pub struct MouseLook {
    per_count: f64,
    invert_y: bool,
    yaw: f64,
    pitch: f64,
}

impl MouseLook {
    pub fn new(sensitivity: f64) -> Self {
        MouseLook {
            per_count: HUNDREDTHS_PER_COUNT * sensitivity,
            invert_y: false,
            yaw: 0.0,
            pitch: 0.0,
        }
    }

    pub fn configure(&mut self, sensitivity: f64, invert_y: bool) {
        self.per_count = HUNDREDTHS_PER_COUNT * sensitivity;
        self.invert_y = invert_y;
    }

    pub fn moved(&mut self, dx: f64, dy: f64) {
        self.yaw += dx * self.per_count;
        let up = if self.invert_y { dy } else { -dy };
        self.pitch += up * self.per_count;
    }

    pub fn turned(&mut self, stick: Stick, degrees_a_second: f64, elapsed: Duration) {
        let faster = f64::from(stick.length());
        let by = faster * degrees_a_second * 100.0 * elapsed.as_secs_f64().min(LONGEST_FRAME);
        self.yaw += f64::from(stick.right) * by;
        let up = f64::from(stick.up) * by;
        self.pitch += if self.invert_y { -up } else { up };
    }

    pub fn pending(&self) -> (i32, i32) {
        let whole = |value: f64| value.trunc().clamp(-LOOK_LIMIT, LOOK_LIMIT) as i32;
        (whole(self.yaw), whole(self.pitch))
    }

    pub fn take(&mut self) -> Option<(i32, i32)> {
        let (yaw, pitch) = self.pending();
        self.yaw -= f64::from(yaw);
        self.pitch -= f64::from(pitch);
        ((yaw, pitch) != (0, 0)).then_some((yaw, pitch))
    }

    pub fn clear(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.0;
    }
}

#[derive(Clone, Debug)]
pub struct WheelSteps {
    pixels_per_step: f64,
    right: f64,
    up: f64,
}

impl WheelSteps {
    pub fn new(pixels_per_step: f64) -> Self {
        WheelSteps {
            pixels_per_step,
            right: 0.0,
            up: 0.0,
        }
    }

    pub fn turned(&mut self, turn: MouseScrollDelta) {
        let (right, up) = match turn {
            MouseScrollDelta::LineDelta(right, up) => (f64::from(right), f64::from(up)),
            MouseScrollDelta::PixelDelta(by) => {
                (by.x / self.pixels_per_step, by.y / self.pixels_per_step)
            }
        };
        self.right += right;
        self.up += up;
    }

    pub fn take(&mut self) -> Option<(i32, i32)> {
        let (right, up) = (self.right.trunc() as i32, self.up.trunc() as i32);
        self.right -= f64::from(right);
        self.up -= f64::from(up);
        ((right, up) != (0, 0)).then_some((right, up))
    }

    pub fn clear(&mut self) {
        self.right = 0.0;
        self.up = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use winit::dpi::PhysicalPosition;

    use super::*;

    #[test]
    fn a_fine_wheel_adds_up_to_whole_steps_and_keeps_the_rest() {
        let mut wheel = WheelSteps::new(20.0);
        wheel.turned(MouseScrollDelta::LineDelta(0.0, 0.75));
        assert_eq!(wheel.take(), None);
        wheel.turned(MouseScrollDelta::LineDelta(-2.0, 0.75));
        assert_eq!(wheel.take(), Some((-2, 1)));
        wheel.turned(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
            0.0, 10.0,
        )));
        assert_eq!(wheel.take(), Some((0, 1)));
        wheel.turned(MouseScrollDelta::LineDelta(0.0, 0.5));
        wheel.clear();
        wheel.turned(MouseScrollDelta::LineDelta(0.0, 0.5));
        assert_eq!(wheel.take(), None);
    }

    #[test]
    fn held_keys_make_an_axis_and_pressing_twice_needs_one_release() {
        let mut held = Held::default();
        held.press('w');
        held.press('w');
        assert_eq!(held.axis('w', 's'), 1);
        held.press('s');
        assert_eq!(held.axis('w', 's'), 0);
        held.set('w', false);
        assert_eq!(held.axis('w', 's'), -1);
        held.release_all();
        assert_eq!(held.axis('w', 's'), 0);
    }

    #[test]
    fn a_key_table_finds_only_what_it_lists() {
        let table = [(KeyCode::KeyW, 1), (KeyCode::KeyE, 2)];
        assert_eq!(bound(&table, KeyCode::KeyE), Some(2));
        assert_eq!(bound(&table, KeyCode::KeyQ), None);
    }

    #[test]
    fn a_stick_turns_by_time_and_gently_near_the_middle() {
        let turned = |right: f32, frames: u32| {
            let mut look = MouseLook::new(1.0);
            let stick = Stick { right, up: 0.0 };
            let frame = Duration::from_secs(1) / frames;
            (0..frames).for_each(|_| look.turned(stick, 180.0, frame));
            look.pending().0
        };
        assert!((turned(1.0, 60) - 18_000).abs() <= 1);
        assert!((turned(1.0, 144) - turned(1.0, 60)).abs() <= 1);
        assert!((turned(-0.5, 60) + 4_500).abs() <= 1);
    }

    #[test]
    fn mouse_look_keeps_the_fraction_and_splits_a_huge_turn() {
        let mut look = MouseLook::new(0.1);
        look.moved(3.0, 0.0);
        assert_eq!(look.take(), Some((1, 0)));
        assert_eq!(look.take(), None);
        look.moved(1.0, 0.0);
        assert_eq!(look.take(), Some((1, 0)));
        look.configure(1.0, true);
        look.moved(8_000.0, 1.0);
        assert_eq!(look.take(), Some((36_000, 5)));
        assert_eq!(look.take(), Some((4_000, 0)));
    }
}
