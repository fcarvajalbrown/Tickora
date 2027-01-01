use std::path::Path;

use tickora_app::canvas::Canvas;
use tickora_app::input::{Held, MouseLook, bound};
use tickora_app::paint::{Metrics, TEXT, centred, faded, plate};
use tickora_app::{Action, Game, KeyCode, KeyInput, Options, Picture, Place, Sound, Stage, font};
use tickora_mcp::Playable;

use crate::command::Command;
use crate::rooms::Rooms;
use crate::view::MOST_PITCH;
use crate::{level, look};

const TICKS_PER_SECOND: u64 = 60;
const OPENING_TICKS: u64 = 8 * TICKS_PER_SECOND;
const OPENING: [&str; 2] = [
    "Climb to the ledge, drop into the next room and crawl back.",
    "Space jump, Ctrl crouch, Shift run, F lamp, R start again",
];
const OPENING_OF_THE_CLIMBS: [&str; 2] = [
    "Climb the ladder, jump from crate to crate, push the small one, ride the lift.",
    "E climb, let go or send the lift, Space jump, Ctrl crouch, Shift run, R start again",
];

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Forward,
    Back,
    Left,
    Right,
    Run,
    Crouch,
    Jump,
    Lamp,
    Restart,
    Use,
}

const KEYS: [(KeyCode, Key); 11] = [
    (KeyCode::KeyW, Key::Forward),
    (KeyCode::KeyS, Key::Back),
    (KeyCode::KeyA, Key::Left),
    (KeyCode::KeyD, Key::Right),
    (KeyCode::ShiftLeft, Key::Run),
    (KeyCode::ControlLeft, Key::Crouch),
    (KeyCode::KeyC, Key::Crouch),
    (KeyCode::Space, Key::Jump),
    (KeyCode::KeyF, Key::Lamp),
    (KeyCode::KeyR, Key::Restart),
    (KeyCode::KeyE, Key::Use),
];

pub struct Window {
    stage: Stage<Rooms>,
    held: Held<Key>,
    look: MouseLook,
    walking: (i8, i8),
    running: bool,
    crouching: bool,
    pressed: Vec<Command>,
    before: [f64; 3],
    began: u64,
}

impl Game for Window {
    type Sim = Rooms;

    const NAME: &'static str = "rooms";
    const TITLE: &'static str = "Rooms";
    const HELP: &'static str = "\nKeys: WASD walk, Shift run, Space jump, Ctrl or C crouch, F lamp, R start again, E climb or lift, Esc pause.";

    fn sim(seed: u64) -> Rooms {
        Rooms::start(seed)
    }

    fn sim_at(seed: u64, place: Place) -> Result<Rooms, String> {
        Rooms::open(seed, place.start)
    }

    fn starts(_project: Option<&Path>) -> Vec<String> {
        level::NAMES.map(str::to_string).to_vec()
    }

    fn level(place: Place) -> Option<Vec<u8>> {
        level::bytes(place.start).ok()
    }

    fn new(seed: u64, options: &Options) -> Self {
        let start = options.start.as_deref();
        let rooms = Rooms::open(seed, start).unwrap_or_else(|error| panic!("{error}"));
        let mut stage = Stage::new(rooms, seed);
        if let Some(start) = start {
            stage = stage.started_at(start);
        }
        Window {
            before: look::place(&stage.sim().eye()),
            stage,
            held: Held::default(),
            look: MouseLook::new(options.sensitivity.unwrap_or(1.0)),
            walking: (0, 0),
            running: false,
            crouching: false,
            pressed: Vec::new(),
            began: 0,
        }
    }

    fn stage(&self) -> &Stage<Rooms> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Rooms> {
        &mut self.stage
    }

    fn key(&mut self, input: KeyInput) -> Action {
        if let Some(action) = self.stage.escape(input) {
            return action;
        }
        let Some(key) = bound(&KEYS, input.code) else {
            return Action::Stay;
        };
        self.held.set(key, input.pressed);
        if input.pressed && input.is_fresh() {
            self.pressed.extend(match key {
                Key::Jump => Some(Command::Jump),
                Key::Lamp => Some(Command::Lamp),
                Key::Restart => Some(Command::Restart),
                Key::Use => Some(Command::Use),
                _ => None,
            });
        }
        Action::Stay
    }

    fn mouse(&mut self, dx: f64, dy: f64) {
        self.look.moved(dx, dy);
    }

    fn focus(&mut self, focused: bool) -> bool {
        self.held.release_all();
        self.stage.focus(focused)
    }

    fn tick(&mut self) -> bool {
        let mut commands = std::mem::take(&mut self.pressed);
        let restarted = commands.contains(&Command::Restart);
        if restarted {
            (self.walking, self.running, self.crouching) = ((0, 0), false, false);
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
        let crouching = self.held.is_down(Key::Crouch);
        if crouching != self.crouching {
            self.crouching = crouching;
            commands.push(Command::Crouch(crouching));
        }
        if let Some((yaw, pitch)) = self.look.take() {
            commands.push(Command::Look { yaw, pitch });
        }
        self.before = look::place(&self.stage.sim().eye());
        self.stage.step(commands);
        if restarted {
            self.before = look::place(&self.stage.sim().eye());
        }
        restarted
    }

    fn draw(&self, width: u32, height: u32) -> Picture {
        let rooms = self.stage.sim();
        let mut eye = look::eye(rooms);
        eye.at = look::between(self.before, eye.at, self.stage.alpha());
        let (yaw, pitch) = self.look.pending();
        let most = look::degrees(MOST_PITCH);
        eye.yaw += look::degrees(yaw);
        eye.pitch = (eye.pitch + look::degrees(pitch)).clamp(-most, most);
        let mut canvas = Canvas::new(width, height);
        self.write(&mut canvas);
        Picture::new(look::scene(rooms, self.stage.ticks(), eye), canvas.rects)
    }

    fn sound() -> Option<Sound<Rooms>> {
        Some(Sound {
            mixer: Rooms::mixer(),
            render: Rooms::sound,
        })
    }
}

impl Window {
    fn write(&self, canvas: &mut Canvas) {
        if !self.running() {
            let heading = font::face(Metrics::new(canvas.width, canvas.height).heading);
            let height = canvas.height as i32;
            canvas.veil([0, 0, 0, 120]);
            centred(canvas, heading, "PAUSED", height / 2, 0, TEXT);
            return;
        }
        words(canvas, self.stage.sim(), self.stage.ticks(), self.began);
    }
}

pub fn words(canvas: &mut Canvas, rooms: &Rooms, tick: u64, began: u64) {
    let body = font::face(Metrics::new(canvas.width, canvas.height).body);
    let height = canvas.height as i32;
    let since = tick.saturating_sub(began);
    let opening = if rooms.climbs().is_some() {
        OPENING_OF_THE_CLIMBS
    } else {
        OPENING
    };
    if since < OPENING_TICKS {
        let left = (OPENING_TICKS - since) as f64 / TICKS_PER_SECOND as f64;
        let widths = opening.iter().map(|text| body.width(text, 0));
        let width = widths.max().unwrap_or(0);
        let at = ((canvas.width as i32 - width as i32) / 2, height * 3 / 4);
        plate(canvas, body, at, (width, opening.len()), left);
        for (row, text) in (0..).zip(opening) {
            let y = at.1 + row * body.line as i32;
            centred(canvas, body, text, y, 0, faded(TEXT, left));
        }
    }
}
