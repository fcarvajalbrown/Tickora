use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tickora_app::bindings::{Act, FILE, Layout, Press};
use tickora_app::canvas::Canvas;
use tickora_app::controls_page::Said;
use tickora_app::front::{BY_HAND, CHECKPOINT, CHECKPOINT_BEFORE, Front, Pick, SAVES, Situation};
use tickora_app::further::Further;
use tickora_app::game::menu_key;
use tickora_app::head::{Head, Walked};
use tickora_app::input::{Held, MouseLook};
use tickora_app::journal_page::{JournalPage, Turned};
use tickora_app::nav::{Nav, nav};
use tickora_app::pack_page::{Asked, PackPage};
use tickora_app::paint::{BEHIND_WORDS, DIM, TEXT, centred, faded};
use tickora_app::report::{note, tell};
use tickora_app::saves::{Kept, Older, Written};
use tickora_app::settings::Chosen;
use tickora_app::sheet::{Letter, Reader, translated, wrapped};
use tickora_app::stack::{Block, stacked};
use tickora_app::words::PROGRESS_KEPT;
use tickora_app::{
    Action, ButtonInput, Controls, ControlsPage, Device, Game, KeyCode, KeyInput, Letters,
    MouseButton, MouseScrollDelta, Options, PadButton, PadInput, Picture, Place, Preferences,
    Saves, Show, Sound, Stage, Subtitles, Words, store,
};
use tickora_assets::AssetSet;
use tickora_core::console::{IS_BUILT_IN, Line, Word};
use tickora_core::debugging::{Values, Watched};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::sim::Loaded;
use tickora_mcp::Playable;
use tickora_objects::{CreatureMind, Glance, OnScreen, STEP_BACK};
use tickora_physics::Axes;
use tickora_play::Mover;
use tickora_project::Saving;
use tickora_render::Lines;

use crate::cellar::{Cellar, Wanted};
use crate::command::Command;
use crate::parts::{Gait, Outcome, Player};
use crate::screens::{
    CAUGHT, ESCAPED, FOR_THE_MENU, FROM_BEFORE_A_CHANGE, LOADING, LOOK, SAVED, SAVING, SETTINGS,
    TO_START_AGAIN, VIEW_WIDTHS,
};
use crate::tuning::{MAY_CROUCH, TICKS_PER_SECOND, WALKER};
use crate::{assets, console, level, look};

const BY_HAND_BEFORE: &str = "hand_before";
const NOTICE_TICKS: u64 = 3 * TICKS_PER_SECOND as u64;
const LIGHT_AGAIN_TICKS: u64 = TICKS_PER_SECOND as u64 / 2;
const MOST_SUBTITLES: usize = 3;
const LEAST_STEP_CM: f64 = 0.1;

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
    Pack,
    Journal,
    Throw,
    Turn,
    Jump,
    Crouch,
    Console,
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
        Key::Pack,
        Key::Journal,
        Key::Throw,
        Key::Turn,
        Key::Jump,
        Key::Crouch,
        Key::Console,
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
        (Key::Pack, Press::Key(KeyCode::Tab)),
        (Key::Journal, Press::Key(KeyCode::KeyJ)),
        (Key::Use, Press::Mouse(MouseButton::Left)),
        (Key::Throw, Press::Mouse(MouseButton::Right)),
        (Key::Turn, Press::Key(KeyCode::KeyQ)),
        (Key::Jump, Press::Key(KeyCode::Space)),
        (Key::Crouch, Press::Key(KeyCode::ControlLeft)),
        (Key::Console, Press::Key(KeyCode::Backquote)),
    ];
    const LAYOUTS: &'static [Layout<Key>] = &[
        (
            "Face buttons",
            &[
                (Key::Run, PadButton::LeftStick),
                (Key::Lamp, PadButton::West),
                (Key::Use, PadButton::South),
                (Key::Pack, PadButton::Select),
                (Key::Journal, PadButton::North),
                (Key::Throw, PadButton::RightTrigger),
                (Key::Turn, PadButton::LeftShoulder),
                (Key::Jump, PadButton::RightShoulder),
                (Key::Crouch, PadButton::East),
            ],
        ),
        (
            "Triggers",
            &[
                (Key::Run, PadButton::LeftTrigger),
                (Key::Lamp, PadButton::LeftShoulder),
                (Key::Use, PadButton::RightTrigger),
                (Key::Pack, PadButton::Select),
                (Key::Journal, PadButton::North),
                (Key::Throw, PadButton::RightShoulder),
                (Key::Turn, PadButton::West),
                (Key::Jump, PadButton::South),
                (Key::Crouch, PadButton::East),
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
            Key::Pack => "pack",
            Key::Journal => "journal",
            Key::Throw => "throw",
            Key::Turn => "turn",
            Key::Jump => "jump",
            Key::Crouch => "crouch",
            Key::Console => "console",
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
            Key::Pack => "Pack",
            Key::Journal => "Journal",
            Key::Throw => "Throw what you hold",
            Key::Turn => "Turn what you hold",
            Key::Jump => "Jump",
            Key::Crouch => "Crouch",
            Key::Console => "Developer console",
        }
    }

    fn is_offered(self) -> bool {
        self != Key::Console || IS_BUILT_IN
    }
}

pub struct Hints {
    pub act: String,
    pub again: String,
    pub menu: String,
    pub reader: Reader,
    pub pack: PackPage,
    pub journal: JournalPage,
    pub words: Words,
    pub subtitles: Subtitles,
}

impl Hints {
    fn new(controls: &Controls<Key>, device: Device, words: &Words) -> Hints {
        let menu = match device {
            Device::Keys => "Esc",
            Device::Pad(names) => PadButton::Start.shown(names),
        };
        let is_on_a_pad = matches!(device, Device::Pad(_));
        let mut restarts = controls.of(Key::Restart);
        let again = if restarts.any(|press| press.is_pad() == is_on_a_pad) {
            Key::Restart
        } else {
            Key::Pack
        };
        Hints {
            act: controls.shown_in(Key::Use, device, words),
            again: controls.shown_in(again, device, words),
            menu: menu.to_string(),
            reader: Reader::default(),
            pack: PackPage::default(),
            journal: JournalPage::default(),
            words: words.clone(),
            subtitles: Subtitles::default(),
        }
    }
}

impl Default for Hints {
    fn default() -> Self {
        Hints::new(&Controls::default(), Device::Keys, &Words::default())
    }
}

pub struct Window {
    stage: Stage<Cellar>,
    project: Option<PathBuf>,
    held: Held<Press>,
    controls: Controls<Key>,
    controls_file: Option<PathBuf>,
    page: Option<ControlsPage>,
    look: MouseLook,
    head: Head,
    walking: (i8, i8),
    lean: [i8; 2],
    running: bool,
    sprinting: bool,
    crouch_was_pressed: bool,
    pressed: Vec<Command>,
    before: [f64; 3],
    arrived: Option<u64>,
    saves: Option<Saves>,
    further: Further,
    uses_unsaved: Vec<(u64, u16)>,
    front: Front,
    title: String,
    pack: PackPage,
    journal: JournalPage,
    reader: Reader,
    seen: (Option<OnScreen>, Option<String>),
    pointer: (f64, f64),
    notice: Option<(String, u64)>,
    loaded: bool,
    answers: Vec<Result<String, String>>,
}

impl Game for Window {
    type Sim = Cellar;

    const NAME: &'static str = "starter-game";
    const TITLE: &'static str = "Starter Game";
    const FOLDER: &'static str = "Starter Game";
    const HAS_MENU: bool = true;
    const HAS_PROJECT: bool = true;
    const HELP: &'static str = "\nKeys: WASD walk, Shift run, Space jump, Left control crouch, F lamp, E or left button use and hold, right button throw, Q turn what you hold, wheel nearer or farther, Tab pack, J journal, R start again, Esc pause.\nOr a controller. Esc, then Controls, changes them.";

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
        level::tell_everything_anew();
        cellar.plan().tell_what_is_wrong();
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
        let (languages, mistakes) = level::languages(options.project.as_deref());
        for mistake in mistakes {
            tell(mistake);
        }
        let settings = Chosen::open(options, VIEW_WIDTHS).with_languages(languages);
        let (font, mistakes) = level::font(options.project.as_deref());
        for mistake in mistakes {
            tell(mistake);
        }
        let settings = settings.with_font(font);
        Window {
            before: eyes(stage.sim()),
            stage,
            project: options.project.clone(),
            held: Held::default(),
            controls,
            controls_file,
            page: None,
            look: MouseLook::new(options.sensitivity.unwrap_or(1.0)),
            head: Head::default(),
            walking: (0, 0),
            lean: [0, 0],
            running: false,
            sprinting: false,
            crouch_was_pressed: false,
            pressed: Vec::new(),
            arrived: None,
            saves: options
                .data
                .as_deref()
                .map(|data| Saves::new(data, Self::NAME)),
            further: Further::default(),
            uses_unsaved: Vec::new(),
            front: Front::new(settings, SETTINGS),
            title: level::name_of_the_game(options.project.as_deref())
                .unwrap_or_else(|| Self::TITLE.to_string()),
            pack: PackPage::default(),
            journal: JournalPage::default(),
            reader: Reader::default(),
            seen: (None, None),
            pointer: (-1.0, -1.0),
            notice: None,
            loaded: false,
            answers: Vec::new(),
        }
        .opened(options.opens_menu())
    }

    fn change(&mut self, place: Place) -> Result<(), String> {
        self.stage.sim_mut().change(place)?;
        self.project = place.project.map(Path::to_path_buf);
        Ok(())
    }

    fn wear(folder: &Path, assets: &Arc<AssetSet>) -> bool {
        assets::wear(folder, assets);
        true
    }

    fn letters(&self) -> Letters {
        self.front.settings.letters()
    }

    fn opens_console(&self, press: Press) -> bool {
        self.controls.act(press) == Some(Key::Console)
    }

    fn console_words(&self) -> Vec<Word> {
        console::words(self.stage.sim())
    }

    fn console_follows(&self, before: &[String]) -> Vec<String> {
        if before == ["level"] {
            return level::names(self.project.as_deref());
        }
        let cellar = self.stage.sim();
        let things = cellar.things();
        let meters = &cellar.plan().meters;
        things
            .objects()
            .could_follow(before, things.scripts(), meters)
    }

    fn console_line(&mut self, line: Line) -> Result<String, String> {
        if let ["level", name] = line.words().iter().map(String::as_str).collect::<Vec<_>>()[..]
            && !self.is_joined(name)
        {
            return self.begin_in(name);
        }
        self.pressed.push(Command::Console(line));
        Ok(String::new())
    }

    fn console_answers(&mut self) -> Vec<Result<String, String>> {
        std::mem::take(&mut self.answers)
    }

    fn console_lines(&self, show: Show) -> Vec<Lines> {
        look::debug_lines(self.stage.sim(), show)
    }

    fn mistakes(&self) -> Vec<String> {
        let things = self.stage.sim().things();
        things.mistakes().map(str::to_string).collect()
    }

    fn boxes_run(&mut self) -> tickora_app::BoxesRun {
        self.stage.sim_mut().boxes_run()
    }

    fn be_watched(&mut self, by: Option<&Watched>) {
        self.stage.sim_mut().be_watched(by);
    }

    fn values(&self, object: Option<&str>) -> Option<Values> {
        Some(self.stage.sim().values(object))
    }

    fn glance(cellar: &Cellar) -> Option<Glance> {
        Some(cellar.glance())
    }

    fn minds(cellar: &Cellar) -> Option<Vec<CreatureMind>> {
        Some(cellar.minds())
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
            if fresh && !self.front.back() {
                return self.go_on();
            }
            return Action::Stay;
        }
        if self.is_on_screen() && input.pressed {
            if fresh {
                self.on_the_screen(press);
            }
            return Action::Stay;
        }
        if let Some(action) = self.stage.escape(input) {
            self.front.open(self.kept());
            return action;
        }
        if self.stage.paused() && input.pressed {
            let pick = self.front.hear(press, self.situation());
            return pick.map_or(Action::Stay, |pick| self.picked(pick));
        }
        if input.pressed && self.page_is_open() {
            self.turn_the_note(press);
        }
        self.pressed(press, input.pressed, fresh);
        Action::Stay
    }

    fn wheel(&mut self, turn: MouseScrollDelta) {
        let down = match turn {
            MouseScrollDelta::LineDelta(_, y) => -f64::from(y),
            MouseScrollDelta::PixelDelta(at) => -at.y,
        };
        if down == 0.0 {
            return;
        }
        let nav = if down > 0.0 { Nav::Down } else { Nav::Up };
        if let Some(page) = &mut self.page {
            page.scroll::<Key>(nav);
            return;
        }
        if self.stage.paused() {
            self.front.scroll(nav, self.situation());
            return;
        }
        if !self.running() {
            return;
        }
        if self.page_is_open() {
            self.read_on(nav);
        } else if self.is_on_screen() {
            self.moved_on_the_screen(nav);
        } else if self.stage.sim().holds().is_some() {
            let notches = if down > 0.0 { -1 } else { 1 };
            self.pressed.push(Command::Farther { notches });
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
        if input.pressed && self.running() && self.is_on_screen() {
            self.on_the_screen(press);
            return Action::Stay;
        }
        if input.pressed && self.running() && self.page_is_open() {
            self.turn_the_note(press);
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
            self.front.open(self.kept());
        }
    }

    fn pointer(&mut self, x: f64, y: f64) {
        self.pointer = (x, y);
        let (at, size) = (self.pointer, self.stage.size());
        if let Some(page) = &mut self.page {
            page.point::<Key>(y, size);
        } else if self.stage.paused() {
            self.front.point(at, size, self.situation());
        } else {
            let cellar = self.stage.sim();
            match cellar.on_screen() {
                Some(OnScreen::Pack) => self.pack.point(at, size, &cellar.contents()),
                Some(OnScreen::Journal) => self.journal.point(at, size, &titles(cellar)),
                Some(OnScreen::Page(_)) | None => {}
            }
        }
    }

    fn click(&mut self) -> Action {
        let size = self.stage.size();
        if !self.stage.paused() {
            if !self.is_on_screen() {
                return Action::TakeMouse;
            }
            self.clicked_on_the_screen(size);
            return Action::Stay;
        }
        if let Some(page) = &mut self.page {
            let said = page.click(self.pointer.1, size, &mut self.controls);
            self.after_the_page(said);
            return Action::Stay;
        }
        let pick = self.front.click(self.pointer, size, self.situation());
        pick.map_or(Action::Stay, |pick| self.picked(pick))
    }

    fn mouse(&mut self, dx: f64, dy: f64) {
        self.look.moved(dx, dy);
    }

    fn focus(&mut self, focused: bool) -> bool {
        self.held.release_all();
        if !focused && !self.stage.paused() {
            self.front.open(self.kept());
        }
        let is_first = self.stage.focus(focused);
        if is_first && self.front.is_title() {
            self.stage.pause();
            return false;
        }
        is_first
    }

    fn wants_mouse(&self) -> bool {
        !self.stage.paused() && !self.is_on_screen()
    }

    fn preferences(&self) -> Preferences {
        self.front.settings.preferences()
    }

    fn elapsed(&mut self, elapsed: Duration) {
        let chosen = self.front.settings.now();
        self.look.configure(chosen.sensitivity, chosen.invert_y);
        if self.running() && !self.is_on_screen() {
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
            self.uses_unsaved.clear();
            let written = self.saves.as_mut().map(Saves::wait);
            for one in written.unwrap_or_default() {
                self.settle(one);
            }
            self.further.began_anew();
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
        let holds = self.stage.sim().holds().is_some();
        if holds && down(Key::Use) == 0 && !self.is_on_screen() {
            commands.push(Command::LetGo);
        }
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
        let is_still = (walking, lean) == ((0, 0), [0, 0]);
        let begins_to_run = running && !self.running && !is_still;
        if running != self.running {
            self.running = running;
            commands.push(Command::Run(running));
        }
        commands.extend(self.crouches_or_stands_up(begins_to_run));
        if let Some((yaw, pitch)) = self.look.take() {
            let turns = self.controls.is_down(&self.held, Key::Turn);
            commands.push(if turns && self.stage.sim().holds().is_some() {
                Command::Turn { yaw, pitch }
            } else {
                Command::Look { yaw, pitch }
            });
        }
        self.before = eyes(self.stage.sim());
        let leaves = self.is_loading();
        self.stage.step(commands);
        let answers = self.stage.sim().things().objects();
        self.answers
            .extend_from_slice(answers.told_in_the_console());
        if leaves {
            self.stage.sim().plan().tell_what_is_wrong();
            self.look.take();
            self.arrived = Some(self.stage.ticks());
        }
        let restarted = restarted || leaves;
        if restarted {
            self.before = eyes(self.stage.sim());
            self.head = Head::default();
        }
        self.head.tick(walked(self.stage.sim(), self.before));
        self.follow_the_screen();
        self.count_a_quick_death();
        self.save_what_is_wanted();
        std::mem::take(&mut self.loaded) || restarted
    }

    fn is_loading(&self) -> bool {
        self.stage.sim().is_leaving()
    }

    fn draw(&self, width: u32, height: u32) -> Picture {
        let cellar = self.stage.sim();
        let part = self.stage.alpha();
        let mut eye = look::eye(cellar);
        eye.at = look::between(self.before, eye.at, part);
        eye.movement = self.front.settings.head_movement();
        let sway = self.head.aside_and_up(part, eye.movement);
        eye.at = look::beside(eye.at, eye.yaw, sway);
        if cellar.outcome() == Outcome::Playing && cellar.look_turns_the_view() {
            let (yaw, pitch) = self.look.pending();
            let most = look::degrees(WALKER.max_pitch);
            eye.yaw += look::degrees(yaw);
            eye.pitch = (eye.pitch + look::degrees(pitch)).clamp(-most, most);
        }
        let letters = self.front.settings.letters();
        let mut canvas = Canvas::new(width, height).with(letters);
        self.write(&mut canvas);
        let mut scene = look::scene(cellar, self.stage.ticks(), eye);
        let usual = self.front.settings.view_width().into();
        scene.camera.fov = look::view_width(cellar, usual);
        Picture {
            display: self.front.settings.display(),
            ..Picture::new(scene, canvas.rects)
        }
    }

    fn keep_progress(&mut self) -> String {
        if !self.may_be_saved_now() {
            return self.what_is_kept();
        }
        match self.save_over_the_hand_save() {
            Ok(()) => "Your game was saved just now, as a save made by you. Start the game again \
                       and load it."
                .to_string(),
            Err(reason) => format!("Saving your game failed: {reason}. {}", self.what_is_kept()),
        }
    }

    fn sound() -> Option<Sound<Cellar>> {
        Some(Sound {
            mixer: Cellar::mixer(),
            render: Cellar::sound,
        })
    }
}

impl Window {
    fn is_joined(&self, name: &str) -> bool {
        let files = self.stage.sim().levels().files();
        files
            .iter()
            .any(|file| file.as_str() == name || tickora_project::level_name(file) == Some(name))
    }

    fn begin_in(&mut self, name: &str) -> Result<String, String> {
        let seed = self.stage.seed();
        let place = || Place {
            project: self.project.as_deref(),
            start: Some(name),
        };
        let fresh = Stage::new(Cellar::at(seed, place())?, seed).started_at(name);
        let save = fresh.to_save(Self::NAME);
        let save = save.map_err(|error| error.to_string())?;
        let cellar = Cellar::at(seed, place())?;
        self.stage
            .load(cellar, &save)
            .map_err(|error| error.to_string())?;
        self.settle_in(None);
        Ok(format!(
            "{name} begins anew, for no exit leads there from here"
        ))
    }

    fn opened(mut self, at_the_title: bool) -> Self {
        if at_the_title {
            self.open_the_title();
        } else {
            self.front.open(self.kept());
        }
        self
    }

    fn open_the_title(&mut self) {
        let saves = self.saves.as_ref();
        let newest = saves.and_then(|saves| saves.newest(&SAVES));
        self.front.open_title(self.kept(), newest);
    }

    fn is_on_screen(&self) -> bool {
        self.stage.sim().on_screen().is_some()
    }

    fn on_the_screen(&mut self, press: Press) {
        match self.controls.act(press) {
            Some(Key::Pack) => self.pressed.push(Command::Pack),
            Some(Key::Journal) => self.pressed.push(Command::Journal),
            _ => {
                if let Some(nav) = nav(press) {
                    self.moved_on_the_screen(nav);
                }
            }
        }
    }

    fn moved_on_the_screen(&mut self, nav: Nav) {
        let cellar = self.stage.sim();
        match cellar.on_screen() {
            Some(OnScreen::Pack) => {
                let asked = self.pack.hear(nav, &cellar.contents());
                self.asked(asked);
            }
            Some(OnScreen::Journal) => {
                let turned = self.journal.hear(nav, &titles(cellar));
                self.turned(turned);
            }
            Some(OnScreen::Page(_)) => self.read_on(nav),
            None => {}
        }
    }

    fn clicked_on_the_screen(&mut self, size: (u32, u32)) {
        let cellar = self.stage.sim();
        match cellar.on_screen() {
            Some(OnScreen::Pack) => {
                let asked = self.pack.click(self.pointer, size, &cellar.contents());
                self.asked(asked);
            }
            Some(OnScreen::Journal) => {
                let turned = self.journal.click(self.pointer, size, &titles(cellar));
                self.turned(turned);
            }
            Some(OnScreen::Page(_)) => {
                let words = self.front.words();
                let letters = self.front.settings.letters();
                let is_read =
                    with_the_letter(cellar, words, letters, |letter| self.reader.click(letter));
                if is_read == Some(true) {
                    self.pressed.push(Command::Journal);
                }
            }
            None => {}
        }
    }

    fn asked(&mut self, asked: Option<Asked>) {
        let row = |row: usize| u16::try_from(row).unwrap_or(u16::MAX);
        self.pressed.extend(asked.map(|asked| match asked {
            Asked::Close => Command::Close,
            Asked::Use(one) => Command::UseItem(row(one)),
            Asked::Combine(one, with) => Command::Combine {
                row: row(one),
                with: row(with),
            },
            Asked::Drop(one) => Command::Drop(row(one)),
        }));
    }

    fn turned(&mut self, turned: Option<Turned>) {
        self.pressed.extend(turned.map(|turned| match turned {
            Turned::Close => Command::Close,
            Turned::Read(page) => Command::Page(u16::try_from(page).unwrap_or(u16::MAX)),
        }));
    }

    fn read_on(&mut self, nav: Nav) {
        let size = self.stage.size();
        let cellar = self.stage.sim();
        let letters = self.front.settings.letters();
        let is_read = with_the_letter(cellar, self.front.words(), letters, |letter| {
            self.reader.hear(nav, letter, size)
        });
        if is_read == Some(true) && self.is_on_screen() {
            self.pressed.push(Command::Journal);
        }
    }

    fn turn_the_note(&mut self, press: Press) {
        let nav = nav(press).filter(|nav| !matches!(nav, Nav::Pick | Nav::Back));
        if let Some(nav) = nav {
            self.read_on(nav);
        }
    }

    fn follow_the_screen(&mut self) {
        let cellar = self.stage.sim();
        let note = cellar.page().map(|page| page.id.to_string());
        let now = (cellar.on_screen(), note);
        if now == self.seen {
            return;
        }
        self.reader = Reader::default();
        let was_reading = matches!(self.seen.0, Some(OnScreen::Page(_)));
        match now.0 {
            Some(OnScreen::Pack) => {
                self.pack = PackPage::default();
                self.pack
                    .speak(self.front.words(), self.front.settings.letters());
            }
            Some(OnScreen::Journal) if !was_reading => {
                self.journal = JournalPage::at_the_newest(cellar.pages().len());
                self.journal
                    .speak(self.front.words(), self.front.settings.letters());
            }
            _ => {}
        }
        self.seen = now;
    }

    fn kept(&self) -> Vec<Kept> {
        let saves = self.saves.as_ref();
        saves.map_or(Vec::new(), |saves| saves.kept(&SAVES))
    }

    fn situation(&self) -> Situation {
        let cellar = self.stage.sim();
        Situation {
            save_is_offered: cellar.plan().saving == Saving::Menu,
            is_playing: cellar.outcome() == Outcome::Playing,
            may_go_back_further: self.further.is_offered(),
        }
    }

    fn page_is_open(&self) -> bool {
        self.stage.sim().page().is_some()
    }

    pub fn said(&self) -> Option<&str> {
        let playing = self.notice.as_ref().map(|(said, _)| said.as_str());
        let paused = self.front.notice.as_deref();
        if self.stage.paused() { paused } else { playing }
    }

    pub fn offers(&self) -> Vec<Pick> {
        self.front.offers(self.situation())
    }

    pub fn front(&self) -> &Front {
        &self.front
    }

    pub fn front_mut(&mut self) -> &mut Front {
        &mut self.front
    }

    fn crouches_or_stands_up(&mut self, begins_to_run: bool) -> Option<Command> {
        let was_pressed = std::mem::take(&mut self.crouch_was_pressed);
        let cellar = self.stage.sim();
        let now = cellar.player::<Mover>().crouching;
        let wanted = if self.front.settings.now().hold_to_crouch {
            self.controls.is_down(&self.held, Key::Crouch)
        } else {
            (now && !begins_to_run) != was_pressed
        };
        let may = MAY_CROUCH && cellar.outcome() == Outcome::Playing;
        (may && wanted != now).then_some(Command::Crouch(wanted))
    }

    fn dead_zone(&self) -> f32 {
        self.controls.dead_zone as f32 / 100.0
    }

    fn pressed(&mut self, press: Press, down: bool, fresh: bool) {
        self.held.set(press, down);
        let Some(key) = self.controls.act(press).filter(|_| fresh) else {
            return;
        };
        let has_ended = self.stage.sim().outcome() != Outcome::Playing;
        self.sprinting |= key == Key::Run && press == Press::Pad(PadButton::LeftStick);
        self.crouch_was_pressed ^= key == Key::Crouch && !self.page_is_open();
        self.pressed.extend(match key {
            Key::Jump => Some(Command::Jump),
            Key::Lamp => Some(Command::Lamp),
            Key::Use => Some(Command::Use),
            Key::Restart => Some(Command::Restart),
            Key::Pack if has_ended => Some(Command::Restart),
            Key::Pack => Some(Command::Pack),
            Key::Journal => Some(Command::Journal),
            Key::Throw if self.stage.sim().holds().is_some() => Some(Command::Throw),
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

    fn begin_anew(&mut self) -> Action {
        self.pressed.clear();
        if self.stage.ticks() > 0 {
            self.pressed.push(Command::Restart);
        }
        self.go_on()
    }

    fn go_on(&mut self) -> Action {
        self.pack
            .speak(self.front.words(), self.front.settings.letters());
        self.journal
            .speak(self.front.words(), self.front.settings.letters());
        self.front.close();
        self.stage.resume();
        Action::TakeMouse
    }

    fn picked(&mut self, pick: Pick) -> Action {
        match pick {
            Pick::Continue => return self.go_on(),
            Pick::Quit => return Action::Quit,
            Pick::NewGame | Pick::Restart => return self.begin_anew(),
            Pick::MainMenu => self.open_the_title(),
            Pick::Controls => {
                let letters = self.front.settings.letters();
                self.page = Some(ControlsPage::speaking(self.front.words(), letters));
            }
            Pick::Save => {
                let said = self.save(BY_HAND).err();
                self.front.notice = Some(said.unwrap_or(SAVING.to_string()));
            }
            Pick::Open(name) => match self.load(&name) {
                Ok(()) => return self.go_on(),
                Err(reason) => self.front.notice = Some(reason),
            },
            Pick::Load | Pick::Settings | Pick::Back | Pick::No | Pick::Yes => {}
        }
        Action::Stay
    }

    fn may_be_saved_now(&self) -> bool {
        let situation = self.situation();
        self.saves.is_some()
            && situation.save_is_offered
            && situation.is_playing
            && !self.front.is_title()
            && self.stage.ticks() > 0
    }

    fn save_over_the_hand_save(&mut self) -> Result<(), String> {
        let save = self.stage.to_save(Self::NAME);
        let save = save.map_err(|error| error.to_string())?;
        let saves = self
            .saves
            .as_mut()
            .ok_or("There is no folder to save in.")?;
        saves.write_behind_over(BY_HAND, save, Older::KeptAs(BY_HAND_BEFORE));
        let written = saves.wait().into_iter().rev();
        let mut by_hand = written.filter(|one| one.name == BY_HAND);
        by_hand
            .next()
            .map_or(Err("The save was not written.".to_string()), |one| {
                one.result
            })
    }

    fn what_is_kept(&mut self) -> String {
        let written = self.saves.as_mut().map(Saves::wait);
        for one in written.unwrap_or_default() {
            self.settle(one);
        }
        let is_there = self.kept().iter().any(|kept| kept.ticks.is_ok());
        if is_there {
            "Nothing new was saved. The games saved before are kept.".to_string()
        } else {
            "Nothing new was saved, and there is no saved game to go back to.".to_string()
        }
    }

    fn count_a_quick_death(&mut self) {
        if self.stage.sim().outcome() != Outcome::Caught {
            return;
        }
        let saves = self.saves.as_ref();
        let is_there = || saves.is_some_and(|saves| saves.read(CHECKPOINT_BEFORE).is_ok());
        self.further.died(self.stage.ticks(), is_there);
    }

    fn save(&mut self, name: &str) -> Result<(), String> {
        let saves = self
            .saves
            .as_mut()
            .ok_or("There is no folder to save in.")?;
        let save = self.stage.to_save(Self::NAME);
        let save = save.map_err(|error| error.to_string())?;
        let older = if name == CHECKPOINT {
            self.further.older()
        } else {
            Older::Replaced
        };
        saves.write_behind_over(name, save, older);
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
        if written.name == CHECKPOINT && written.result.is_ok() {
            self.further.wrote_a_checkpoint();
        }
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
            self.front.keep(self.kept());
            self.front.notice = Some(said);
        } else {
            self.notice = Some((said, self.stage.ticks()));
        }
    }

    fn load(&mut self, name: &str) -> Result<(), String> {
        let saves = self
            .saves
            .as_mut()
            .ok_or("There is no folder with saves.")?;
        let save = saves.read_the_newest(name);
        for one in saves.written() {
            self.settle(one);
        }
        let mut save = save?;
        let project = self.project.as_deref();
        let start = save.start.as_deref();
        let cellar = Cellar::at(save.seed, Place { project, start }).or_else(|gone| {
            if !save.has_progress() {
                return Err(gone);
            }
            note(gone);
            save.start = None;
            let start = None;
            Cellar::at(save.seed, Place { project, start })
        })?;
        let loaded = self.stage.load(cellar, &save);
        let loaded = loaded.map_err(|error| {
            note(format!("{name} cannot be loaded: {error}"));
            FROM_BEFORE_A_CHANGE.to_string()
        })?;
        let is_changed = matches!(loaded, Loaded::WithProgress { .. });
        let kept = || (PROGRESS_KEPT.to_string(), self.stage.ticks());
        let notice = is_changed.then(kept);
        self.settle_in(notice);
        self.further.loaded(name, self.stage.ticks());
        Ok(())
    }

    fn settle_in(&mut self, notice: Option<(String, u64)>) {
        let cellar = self.stage.sim();
        let mover = cellar.player::<Mover>();
        (self.walking, self.running) = ((mover.forward, mover.right), mover.running);
        self.lean = mover.lean;
        self.before = eyes(cellar);
        self.held.release_all();
        self.head = Head::default();
        self.look.take();
        self.pressed.clear();
        self.crouch_was_pressed = false;
        self.uses_unsaved.clear();
        self.notice = notice;
        self.arrived = None;
        self.loaded = true;
    }

    fn write(&self, canvas: &mut Canvas) {
        let cellar = self.stage.sim();
        let metrics = canvas.metrics();
        let body = metrics.face(metrics.body);
        let height = canvas.height as i32;
        if let Some(page) = &self.page {
            canvas.veil([0, 0, 0, 190]);
            page.draw(canvas, &self.controls, self.stage.device());
            return;
        }
        if !self.running() {
            self.front
                .draw(canvas, &LOOK, &self.title, self.situation());
            return;
        }
        if self.is_loading() {
            let dark = self.stage.darkness();
            canvas.veil(faded([0, 0, 0, 255], dark));
            let loading = self.front.words().of(LOADING);
            centred(canvas, body, &loading, height / 2, 0, faded(TEXT, dark));
            return;
        }
        let since = self.arrived.map(|at| self.stage.ticks().saturating_sub(at));
        if let Some(since) = since.filter(|since| *since < LIGHT_AGAIN_TICKS) {
            let left = (LIGHT_AGAIN_TICKS - since) as f64 / LIGHT_AGAIN_TICKS as f64;
            canvas.veil(faded([0, 0, 0, 255], left));
        }
        let hints = Hints {
            reader: self.reader,
            pack: self.pack.clone(),
            journal: self.journal.clone(),
            subtitles: self.front.settings.now().subtitles,
            ..Hints::new(&self.controls, self.stage.device(), self.front.words())
        };
        words(canvas, cellar, &hints);
        if cellar.outcome() != Outcome::Playing {
            return;
        }
        if let Some((said, at)) = &self.notice {
            let since = self.stage.ticks().saturating_sub(*at);
            if since < NOTICE_TICKS {
                let left = (NOTICE_TICKS - since) as f64 / f64::from(TICKS_PER_SECOND);
                let said = self.front.words().of(said);
                let block = Block {
                    text: &said,
                    face: body,
                    y: height / 10,
                    color: faded(TEXT, left),
                };
                stacked(canvas, &[block], height / 2);
            }
        }
    }
}

pub fn words(canvas: &mut Canvas, cellar: &Cellar, hints: &Hints) {
    let metrics = canvas.metrics();
    let (heading, body) = (metrics.face(metrics.heading), metrics.face(metrics.body));
    let height = canvas.height as i32;
    let line = body.line as i32;
    let ended = cellar.player::<Player>();
    let ending = match ended.outcome {
        Outcome::Playing => None,
        Outcome::Escaped => Some(ESCAPED),
        Outcome::Caught => Some(CAUGHT),
    };
    let of_the_level = cellar.ending_text();
    let ending = ending.map(|usual| of_the_level.unwrap_or(usual));
    let room = canvas.width * 4 / 5;
    if let Some(ending) = ending {
        let shown = f64::from(ended.ended_ticks) / f64::from(2 * TICKS_PER_SECOND);
        canvas.veil(faded([0, 0, 0, 215], shown));
        let lines = wrapped(heading, &hints.words.of(ending), room);
        let above = heading.line as i32 * (lines.len() as i32 - 1);
        for (row, text) in (0..).zip(&lines) {
            let y = height * 2 / 5 - above + row * heading.line as i32;
            centred(canvas, heading, text, y, 0, faded(TEXT, shown));
        }
        let again = hints.words.filled(TO_START_AGAIN, &[&hints.again]);
        centred(canvas, body, &again, height * 3 / 5, 0, faded(DIM, shown));
        let menu = hints.words.filled(FOR_THE_MENU, &[&hints.menu]);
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
    let message = cellar.message().map(|(message, _)| message);
    match cellar.on_screen() {
        Some(OnScreen::Pack) => {
            hints.pack.draw(canvas, &LOOK, &cellar.contents(), message);
            draw_all(canvas, &read_out(cellar, hints, height));
            return;
        }
        Some(OnScreen::Journal) => {
            hints.journal.draw(canvas, &LOOK, &titles(cellar));
            draw_all(canvas, &read_out(cellar, hints, height));
            return;
        }
        Some(OnScreen::Page(_)) | None => {}
    }
    let is_drawn = with_the_letter(cellar, &hints.words, canvas.letters, |letter| {
        hints.reader.draw(canvas, letter, &hints.act, &hints.words);
    });
    if is_drawn.is_some() {
        draw_all(canvas, &read_out(cellar, hints, height));
        return;
    }
    draw_the_mark(canvas, cellar);
    if let Some(shown) = cellar.shown_meters() {
        shown.draw(canvas, &cellar.plan().meters);
    }
    let mut said = said_while_playing(cellar, hints, height);
    said.extend(read_out(cellar, hints, height));
    draw_all(canvas, &said);
}

fn draw_the_mark(canvas: &mut Canvas, cellar: &Cellar) {
    let Some(mark) = cellar.mark_near() else {
        return;
    };
    let mover = cellar.player::<Mover>();
    let axes = |yaw: i32, pitch: i32| {
        let [pitch, yaw] = [pitch, yaw].map(|turn| Fx::from_ratio(turn.into(), 100));
        Axes::from_degrees(pitch, yaw, Fx::ZERO)
    };
    let view = axes(mover.yaw, mover.pitch);
    let way = axes(mover.yaw + mark.yaw, mover.pitch + mark.pitch).forward;
    let along = |axis: Location| {
        let [x, y, z] = [way.x * axis.x, way.y * axis.y, way.z * axis.z];
        (x + y + z).to_f64()
    };
    let half = f64::from(canvas.width) / 2.0;
    let width = look::view_width(cellar, look::FIELD_OF_VIEW).to_radians() / 2.0;
    let out = half / width.tan() / along(view.forward);
    let x = half + along(view.right) * out;
    let y = f64::from(canvas.height) / 2.0 - along(view.up) * out;
    let is_on_a_thing = cellar
        .prompt()
        .is_some_and(|prompt| prompt.text != STEP_BACK);
    let unit = canvas.metrics().unit as i32;
    let (size, color) = if is_on_a_thing {
        (unit / 110, LOOK.chosen)
    } else {
        (unit / 220, LOOK.text)
    };
    let (size, edge) = (size.max(1), (unit / 360).max(1));
    for (reach, color) in [(size + edge, BEHIND_WORDS), (size, color)] {
        let (x, y) = (x as i32, y as i32);
        canvas.fill((x - reach, y - reach), (x + reach, y + reach), color);
    }
}

struct Told {
    text: String,
    y: i32,
    color: [u8; 4],
}

impl Told {
    fn at(y: i32, text: impl Into<String>, color: [u8; 4]) -> Told {
        Told {
            text: text.into(),
            y,
            color,
        }
    }
}

fn draw_all(canvas: &mut Canvas, said: &[Told]) {
    let metrics = canvas.metrics();
    let blocks = said.iter().map(|said| Block {
        text: &said.text,
        face: metrics.face(metrics.body),
        y: said.y,
        color: said.color,
    });
    let blocks: Vec<Block> = blocks.collect();
    stacked(canvas, &blocks, canvas.height as i32 * 24 / 25);
}

fn read_out(cellar: &Cellar, hints: &Hints, height: i32) -> Vec<Told> {
    let subtitles = cellar.subtitles().into_iter();
    let wanted = subtitles.filter(|it| hints.subtitles.shows(it.is_speech));
    let mut wanted: Vec<_> = wanted.collect();
    wanted.sort_by_key(|it| !it.is_speech);
    wanted.dedup();
    let shown = wanted.iter().take(MOST_SUBTITLES);
    shown
        .map(|it| Told::at(height, hints.words.of(&it.text), TEXT))
        .collect()
}

fn said_while_playing(cellar: &Cellar, hints: &Hints, height: i32) -> Vec<Told> {
    let mut said = Vec::new();
    if let Some(prompt) = cellar.prompt() {
        let text = hints.words.of(&prompt.text);
        let (text, color) = if prompt.usable {
            (format!("{}  {text}", hints.act), TEXT)
        } else {
            (text.into_owned(), DIM)
        };
        said.push(Told::at(height * 3 / 5, text, color));
    }
    if let Some((message, ticks_left)) = cellar.message() {
        let left = ticks_left as f64 / f64::from(TICKS_PER_SECOND);
        let message = hints.words.of(message);
        said.push(Told::at(height * 27 / 40, message, faded(TEXT, left)));
    }
    said
}

fn titles(cellar: &Cellar) -> Vec<String> {
    let pages = cellar.pages().into_iter();
    pages.map(|page| page.title).collect()
}

fn with_the_letter<T>(
    cellar: &Cellar,
    words: &Words,
    letters: Letters,
    then: impl FnOnce(&Letter) -> T,
) -> Option<T> {
    if let Some(OnScreen::Page(number)) = cellar.on_screen() {
        let pages = cellar.pages();
        let page = pages.get(number as usize)?;
        let (title, text) = translated(&page.title, &page.text, words);
        return Some(then(&Letter {
            title: &title,
            text: &text,
            letters,
        }));
    }
    let page = cellar.page()?;
    let (title, text) = translated(page.title, page.text, words);
    Some(then(&Letter {
        title: &title,
        text: &text,
        letters,
    }))
}

fn walked(cellar: &Cellar, before: [f64; 3]) -> Walked {
    let mover = cellar.player::<Mover>();
    let now = eyes(cellar);
    let gait = cellar.gait();
    Walked {
        is_moving: (now[0] - before[0]).hypot(now[1] - before[1]) > LEAST_STEP_CM,
        is_running: gait == Gait::Running,
        stride: mover.stride.to_f64(),
        length: gait.stride_cm(cellar.swims()).into(),
    }
}

fn eyes(cellar: &Cellar) -> [f64; 3] {
    look::place(&cellar.eye())
}
