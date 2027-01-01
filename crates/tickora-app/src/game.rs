use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tickora_assets::AssetSet;
use tickora_audio::Levels;
use tickora_core::console::{Line, Word};
use tickora_core::debugging::{Values, Watched};
use tickora_core::input::InputCodec;
use tickora_core::sim::Sim;
use tickora_play::minds::{CreatureMind, Glance};
use tickora_render::{Display, Lines, PixelRect, Scene3, ViewMode};
use winit::event::{MouseButton, MouseScrollDelta};
use winit::keyboard::KeyCode;

use crate::bindings::Press;
use crate::console::{Console, Show};
use crate::font::Letters;
use crate::options::Options;
use crate::pad::{PadButton, PadInput};
use crate::sound::Sound;
use crate::stage::Stage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Stay,
    ReleaseMouse,
    TakeMouse,
    Quit,
}

#[derive(Clone, Copy, Debug)]
pub struct KeyInput {
    pub code: KeyCode,
    pub pressed: bool,
    pub repeat: bool,
    pub synthetic: bool,
}

impl KeyInput {
    pub fn is_fresh(&self) -> bool {
        !self.repeat && !self.synthetic
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonInput {
    pub button: MouseButton,
    pub pressed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preferences {
    pub fullscreen: bool,
    pub vsync: bool,
    pub frame_limit: u32,
    pub gain: f32,
    pub levels: Levels,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            fullscreen: false,
            vsync: true,
            frame_limit: 0,
            gain: 1.0,
            levels: Levels::FULL,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place<'a> {
    pub project: Option<&'a Path>,
    pub start: Option<&'a str>,
}

impl<'a> Place<'a> {
    pub fn named(start: &'a str) -> Place<'a> {
        Place {
            start: Some(start),
            ..Place::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoxesRun {
    pub ran: Vec<(String, String)>,
    pub waits: Vec<(String, String, u32)>,
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub scene: Scene3,
    pub overlay: Vec<PixelRect>,
    pub display: Display,
    pub view: ViewMode,
}

impl Picture {
    pub fn new(scene: Scene3, overlay: Vec<PixelRect>) -> Self {
        Picture {
            scene,
            overlay,
            display: Display::default(),
            view: ViewMode::Lit,
        }
    }
}

pub trait Game: Sized {
    type Sim: Sim<Input: InputCodec>;

    const NAME: &'static str;
    const TITLE: &'static str;
    const FOLDER: &'static str = Self::TITLE;
    const HELP: &'static str = "";
    const HAS_MENU: bool = false;
    const HAS_PROJECT: bool = false;
    const SESSIONS: &'static str = "sessions";

    fn sim(seed: u64) -> Self::Sim;

    fn sim_at(seed: u64, place: Place) -> Result<Self::Sim, String> {
        match place.start {
            None => Ok(Self::sim(seed)),
            Some(start) => Err(format!("{} has no start named {start:?}", Self::NAME)),
        }
    }

    fn starts(_project: Option<&Path>) -> Vec<String> {
        Vec::new()
    }

    fn level(_place: Place) -> Option<Vec<u8>> {
        None
    }

    fn new(seed: u64, options: &Options) -> Self;

    fn change(&mut self, _place: Place) -> Result<(), String> {
        Err(format!("{} takes changes when it starts", Self::TITLE))
    }

    fn wear(_folder: &Path, _assets: &Arc<AssetSet>) -> bool {
        false
    }

    fn boxes_run(&mut self) -> BoxesRun {
        BoxesRun::default()
    }

    fn be_watched(&mut self, _by: Option<&Watched>) {}

    fn values(&self, _object: Option<&str>) -> Option<Values> {
        None
    }

    fn glance(_sim: &Self::Sim) -> Option<Glance> {
        None
    }

    fn minds(_sim: &Self::Sim) -> Option<Vec<CreatureMind>> {
        None
    }

    fn stage(&self) -> &Stage<Self::Sim>;

    fn stage_mut(&mut self) -> &mut Stage<Self::Sim>;

    fn key(&mut self, input: KeyInput) -> Action;

    fn tick(&mut self) -> bool;

    fn draw(&self, width: u32, height: u32) -> Picture;

    fn mouse(&mut self, _dx: f64, _dy: f64) {}

    fn pointer(&mut self, _x: f64, _y: f64) {}

    fn click(&mut self) -> Action {
        if self.stage().paused() {
            self.stage_mut().resume();
        }
        Action::TakeMouse
    }

    fn button(&mut self, input: ButtonInput) -> Action {
        if input.pressed && input.button == MouseButton::Left {
            self.click()
        } else {
            Action::Stay
        }
    }

    fn wheel(&mut self, _turn: MouseScrollDelta) {}

    fn pad(&mut self, input: PadInput) -> Action {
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

    fn unplugged(&mut self) {
        if !self.stage().never_pauses() {
            self.stage_mut().pause();
        }
    }

    fn focus(&mut self, focused: bool) -> bool {
        self.stage_mut().focus(focused)
    }

    fn running(&self) -> bool {
        self.stage().running()
    }

    fn wants_mouse(&self) -> bool {
        !self.stage().paused()
    }

    fn preferences(&self) -> Preferences {
        self.stage().preferences
    }

    fn elapsed(&mut self, _elapsed: Duration) {}

    fn sound() -> Option<Sound<Self::Sim>> {
        None
    }

    fn keep_progress(&mut self) -> String {
        "Nothing more was saved.".to_string()
    }

    fn is_loading(&self) -> bool {
        false
    }

    fn preload(&self, _scene: &mut Scene3) {}

    fn letters(&self) -> Letters {
        Letters::default()
    }

    fn opens_console(&self, press: Press) -> bool {
        press == Press::Key(KeyCode::Backquote)
    }

    fn console_words(&self) -> Vec<Word> {
        Vec::new()
    }

    fn console_follows(&self, _before: &[String]) -> Vec<String> {
        Vec::new()
    }

    fn console_line(&mut self, line: Line) -> Result<String, String> {
        Err(format!(
            "there is no command {:?}; help lists them",
            line.text()
        ))
    }

    fn console_answers(&mut self) -> Vec<Result<String, String>> {
        Vec::new()
    }

    fn console_lines(&self, _show: Show) -> Vec<Lines> {
        Vec::new()
    }

    fn mistakes(&self) -> Vec<String> {
        Vec::new()
    }

    fn replay_lines(_start: &Self::Sim, _end: &Self::Sim) -> Vec<String> {
        Vec::new()
    }
}

pub fn menu_key(button: PadButton, playing: bool) -> Option<KeyCode> {
    if button == PadButton::Start {
        return Some(KeyCode::Escape);
    }
    if playing {
        return None;
    }
    match button {
        PadButton::Up => Some(KeyCode::ArrowUp),
        PadButton::Down => Some(KeyCode::ArrowDown),
        PadButton::Left => Some(KeyCode::ArrowLeft),
        PadButton::Right => Some(KeyCode::ArrowRight),
        PadButton::South => Some(KeyCode::Enter),
        PadButton::East => Some(KeyCode::Escape),
        _ => None,
    }
}

pub fn advance<G: Game>(game: &mut G, elapsed: Duration, on_tick: impl FnMut(&G::Sim, bool)) {
    advance_timed_by(&mut Console::default(), None, game, elapsed, on_tick);
}

pub(crate) fn advance_timed_by<G: Game>(
    console: &mut Console,
    watched: Option<&Watched>,
    game: &mut G,
    elapsed: Duration,
    mut on_tick: impl FnMut(&G::Sim, bool),
) {
    game.elapsed(elapsed);
    let stands = || watched.is_some_and(|by| by.borrow().stands());
    if !game.running() || stands() {
        return;
    }
    let mut tick = |game: &mut G| {
        if let Some(by) = watched {
            game.be_watched(Some(by));
            by.borrow_mut().begin_tick();
        }
        let restarted = game.tick();
        if let Some(by) = watched {
            by.borrow_mut().end_tick();
        }
        on_tick(game.stage().sim(), restarted);
    };
    let elapsed = game.stage_mut().played_for(elapsed);
    if game.is_loading() {
        if game.stage_mut().has_shown_the_dark(elapsed) {
            tick(game);
            game.stage_mut().has_loaded();
        }
        return;
    }
    let due = game.stage_mut().ticks_due(console.played(elapsed));
    for _ in 0..due.saturating_add(console.take_steps()) {
        tick(game);
        if game.is_loading() || stands() {
            break;
        }
    }
}
