use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use tickora_app::{
    Action, ButtonInput, Game, KeyCode, KeyInput, MouseButton, MouseScrollDelta, Options,
    PadButton, PadInput, Picture, Place, Sound, Stage,
};
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::Sim;
use tickora_project::{Hundredths, Kinds, Level};
use tickora_render::{PerspectiveCamera, PixelRect, Rotator, Scene3};

pub static ASKED_FOR_SOUND: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Walk(i8),
    Turn(i32),
    Break,
}

impl InputCodec for Does {
    fn encode(&self, bytes: &mut Vec<u8>) {
        let (kind, value) = match *self {
            Does::Walk(way) => (0, i32::from(way)),
            Does::Turn(by) => (1, by),
            Does::Break => (2, 0),
        };
        bytes.push(kind);
        bytes.extend(value.to_le_bytes());
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let (kind, value) = bytes.split_first()?;
        let value = i32::from_le_bytes(value.try_into().ok()?);
        match kind {
            0 => Some(Does::Walk(value.try_into().ok()?)),
            1 => Some(Does::Turn(value)),
            2 => Some(Does::Break),
            _ => None,
        }
    }
}

pub const SLOW: i16 = 7_777;
pub const STUCK: i16 = 6_666;
pub const CRUMBLES: i16 = 5_555;
pub const CRUMBLES_AT_TICK: u64 = 30;
pub const CRUMBLING: &str = "the floor\ncrumbles";

pub struct Hall {
    pub at: i64,
    pub facing: i64,
    way: i8,
}

impl Sim for Hall {
    type Input = Does;

    fn step(&mut self, tick: u64, events: &[InputEvent<Does>], _: &mut Rng) {
        while self.at == Hundredths::whole(STUCK).count() {
            std::thread::sleep(Duration::from_millis(20));
        }
        if self.at == Hundredths::whole(SLOW).count() {
            std::thread::sleep(Duration::from_millis(2));
        }
        if self.at == Hundredths::whole(CRUMBLES).count() && tick == CRUMBLES_AT_TICK {
            self.facing += 1;
            panic!("{CRUMBLING}");
        }
        for event in events {
            match event.input {
                Does::Walk(way) => self.way = way,
                Does::Turn(by) => self.facing += i64::from(by),
                Does::Break => panic!("the floor gave way"),
            }
        }
        self.at += i64::from(self.way);
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        for part in [self.at, self.facing, i64::from(self.way)] {
            hasher.write_u64(part as u64);
        }
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        parts.put("hall", &(self.at, self.facing, self.way))
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        (self.at, self.facing, self.way) = parts.take("hall")?;
        Ok(())
    }
}

pub struct Walker {
    stage: Stage<Hall>,
    pushed: bool,
    next: Vec<Does>,
    pointer: (f64, f64),
}

pub fn points_at((x, y): (f64, f64)) -> Does {
    Does::Turn(x as i32 * 10_000 + y as i32)
}

pub const RIGHT_DOWN: Does = Does::Turn(100);
pub const RIGHT_UP: Does = Does::Turn(-30);
pub const NOTCH: i32 = 1_000;

fn file(place: Place) -> Option<Vec<u8>> {
    let file = tickora_project::level_file(place.start?);
    std::fs::read(place.project?.join(file)).ok()
}

impl Game for Walker {
    type Sim = Hall;

    const NAME: &'static str = "walker";
    const TITLE: &'static str = "Walker";
    const HAS_PROJECT: bool = true;

    fn sim(_: u64) -> Hall {
        unreachable!("the editor always names a level")
    }

    fn sim_at(_: u64, place: Place) -> Result<Hall, String> {
        let bytes = file(place).ok_or("there is no such level")?;
        let level = Level::read(&Kinds::engine(), &bytes).map_err(|error| error.to_string())?;
        let mut starts = level.objects().filter(|object| object.kind() == "start");
        let start = starts.next().ok_or("the level has no start")?;
        assert!(start.at[1] < Hundredths::whole(9_000), "too far away");
        Ok(Hall {
            at: start.at[0].count(),
            facing: 0,
            way: 0,
        })
    }

    fn starts(project: Option<&Path>) -> Vec<String> {
        let names = project.map(tickora_project::level_names);
        names.and_then(Result::ok).unwrap_or_default()
    }

    fn level(place: Place) -> Option<Vec<u8>> {
        file(place)
    }

    fn new(seed: u64, options: &Options) -> Self {
        let sim = Self::sim_at(seed, options.place()).expect("the level was checked");
        let stage = Stage::new(sim, seed);
        Walker {
            stage: match &options.start {
                Some(start) => stage.started_at(start),
                None => stage,
            },
            pushed: false,
            next: Vec::new(),
            pointer: (0.0, 0.0),
        }
    }

    fn stage(&self) -> &Stage<Hall> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Hall> {
        &mut self.stage
    }

    fn key(&mut self, input: KeyInput) -> Action {
        if let Some(action) = self.stage.escape(input) {
            return action;
        }
        match input.code {
            KeyCode::KeyW if !input.repeat => self.next.push(Does::Walk(input.pressed.into())),
            KeyCode::KeyB if input.pressed => self.next.push(Does::Break),
            KeyCode::KeyP if input.pressed => self.next.push(points_at(self.pointer)),
            KeyCode::KeyN if input.pressed => panic!("no key for {}", 7),
            KeyCode::KeyQ if input.pressed => return Action::Quit,
            KeyCode::KeyM if input.pressed => return Action::ReleaseMouse,
            _ => {}
        }
        Action::Stay
    }

    fn pointer(&mut self, x: f64, y: f64) {
        self.pointer = (x, y);
    }

    fn mouse(&mut self, dx: f64, _: f64) {
        self.next.push(Does::Turn(dx as i32));
    }

    fn button(&mut self, input: ButtonInput) -> Action {
        match (input.button, input.pressed) {
            (MouseButton::Left, true) => return self.click(),
            (MouseButton::Right, true) => self.next.push(RIGHT_DOWN),
            (MouseButton::Right, false) => self.next.push(RIGHT_UP),
            _ => {}
        }
        Action::Stay
    }

    fn wheel(&mut self, turn: MouseScrollDelta) {
        if let MouseScrollDelta::LineDelta(_, up) = turn {
            self.next.push(Does::Turn(up as i32 * NOTCH));
        }
    }

    fn pad(&mut self, input: PadInput) -> Action {
        if input.button == PadButton::South {
            self.next.push(Does::Walk(input.pressed.into()));
        }
        Action::Stay
    }

    fn tick(&mut self) -> bool {
        let pushed = self.stage.sticks().walk.up > 0.5;
        if pushed != self.pushed {
            self.pushed = pushed;
            self.next.push(Does::Walk(if pushed { 2 } else { 0 }));
        }
        self.stage.step(std::mem::take(&mut self.next));
        false
    }

    fn draw(&self, width: u32, height: u32) -> Picture {
        let ahead = Rotator::new(0.0, 0.0, 0.0);
        let camera = PerspectiveCamera::new([0.0; 3], ahead, 80.0).unwrap();
        let all_green = PixelRect {
            x0: 0,
            y0: 0,
            x1: width,
            y1: height,
            color: [0, 255, 0, 255],
        };
        Picture::new(Scene3::new(camera), vec![all_green])
    }

    fn sound() -> Option<Sound<Hall>> {
        ASKED_FOR_SOUND.fetch_add(1, Ordering::Relaxed);
        None
    }
}
