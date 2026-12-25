use std::time::Duration;

use tickora_app::canvas::Canvas;
use tickora_app::input::{Held, MouseLook, bound};
use tickora_app::paint::{DIM, Metrics, TEXT, centred, faded};
use tickora_app::saves::Kept;
use tickora_app::{Action, Game, KeyCode, KeyInput, Options, Picture, Saves, Sound, Stage, font};
use tickora_core::noise::Location;
use tickora_mcp::Playable;
use tickora_play::Mover;
use tickora_project::Saving;

use crate::cellar::{Cellar, Wanted};
use crate::command::Command;
use crate::layout::EXIT;
use crate::parts::{Outcome, Player};
use crate::pause::{BY_HAND, CHECKPOINT, Pause, Pick, SAVES};
use crate::tuning::{TICKS_PER_SECOND, WALKER};
use crate::{level, look};

const A_WAY_OUT: &str = "Get out through the hatch.";
const A_CREATURE: &str = "It can hear you.";
const SAVED: &str = "Saved.";
const SAVING: &str = "Saving...";
const NOTICE_TICKS: u64 = 3 * TICKS_PER_SECOND as u64;
const OPENING_TICKS: u64 = 6 * TICKS_PER_SECOND as u64;

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Forward,
    Back,
    Left,
    Right,
    Run,
    Lamp,
    Use,
    Restart,
}

const KEYS: [(KeyCode, Key); 8] = [
    (KeyCode::KeyW, Key::Forward),
    (KeyCode::KeyS, Key::Back),
    (KeyCode::KeyA, Key::Left),
    (KeyCode::KeyD, Key::Right),
    (KeyCode::ShiftLeft, Key::Run),
    (KeyCode::KeyF, Key::Lamp),
    (KeyCode::KeyE, Key::Use),
    (KeyCode::KeyR, Key::Restart),
];

type Places = ([f64; 3], Option<[f64; 3]>);

pub struct Window {
    stage: Stage<Cellar>,
    held: Held<Key>,
    look: MouseLook,
    walking: (i8, i8),
    running: bool,
    pressed: Vec<Command>,
    before: Places,
    began: u64,
    saves: Option<Saves>,
    pause: Pause,
    pointer: f64,
    notice: Option<(String, u64)>,
    loaded: bool,
}

impl Game for Window {
    type Sim = Cellar;

    const NAME: &'static str = "starter-game";
    const TITLE: &'static str = "Starter Game";
    const HELP: &'static str =
        "\nKeys: WASD walk, Shift run, F lamp, E use, R start again, Esc pause.";

    fn sim(seed: u64) -> Cellar {
        Cellar::start(seed)
    }

    fn starts() -> Vec<String> {
        level::names()
    }

    fn level(start: Option<&str>) -> Option<Vec<u8>> {
        level::saved_with(start)
    }

    fn sim_at(seed: u64, start: Option<&str>) -> Result<Cellar, String> {
        Cellar::at(seed, start)
    }

    fn new(seed: u64, options: &Options) -> Self {
        let start = options.start.as_deref();
        let cellar = Cellar::at(seed, start).unwrap_or_else(|error| panic!("{error}"));
        let mut stage = Stage::new(cellar, seed);
        if let Some(start) = start {
            stage = stage.started_at(start);
        }
        Window {
            before: places(stage.sim()),
            stage,
            held: Held::default(),
            look: MouseLook::new(options.sensitivity.unwrap_or(1.0)),
            walking: (0, 0),
            running: false,
            pressed: Vec::new(),
            began: 0,
            saves: options
                .data
                .as_deref()
                .map(|data| Saves::new(data, Self::NAME)),
            pause: Pause::default(),
            pointer: 0.0,
            notice: None,
            loaded: false,
        }
        .with_saves()
    }

    fn stage(&self) -> &Stage<Cellar> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Cellar> {
        &mut self.stage
    }

    fn key(&mut self, input: KeyInput) -> Action {
        if input.code == KeyCode::Escape && self.stage.paused() {
            if input.pressed && input.is_fresh() && !self.pause.back() {
                return self.go_on();
            }
            return Action::Stay;
        }
        if let Some(action) = self.stage.escape(input) {
            self.pause.open(self.kept());
            return action;
        }
        if self.stage.paused() && input.pressed {
            let (saving, playing) = self.menu();
            let pick = self.pause.key(input.code, saving, playing);
            return pick.map_or(Action::Stay, |pick| self.picked(pick));
        }
        let Some(key) = bound(&KEYS, input.code) else {
            return Action::Stay;
        };
        self.held.set(key, input.pressed);
        if input.pressed && input.is_fresh() {
            self.pressed.extend(match key {
                Key::Lamp => Some(Command::Lamp),
                Key::Use => Some(Command::Use),
                Key::Restart => Some(Command::Restart),
                _ => None,
            });
        }
        Action::Stay
    }

    fn pointer(&mut self, _x: f64, y: f64) {
        self.pointer = y;
        if self.stage.paused() {
            let (saving, playing) = self.menu();
            self.pause.point(y, self.stage.size(), saving, playing);
        }
    }

    fn click(&mut self) -> Action {
        if !self.stage.paused() {
            return Action::TakeMouse;
        }
        let (saving, playing) = self.menu();
        let size = self.stage.size();
        let pick = self.pause.click(self.pointer, size, saving, playing);
        pick.map_or(Action::Stay, |pick| self.picked(pick))
    }

    fn mouse(&mut self, dx: f64, dy: f64) {
        self.look.moved(dx, dy);
    }

    fn focus(&mut self, focused: bool) -> bool {
        self.held.release_all();
        if !focused && !self.stage.paused() {
            self.pause.open(self.kept());
        }
        self.stage.focus(focused)
    }

    fn elapsed(&mut self, _: Duration) {
        let written = self.saves.as_mut().map(Saves::written);
        for one in written.unwrap_or_default() {
            self.say_saved(one.result);
        }
    }

    fn tick(&mut self) -> bool {
        let mut commands = std::mem::take(&mut self.pressed);
        let restarted = commands.contains(&Command::Restart);
        if restarted {
            (self.walking, self.running) = ((0, 0), false);
            self.began = self.stage.ticks();
        }
        let walking = (
            self.held.axis(Key::Forward, Key::Back),
            self.held.axis(Key::Right, Key::Left),
        );
        if walking != self.walking {
            self.walking = walking;
            let (forward, right) = walking;
            commands.push(Command::Move { forward, right });
        }
        let running = self.held.is_down(Key::Run);
        if running != self.running {
            self.running = running;
            commands.push(Command::Run(running));
        }
        if let Some((yaw, pitch)) = self.look.take() {
            commands.push(Command::Look { yaw, pitch });
        }
        self.before = places(self.stage.sim());
        self.stage.step(commands);
        if restarted {
            self.before = places(self.stage.sim());
        }
        self.save_what_is_wanted();
        std::mem::take(&mut self.loaded) || restarted
    }

    fn draw(&self, width: u32, height: u32) -> Picture {
        let cellar = self.stage.sim();
        let (player, creature) = places(cellar);
        let part = self.stage.alpha();
        let mut eye = look::eye(cellar);
        eye.at = look::between(self.before.0, player, part);
        let creature = self.before.1.zip(creature);
        eye.creature = creature.map(|(before, now)| look::between(before, now, part));
        if cellar.outcome() == Outcome::Playing {
            let (yaw, pitch) = self.look.pending();
            let most = look::degrees(WALKER.max_pitch);
            eye.yaw += look::degrees(yaw);
            eye.pitch = (eye.pitch + look::degrees(pitch)).clamp(-most, most);
        }
        let mut canvas = Canvas::new(width, height);
        self.write(&mut canvas);
        Picture::new(look::scene(cellar, self.stage.ticks(), eye), canvas.rects)
    }

    fn sound() -> Option<Sound<Cellar>> {
        Some(Sound {
            mixer: Cellar::mixer(),
            render: Cellar::sound,
        })
    }
}

impl Window {
    fn with_saves(mut self) -> Self {
        self.pause.open(self.kept());
        self
    }

    fn kept(&self) -> Vec<Kept> {
        let saves = self.saves.as_ref();
        saves.map_or(Vec::new(), |saves| saves.kept(&SAVES))
    }

    fn menu(&self) -> (Saving, bool) {
        let cellar = self.stage.sim();
        let playing = cellar.outcome() == Outcome::Playing;
        (cellar.plan().saving, playing)
    }

    pub fn said(&self) -> Option<&str> {
        let playing = self.notice.as_ref().map(|(said, _)| said.as_str());
        let paused = self.pause.notice.as_deref();
        if self.stage.paused() { paused } else { playing }
    }

    pub fn offers(&self) -> Vec<Pick> {
        let (saving, playing) = self.menu();
        self.pause.offers(saving, playing)
    }

    fn go_on(&mut self) -> Action {
        self.stage.resume();
        Action::TakeMouse
    }

    fn picked(&mut self, pick: Pick) -> Action {
        match pick {
            Pick::Continue => return self.go_on(),
            Pick::Quit => return Action::Quit,
            Pick::Load => self.pause.show_saves(),
            Pick::Back => {
                self.pause.back();
            }
            Pick::Save => {
                let said = self.save(BY_HAND).err();
                self.pause.notice = Some(said.unwrap_or(SAVING.to_string()));
            }
            Pick::Open(name) => match self.load(&name) {
                Ok(()) => return self.go_on(),
                Err(reason) => self.pause.notice = Some(reason),
            },
        }
        Action::Stay
    }

    fn save(&mut self, name: &str) -> Result<(), String> {
        let saves = self
            .saves
            .as_mut()
            .ok_or("There is no folder to save in.")?;
        let save = self.stage.to_save(Self::NAME);
        saves.write_behind(name, save.map_err(|error| error.to_string())?);
        Ok(())
    }

    fn save_what_is_wanted(&mut self) {
        let names = self.stage.sim().wanted_saves().iter();
        let names: Vec<&str> = names
            .map(|wanted| match wanted {
                Wanted::ByHand => BY_HAND,
                Wanted::Checkpoint => CHECKPOINT,
            })
            .collect();
        for name in names {
            if let Err(reason) = self.save(name) {
                self.say_saved(Err(reason));
            }
        }
    }

    fn say_saved(&mut self, result: Result<(), String>) {
        let said = match result {
            Ok(()) => SAVED.to_string(),
            Err(reason) => format!("Not saved: {reason}"),
        };
        if self.stage.paused() {
            self.pause.keep(self.kept());
            self.pause.notice = Some(said);
        } else {
            self.notice = Some((said, self.stage.ticks()));
        }
    }

    fn load(&mut self, name: &str) -> Result<(), String> {
        let saves = self
            .saves
            .as_mut()
            .ok_or("There is no folder with saves.")?;
        let save = saves.read_the_newest(name)?;
        let cellar = Cellar::at(save.seed, save.start.as_deref())?;
        let loaded = self.stage.load(cellar, &save);
        loaded.map_err(|error| format!("{name}: {error}"))?;
        let cellar = self.stage.sim();
        let mover = cellar.player::<Mover>();
        (self.walking, self.running) = ((mover.forward, mover.right), mover.running);
        self.before = places(cellar);
        self.held.release_all();
        self.look.take();
        self.pressed.clear();
        self.notice = None;
        self.began = 0;
        self.loaded = true;
        Ok(())
    }

    fn write(&self, canvas: &mut Canvas) {
        let cellar = self.stage.sim();
        let body = font::face(Metrics::new(canvas.width, canvas.height).body);
        let height = canvas.height as i32;
        if !self.running() {
            let (saving, playing) = self.menu();
            self.pause.draw(canvas, saving, playing);
            return;
        }
        words(canvas, cellar, self.stage.ticks(), self.began);
        if cellar.outcome() != Outcome::Playing {
            return;
        }
        if let Some((said, at)) = &self.notice {
            let since = self.stage.ticks().saturating_sub(*at);
            if since < NOTICE_TICKS {
                let left = (NOTICE_TICKS - since) as f64 / f64::from(TICKS_PER_SECOND);
                centred(canvas, body, said, height / 10, 0, faded(TEXT, left));
            }
        }
    }
}

pub fn words(canvas: &mut Canvas, cellar: &Cellar, tick: u64, began: u64) {
    let metrics = Metrics::new(canvas.width, canvas.height);
    let (heading, body) = (font::face(metrics.heading), font::face(metrics.body));
    let height = canvas.height as i32;
    let line = body.line as i32;
    let ended = cellar.player::<Player>();
    let ending = match ended.outcome {
        Outcome::Playing => None,
        Outcome::Escaped => Some("You are out."),
        Outcome::Caught => Some("It found you."),
    };
    if let Some(ending) = ending {
        let shown = f64::from(ended.ended_ticks) / f64::from(2 * TICKS_PER_SECOND);
        canvas.veil(faded([0, 0, 0, 215], shown));
        centred(
            canvas,
            heading,
            ending,
            height * 2 / 5,
            0,
            faded(TEXT, shown),
        );
        let again = "R to start again";
        centred(canvas, body, again, height * 3 / 5, 0, faded(DIM, shown));
        let menu = "Esc for the menu";
        centred(
            canvas,
            body,
            menu,
            height * 3 / 5 + line,
            0,
            faded(DIM, shown),
        );
        return;
    }
    if let Some(action) = cellar.action() {
        let prompt = action.prompt();
        let (text, color) = if prompt.usable {
            (format!("E  {}", prompt.text), TEXT)
        } else {
            (prompt.text.to_string(), DIM)
        };
        centred(canvas, body, &text, height * 3 / 5, 0, color);
    }
    let since = tick.saturating_sub(began);
    if since < OPENING_TICKS {
        let left = (OPENING_TICKS - since) as f64 / f64::from(TICKS_PER_SECOND);
        let exit = (!cellar.grid().marked(EXIT).is_empty()).then_some(A_WAY_OUT);
        let creature = cellar.creature::<Location>().map(|_| A_CREATURE);
        for (row, text) in (0..).zip(exit.into_iter().chain(creature)) {
            let y = height * 3 / 4 + row * line;
            centred(canvas, body, text, y, 0, faded(TEXT, left));
        }
    }
}

fn places(cellar: &Cellar) -> Places {
    (
        look::place(&cellar.eye()),
        cellar.creature().map(look::place),
    )
}
