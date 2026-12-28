use std::cell::RefCell;
use std::path::Path;

use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::Sim;
use tickora_render::{PerspectiveCamera, Rotator, Scene3};
use winit::event::MouseScrollDelta;

use crate::game::{Action, ButtonInput, Game, KeyInput, Picture, Place, menu_key};
use crate::input::WheelSteps;
use crate::options::Options;
use crate::pad::PadInput;
use crate::stage::Stage;

thread_local! {
    pub static CELLAR: RefCell<String> = const { RefCell::new(String::new()) };
}

pub const BREAKS: &str = "it breaks";

#[derive(Debug, PartialEq)]
pub struct Steps(pub usize);

pub struct Push;

impl InputCodec for Push {
    fn encode(&self, _: &mut Vec<u8>) {}

    fn decode(bytes: &[u8]) -> Option<Self> {
        bytes.is_empty().then_some(Push)
    }
}

impl Sim for Steps {
    type Input = Push;

    fn step(&mut self, _: u64, _: &[InputEvent<Push>], _: &mut Rng) {
        let breaks = CELLAR.with_borrow(|text| text == BREAKS);
        assert!(!breaks, "the floor gave way");
        self.0 += 1;
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.0 as u64);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        parts.put("steps", &(self.0 as u64))
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.0 = parts.take::<u64>("steps")? as usize;
        Ok(())
    }
}

pub struct Toy {
    pub stage: Stage<Steps>,
    pub turned: f64,
    pub pauses_itself: bool,
    pub buttons: Vec<ButtonInput>,
    pub wheel: WheelSteps,
    pub pads: Vec<PadInput>,
    pub paints: fn(u64, &mut Scene3),
    pub loads_after: Option<u64>,
}

impl Game for Toy {
    type Sim = Steps;

    const NAME: &'static str = "toy";
    const TITLE: &'static str = "Toy";

    fn sim(_: u64) -> Steps {
        Steps(0)
    }

    fn sim_at(_: u64, place: Place) -> Result<Steps, String> {
        match place.start {
            None | Some("deaf") => Ok(Steps(0)),
            Some("cellar") => Ok(Steps(CELLAR.with_borrow(String::len))),
            Some(other) => Err(format!("{other} is broken")),
        }
    }

    fn starts(_: Option<&Path>) -> Vec<String> {
        ["cellar", "deaf", "torn", " odd"]
            .map(str::to_string)
            .to_vec()
    }

    fn level(place: Place) -> Option<Vec<u8>> {
        place
            .start
            .map(|_| CELLAR.with_borrow(|text| text.as_bytes().to_vec()))
    }

    fn new(seed: u64, options: &Options) -> Self {
        let start = options.start.as_deref();
        let mut stage = Stage::new(Self::sim_at(seed, options.place()).unwrap(), seed);
        if start == Some("cellar") {
            stage = stage.started_at("cellar");
        }
        Toy {
            stage,
            turned: 0.0,
            pauses_itself: false,
            buttons: Vec::new(),
            wheel: WheelSteps::new(20.0),
            pads: Vec::new(),
            paints: |_, _| {},
            loads_after: None,
        }
    }

    fn stage(&self) -> &Stage<Steps> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Steps> {
        &mut self.stage
    }

    fn key(&mut self, input: KeyInput) -> Action {
        self.stage.escape(input).unwrap_or(Action::Quit)
    }

    fn button(&mut self, input: ButtonInput) -> Action {
        self.buttons.push(input);
        if input.pressed {
            self.click()
        } else {
            Action::Stay
        }
    }

    fn pad(&mut self, input: PadInput) -> Action {
        self.pads.push(input);
        match menu_key(input.button, self.running()) {
            Some(code) => self.key(KeyInput {
                code,
                pressed: input.pressed,
                repeat: false,
                synthetic: false,
            }),
            None => Action::Stay,
        }
    }

    fn wheel(&mut self, turn: MouseScrollDelta) {
        self.wheel.turned(turn);
    }

    fn mouse(&mut self, dx: f64, _: f64) {
        self.turned += dx;
    }

    fn tick(&mut self) -> bool {
        self.stage.step([]);
        if self.pauses_itself {
            self.stage.pause();
        }
        false
    }

    fn is_loading(&self) -> bool {
        self.loads_after == Some(self.stage.ticks())
    }

    fn draw(&self, _: u32, _: u32) -> Picture {
        let ahead = Rotator::new(0.0, 0.0, 0.0);
        let camera = PerspectiveCamera::new([0.0; 3], ahead, 80.0).unwrap();
        let mut scene = Scene3::new(camera);
        (self.paints)(self.stage.ticks(), &mut scene);
        Picture::new(scene, Vec::new())
    }

    fn preload(&self, scene: &mut Scene3) {
        scene.ambient = [1.0; 3];
    }
}
