use std::cell::RefCell;
use std::path::Path;
use std::time::Duration;

use tickora_app::canvas::Canvas;
use tickora_app::game::menu_key;
use tickora_app::input::bound;
use tickora_app::pad::PadInput;
use tickora_app::readout::Readout;
use tickora_app::{
    Action, ButtonInput, KeyCode, KeyInput, MouseButton, Options, Picture, Preferences, Sound,
    Stage, Waiting,
};
use tickora_mine::words::Ending;
use tickora_mine::{Dream, Eye, Grid, Mine, Outcome, Start, Tile, creature, look, sounds};
use tickora_render::tone::Display;
use tickora_render::{AdapterInfo, PixelRect, Scene3, ViewMode};

use crate::game::Game;
use crate::graphics::Flattened;
use crate::hud::Hud;
use crate::input::{Controls, KEYS, Key, PAD, TAB_BUTTONS};
use crate::menu::{Ask, Item, Menu, Page, Tab, View};
use crate::screens::{self, Hit, Info, Summary};
use crate::settings::{Config, Field, Overrides, Settings};

pub const END_DELAY_TICKS: u64 = 50;
const BACKDROP_TILE: (i32, i32) = (13, 7);
const BACKDROP_YAW: f64 = 0.0;
const BACKDROP_SWAY: f64 = 7.0;
const BACKDROP_SECONDS: f64 = 48.0;
const HANDS_REACH_CM: f64 = 70.0;
const HELP: &str = "
Keys: WASD move, Shift run, mouse look, F lamp, Q or the right mouse button for its shutter, hold R to wind the lamp, E use, hold E to turn a crank.
Controller: sticks move and look, LT run, X lamp, LB shutter, hold Y to wind the lamp, A or RB use, Menu pause.
Menus: arrows or W and S, Enter, Esc, or the mouse.
In the settings, Q and E or Tab change tabs, LB and RB on a controller.
Esc pauses; while paused, Esc resumes, R restarts and Q quits, both after asking.
Settings are saved and kept for the next time; these options win over them.";

pub struct Play {
    game: Game,
    controls: Controls,
    menu: Menu,
    config: Config,
    hud: Hud,
    backdrop: Option<Mine>,
    clock: Duration,
    pointer: (f64, f64),
    restarting: bool,
    quitting: bool,
    flattened: RefCell<Flattened>,
}

impl Play {
    pub fn new(seed: u64, sensitivity: f64) -> Self {
        let overrides = Overrides {
            sensitivity: Some(sensitivity),
            ..Overrides::default()
        };
        Play::with_config(seed, Config::new(Settings::default(), overrides, None))
    }

    pub fn with_config(seed: u64, config: Config) -> Self {
        let mut menu = Menu::default();
        menu.show(true, true);
        let mut play = Play {
            game: Game::new(seed),
            controls: Controls::new(1.0),
            menu,
            config,
            hud: Hud::default(),
            backdrop: None,
            clock: Duration::ZERO,
            pointer: (-1.0, -1.0),
            restarting: false,
            quitting: false,
            flattened: RefCell::default(),
        };
        play.configure();
        play
    }

    pub fn begin_at(&mut self, start: Start) {
        self.game = Game::starting(self.game.seed(), start);
    }

    pub fn open_menu(&mut self) {
        self.backdrop
            .get_or_insert_with(|| Mine::new(self.game.seed()));
        self.menu.show(false, false);
    }

    pub fn never_pause(&mut self) {
        self.game.stage.never_pause();
        self.menu.paused = false;
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn settings(&self) -> Settings {
        self.config.effective()
    }

    pub fn display(&self) -> Display {
        let settings = self.settings();
        Display {
            gamma: settings.gamma(),
            shadow_quality: settings.graphics.shadow_filter,
            relief: settings.graphics.relief,
            resolution_scale: settings.resolution_scale,
        }
    }

    pub fn view_mode(&self) -> ViewMode {
        self.settings().view
    }

    fn readout(&self, scene: &Scene3) -> Option<Readout> {
        let wanted =
            self.settings().stats || matches!(self.view(), View::Page(Page::Settings(Tab::Engine)));
        wanted.then(|| self.game.stage.readout(scene))
    }

    fn ended(&self) -> Option<Outcome> {
        let outcome = self.game.mine().story();
        let shown = !self.restarting
            && outcome != Outcome::Playing
            && self.game.ticks_since_end() >= END_DELAY_TICKS;
        shown.then_some(outcome)
    }

    pub fn view(&self) -> View {
        self.menu.view(self.ended())
    }

    pub fn selected(&self) -> Option<Item> {
        self.menu.item(self.view())
    }

    pub fn pause(&mut self) {
        if self.view() == View::Playing {
            self.menu.paused = true;
            self.menu.selected = 0;
        }
        self.game.stage.set_grabbed(false);
        self.controls.release_all();
    }

    pub fn resume(&mut self) {
        self.menu.show(true, false);
        self.game.stage.restart_clock();
    }

    fn configure(&mut self) {
        let settings = self.settings();
        self.controls
            .configure(settings.sensitivity, settings.invert_y, settings.run_toggle);
        self.hud.speak(settings.language);
    }

    fn adjust(&mut self, field: Field, direction: i32) {
        self.config.adjust(field, direction);
        self.configure();
    }

    fn restart(&mut self) {
        self.start_over(Key::Restart);
    }

    fn start_over(&mut self, key: Key) {
        self.resume();
        self.controls.release_all();
        self.controls.press(key, true);
        self.controls.release(key);
        self.restarting = true;
        self.hud = Hud::speaking(self.settings().language);
    }

    fn leave(&mut self) {
        self.controls.release_all();
        self.restarting = false;
        self.open_menu();
    }

    fn ending(&self) -> Option<Ending> {
        self.game.mine().dream().and_then(Dream::ending)
    }

    fn end_ready(&self) -> bool {
        let ready = screens::choices_at(self.ending());
        self.game.ticks_since_end() >= END_DELAY_TICKS + ready
    }

    fn r_restarts(&self) -> bool {
        self.ending().is_none() || self.end_ready()
    }

    fn activate(&mut self, item: Item) {
        let ended = matches!(self.view(), View::End(_));
        if ended && !self.end_ready() {
            return;
        }
        match item {
            Item::Start => {
                if self.game.ticks() > 0 {
                    self.start_over(Key::Begin);
                } else {
                    self.resume();
                }
            }
            Item::Resume => self.resume(),
            Item::Restart if ended => self.restart(),
            Item::Restart => self.menu.open(Page::Confirm(Ask::Restart)),
            Item::MainMenu if ended => self.leave(),
            Item::MainMenu => self.menu.open(Page::Confirm(Ask::Leave)),
            Item::Settings => self.menu.open(Page::Settings(Tab::Graphics)),
            Item::Controls => self.menu.open(Page::Controls),
            Item::Credits => self.menu.open(Page::Credits),
            Item::Quit if self.menu.in_run => self.menu.open(Page::Confirm(Ask::Quit)),
            Item::Quit => self.quitting = true,
            Item::Set(field) => {
                if field.is_switch() {
                    self.adjust(field, 1);
                }
            }
            Item::Speak(language) => {
                self.config.speak(language);
                self.configure();
                self.menu.back();
            }
            Item::Back | Item::No => self.menu.back(),
            Item::Yes => match self.view() {
                View::Page(Page::Confirm(Ask::Restart)) => self.restart(),
                View::Page(Page::Confirm(Ask::Leave)) => self.leave(),
                View::Page(Page::Confirm(Ask::Quit)) => self.quitting = true,
                _ => {}
            },
        }
    }

    fn acted(&self, before: View) -> Action {
        let playing = |view| view == View::Playing;
        match (playing(before), playing(self.view())) {
            _ if self.quitting => Action::Quit,
            (true, false) => Action::ReleaseMouse,
            (false, true) => Action::TakeMouse,
            _ => Action::Stay,
        }
    }

    fn play_key(&mut self, input: KeyInput, fresh: bool) {
        if input.code == KeyCode::KeyR {
            let playing = self.game.mine().story() == Outcome::Playing;
            if !input.pressed {
                self.controls.release(Key::Wind);
                self.controls.release(Key::Restart);
            } else if playing {
                self.controls.press(Key::Wind, fresh);
            } else if fresh && self.r_restarts() {
                self.restart();
            }
            return;
        }
        if let Some(key) = bound(&KEYS, input.code) {
            if input.pressed {
                self.controls.press(key, fresh);
            } else {
                self.controls.release(key);
            }
        }
    }

    fn menu_key(&mut self, view: View, code: KeyCode, fresh: bool) {
        let ended = matches!(view, View::End(_));
        if ended && !fresh {
            return;
        }
        if let View::Page(Page::Settings(tab)) = view {
            let turn = match code {
                KeyCode::KeyQ => Some(-1),
                KeyCode::KeyE | KeyCode::Tab => Some(1),
                _ => None,
            };
            if let Some(turn) = turn {
                if fresh {
                    self.menu.turn_to(Page::Settings(tab.beside(turn)));
                }
                return;
            }
        }
        let item = self.menu.item(view);
        let sideways = |play: &mut Self, direction| match item {
            Some(Item::Set(field)) => play.adjust(field, direction),
            Some(Item::No | Item::Yes) => play.menu.step(view, direction),
            _ => {}
        };
        match code {
            KeyCode::KeyW | KeyCode::ArrowUp => self.menu.step(view, -1),
            KeyCode::KeyS | KeyCode::ArrowDown => self.menu.step(view, 1),
            KeyCode::KeyA | KeyCode::ArrowLeft => sideways(self, -1),
            KeyCode::KeyD | KeyCode::ArrowRight => sideways(self, 1),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space if fresh => {
                if let Some(item) = item {
                    self.activate(item);
                }
            }
            KeyCode::KeyQ if fresh && view == View::Pause => {
                self.menu.open(Page::Confirm(Ask::Quit));
            }
            KeyCode::KeyR if fresh && view == View::Pause => {
                self.menu.open(Page::Confirm(Ask::Restart));
            }
            KeyCode::KeyR if fresh && ended && self.r_restarts() => self.restart(),
            _ => {}
        }
    }

    fn info<'a>(&self, settings: &'a Settings) -> Info<'a> {
        let (found, total) = self.game.cans_found();
        Info {
            view: self.view(),
            selected: self.menu.selected,
            in_run: self.menu.in_run,
            settings,
            summary: Summary {
                seconds: self.game.run_ticks() / 60,
                found,
                total,
                seed: self.game.seed(),
            },
            end_age: self.game.ticks_since_end().saturating_sub(END_DELAY_TICKS),
            ending: self.ending(),
            device: self.game.stage.device(),
            readout: None,
        }
    }

    pub fn hits(&self) -> Vec<Hit> {
        let (width, height) = self.game.stage.size();
        let mut canvas = Canvas::dry(width, height);
        let settings = self.settings();
        screens::draw(&mut canvas, &self.info(&settings))
    }

    fn hit(&self) -> Option<Hit> {
        let (x, y) = self.pointer;
        self.hits().into_iter().find(|hit| hit.contains(x, y))
    }

    fn backdrop_scene(&self, backdrop: &Mine) -> Scene3 {
        let grid: &Grid = backdrop.grid();
        let at = grid.centre(Tile::new(BACKDROP_TILE.0, BACKDROP_TILE.1));
        let turn = self.clock.as_secs_f64() / BACKDROP_SECONDS * std::f64::consts::TAU;
        let eye = Eye {
            location: [at.x.to_f64(), at.y.to_f64(), look::EYE_HEIGHT_CM],
            yaw: BACKDROP_YAW + BACKDROP_SWAY * turn.sin(),
            pitch: -3.0,
        };
        let tick = (self.clock.as_secs_f64() * 60.0) as u64;
        let generator = *backdrop.get(backdrop.generator());
        let mut scene = look::staged(backdrop, tick, eye, generator, false);
        scene.instances.retain(|instance| {
            let away = [0, 1, 2].map(|i| instance.location[i] - eye.location[i]);
            away.iter().map(|v| v * v).sum::<f64>() > HANDS_REACH_CM * HANDS_REACH_CM
        });
        scene
    }

    pub fn picture(&self, width: u32, height: u32) -> (Scene3, Vec<PixelRect>) {
        let mut scene = match &self.backdrop {
            Some(backdrop) if !self.menu.in_run => self.backdrop_scene(backdrop),
            _ => {
                let eye = self
                    .game
                    .eye(self.game.stage.alpha(), self.controls.pending_look());
                let supply = self.game.supply();
                let mut scene =
                    look::scene3_to_repose(self.game.mine(), self.game.ticks(), eye, supply);
                let alpha = self.game.stage.alpha();
                creature::repose(&mut scene, &self.game.creature(alpha));
                creature::hide::repose(&mut scene, self.game.hide(alpha).as_ref());
                creature::mare::repose(&mut scene, self.game.mare(alpha).as_ref());
                creature::passing::join(&mut scene, self.game.passing(alpha));
                scene
            }
        };
        let settings = self.settings();
        scene.camera.fov = f64::from(settings.view_width);
        settings
            .graphics
            .apply(&mut scene, &mut self.flattened.borrow_mut());
        let overlay = self.overlay(width, height, self.readout(&scene).as_ref());
        (scene, overlay)
    }

    fn overlay(&self, width: u32, height: u32, readout: Option<&Readout>) -> Vec<PixelRect> {
        let mut canvas = Canvas::new(width, height);
        let settings = self.settings();
        let info = Info {
            readout,
            ..self.info(&settings)
        };
        if info.view == View::Playing {
            let dark = self.game.mine().falls_asleep(self.game.ticks());
            if dark > 0.0 {
                canvas.veil([0, 0, 0, (dark * 255.0) as u8]);
            }
            let taken = readout.map_or(0, |readout| {
                readout.draw(&mut canvas, &screens::readout_words(settings.language))
            });
            if self.game.mine().story() == Outcome::Playing || self.restarting {
                let ticks = if self.restarting {
                    0
                } else {
                    self.game.run_ticks()
                };
                self.hud
                    .draw_in(&mut canvas, self.game.mine(), ticks, taken);
            }
        } else {
            screens::draw(&mut canvas, &info);
        }
        canvas.rects
    }
}

impl tickora_app::Game for Play {
    type Sim = Mine;

    const NAME: &'static str = "coal-mine";
    const TITLE: &'static str = "EL CHIFL\u{d3}N DEL DIABLO";
    const FOLDER: &'static str = "El Chifl\u{f3}n del Diablo";
    const HELP: &'static str = HELP;
    const HAS_MENU: bool = true;

    fn sim(seed: u64) -> Mine {
        Mine::new(seed)
    }

    fn sim_at(seed: u64, place: tickora_app::Place) -> Result<Mine, String> {
        let start = match place.start {
            None => Start::Underground,
            Some(name) => {
                Start::from_name(name).ok_or_else(|| format!("the mine has no start {name:?}"))?
            }
        };
        Ok(Mine::starting(seed, start))
    }

    fn starts(_project: Option<&Path>) -> Vec<String> {
        Start::ALL.map(|start| start.name().to_string()).to_vec()
    }

    fn new(seed: u64, options: &Options) -> Self {
        let mut play = Play::with_config(seed, Config::open(options));
        if let Some(start) = options.start.as_deref().and_then(Start::from_name) {
            play.begin_at(start);
        }
        if options.measure.is_some() {
            play.never_pause();
        }
        if options.opens_menu() {
            play.open_menu();
            if play.config.is_new() {
                play.menu.open(Page::Language);
            }
        }
        play
    }

    fn stage(&self) -> &Stage<Mine> {
        &self.game.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Mine> {
        &mut self.game.stage
    }

    fn key(&mut self, input: KeyInput) -> Action {
        let before = self.view();
        let fresh = input.is_fresh();
        if input.code == KeyCode::Escape {
            if input.pressed && fresh {
                match before {
                    View::Playing => self.pause(),
                    View::Pause => self.resume(),
                    View::Page(_) => self.menu.back(),
                    View::Title | View::End(_) => {}
                }
            }
            return self.acted(before);
        }
        if before == View::Playing {
            self.play_key(input, fresh);
        } else if !input.pressed {
            if input.code == KeyCode::KeyR {
                self.controls.release(Key::Wind);
            }
            if let Some(key) = bound(&KEYS, input.code) {
                self.controls.release(key);
            }
        } else if !input.synthetic {
            self.menu_key(before, input.code, fresh);
        }
        self.acted(before)
    }

    fn tick(&mut self) -> bool {
        let before = self.view();
        let commands = self.controls.take_tick();
        let awake = self.game.mine().dream().is_none();
        let restarted = self.game.step(&commands);
        if awake && self.game.mine().dream().is_some() {
            self.controls.send_again();
        }
        if restarted {
            self.restarting = false;
            self.hud = Hud::speaking(self.settings().language);
        }
        let language = self.settings().language;
        self.hud.follow(self.game.mine(), language);
        self.hud.held(self.game.stage.device());
        if matches!(self.view(), View::End(_)) && !matches!(before, View::End(_)) {
            self.menu.selected = 0;
        }
        restarted
    }

    fn draw(&self, width: u32, height: u32) -> Picture {
        let (scene, overlay) = self.picture(width, height);
        Picture {
            display: self.display(),
            view: self.view_mode(),
            ..Picture::new(scene, overlay)
        }
    }

    fn pointer(&mut self, x: f64, y: f64) {
        self.pointer = (x, y);
        if self.view() != View::Playing
            && let Some(hit) = self.hit()
            && hit.tab.is_none()
        {
            self.menu.selected = hit.index;
        }
    }

    fn click(&mut self) -> Action {
        let before = self.view();
        if before == View::Playing {
            return Action::TakeMouse;
        }
        if let Some(tab) = self.hit().and_then(|hit| hit.tab) {
            self.menu.turn_to(Page::Settings(tab));
        } else if let Some(hit) = self.hit() {
            self.menu.selected = hit.index;
            if let Some(item) = self.menu.item(before) {
                match (item, hit.step) {
                    (Item::Set(field), Some(direction)) => self.adjust(field, direction),
                    _ => self.activate(item),
                }
            }
        }
        self.acted(before)
    }

    fn button(&mut self, input: ButtonInput) -> Action {
        match input.button {
            MouseButton::Left if input.pressed => return self.click(),
            MouseButton::Right if !input.pressed => self.controls.release(Key::Shutter),
            MouseButton::Right if self.view() == View::Playing && self.game.stage.grabbed() => {
                self.controls.press(Key::Shutter, true);
            }
            _ => {}
        }
        Action::Stay
    }

    fn pad(&mut self, input: PadInput) -> Action {
        let before = self.view();
        let bound = PAD
            .into_iter()
            .find_map(|(button, key)| (button == input.button).then_some(key));
        if let (Some(key), false) = (bound, input.pressed) {
            self.controls.release(key);
        }
        if let View::Page(Page::Settings(tab)) = before
            && let Some((_, turn)) = TAB_BUTTONS
                .into_iter()
                .find(|(button, _)| *button == input.button)
        {
            if input.pressed {
                self.menu.turn_to(Page::Settings(tab.beside(turn)));
            }
            return Action::Stay;
        }
        if let Some(code) = menu_key(input.button, before == View::Playing) {
            return self.key(KeyInput {
                code,
                pressed: input.pressed,
                repeat: false,
                synthetic: false,
            });
        }
        if let (Some(key), true, View::Playing) = (bound, input.pressed, before) {
            self.controls.press(key, true);
        }
        Action::Stay
    }

    fn close(&mut self) -> Action {
        let asked = View::Page(Page::Confirm(Ask::Quit));
        let before = self.view();
        let is_over = self.ended().is_some() || self.game.stage.never_pauses();
        if !self.menu.in_run || is_over || before == asked {
            return Action::Quit;
        }
        self.pause();
        self.menu.back();
        self.menu.open(Page::Confirm(Ask::Quit));
        self.acted(before)
    }

    fn unplugged(&mut self) {
        if !self.game.stage.never_pauses() {
            self.pause();
        }
    }

    fn mouse(&mut self, dx: f64, dy: f64) {
        if self.game.stage.grabbed() && self.game.stage.focused() && self.view() == View::Playing {
            self.controls.mouse(dx, dy);
        }
    }

    fn focus(&mut self, focused: bool) -> bool {
        let first = self.game.stage.set_focused(focused);
        if !focused {
            self.pause();
            return false;
        }
        if first && self.menu.in_run {
            self.resume();
            return true;
        }
        false
    }

    fn running(&self) -> bool {
        let stage = &self.game.stage;
        stage.never_pauses()
            || (stage.focused() && matches!(self.view(), View::Playing | View::End(_)))
    }

    fn wants_mouse(&self) -> bool {
        self.view() == View::Playing
    }

    fn preferences(&self) -> Preferences {
        self.settings().preferences()
    }

    fn elapsed(&mut self, elapsed: Duration) {
        self.clock += elapsed;
        if self.view() == View::Playing {
            self.controls.sticks(self.game.stage.sticks(), elapsed);
        }
    }

    fn sound() -> Option<Sound<Mine>> {
        Some(Sound {
            mixer: sounds::mixer(),
            render: sounds::render,
        })
    }

    fn meets(&mut self, card: &AdapterInfo, screen: (u32, u32)) {
        self.config.fit(card, screen);
        self.configure();
    }

    fn read_ahead() {
        look::read_ahead();
    }

    fn waiting(&self, canvas: &mut Canvas, waiting: &Waiting) {
        screens::waiting(canvas, waiting);
    }

    fn preload(&self, scene: &mut Scene3) {
        look::stock(scene);
        scene.ssao = look::CONTACT_SHADOWS;
        let graphics = self.settings().graphics;
        graphics.apply(scene, &mut self.flattened.borrow_mut());
    }

    fn shaders(&self) -> u64 {
        self.settings().graphics.shaders()
    }

    fn replay_lines(start: &Mine, end: &Mine) -> Vec<String> {
        let position = |mine: &Mine| {
            let at = mine.location(mine.player());
            format!("{:.2} {:.2}", at.x.to_f64(), at.y.to_f64())
        };
        vec![
            format!("player: start {} end {}", position(start), position(end)),
            format!("outcome: {}", end.outcome().name()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use tickora_app::pad::Axis;
    use tickora_app::readout::ReadoutWords;
    use tickora_app::{Device, Game as _, Names, PadButton, PadEvent, Running, advance, session};
    use tickora_mine::sim::DREAM_AFTER_TICKS;
    use tickora_render::{AdapterChoice, Renderer};

    use super::*;
    use crate::graphics::Preset;
    use tickora_mine::{Command, Language};

    const FRAME: Duration = Duration::from_millis(10);

    #[test]
    fn the_folder_of_the_player_has_the_title_the_package_tells_him() {
        let packaged = format!("title = \"{}\"\n", Play::FOLDER);
        assert!(include_str!("../Cargo.toml").contains(&packaged));
        assert_eq!(Play::FOLDER.to_uppercase(), Play::TITLE);
    }

    fn key(code: KeyCode, pressed: bool) -> KeyInput {
        KeyInput {
            code,
            pressed,
            repeat: false,
            synthetic: false,
        }
    }

    fn run(play: &mut Play, frames: u32) {
        for _ in 0..frames {
            advance(play, FRAME, |_, _| {});
        }
    }

    fn commands(play: &Play) -> Vec<Command> {
        play.game()
            .log()
            .events()
            .iter()
            .map(|event| event.input)
            .collect()
    }

    #[test]
    fn the_whole_game_speaks_the_language_of_the_settings() {
        let mut play = Play::new(1, 1.0);
        play.begin_at(Start::Surface);
        play.focus(true);
        let english = play.picture(1280, 720).1;
        play.adjust(Field::Language, 1);
        assert_eq!(play.settings().language, Language::Spanish);
        assert_ne!(play.picture(1280, 720).1, english);
        play.adjust(Field::Language, 1);
        assert_eq!(play.settings().language, Language::English);
        assert_eq!(play.picture(1280, 720).1, english);
    }

    #[test]
    fn what_is_loaded_ahead_is_what_the_settings_draw() {
        let mut play = Play::new(1, 1.0);
        let mut loaded = Vec::new();
        for _ in Preset::ALL {
            let graphics = play.settings().graphics;
            let mut scene = play.draw(640, 360).scene;
            play.preload(&mut scene);
            assert_eq!(scene.ssao.active(), graphics.contact_shadows);
            let mut parts = scene.instances.iter().flat_map(|it| &it.mesh.primitives);
            let has_bumps = parts.any(|part| part.normal_map.is_some());
            assert_eq!(has_bumps, graphics.normal_maps);
            assert!(!loaded.contains(&play.shaders()));
            loaded.push(play.shaders());
            play.adjust(Field::Quality, -1);
        }
        assert!(loaded.contains(&play.shaders()));
    }

    #[test]
    #[ignore = "times each switch of quality on a graphics card"]
    fn a_picture_after_a_switch_of_quality_builds_no_shader() {
        let size = (1920, 1080);
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut target = renderer.offscreen(size.0, size.1).unwrap();
        let mut running = Running::<Play>::start(1, &Options::default()).unwrap();
        running.game_mut().menu.in_run = true;
        running.game_mut().begin_at(Start::Underground);
        for _ in 0..=Preset::ALL.len() {
            let begun = Instant::now();
            if let Some(Picture { scene, display, .. }) = running.to_load(size.0, size.1) {
                let loaded = renderer.preload_offscreen(&mut target, &scene, &display);
                loaded.unwrap();
            }
            let quality = running.game().settings().value_text(Field::Quality);
            println!("{quality}: {} ms", begun.elapsed().as_millis());
            let Picture { scene, display, .. } = running.draw(size.0, size.1);
            let lit = ViewMode::Lit;
            renderer
                .draw3(&mut target, &scene, &scene.camera, lit, &display, &[])
                .unwrap();
            assert_eq!(target.cost().pipelines_created, 0, "{quality}");
            running.game_mut().adjust(Field::Quality, -1);
        }
    }

    #[test]
    fn nothing_runs_until_the_window_has_focus() {
        let mut play = Play::new(1, 1.0);
        run(&mut play, 10);
        assert_eq!(play.game().ticks(), 0);
        assert!(play.focus(true));
        run(&mut play, 10);
        assert_eq!(play.game().ticks(), 6);
        play.never_pause();
        assert!(!play.focus(false));
        run(&mut play, 10);
        assert_eq!(play.game().ticks(), 12);
    }

    #[test]
    fn losing_focus_releases_keys_and_the_mouse_and_pauses() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.stage_mut().set_grabbed(true);
        play.key(key(KeyCode::KeyW, true));
        run(&mut play, 5);
        play.mouse(100.0, 0.0);
        play.focus(false);
        assert!(!play.stage().grabbed());
        let paused = play.game().ticks();
        run(&mut play, 20);
        assert_eq!(play.game().ticks(), paused);
        assert!(!play.focus(true));
        run(&mut play, 20);
        assert_eq!(play.game().ticks(), paused);
        play.resume();
        play.mouse(100.0, 0.0);
        run(&mut play, 5);
        assert_eq!(
            commands(&play),
            [
                Command::Move {
                    forward: 1,
                    right: 0
                },
                Command::Move {
                    forward: 0,
                    right: 0
                }
            ]
        );
    }

    #[test]
    fn escape_pauses_and_resumes_and_quitting_a_run_asks_once() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.stage_mut().set_grabbed(true);
        assert_eq!(play.key(key(KeyCode::Escape, true)), Action::ReleaseMouse);
        assert!(!play.running());
        run(&mut play, 10);
        assert_eq!(play.game().ticks(), 0);
        assert_eq!(play.key(key(KeyCode::Escape, false)), Action::Stay);
        let held = KeyInput {
            repeat: true,
            ..key(KeyCode::Escape, true)
        };
        assert_eq!(play.key(held), Action::Stay);
        assert_eq!(play.key(key(KeyCode::Escape, true)), Action::TakeMouse);
        assert!(play.running());
        assert_eq!(play.key(key(KeyCode::KeyQ, true)), Action::Stay);
        assert_eq!(play.view(), View::Playing);
        play.pause();
        assert_eq!(play.key(key(KeyCode::KeyQ, true)), Action::Stay);
        assert_eq!(play.view(), View::Page(Page::Confirm(Ask::Quit)));
        assert_eq!(play.key(key(KeyCode::Enter, true)), Action::Stay);
        assert_eq!(play.view(), View::Pause);
        play.key(key(KeyCode::KeyQ, true));
        assert_eq!(play.key(key(KeyCode::Escape, true)), Action::Stay);
        assert_eq!(play.view(), View::Pause);
        play.key(key(KeyCode::KeyQ, true));
        play.key(key(KeyCode::ArrowDown, true));
        assert_eq!(play.key(key(KeyCode::Enter, true)), Action::Quit);
    }

    #[test]
    fn closing_the_window_in_a_run_asks_once_and_again_ends_the_game() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.stage_mut().set_grabbed(true);
        run(&mut play, 5);
        assert_eq!(play.close(), Action::ReleaseMouse);
        assert_eq!(play.view(), View::Page(Page::Confirm(Ask::Quit)));
        assert_eq!(play.selected(), Some(Item::No));
        let stopped = play.game().ticks();
        run(&mut play, 5);
        assert_eq!(play.game().ticks(), stopped);
        assert_eq!(play.key(key(KeyCode::Enter, true)), Action::Stay);
        assert_eq!(play.view(), View::Pause);
        play.menu.open(Page::Controls);
        assert_eq!(play.close(), Action::Stay);
        assert_eq!(play.view(), View::Page(Page::Confirm(Ask::Quit)));
        assert_eq!(play.close(), Action::Quit);
        assert_eq!(menu().close(), Action::Quit);
        play.never_pause();
        play.resume();
        assert_eq!(play.close(), Action::Quit);
    }

    #[test]
    fn coming_back_to_the_window_waits_paused_and_escape_does_not_quit() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.stage_mut().set_grabbed(true);
        play.focus(false);
        play.focus(true);
        assert!(!play.running());
        assert_eq!(play.key(key(KeyCode::Escape, true)), Action::TakeMouse);
        assert!(play.running());
    }

    #[test]
    fn restarting_from_the_pause_asks_once_and_r_winds_in_play() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.key(key(KeyCode::KeyR, true));
        run(&mut play, 5);
        assert_eq!(commands(&play), [Command::Wind(true)]);
        play.key(key(KeyCode::KeyR, false));
        run(&mut play, 5);
        assert_eq!(commands(&play), [Command::Wind(true), Command::Wind(false)]);
        play.pause();
        assert_eq!(play.key(key(KeyCode::KeyR, true)), Action::Stay);
        assert_eq!(play.selected(), Some(Item::No));
        play.key(key(KeyCode::KeyD, true));
        assert_eq!(play.key(key(KeyCode::Space, true)), Action::TakeMouse);
        run(&mut play, 5);
        assert_eq!(
            commands(&play),
            [Command::Wind(true), Command::Wind(false), Command::Restart]
        );
    }

    fn menu() -> Play {
        let mut play = Play::new(1, 1.0);
        play.open_menu();
        play.focus(true);
        play
    }

    fn tap(play: &mut Play, code: KeyCode) -> Action {
        let action = play.key(key(code, true));
        play.key(key(code, false));
        action
    }

    fn point_at(play: &mut Play, index: usize, step: Option<i32>) {
        let hit = play
            .hits()
            .into_iter()
            .find(|hit| hit.index == index && hit.step == step)
            .unwrap();
        let middle = |from: i32, to: i32| f64::from(from + to) / 2.0;
        play.pointer(middle(hit.from.0, hit.to.0), middle(hit.from.1, hit.to.1));
    }

    #[test]
    fn the_menu_waits_and_start_takes_the_mouse() {
        let mut play = menu();
        assert_eq!(play.view(), View::Title);
        run(&mut play, 30);
        assert_eq!(play.game().ticks(), 0);
        assert_eq!(tap(&mut play, KeyCode::Escape), Action::Stay);
        assert_eq!(tap(&mut play, KeyCode::KeyR), Action::Stay);
        assert_eq!(tap(&mut play, KeyCode::KeyQ), Action::Stay);
        assert_eq!(play.view(), View::Title);
        assert_eq!(tap(&mut play, KeyCode::Enter), Action::TakeMouse);
        run(&mut play, 5);
        assert_eq!(play.game().ticks(), 3);
    }

    #[test]
    fn a_new_player_is_asked_for_his_language_once() {
        let folder = std::env::temp_dir().join(format!("coal-mine-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let options = Options {
            data: Some(folder.clone()),
            ..Options::default()
        };
        let mut play = <Play as tickora_app::Game>::new(1, &options);
        play.focus(true);
        assert_eq!(play.view(), View::Page(Page::Language));
        tap(&mut play, KeyCode::ArrowDown);
        assert_eq!(tap(&mut play, KeyCode::Enter), Action::Stay);
        assert_eq!(play.view(), View::Title);
        assert_eq!(play.selected(), Some(Item::Start));
        assert_eq!(play.settings().language, Language::Spanish);
        let again = <Play as tickora_app::Game>::new(1, &options);
        assert_eq!(again.view(), View::Title);
        assert_eq!(again.settings().language, Language::Spanish);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn keys_reach_every_page_and_come_back() {
        let mut play = menu();
        for (steps, page) in [
            (1, Page::Settings(Tab::Graphics)),
            (2, Page::Controls),
            (3, Page::Credits),
        ] {
            for _ in 0..steps {
                tap(&mut play, KeyCode::ArrowDown);
            }
            tap(&mut play, KeyCode::Enter);
            assert_eq!(play.view(), View::Page(page));
            tap(&mut play, KeyCode::Escape);
            assert_eq!(play.view(), View::Title);
            for _ in 0..steps {
                tap(&mut play, KeyCode::KeyW);
            }
            assert_eq!(play.selected(), Some(Item::Start));
        }
        tap(&mut play, KeyCode::KeyW);
        assert_eq!(play.selected(), Some(Item::Quit));
        assert_eq!(tap(&mut play, KeyCode::Enter), Action::Quit);
    }

    #[test]
    fn leaving_a_run_asks_once_and_start_begins_again() {
        let mut play = menu();
        tap(&mut play, KeyCode::Enter);
        run(&mut play, 20);
        tap(&mut play, KeyCode::Escape);
        for _ in 0..4 {
            tap(&mut play, KeyCode::ArrowDown);
        }
        assert_eq!(play.selected(), Some(Item::MainMenu));
        tap(&mut play, KeyCode::Enter);
        assert_eq!(play.view(), View::Page(Page::Confirm(Ask::Leave)));
        tap(&mut play, KeyCode::ArrowDown);
        tap(&mut play, KeyCode::Enter);
        assert_eq!(play.view(), View::Title);
        assert_eq!(tap(&mut play, KeyCode::Enter), Action::TakeMouse);
        run(&mut play, 5);
        assert_eq!(commands(&play), [Command::Begin]);
    }

    fn click_tab(play: &mut Play, tab: Tab) {
        let hit = play
            .hits()
            .into_iter()
            .find(|hit| hit.tab == Some(tab))
            .unwrap();
        play.pointer(
            f64::from(hit.from.0 + hit.to.0) / 2.0,
            f64::from(hit.from.1 + hit.to.1) / 2.0,
        );
        play.click();
    }

    fn open_tab(play: &mut Play) -> Tab {
        match play.view() {
            View::Page(Page::Settings(tab)) => tab,
            view => panic!("{view:?} is not the settings"),
        }
    }

    #[test]
    fn the_mouse_hovers_clicks_and_turns_settings() {
        let mut play = menu();
        point_at(&mut play, 1, None);
        assert_eq!(play.selected(), Some(Item::Settings));
        assert_eq!(play.click(), Action::Stay);
        assert_eq!(open_tab(&mut play), Tab::Graphics);
        point_at(&mut play, 10, None);
        play.click();
        assert!(!play.settings().graphics.fog);
        assert_eq!(play.settings().value_text(Field::Quality), "Custom");
        point_at(&mut play, 0, Some(-1));
        play.click();
        assert_eq!(play.settings().graphics, Preset::Low.graphics());
        click_tab(&mut play, Tab::Display);
        assert_eq!(open_tab(&mut play), Tab::Display);
        assert_eq!(play.display().resolution_scale, 100);
        point_at(&mut play, 2, Some(-1));
        play.click();
        assert_eq!(play.settings().value_text(Field::ResolutionScale), "95");
        assert_eq!(play.display().resolution_scale, 95);
        point_at(&mut play, 3, Some(-1));
        play.click();
        assert_eq!(play.settings().value_text(Field::ViewWidth), "78");
        point_at(&mut play, 4, Some(1));
        play.click();
        assert_eq!(play.settings().brightness, 1);
        point_at(&mut play, 4, Some(-1));
        play.click();
        play.click();
        assert_eq!(play.settings().brightness, -1);
        point_at(&mut play, 5, None);
        play.click();
        assert!(!play.settings().vsync);
        point_at(&mut play, 6, Some(1));
        play.click();
        assert_eq!(play.settings().frame_limit, 30);
        click_tab(&mut play, Tab::Audio);
        point_at(&mut play, 0, Some(-1));
        play.click();
        assert_eq!(play.settings().volume, 9);
        click_tab(&mut play, Tab::Controls);
        point_at(&mut play, 1, None);
        play.click();
        assert!(play.settings().invert_y);
        tap(&mut play, KeyCode::ArrowDown);
        tap(&mut play, KeyCode::ArrowRight);
        assert!(play.settings().run_toggle);
        click_tab(&mut play, Tab::Engine);
        point_at(&mut play, 0, Some(1));
        play.click();
        assert_eq!(play.view_mode(), ViewMode::Unlit);
        play.pointer(5.0, 5.0);
        assert_eq!(play.click(), Action::Stay);
        point_at(&mut play, 2, None);
        play.click();
        assert_eq!(play.view(), View::Title);
        point_at(&mut play, 0, None);
        assert_eq!(play.click(), Action::TakeMouse);
    }

    #[test]
    fn keys_walk_the_tabs_and_change_every_row() {
        let mut play = menu();
        tap(&mut play, KeyCode::ArrowDown);
        tap(&mut play, KeyCode::Enter);
        for expected in Tab::ALL {
            assert_eq!(open_tab(&mut play), expected);
            for index in 0..expected.items().len() - 1 {
                let Some(Item::Set(field)) = play.selected() else {
                    panic!("row {index} of {expected:?} is not a setting");
                };
                let before = play.settings().value_text(field);
                let key = if matches!(
                    field,
                    Field::Volume | Field::ResolutionScale | Field::ViewWidth
                ) {
                    KeyCode::ArrowLeft
                } else {
                    KeyCode::ArrowRight
                };
                tap(&mut play, key);
                assert_ne!(play.settings().value_text(field), before, "{field:?}");
                tap(&mut play, KeyCode::ArrowDown);
            }
            assert_eq!(play.selected(), Some(Item::Back));
            tap(&mut play, KeyCode::KeyE);
        }
        assert_eq!(open_tab(&mut play), Tab::Graphics);
        tap(&mut play, KeyCode::KeyQ);
        assert_eq!(open_tab(&mut play), Tab::Engine);
        tap(&mut play, KeyCode::Tab);
        assert_eq!(open_tab(&mut play), Tab::Graphics);
        tap(&mut play, KeyCode::Escape);
        assert_eq!(play.view(), View::Title);
        assert!(play.game().log().events().is_empty());
    }

    #[test]
    fn the_width_of_the_view_changes_the_picture_and_not_the_rules() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        run(&mut play, 5);
        let hash = play.game().summary().state_hash;
        let (scene, _) = play.picture(1280, 720);
        assert_eq!(scene.camera.fov, look::FOV);
        for _ in 0..30 {
            play.adjust(Field::ViewWidth, -1);
        }
        let (scene, _) = play.picture(1280, 720);
        assert_eq!(scene.camera.fov, 60.0);
        assert_eq!(play.game().summary().state_hash, hash);
    }

    #[test]
    fn the_engine_readout_counts_the_frame_that_is_drawn() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.stage_mut().set_adapter("adapter".to_string());
        play.stage_mut().frame_time(Duration::from_millis(8));
        run(&mut play, 5);
        let (scene, plain) = play.picture(1280, 720);
        assert!(play.readout(&scene).is_none());
        play.adjust(Field::Stats, 1);
        let (scene, shown) = play.picture(1280, 720);
        assert!(shown.len() > plain.len());
        let readout = play.readout(&scene).unwrap();
        assert!(readout.triangles > 1_000 && readout.lights > 0);
        assert_eq!(readout.tick, play.game().ticks());
        assert_eq!(readout.state_hash, play.game().summary().state_hash);
        assert!((readout.frame_ms - 8.0).abs() < 1e-9);
    }

    #[test]
    fn the_stats_overlay_stays_clear_of_the_start_card() {
        for (width, height) in [(1280, 720), (1920, 1080)] {
            let mut play = Play::new(1, 1.0);
            play.focus(true);
            play.stage_mut()
                .set_adapter("NVIDIA GeForce RTX 3060 (dx12)".to_string());
            play.adjust(Field::Stats, 1);
            play.stage_mut().resize(width, height);
            let (scene, overlay) = play.picture(width, height);
            let mut alone = Canvas::new(width, height);
            play.readout(&scene)
                .unwrap()
                .draw(&mut alone, &ReadoutWords::default());
            let plate = alone.rects[0];
            let rest = &overlay[alone.rects.len()..];
            assert_eq!(overlay[..alone.rects.len()], alone.rects[..]);
            assert!(!rest.is_empty());
            assert!(rest.iter().all(|rect| {
                rect.x1 <= plate.x0
                    || rect.x0 >= plate.x1
                    || rect.y1 <= plate.y0
                    || rect.y0 >= plate.y1
            }));
        }
    }

    #[test]
    fn hit_targets_move_with_the_window() {
        let mut play = menu();
        let large = play.hits();
        play.stage_mut().resize(640, 480);
        let small = play.hits();
        assert_ne!(large, small);
        play.stage_mut().resize(0, 0);
        assert_eq!(play.hits(), small);
        point_at(&mut play, 1, None);
        play.click();
        assert_eq!(play.view(), View::Page(Page::Settings(Tab::Graphics)));
    }

    #[test]
    fn focus_loss_keeps_every_screen_and_only_a_run_pauses() {
        let pages: [&[KeyCode]; 4] = [
            &[],
            &[KeyCode::ArrowDown, KeyCode::Enter],
            &[KeyCode::Enter, KeyCode::Escape],
            &[KeyCode::Enter, KeyCode::Escape, KeyCode::KeyR],
        ];
        for keys in pages {
            let mut play = menu();
            for &code in keys {
                tap(&mut play, code);
            }
            let view = play.view();
            let ticks = play.game().ticks();
            assert!(!play.focus(false));
            run(&mut play, 10);
            assert!(!play.focus(true));
            play.stage_mut().resize(800, 600);
            assert_eq!(play.view(), view);
            assert_eq!(play.game().ticks(), ticks);
            assert!(!play.picture(800, 600).1.is_empty());
        }
        let mut play = menu();
        tap(&mut play, KeyCode::Enter);
        play.focus(false);
        play.focus(true);
        assert_eq!(play.view(), View::Pause);
    }

    fn caught() -> Play {
        let mut play = Play::new(1, 1.0);
        play.begin_at(Start::Underground);
        play.focus(true);
        play.key(key(KeyCode::KeyF, true));
        play.key(key(KeyCode::ShiftLeft, true));
        play.key(key(KeyCode::KeyW, true));
        for _ in 0..60_000 {
            run(&mut play, 1);
            if matches!(play.view(), View::End(_)) {
                return play;
            }
        }
        panic!("the monster never came");
    }

    #[test]
    fn the_end_screen_waits_for_its_fade_and_restarts_or_leaves() {
        let mut play = caught();
        assert_eq!(play.view(), View::End(Outcome::Caught));
        assert_eq!(tap(&mut play, KeyCode::Enter), Action::Stay);
        assert_eq!(tap(&mut play, KeyCode::Escape), Action::Stay);
        assert!(matches!(play.view(), View::End(_)));
        run(&mut play, 200);
        assert!(!play.focus(false));
        assert!(!play.running());
        play.focus(true);
        assert!(play.running());
        assert_eq!(tap(&mut play, KeyCode::Enter), Action::TakeMouse);
        assert_eq!(play.view(), View::Playing);
        run(&mut play, 5);
        assert_eq!(commands(&play).last(), Some(&Command::Restart));
        assert!(play.game().run_ticks() < 10);

        let mut play = caught();
        run(&mut play, 200);
        tap(&mut play, KeyCode::ArrowDown);
        assert_eq!(tap(&mut play, KeyCode::Enter), Action::Stay);
        assert_eq!(play.view(), View::Title);
    }

    #[test]
    fn a_session_without_a_start_is_an_old_underground_one() {
        use tickora_app::Game;
        let start = |start| {
            let place = tickora_app::Place {
                start,
                ..Default::default()
            };
            Play::sim_at(1, place).map(|mine| mine.start())
        };
        assert_eq!(start(None), Ok(Start::Underground));
        assert_eq!(start(Some("surface")), Ok(Start::Surface));
        assert!(start(Some("cellar")).is_err());
    }

    #[test]
    fn every_start_can_be_chosen_when_the_game_is_opened() {
        use tickora_app::Game;
        assert_eq!(Play::starts(None), ["surface", "underground", "dream"]);
        for name in Play::starts(None) {
            let options = Options {
                start: Some(name.clone()),
                ..Options::default()
            };
            let mut play = <Play as Game>::new(1, &options);
            assert_ne!(play.view(), View::Title);
            play.focus(true);
            assert_eq!(play.view(), View::Playing);
            assert_eq!(play.stage().start(), Some(name.as_str()));
            assert_eq!(play.game().mine().dream().is_some(), name == "dream");
        }
    }

    #[test]
    fn settings_and_menus_stay_out_of_the_simulation() {
        let mut plain = Play::new(5, 1.0);
        let mut menus = menu();
        plain.focus(true);
        tap(&mut menus, KeyCode::ArrowDown);
        tap(&mut menus, KeyCode::Enter);
        for _ in Tab::ALL {
            for _ in 0..3 {
                tap(&mut menus, KeyCode::ArrowRight);
                tap(&mut menus, KeyCode::ArrowDown);
            }
            tap(&mut menus, KeyCode::KeyE);
        }
        tap(&mut menus, KeyCode::Escape);
        run(&mut menus, 50);
        assert_eq!(menus.game().ticks(), 0);
        assert!(menus.game().log().events().is_empty());
        assert_eq!(plain.game().summary().ticks, 0);

        let settings = Settings {
            brightness: 5,
            volume: 0,
            sensitivity: 2.3,
            invert_y: true,
            run_toggle: true,
            head_bob: 0,
            fullscreen: true,
            graphics: Preset::Low.graphics(),
            view: ViewMode::Wireframe,
            stats: true,
            ..Settings::default()
        };
        let mut play = Play::with_config(9, Config::new(settings, Overrides::default(), None));
        play.focus(true);
        play.stage_mut().set_grabbed(true);
        tap(&mut play, KeyCode::ShiftLeft);
        play.key(key(KeyCode::KeyW, true));
        for _ in 0..90 {
            play.mouse(7.0, 3.0);
            run(&mut play, 1);
        }
        tap(&mut play, KeyCode::Escape);
        run(&mut play, 30);
        let summary = play.game().summary();
        let replayed = session::replay(
            Mine::new(summary.seed),
            play.game().log(),
            summary.seed,
            summary.ticks,
        );
        assert_eq!(
            session::Summary::of(&replayed, summary.seed, Some("surface")),
            summary
        );
        assert!(commands(&play).contains(&Command::Run(true)));
    }

    #[test]
    fn the_picture_follows_the_mouse_before_the_next_tick() {
        let mut play = Play::new(1, 1.0);
        play.focus(true);
        play.stage_mut().set_grabbed(true);
        let (before, hint) = play.picture(1280, 720);
        play.mouse(200.0, 0.0);
        let (after, _) = play.picture(1280, 720);
        assert_ne!(before.camera, after.camera);
        assert!(!hint.is_empty());
    }

    fn running(mine: Mine) -> Running<Play> {
        let mut running = Running::<Play>::start(1, &Options::default()).unwrap();
        running.game_mut().game = Game::of(mine, 1);
        running.game_mut().resume();
        running.focus(true);
        running.hold_mouse(true);
        running
    }

    fn frames(running: &mut Running<Play>, count: u64) {
        for _ in 0..count {
            running.frame(Duration::from_millis(20));
        }
    }

    fn push(running: &mut Running<Play>, button: PadButton) {
        running.pad(0, PadEvent::Button(button, true));
        running.pad(0, PadEvent::Button(button, false));
    }

    fn asleep() -> Mine {
        Mine::starting(1, Start::Dream)
    }

    fn morning() -> Mine {
        asleep().dreaming(|dream| dream.won(true))
    }

    fn moves(commands: &[Command]) -> Vec<Command> {
        let still = |command: &&Command| matches!(command, Command::Move { .. } | Command::Run(_));
        commands.iter().filter(still).copied().collect()
    }

    #[test]
    fn a_controller_turns_the_width_of_the_view() {
        let mut running = running(Mine::new(1));
        push(&mut running, PadButton::Start);
        running.game_mut().menu.open(Page::Settings(Tab::Display));
        for _ in 0..3 {
            push(&mut running, PadButton::Down);
        }
        let field = Item::Set(Field::ViewWidth);
        assert_eq!(running.game().selected(), Some(field));
        push(&mut running, PadButton::Left);
        assert_eq!(running.game().settings().view_width, 78);
        push(&mut running, PadButton::Right);
        assert_eq!(running.game().settings().view_width, 80);
    }

    #[test]
    fn a_controller_unplugged_in_play_opens_the_pause() {
        let mut running = running(Mine::new(1));
        push(&mut running, PadButton::West);
        frames(&mut running, 5);
        assert_eq!(running.pad(0, PadEvent::Unplugged), Action::ReleaseMouse);
        assert_eq!(running.game().view(), View::Pause);
        let ticks = running.game().game().ticks();
        assert!(ticks > 0);
        frames(&mut running, 5);
        assert_eq!(running.game().game().ticks(), ticks);
        assert_eq!(running.key(key(KeyCode::Escape, true)), Action::TakeMouse);
    }

    #[test]
    fn the_shoulder_buttons_turn_the_tabs_of_the_settings() {
        let mut running = running(Mine::new(1));
        push(&mut running, PadButton::Start);
        for button in [PadButton::Down, PadButton::Down, PadButton::South] {
            push(&mut running, button);
        }
        for tab in [Tab::Display, Tab::Audio, Tab::Controls, Tab::Engine] {
            push(&mut running, PadButton::RightShoulder);
            assert_eq!(open_tab(running.game_mut()), tab);
        }
        push(&mut running, PadButton::RightShoulder);
        push(&mut running, PadButton::LeftShoulder);
        assert_eq!(open_tab(running.game_mut()), Tab::Engine);
        assert_eq!(running.game().game.stage.device(), Device::Pad(Names::Xbox));
        push(&mut running, PadButton::Start);
        push(&mut running, PadButton::Start);
        assert_eq!(running.game().view(), View::Playing);
        frames(&mut running, 5);
        assert!(commands(running.game()).is_empty());
    }

    #[test]
    fn start_on_the_title_leaves_the_dream_and_restart_does_not() {
        let mut play = Play::new(1, 1.0);
        play.game = Game::of(Mine::new(1).escaped(), 1);
        play.focus(true);
        run(&mut play, 2 * DREAM_AFTER_TICKS as u32);
        assert!(play.game().mine().dream().is_some());
        play.pause();
        play.activate(Item::Restart);
        play.activate(Item::Yes);
        run(&mut play, 5);
        assert!(play.game().mine().dream().is_some());
        play.pause();
        play.activate(Item::MainMenu);
        play.activate(Item::Yes);
        assert_eq!(play.view(), View::Title);
        assert_eq!(tap(&mut play, KeyCode::Enter), Action::TakeMouse);
        run(&mut play, 5);
        assert_eq!(commands(&play).last(), Some(&Command::Begin));
        let mine = play.game().mine();
        assert!(mine.dream().is_none() && mine.on_surface());
        assert!(play.game().run_ticks() < 10 && !play.restarting);
    }

    #[test]
    fn the_goal_of_the_mine_is_not_shown_in_the_dream() {
        let on_the_card = |mine: Mine| {
            let mut play = Play::new(1, 1.0);
            play.game = Game::of(mine, 1);
            play.focus(true);
            let card = 720 * 22 / 100..720 * 40 / 100;
            let rects = play.picture(1280, 720).1;
            let shown = rects.iter().filter(|rect| card.contains(&rect.y0));
            shown.count()
        };
        assert!(on_the_card(Mine::new(1)) > 0);
        assert_eq!(on_the_card(asleep()), 0);
    }

    #[test]
    fn what_he_holds_goes_with_him_into_the_dream() {
        let mut play = Play::new(1, 1.0);
        play.adjust(Field::Run, 1);
        play.game = Game::of(Mine::new(1).escaped(), 1);
        play.focus(true);
        tap(&mut play, KeyCode::ShiftLeft);
        play.key(key(KeyCode::KeyW, true));
        run(&mut play, 2 * DREAM_AFTER_TICKS as u32);
        let ahead = Command::Move {
            forward: 1,
            right: 0,
        };
        assert_eq!(
            moves(&commands(&play)),
            [Command::Run(true), ahead, ahead, Command::Run(true)]
        );
        let dream = play.game().mine().dream().expect("he is asleep");
        let player: &tickora_mine::component::Player = dream.get(dream.player());
        assert!(player.forward == 1 && player.run);
        tap(&mut play, KeyCode::ShiftLeft);
        run(&mut play, 5);
        assert_eq!(moves(&commands(&play)).last(), Some(&Command::Run(false)));
    }

    #[test]
    fn r_waits_for_the_last_picture_and_then_restarts() {
        let mut play = Play::new(1, 1.0);
        play.game = Game::of(morning(), 1);
        play.focus(true);
        run(&mut play, 5);
        tap(&mut play, KeyCode::KeyR);
        run(&mut play, 200);
        assert_eq!(play.view(), View::End(Outcome::Escaped));
        tap(&mut play, KeyCode::KeyR);
        assert_eq!(play.view(), View::End(Outcome::Escaped));
        while !play.end_ready() {
            run(&mut play, 1);
        }
        assert!(commands(&play).is_empty());
        assert_eq!(tap(&mut play, KeyCode::KeyR), Action::TakeMouse);
        run(&mut play, 5);
        assert_eq!(commands(&play), [Command::Restart]);
    }

    #[test]
    fn r_after_a_death_restarts_at_once() {
        let mut play = caught();
        tap(&mut play, KeyCode::KeyR);
        assert_eq!(play.view(), View::Playing);
    }

    #[test]
    fn the_stick_moves_the_choice_on_an_end_screen() {
        let mut running = running(morning());
        frames(&mut running, END_DELAY_TICKS + 5);
        assert_eq!(running.game().view(), View::End(Outcome::Escaped));
        assert_eq!(running.game().selected(), Some(Item::Restart));
        running.pad(0, PadEvent::Axis(Axis::MoveUp, -1.0));
        assert_eq!(running.game().selected(), Some(Item::MainMenu));
        running.pad(0, PadEvent::Axis(Axis::MoveUp, 0.0));
        running.pad(0, PadEvent::Axis(Axis::MoveUp, 1.0));
        assert_eq!(running.game().selected(), Some(Item::Restart));
    }

    #[test]
    fn the_dream_plays_and_restarting_in_it_wakes_in_the_stable() {
        let mut play = Play::new(1, 1.0);
        play.begin_at(Start::Dream);
        play.focus(true);
        run(&mut play, 900);
        assert_eq!(play.view(), View::Playing);
        let dream = play.game().mine().dream().expect("it starts asleep");
        assert!(!dream.is_arriving());
        let (_, total) = play.game().cans_found();
        assert_eq!(play.game().cans_found(), (0, total));
        play.key(key(KeyCode::KeyW, true));
        play.key(key(KeyCode::ShiftLeft, true));
        for _ in 0..1_500 {
            run(&mut play, 1);
        }
        let eye = play.game().eye(0.5, (0, 0));
        let scene = look::scene3(play.game().mine(), play.game().ticks(), eye);
        assert!(!scene.instances.is_empty());
        play.key(key(KeyCode::KeyW, false));
        play.restart();
        run(&mut play, 5);
        assert_eq!(play.view(), View::Playing);
        assert!(play.game().mine().dream().is_some());
    }
}
