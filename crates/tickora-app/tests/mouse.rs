use std::time::Duration;

use tickora_app::input::{MouseLook, WheelSteps};
use tickora_app::{
    Action, ButtonInput, Game, KeyInput, MouseButton, MouseScrollDelta, Options, Picture, Running,
    Stage, session,
};
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::Sim;
use tickora_render::{PerspectiveCamera, Rotator, Scene3};

const FRAME: Duration = Duration::from_millis(20);
const WIDE_OPEN: i32 = 9_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Hold(bool),
    Pull(i32),
    Push,
    Reach(i32),
}

impl InputCodec for Command {
    fn encode(&self, out: &mut Vec<u8>) {
        let (kind, value) = match *self {
            Command::Hold(on) => (0, i32::from(on)),
            Command::Pull(by) => (1, by),
            Command::Push => (2, 0),
            Command::Reach(by) => (3, by),
        };
        out.push(kind);
        out.extend(value.to_le_bytes());
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let (kind, value) = bytes.split_first()?;
        let value = i32::from_le_bytes(value.try_into().ok()?);
        Some(match kind {
            0 => Command::Hold(value != 0),
            1 => Command::Pull(value),
            2 => Command::Push,
            3 => Command::Reach(value),
            _ => return None,
        })
    }
}

#[derive(Default)]
struct Door {
    held: bool,
    angle: i32,
    reach: i32,
}

impl Sim for Door {
    type Input = Command;

    fn step(&mut self, _: u64, inputs: &[InputEvent<Command>], _: &mut Rng) {
        for event in inputs {
            match event.input {
                Command::Hold(on) => self.held = on,
                Command::Pull(by) if self.held => {
                    self.angle = (self.angle + by).clamp(0, WIDE_OPEN);
                }
                Command::Pull(_) => {}
                Command::Push => self.angle = WIDE_OPEN,
                Command::Reach(by) => self.reach += by,
            }
        }
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        hasher.write_u64(u64::from(self.held));
        hasher.write_u64(self.angle as u64);
        hasher.write_u64(self.reach as u64);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        parts.put("door", &(self.held, self.angle, self.reach))
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        (self.held, self.angle, self.reach) = parts.take("door")?;
        Ok(())
    }
}

struct Hall {
    stage: Stage<Door>,
    pull: MouseLook,
    wheel: WheelSteps,
    queue: Vec<Command>,
}

impl Game for Hall {
    type Sim = Door;

    const NAME: &'static str = "hall";
    const TITLE: &'static str = "Hall";

    fn sim(_: u64) -> Door {
        Door::default()
    }

    fn new(seed: u64, _: &Options) -> Self {
        Hall {
            stage: Stage::new(Door::default(), seed),
            pull: MouseLook::new(1.0),
            wheel: WheelSteps::new(20.0),
            queue: Vec::new(),
        }
    }

    fn stage(&self) -> &Stage<Door> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Door> {
        &mut self.stage
    }

    fn key(&mut self, _: KeyInput) -> Action {
        Action::Stay
    }

    fn button(&mut self, input: ButtonInput) -> Action {
        match (input.button, input.pressed) {
            (MouseButton::Left, on) => self.queue.push(Command::Hold(on)),
            (MouseButton::Right, false) => self.queue.push(Command::Push),
            _ => {}
        }
        Action::Stay
    }

    fn wheel(&mut self, turn: MouseScrollDelta) {
        self.wheel.turned(turn);
    }

    fn mouse(&mut self, dx: f64, dy: f64) {
        self.pull.moved(dx, dy);
    }

    fn tick(&mut self) -> bool {
        let mut commands = std::mem::take(&mut self.queue);
        commands.extend(self.pull.take().map(|(by, _)| Command::Pull(by)));
        commands.extend(self.wheel.take().map(|(_, up)| Command::Reach(up)));
        self.stage.step(commands);
        false
    }

    fn draw(&self, _: u32, _: u32) -> Picture {
        let ahead = Rotator::new(0.0, 0.0, 0.0);
        let camera = PerspectiveCamera::new([0.0; 3], ahead, 80.0).unwrap();
        Picture::new(Scene3::new(camera), Vec::new())
    }
}

fn playing() -> Running<Hall> {
    let mut running = Running::<Hall>::start(1, &Options::default()).unwrap();
    running.focus(true);
    running.hold_mouse(true);
    running
}

fn send(running: &mut Running<Hall>, button: MouseButton, pressed: bool) {
    running.button(ButtonInput { button, pressed });
    running.frame(FRAME);
}

fn drag(running: &mut Running<Hall>, counts: f64) {
    running.mouse(counts, 0.0);
    running.frame(FRAME);
}

fn angle(running: &Running<Hall>) -> i32 {
    running.game().stage().sim().angle
}

#[test]
fn a_door_is_held_dragged_let_go_and_the_recording_replays_the_same() {
    let folder = std::env::temp_dir().join(format!("tickora-mouse-{}", std::process::id()));
    let path = folder.join("1.tkil");
    let mut running = playing();
    running.game_mut().stage_mut().record_to(path.clone());
    drag(&mut running, 100.0);
    assert_eq!(angle(&running), 0);
    send(&mut running, MouseButton::Left, true);
    drag(&mut running, 100.0);
    drag(&mut running, 100.0);
    assert_eq!(angle(&running), 1_000);
    send(&mut running, MouseButton::Left, false);
    drag(&mut running, 100.0);
    assert_eq!(angle(&running), 1_000);
    running.wheel(MouseScrollDelta::LineDelta(0.0, 3.0));
    send(&mut running, MouseButton::Right, true);
    assert_eq!(angle(&running), 1_000);
    send(&mut running, MouseButton::Right, false);
    assert_eq!(angle(&running), WIDE_OPEN);
    assert_eq!(running.game().stage().sim().reach, 3);

    let played = running.game().stage().summary();
    drop(running);
    let (log, saved) = session::load::<Command>(&path).unwrap();
    assert_eq!(saved, played);
    let runner = session::replay(Door::default(), &log, saved.seed, saved.ticks);
    assert_eq!(runner.state_hash(), played.state_hash);
    assert_eq!(runner.replay_hash().hash, played.replay_hash);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn losing_the_focus_lets_go_once_and_a_late_release_is_not_heard_again() {
    let mut running = playing();
    send(&mut running, MouseButton::Left, true);
    running.focus(false);
    assert_eq!(running.game().queue, [Command::Hold(false)]);
    running.button(ButtonInput {
        button: MouseButton::Left,
        pressed: false,
    });
    assert_eq!(running.game().queue, [Command::Hold(false)]);
}
