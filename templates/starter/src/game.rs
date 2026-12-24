use std::path::Path;

use tickora_app::canvas::Canvas;
use tickora_app::input::{Held, MouseLook, bound};
use tickora_app::paint::{DIM, Metrics, TEXT, centred, faded};
use tickora_app::{Action, Game, KeyCode, KeyInput, Options, Picture, Place, Sound, Stage, font};
use tickora_core::noise::Location;
use tickora_mcp::Playable;

use crate::cellar::Cellar;
use crate::command::Command;
use crate::layout::EXIT;
use crate::parts::{Outcome, Player};
use crate::tuning::{TICKS_PER_SECOND, WALKER};
use crate::{level, look};

const A_WAY_OUT: &str = "Get out through the hatch.";
const A_CREATURE: &str = "It can hear you.";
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

type Places = (Location, Option<Location>);

pub struct Window {
    stage: Stage<Cellar>,
    held: Held<Key>,
    look: MouseLook,
    walking: (i8, i8),
    running: bool,
    pressed: Vec<Command>,
    before: Places,
    began: u64,
}

impl Game for Window {
    type Sim = Cellar;

    const NAME: &'static str = "starter-game";
    const TITLE: &'static str = "Starter Game";
    const HAS_PROJECT: bool = true;
    const HELP: &'static str =
        "\nKeys: WASD walk, Shift run, F lamp, E use, R start again, Esc pause.";

    fn sim(seed: u64) -> Cellar {
        Cellar::start(seed)
    }

    fn starts(project: Option<&Path>) -> Vec<String> {
        level::names(project)
    }

    fn level(place: Place) -> Option<Vec<u8>> {
        level::bytes(place).ok().map(|(_, bytes)| bytes)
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
        Window {
            before: places(stage.sim()),
            stage,
            held: Held::default(),
            look: MouseLook::new(options.sensitivity.unwrap_or(1.0)),
            walking: (0, 0),
            running: false,
            pressed: Vec::new(),
            began: 0,
        }
    }

    fn stage(&self) -> &Stage<Cellar> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Cellar> {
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
                Key::Lamp => Some(Command::Lamp),
                Key::Use => Some(Command::Use),
                Key::Restart => Some(Command::Restart),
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
        restarted
    }

    fn draw(&self, width: u32, height: u32) -> Picture {
        let cellar = self.stage.sim();
        let (player, creature) = places(cellar);
        let part = self.stage.alpha();
        let mut eye = look::eye(cellar);
        eye.at = look::between(&self.before.0, &player, part);
        let creature = self.before.1.zip(creature);
        eye.creature = creature.map(|(before, now)| look::between(&before, &now, part));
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
    fn write(&self, canvas: &mut Canvas) {
        let cellar = self.stage.sim();
        let metrics = Metrics::new(canvas.width, canvas.height);
        let (heading, body) = (font::face(metrics.heading), font::face(metrics.body));
        let height = canvas.height as i32;
        let line = body.line as i32;
        if !self.running() {
            canvas.veil([0, 0, 0, 120]);
            centred(canvas, heading, "PAUSED", height / 2, 0, TEXT);
            return;
        }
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
        let since = self.stage.ticks().saturating_sub(self.began);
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
}

fn places(cellar: &Cellar) -> Places {
    (*cellar.player(), cellar.creature().copied())
}
