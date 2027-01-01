# tickora-app

Runs a Tickora game: the window and mouse, 60 ticks a second at any frame rate, the sound device, saved sessions and their replay, settings files, text on screen, a headless frame time measure and the common command line. A game says what it is through the `Game` trait and starts with one line. Its code names no game.

## A game in one file

This one is a lit room with eight coloured walls, and the mouse turns you round in it. It is complete, needs no asset files and is `examples/look_around.rs`, so `cargo run --release -p tickora-app --example look_around` starts it. It opens a window, pauses on Esc or when it loses focus, saves its session and replays it.

```rust,no_run
use std::collections::BTreeMap;
use std::process::ExitCode;
use std::sync::Arc;

use tickora_app::input::MouseLook;
use tickora_app::{Action, Game, KeyInput, Options, Picture, Stage};
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::Sim;
use tickora_render::{
    Mesh, MeshInstance, PerspectiveCamera, PointLight, Primitive, Rotator, Scene3,
};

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

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        parts.put("yaw", &self.yaw)
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.yaw = parts.take("yaw")?;
        Ok(())
    }
}

const SIDES: u32 = 8;
const TO_THE_WALL_CM: f32 = 300.0;

fn wall() -> Mesh {
    let half = TO_THE_WALL_CM * (std::f32::consts::PI / SIDES as f32).tan();
    Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [1.0; 4],
            positions: vec![
                [0.0, -half, 0.0],
                [0.0, half, 0.0],
                [0.0, half, 330.0],
                [0.0, -half, 330.0],
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    }
}

fn walls(mesh: &Arc<Mesh>) -> Vec<MeshInstance> {
    (0..SIDES)
        .map(|side| {
            let yaw = 360.0 * f64::from(side) / f64::from(SIDES);
            let (sin, cos) = yaw.to_radians().sin_cos();
            let away = f64::from(TO_THE_WALL_CM);
            let shade = 0.3 + 0.08 * side as f32;
            MeshInstance {
                rotation: Rotator::new(0.0, yaw, 0.0),
                color: Some([shade, 0.45, 0.4, 1.0]),
                ..MeshInstance::new(mesh.clone(), [away * cos, away * sin, 0.0])
            }
        })
        .collect()
}

struct LookAround {
    stage: Stage<Head>,
    look: MouseLook,
    wall: Arc<Mesh>,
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
            wall: Arc::new(wall()),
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
            background: [0, 0, 0, 255],
            ambient: [0.02; 3],
            exposure: 1.0,
            white_point: 11.2,
            instances: walls(&self.wall),
            lights: vec![PointLight {
                location: [150.0, 0.0, 220.0],
                color: [1.0, 0.8, 0.55],
                intensity: 1.5,
                attenuation_radius: 700.0,
                falloff_pow: 1.0,
                specular_color: None,
                cast_specular: true,
                affected_by_ssao: false,
            }],
            spots: Vec::new(),
            textures: BTreeMap::new(),
            gobos: BTreeMap::new(),
            materials: BTreeMap::new(),
            sampling: Default::default(),
            fog: Default::default(),
            post: Default::default(),
            tick: self.stage.ticks(),
            ..Scene3::new(camera)
        };
        Picture::new(scene, Vec::new())
    }
}

fn main() -> ExitCode {
    tickora_app::run::<LookAround>()
}
```

`examples/one_room` is the next step up: walking, walls that stop you, a footstep and a paused screen, in one file with its tests beside it. `cargo run --release -p tickora-app --example one_room` plays it. The coal mine (`crates/coal-mine`) is the large user, with menus, settings and a HUD.

## What a game must and may say

Required: `Sim`, `NAME`, `TITLE`, `sim`, `new`, `stage`, `stage_mut`, `key`, `tick` and `draw`. `sim(seed)` must depend on the seed alone, because a replay starts from it. `tick` steps the stage once and returns `true` when the run started again, which also starts the sound afresh.

The rest has defaults: `starts`, `sim_at` and `level` for named levels, `mouse`, `pointer`, `click`, `button` and `wheel`, `focus`, `running` and `wants_mouse` for a game with its own menus, `preferences` (fullscreen, vsync, frame limit, volume), `sound`, `preload`, `elapsed`, `replay_lines`, `HELP`, `HAS_MENU`, `HAS_PROJECT` and `SESSIONS`.

Only commands given to `Stage::step` reach the simulation. They go into the saved session, so anything else a game changes there is lost on replay.

## Levels to start at

A game with more than one place to begin gives their names in `starts`. `sim_at(seed, place)` builds the simulation of the one in `place.start`, `new` reads `options.start` and tells its stage with `started_at`, and a saved session keeps the name. `level(place)` may give the bytes the place is built from. The session then keeps a short mark of them, and `--replay` says when the level has changed since. `examples/one_room` has two levels.

A game that reads its levels from files can set `HAS_PROJECT`. `--project FOLDER` then says where `tickora.json` and `levels/` are, and `starts`, `sim_at` and `level` get that folder in `Place::project`. The editor uses it to play a level that is not saved. The starter does it in `src/level.rs`.

## A game without a window of its own

`Running<G>` is the game that `run` puts in a window: its loop, sound, mouse, pause and saved session. A program with its own window, such as the editor, can hold one instead.

- `Running::start(seed, &options)` makes it. It is silent until `open_sound`.
- `key`, `click`, `button`, `focus` and `frame(elapsed)` answer with an `Action`. On `TakeMouse` take the pointer and call `hold_mouse(true)`; on `ReleaseMouse` give it back. `mouse` turns the game only while the pointer is held. Send `button` for every mouse button, down and up, or `click` for the left one alone, not both. `wheel` is heard while the game has the focus.
- Nothing moves until `focus(true)`.
- `draw(width, height)` gives the picture. `everything` gives the first one, with all the game will need, to load before the game begins.
- `game_mut().stage_mut().record_to(path)` saves the session, every 10 seconds and when the game is dropped.

The same keys and frame times give the same hashes in a window and here.

## A picture the renderer refuses

`Scene3::check` says what the renderer refuses, such as an exposure of 0. When a game hands one over, the window keeps the last good picture and the game goes on. The reason goes to the console once and to `log.txt` at most once a second. After a whole second with nothing but refused pictures the game ends and says why.

`pictures::play_in_pictures` finds such a picture before a player does: it plays a game with a bot, asks about every tick and draws those around each change. [Making a game](../../docs/making-a-game.md#10-see-that-every-picture-can-be-drawn) shows it.

## The developer console

Every game has one, opened by the key left of 1 (`Game::opens_console`), with the commands about time, drawing and the log. A game adds commands about its world by `console_words`, which lists them, `console_line`, which turns a typed line into an input of its own, and `console_answers`. `console_follows` completes names and `console_lines` draws ways and areas. A host that is no window passes typed letters to `Running::text`. A build with `TICKORA_CONSOLE=off` has none of it. `docs/design/console.md` says why.

## Command line

| Option | Effect |
| --- | --- |
| `--seed N` | Seed of the run |
| `--start NAME` | Where to begin; `--help` lists the names of a game that has `starts` |
| `--project FOLDER` | Read `tickora.json` and the levels from this folder; only for a game with `HAS_PROJECT` |
| `--skip-menu` | Start playing at once; only for a game with `HAS_MENU` |
| `--sensitivity F` | Mouse sensitivity multiplier, for the game to use |
| `--windowed-size WxH` | Size of the window |
| `--mute` | Start silent, whatever `preferences` says, until the volume it gives changes |
| `--measure SECONDS` | Run without vsync, print frame times and exit |
| `--headless` | No window and no sound: with `--measure` draw offscreen and time each effect on the graphics card, with `--ticks` play without drawing |
| `--measure SECONDS --headless --replay PATH` | Time a saved session as it plays, until SECONDS or its end, whichever comes first. The report says how many ticks were played and whether the hashes match; a mismatch exits 1. It uses the settings of a new player and writes no saves |
| `--ticks N` | With `--headless`: play N ticks, 60 a second, with no keys, and print the seed, ticks and hashes. Nothing is saved without `--record` |
| `--record PATH` | Save the session to this `.tkil` file, not among the others |
| `--until-input-ends` | End the game and save it when its standard input is closed. The editor starts a game this way, so the game never outlives it. A game that has not ended 5 seconds later is ended by force |
| `--replay PATH` | Play a saved session with no window and compare its hashes: exits 0 on a match, 1 on a mismatch, 2 when it cannot be read. A name alone is looked for among the saved sessions |
| `--data FOLDER` | Keep settings, sessions and the log in this folder |

Sessions are saved every 10 seconds and on exit, as a `.tkil` file and a `.txt` beside it, in `Game::SESSIONS` inside the data folder. That is `work/` in a debug build. In a release build it is `%LOCALAPPDATA%\<FOLDER>` on Windows and `~/.local/share/<FOLDER>` on Linux, where `Game::FOLDER` is the title unless the game says otherwise, without the characters a folder cannot have. `data::home` copies what an older build kept in `Tickora/<NAME>` there once and leaves the old folder as it was. `run` puts the folder in `Options::data`; when a test builds a game itself it is `None`, and nothing should be saved. `data::existing` finds a file there or in the old `work/`.

`Saves` keeps saved games in `saves/` of the data folder: `Stage::to_save` makes one, `Saves::write_behind` keeps it without stopping the game and `written` says when it is on the disk or why it is not, `read_the_newest` waits for it and reads it, and `Stage::load` goes on from it, as a new session. Which saves there are and what the menu offers is the game's; `Front` offers the two of `front::SAVES`.

The screens every game needs are here too. `Front` is the title, the pause, the list of saves and the settings; `PackPage` and `JournalPage` show rows the game gives them and answer what was asked for; `Reader` draws a letter and starts a new sheet at a row `[new_page]`. `settings::Chosen` keeps the settings in `settings.txt`. `screens::Look` holds the colours of all of them. `Words` gives each of them its texts in the language the player chose, from the `Language`s given to `Chosen::with_languages`; `docs/design/words.md` has the file. They change nothing in the simulation themselves. `templates/starter/src/game.rs` uses all of it, and the coal mine draws its own menus with the same `Look`.

When a tick panics, the session keeps the hashes of the last whole tick and the reason, as `broke=` in the `.txt`. `--replay` then runs that tick too and prints `broke in tick N: reason`. It is a match when the same reason comes back. What the simulation looks like halfway through that tick is not compared, and `replay_lines` is left out.

`report::tell` prints a problem and writes it to `log.txt` in the data folder. When a game cannot start or panics, `run` says so in the terminal, or in a message box if there is none. It also leaves a folder in `crashes/` with the log, the session and the facts about the computer (`crash`).

`meters::ShownMeters` turns the meters of a project into dark edges, grain, less colour, sounds and, if a file asks for it, a bar. `head::Head` sways the view with the steps and `head::Shake` shakes it; `Chosen::head_movement` is how much of it the player wants. `Chosen::display` carries his colour-blind mode. `docs/design/meters-comfort.md` has all of it.

`Controls` holds which key, mouse button or controller button does which of a game's actions, `ControlsPage` is the page where the player changes them, and `Stage::device` says whether prompts name keys or buttons. `docs/design/app-crate.md`, "Controllers and named actions"; `templates/starter/src/game.rs` uses all of it.

On Linux, sound needs the ALSA headers and `--features alsa`. Without them the game runs silent. Controllers there need the headers of `libudev` and `--features controllers`. The text on screen is Special Elite by Astigmatic, Apache License 2.0.
