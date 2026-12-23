# tickora-app

Runs a Tickora game: the window and mouse, 60 ticks a second at any frame rate, the sound device, saved sessions and their replay, settings files, text on screen, a headless frame time measure and the common command line. A game says what it is through the `Game` trait and starts with one line. Its code names no game.

## A game in one file

This one has a lamp you turn round and nothing to bump into. It is complete: it opens a window, pauses on Esc or when it loses focus, saves its session and replays it.

```rust,no_run
use std::collections::BTreeMap;
use std::process::ExitCode;

use tickora_app::input::MouseLook;
use tickora_app::{Action, Game, KeyInput, Options, Picture, Stage};
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent};
use tickora_core::rng::Rng;
use tickora_core::sim::Sim;
use tickora_render::{PerspectiveCamera, Rotator, Scene3};

struct Turn(i32);

impl InputCodec for Turn {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend(self.0.to_le_bytes());
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        Some(Turn(i32::from_le_bytes(bytes.try_into().ok()?)))
    }
}

#[derive(Default)]
struct Head {
    yaw: i32,
}

impl Sim for Head {
    type Input = Turn;

    fn step(&mut self, _tick: u64, inputs: &[InputEvent<Turn>], _rng: &mut Rng) {
        for event in inputs {
            self.yaw = (self.yaw + event.input.0).rem_euclid(36_000);
        }
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        hasher.write_i32(self.yaw);
    }
}

struct LookAround {
    stage: Stage<Head>,
    look: MouseLook,
}

impl Game for LookAround {
    type Sim = Head;

    const NAME: &'static str = "look-around";
    const TITLE: &'static str = "Look around";

    fn sim(_seed: u64) -> Head {
        Head::default()
    }

    fn new(seed: u64, options: &Options) -> Self {
        LookAround {
            stage: Stage::new(Self::sim(seed), seed),
            look: MouseLook::new(options.sensitivity.unwrap_or(1.0)),
        }
    }

    fn stage(&self) -> &Stage<Head> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Head> {
        &mut self.stage
    }

    fn key(&mut self, input: KeyInput) -> Action {
        self.stage.escape(input).unwrap_or(Action::Stay)
    }

    fn mouse(&mut self, dx: f64, dy: f64) {
        self.look.moved(dx, dy);
    }

    fn tick(&mut self) -> bool {
        let turn = self.look.take().map(|(yaw, _)| Turn(yaw));
        self.stage.step(turn);
        false
    }

    fn draw(&self, _width: u32, _height: u32) -> Picture {
        let yaw = f64::from(self.stage.sim().yaw + self.look.pending().0) / 100.0;
        let camera = PerspectiveCamera::new([0.0, 0.0, 165.0], Rotator::new(0.0, yaw, 0.0), 80.0)
            .expect("the eye is finite");
        let scene = Scene3 {
            background: [24, 24, 28, 255],
            ambient: [0.1; 3],
            exposure: 1.0,
            white_point: 11.2,
            instances: Vec::new(),
            lights: Vec::new(),
            spots: Vec::new(),
            textures: BTreeMap::new(),
            gobos: BTreeMap::new(),
            materials: BTreeMap::new(),
            sampling: Default::default(),
            fog: Default::default(),
            post: Default::default(),
            tick: self.stage.ticks(),
            camera,
        };
        Picture::new(scene, Vec::new())
    }
}

fn main() -> ExitCode {
    tickora_app::run::<LookAround>()
}
```

`examples/one_room` is the next step up: walls, walking, a footstep and a paused screen, in one file with its tests beside it. `cargo run --release -p tickora-app --example one_room` plays it. The coal mine (`crates/coal-mine`) is the large user, with menus, settings and a HUD.

## What a game must and may say

Required: `Sim`, `NAME`, `TITLE`, `sim`, `new`, `stage`, `stage_mut`, `key`, `tick` and `draw`. `sim(seed)` must depend on the seed alone, because a replay starts from it. `tick` steps the stage once and returns `true` when the run started again, which also starts the sound afresh.

The rest has defaults: `mouse`, `pointer` and `click`, `focus`, `running` and `wants_mouse` for a game with its own menus, `preferences` (fullscreen, vsync, frame limit, volume), `sound`, `preload`, `elapsed`, `replay_lines`, `HELP`, `HAS_MENU` and `SESSIONS`.

Only commands given to `Stage::step` reach the simulation. They go into the saved session, so anything else a game changes there is lost on replay.

## Command line

| Option | Effect |
| --- | --- |
| `--seed N` | Seed of the run |
| `--skip-menu` | Start playing at once; only for a game with `HAS_MENU` |
| `--sensitivity F` | Mouse sensitivity multiplier, for the game to use |
| `--windowed-size WxH` | Size of the window |
| `--mute` | Start silent |
| `--measure SECONDS` | Run without vsync, print frame times and exit |
| `--headless` | With `--measure`: draw offscreen, with no window and no sound |
| `--replay PATH` | Play a saved session with no window and compare its hashes: exits 0 on a match, 1 on a mismatch, 2 when it cannot be read |

Sessions are saved every 10 seconds and on exit, as a `.tkil` file and a `.txt` beside it, in `Game::SESSIONS` under the working directory.

On Linux, sound needs the ALSA headers and `--features alsa`. Without them the game runs silent. The text on screen is Special Elite by Astigmatic, Apache License 2.0.
