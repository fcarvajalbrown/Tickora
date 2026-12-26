use std::path::{Path, PathBuf};
use std::time::Duration;

use tickora_app::bindings::{Act, FILE, Layout, Press};
use tickora_app::canvas::Canvas;
use tickora_app::controls_page::Said;
use tickora_app::game::menu_key;
use tickora_app::input::{Held, MouseLook};
use tickora_app::paint::{DIM, Metrics, TEXT, centred, faded};
use tickora_app::report::note;
use tickora_app::saves::{Kept, Written};
use tickora_app::{
    Action, ButtonInput, Controls, ControlsPage, Device, Game, KeyCode, KeyInput, MouseButton,
    MouseScrollDelta, Options, PadButton, PadInput, Picture, Place, Saves, Sound, Stage, font,
    store,
};
use tickora_core::noise::Location;
use tickora_mcp::Playable;
use tickora_play::Mover;
use tickora_project::Saving;

use crate::cellar::{Cellar, Wanted};
use crate::command::Command;
use crate::layout::EXIT;
use crate::page;
use crate::parts::{Outcome, Player};
use crate::pause::{BY_HAND, CHECKPOINT, Pause, Pick, SAVES};
use crate::tuning::{TICKS_PER_SECOND, WALKER};
use crate::{level, look};

const A_WAY_OUT: &str = "Get out through the hatch.";
const A_CREATURE: &str = "It can hear you.";
const SAVED: &str = "Saved.";
const SAVING: &str = "Saving...";
const FROM_BEFORE_A_CHANGE: &str =
    "This save is from before the level or the game was changed, so it cannot be loaded.";
const NOTICE_TICKS: u64 = 3 * TICKS_PER_SECOND as u64;
const LOADING: &str = "Loading";
const LIGHT_AGAIN_TICKS: u64 = TICKS_PER_SECOND as u64 / 2;
const OPENING_TICKS: u64 = 6 * TICKS_PER_SECOND as u64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Forward,
    Back,
    Left,
    Right,
    Run,
    Lamp,
    Use,
    Restart,
}

impl Act for Key {
    const ALL: &'static [Key] = &[
        Key::Forward,
        Key::Back,
        Key::Left,
        Key::Right,
        Key::Run,
        Key::Lamp,
        Key::Use,
        Key::Restart,
    ];
    const KEYS: &'static [(Key, Press)] = &[
        (Key::Forward, Press::Key(KeyCode::KeyW)),
        (Key::Back, Press::Key(KeyCode::KeyS)),
        (Key::Left, Press::Key(KeyCode::KeyA)),
        (Key::Right, Press::Key(KeyCode::KeyD)),
        (Key::Run, Press::Key(KeyCode::ShiftLeft)),
        (Key::Lamp, Press::Key(KeyCode::KeyF)),
        (Key::Use, Press::Key(KeyCode::KeyE)),
        (Key::Restart, Press::Key(KeyCode::KeyR)),
    ];
    const LAYOUTS: &'static [Layout<Key>] = &[
        (
            "Face buttons",
            &[
                (Key::Run, PadButton::LeftStick),
                (Key::Lamp, PadButton::West),
                (Key::Use, PadButton::South),
                (Key::Restart, PadButton::Select),
            ],
        ),
        (
            "Triggers",
            &[
                (Key::Run, PadButton::LeftTrigger),
                (Key::Lamp, PadButton::LeftShoulder),
                (Key::Use, PadButton::RightTrigger),
                (Key::Restart, PadButton::Select),
            ],
        ),
    ];

    fn name(self) -> &'static str {
        match self {
            Key::Forward => "forward",
            Key::Back => "back",
            Key::Left => "left",
            Key::Right => "right",
            Key::Run => "run",
            Key::Lamp => "lamp",
            Key::Use => "use",
            Key::Restart => "restart",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Key::Forward => "Walk forward",
            Key::Back => "Walk back",
            Key::Left => "Walk left",
            Key::Right => "Walk right",
            Key::Run => "Run",
            Key::Lamp => "Lamp",
            Key::Use => "Use",
            Key::Restart => "Start again",
        }
    }
}

pub struct Hints {
    pub act: String,
    pub again: String,
    pub menu: String,
    pub scrolled: usize,
}

impl Hints {
    fn new(controls: &Controls<Key>, device: Device) -> Hints {
        let menu = match device {
            Device::Keys => "Esc",
            Device::Pad(names) => PadButton::Start.shown(names),
        };
        Hints {
            act: controls.shown(Key::Use, device),
            again: controls.shown(Key::Restart, device),
            menu: menu.to_string(),
            scrolled: 0,
        }
    }
}

impl Default for Hints {
    fn default() -> Self {
        Hints::new(&Controls::default(), Device::Keys)
    }
}

type Positions = ([f64; 3], Option<[f64; 3]>);

pub struct Window {
    stage: Stage<Cellar>,
    project: Option<PathBuf>,
    held: Held<Press>,
    controls: Controls<Key>,
    controls_file: Option<PathBuf>,
    page: Option<ControlsPage>,
    look: MouseLook,
    walking: (i8, i8),
    lean: [i8; 2],
    running: bool,
    sprinting: bool,
    pressed: Vec<Command>,
    before: Positions,
    began: u64,
    arrived: Option<u64>,
    saves: Option<Saves>,
    uses_unsaved: Vec<(u64, u16)>,
    pause: Pause,
    pointer: f64,
    notice: Option<(String, u64)>,
    scrolled: usize,
    loaded: bool,
}

impl Game for Window {
    type Sim = Cellar;

    const NAME: &'static str = "starter-game";
    const TITLE: &'static str = "Starter Game";
    const HAS_PROJECT: bool = true;
    const HELP: &'static str = "\nKeys: WASD walk, Shift run, F lamp, E use, R start again, Esc pause.\nOr a controller. Esc, then Controls, changes them.";

    fn sim(seed: u64) -> Cellar {
        Cellar::start(seed)
    }

    fn starts(project: Option<&Path>) -> Vec<String> {
        level::names(project)
    }

    fn level(place: Place) -> Option<Vec<u8>> {
        level::saved_with(place)
    }

    fn sim_at(seed: u64, place: Place) -> Result<Cellar, String> {
        Cellar::at(seed, place)
    }

    fn new(seed: u64, options: &Options) -> Self {
        let start = options.start.as_deref();
        let cellar = Cellar::at(seed, options.place()).unwrap_or_else(|error| panic!("{error}"));
        let mut stage = Stage::new(cellar, seed);
        if let Some(start) = start {
            stage = stage.started_at(start);
        }
        let controls_file = options.data.as_deref().map(|data| data.join(FILE));
        let controls = controls_file.as_deref().map(store::load);
        let (controls, messages): (Controls<Key>, Vec<String>) = controls.unwrap_or_default();
        for message in messages {
            note(message);
        }
        Window {
            before: places(stage.sim()),
            stage,
            project: options.project.clone(),
            held: Held::default(),
            controls,
            controls_file,
            page: None,
            look: MouseLook::new(options.sensitivity.unwrap_or(1.0)),
            walking: (0, 0),
            lean: [0, 0],
            running: false,
            sprinting: false,
            pressed: Vec::new(),
            began: 0,
            arrived: None,
            saves: options
                .data
                .as_deref()
                .map(|data| Saves::new(data, Self::NAME)),
            uses_unsaved: Vec::new(),
            pause: Pause::default(),
            pointer: 0.0,
            notice: None,
            scrolled: 0,
            loaded: false,
        }
        .with_saves()
    }

    fn change(&mut self, place: Place) -> Result<(), String> {
        self.stage.sim_mut().change(place)?;
        self.project = place.project.map(Path::to_path_buf);
        Ok(())
    }

    fn stage(&self) -> &Stage<Cellar> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Cellar> {
        &mut self.stage
    }

    fn key(&mut self, input: KeyInput) -> Action {
        let fresh = input.pressed && input.is_fresh();
        let press = Press::Key(input.code);
        if self.page.is_some() {
            if fresh {
                self.on_the_page(press);
            }
            return Action::Stay;
        }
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
        if input.pressed && self.page_is_open() {
            match input.code {
                KeyCode::ArrowDown => self.scroll(1),
                KeyCode::ArrowUp => self.scroll(-1),
                _ => {}
            }
        }
        self.pressed(press, input.pressed, fresh);
        Action::Stay
    }

    fn wheel(&mut self, turn: MouseScrollDelta) {
        let down = match turn {
            MouseScrollDelta::LineDelta(_, y) => -f64::from(y),
            MouseScrollDelta::PixelDelta(at) => -at.y,
        };
        if self.running() && self.page_is_open() && down != 0.0 {
            self.scroll(if down > 0.0 { 1 } else { -1 });
        }
    }

    fn button(&mut self, input: ButtonInput) -> Action {
        let press = Press::Mouse(input.button);
        let left = input.pressed && input.button == MouseButton::Left;
        if self.page.as_ref().is_some_and(ControlsPage::is_waiting) {
            if input.pressed {
                self.on_the_page(press);
            }
            return Action::Stay;
        }
        if self.stage.grabbed() || !input.pressed {
            self.pressed(press, input.pressed, input.pressed);
        }
        if left { self.click() } else { Action::Stay }
    }

    fn pad(&mut self, input: PadInput) -> Action {
        let press = Press::Pad(input.button);
        if !input.pressed {
            self.held.release(press);
        }
        if let Some(page) = &self.page {
            if input.pressed && !(input.by_stick && page.is_waiting()) {
                self.on_the_page(press);
            }
            return Action::Stay;
        }
        if let Some(code) = menu_key(input.button, self.running()) {
            return self.key(KeyInput {
                code,
                pressed: input.pressed,
                repeat: false,
                synthetic: false,
            });
        }
        if input.pressed && self.running() {
            self.pressed(press, true, true);
        }
        Action::Stay
    }

    fn unplugged(&mut self) {
        if !self.stage.never_pauses() {
            self.stage.pause();
            self.pause.open(self.kept());
        }
    }

    fn pointer(&mut self, _x: f64, y: f64) {
        self.pointer = y;
        if let Some(page) = &mut self.page {
            page.point::<Key>(y, self.stage.size());
        } else if self.stage.paused() {
            let (saving, playing) = self.menu();
            self.pause.point(y, self.stage.size(), saving, playing);
        }
    }

    fn click(&mut self) -> Action {
        if !self.stage.paused() {
            return Action::TakeMouse;
        }
        let size = self.stage.size();
        if let Some(page) = &mut self.page {
            let said = page.click(self.pointer, size, &mut self.controls);
            self.after_the_page(said);
            return Action::Stay;
        }
        let (saving, playing) = self.menu();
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

    fn elapsed(&mut self, elapsed: Duration) {
        if self.running() {
            let stick = self.stage.sticks().look.past(self.dead_zone());
            let speed = f64::from(self.controls.look_speed);
            self.look.turned(stick, speed, elapsed);
        }
        let written = self.saves.as_mut().map(Saves::written);
        for one in written.unwrap_or_default() {
            self.settle(one);
        }
    }

    fn tick(&mut self) -> bool {
        let mut commands = std::mem::take(&mut self.pressed);
        let restarted = commands.contains(&Command::Restart);
        if restarted {
            (self.walking, self.lean, self.running) = ((0, 0), [0, 0], false);
            self.began = self.stage.ticks();
            self.uses_unsaved.clear();
            commands.retain(|command| !matches!(command, Command::NotSaved { .. }));
        }
        let down = |key| i8::from(self.controls.is_down(&self.held, key));
        let walking = (
            down(Key::Forward) - down(Key::Back),
            down(Key::Right) - down(Key::Left),
        );
        let lean = if walking == (0, 0) {
            self.stage.sticks().walk.past(self.dead_zone()).lean()
        } else {
            [0, 0]
        };
        let running = down(Key::Run) > 0;
        self.sprinting &= lean != [0, 0];
        let running = running || self.sprinting;
        if (walking, lean) != (self.walking, self.lean) {
            (self.walking, self.lean) = (walking, lean);
            commands.push(if lean == [0, 0] {
                let (forward, right) = walking;
                Command::Move { forward, right }
            } else {
                let [forward, right] = lean;
                Command::Lean { forward, right }
            });
        }
        if running != self.running {
            self.running = running;
            commands.push(Command::Run(running));
        }
        if let Some((yaw, pitch)) = self.look.take() {
            commands.push(Command::Look { yaw, pitch });
        }
        self.before = places(self.stage.sim());
        let leaves = self.is_loading();
        self.stage.step(commands);
        if leaves {
            self.look.take();
            self.arrived = Some(self.stage.ticks());
        }
        let restarted = restarted || leaves;
        if restarted {
            self.before = places(self.stage.sim());
        }
        if !self.page_is_open() {
            self.scrolled = 0;
        }
        self.save_what_is_wanted();
        std::mem::take(&mut self.loaded) || restarted
    }

    fn is_loading(&self) -> bool {
        self.stage.sim().is_leaving()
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

    fn page_is_open(&self) -> bool {
        self.stage.sim().page().is_some()
    }

    fn scroll(&mut self, lines: isize) {
        let page = self.stage.sim().page();
        let farthest = page.map_or(0, |page| page::farthest(&page, self.stage.size()));
        self.scrolled = self.scrolled.saturating_add_signed(lines).min(farthest);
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

    fn dead_zone(&self) -> f32 {
        self.controls.dead_zone as f32 / 100.0
    }

    fn pressed(&mut self, press: Press, down: bool, fresh: bool) {
        self.held.set(press, down);
        let Some(key) = self.controls.act(press).filter(|_| fresh) else {
            return;
        };
        self.sprinting |= key == Key::Run && press == Press::Pad(PadButton::LeftStick);
        self.pressed.extend(match key {
            Key::Lamp => Some(Command::Lamp),
            Key::Use => Some(Command::Use),
            Key::Restart => Some(Command::Restart),
            _ => None,
        });
    }

    fn on_the_page(&mut self, press: Press) {
        if let Some(page) = &mut self.page {
            let said = page.hear(press, &mut self.controls);
            self.after_the_page(said);
        }
    }

    fn after_the_page(&mut self, said: Said) {
        match (said, &self.controls_file) {
            (Said::Back, _) => self.page = None,
            (Said::Changed, Some(file)) => {
                if let Err(error) = store::save(file, &self.controls) {
                    note(error);
                }
            }
            (Said::Changed, None) | (Said::Stay, _) => {}
        }
    }

    pub fn controls(&self) -> &Controls<Key> {
        &self.controls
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
            Pick::Controls => self.page = Some(ControlsPage::default()),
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
        let tick = self.stage.ticks();
        let places = self.stage.sim().used_places().iter();
        let used = places.map(|place| (tick, *place));
        self.uses_unsaved.extend(used);
        let names = self.stage.sim().wanted_saves().iter();
        let names: Vec<&str> = names
            .map(|wanted| match wanted {
                Wanted::ByHand => BY_HAND,
                Wanted::Checkpoint => CHECKPOINT,
            })
            .collect();
        for name in names {
            if let Err(reason) = self.save(name) {
                self.settle(Written {
                    name: name.to_string(),
                    tick,
                    result: Err(reason),
                });
            }
        }
    }

    fn settle(&mut self, written: Written) {
        if written.name == BY_HAND {
            let uses = std::mem::take(&mut self.uses_unsaved).into_iter();
            let (settled, waiting): (Vec<_>, Vec<_>) =
                uses.partition(|(tick, _)| *tick <= written.tick);
            self.uses_unsaved = waiting;
            if written.result.is_err() {
                let lost = settled.into_iter();
                let given_back = lost.map(|(_, place)| Command::NotSaved { place });
                self.pressed.extend(given_back);
            }
        }
        self.say_saved(written.result);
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
        let place = Place {
            project: self.project.as_deref(),
            start: save.start.as_deref(),
        };
        let cellar = Cellar::at(save.seed, place)?;
        let loaded = self.stage.load(cellar, &save);
        loaded.map_err(|error| {
            note(format!("{name} cannot be loaded: {error}"));
            FROM_BEFORE_A_CHANGE.to_string()
        })?;
        let cellar = self.stage.sim();
        let mover = cellar.player::<Mover>();
        (self.walking, self.running) = ((mover.forward, mover.right), mover.running);
        self.lean = mover.lean;
        self.before = places(cellar);
        self.held.release_all();
        self.look.take();
        self.pressed.clear();
        self.uses_unsaved.clear();
        self.notice = None;
        self.began = 0;
        self.arrived = None;
        self.loaded = true;
        Ok(())
    }

    fn write(&self, canvas: &mut Canvas) {
        let cellar = self.stage.sim();
        let body = font::face(Metrics::new(canvas.width, canvas.height).body);
        let height = canvas.height as i32;
        if let Some(page) = &self.page {
            canvas.veil([0, 0, 0, 190]);
            page.draw(canvas, &self.controls, self.stage.device());
            return;
        }
        if !self.running() {
            let (saving, playing) = self.menu();
            self.pause.draw(canvas, saving, playing);
            return;
        }
        if self.is_loading() {
            let dark = self.stage.darkness();
            canvas.veil(faded([0, 0, 0, 255], dark));
            centred(canvas, body, LOADING, height / 2, 0, faded(TEXT, dark));
            return;
        }
        let since = self.arrived.map(|at| self.stage.ticks().saturating_sub(at));
        if let Some(since) = since.filter(|since| *since < LIGHT_AGAIN_TICKS) {
            let left = (LIGHT_AGAIN_TICKS - since) as f64 / LIGHT_AGAIN_TICKS as f64;
            canvas.veil(faded([0, 0, 0, 255], left));
        }
        let hints = Hints {
            scrolled: self.scrolled,
            ..Hints::new(&self.controls, self.stage.device())
        };
        words(canvas, cellar, self.stage.ticks(), self.began, &hints);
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

pub fn words(canvas: &mut Canvas, cellar: &Cellar, tick: u64, began: u64, hints: &Hints) {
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
    let of_the_level = cellar.ending_text();
    let ending = ending.map(|usual| of_the_level.unwrap_or(usual));
    let room = canvas.width * 4 / 5;
    if let Some(ending) = ending {
        let shown = f64::from(ended.ended_ticks) / f64::from(2 * TICKS_PER_SECOND);
        canvas.veil(faded([0, 0, 0, 215], shown));
        let lines = page::wrapped(heading, ending, room);
        let above = heading.line as i32 * (lines.len() as i32 - 1);
        for (row, text) in (0..).zip(&lines) {
            let y = height * 2 / 5 - above + row * heading.line as i32;
            centred(canvas, heading, text, y, 0, faded(TEXT, shown));
        }
        let again = format!("{} to start again", hints.again);
        centred(canvas, body, &again, height * 3 / 5, 0, faded(DIM, shown));
        let menu = format!("{} for the menu", hints.menu);
        centred(
            canvas,
            body,
            &menu,
            height * 3 / 5 + line,
            0,
            faded(DIM, shown),
        );
        return;
    }
    if let Some(page) = cellar.page() {
        page::draw(canvas, &page, hints.scrolled, &hints.act);
        return;
    }
    if let Some((message, ticks_left)) = cellar.message() {
        let left = ticks_left as f64 / f64::from(TICKS_PER_SECOND);
        for (row, text) in (0..).zip(page::wrapped(body, message, room)) {
            let y = height * 27 / 40 + row * line;
            centred(canvas, body, &text, y, 0, faded(TEXT, left));
        }
    }
    if let Some(prompt) = cellar.prompt() {
        let (text, color) = if prompt.usable {
            (format!("{}  {}", hints.act, prompt.text), TEXT)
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

fn places(cellar: &Cellar) -> Positions {
    (
        look::place(&cellar.eye()),
        cellar.creature().map(look::place),
    )
}
