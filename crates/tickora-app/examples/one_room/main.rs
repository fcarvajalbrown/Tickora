use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::sync::{Arc, LazyLock};

use tickora_app::canvas::Canvas;
use tickora_app::input::{Held, MouseLook, bound};
use tickora_app::paint::{Metrics, TEXT, centred};
use tickora_app::{Action, Game, KeyCode, KeyInput, Options, Picture, Place, Sound, Stage, font};
use tickora_audio::component::{self, Listener};
use tickora_audio::{
    Attenuation, AudioFormat, Envelope, MixGraph, Mixer, SoundBank, SoundDef, SoundId, Source,
    SubmixId, TakeHistory, Variation,
};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent};
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::Sim;
use tickora_play::{Cell, Grid, Legend, Mover, MoverTuning};
use tickora_render::{Mesh, MeshInstance, PerspectiveCamera, PointLight, Rotator, Scene3};

#[cfg(test)]
mod tests;

const LEVELS: [(&str, &str); 2] = [
    ("room", "######\n#....#\n#...##\n#....#\n#@...#\n######\n"),
    ("hall", "########\n#@.....#\n########\n"),
];
const TILE_CM: i32 = 200;
const EYE_CM: f64 = 165.0;
const CUBE: &[u8] = include_bytes!("../../../../assets/gen/render_fixtures/meshes/cube.glb");
const STONE: [f32; 4] = [0.45, 0.42, 0.38, 1.0];
const PALE: [f32; 4] = [0.3, 0.28, 0.26, 1.0];
const DARK: [f32; 4] = [0.12, 0.12, 0.14, 1.0];
const ACROSS_THE_ROOM: i32 = 4_500;
const WALKER: MoverTuning = MoverTuning {
    walk_cm_per_tick: Fx::from_int(4),
    run_cm_per_tick: Fx::from_int(8),
    half_width_cm: 30,
    max_pitch: 8_000,
    walk_stride_cm: 90,
    run_stride_cm: 150,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Walk { forward: i8, right: i8 },
    Look { yaw: i32, pitch: i32 },
}

impl InputCodec for Command {
    fn encode(&self, out: &mut Vec<u8>) {
        match *self {
            Command::Walk { forward, right } => out.extend([0, forward as u8, right as u8]),
            Command::Look { yaw, pitch } => {
                out.push(1);
                out.extend(yaw.to_le_bytes());
                out.extend(pitch.to_le_bytes());
            }
        }
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        match *bytes {
            [0, forward, right] => Some(Command::Walk {
                forward: forward as i8,
                right: right as i8,
            }),
            [1, a, b, c, d, e, f, g, h] => Some(Command::Look {
                yaw: i32::from_le_bytes([a, b, c, d]),
                pitch: i32::from_le_bytes([e, f, g, h]),
            }),
            _ => None,
        }
    }
}

static SOUNDS: LazyLock<(Arc<SoundBank>, SoundId)> = LazyLock::new(|| {
    let mut bank = SoundBank::new();
    let step = SoundDef {
        source: Source::Noise,
        envelope: Envelope {
            attack: 60,
            release: 2_400,
            duration: 2_600,
        },
        variation: Variation {
            gain: (Fx::from_ratio(1, 10), Fx::from_ratio(1, 6)),
            pitch: (Fx::from_ratio(1, 2), Fx::from_ratio(3, 4)),
        },
        attenuation: Attenuation::None,
        submix: SubmixId::MASTER,
    };
    let step = bank.add("step", step).expect("the step is a valid sound");
    (Arc::new(bank), step)
});

struct Room {
    grid: Grid,
    world: World,
    ears: Entity,
    at: Location,
    mover: Mover,
    sound_rng: Rng,
    takes: TakeHistory,
}

fn map(start: Option<&str>) -> Option<&'static str> {
    let wanted = start.unwrap_or(LEVELS[0].0);
    let level = LEVELS.iter().find(|(name, _)| *name == wanted)?;
    Some(level.1)
}

impl Room {
    fn new(seed: u64, map: &str) -> Room {
        let cells = [
            Cell::wall(b'#'),
            Cell::open(b'.'),
            Cell::open(b'@').marked(&["start"]).exactly_one(),
        ];
        let legend = Legend::new(&cells, b'#', TILE_CM).expect("the legend is valid");
        let grid = Grid::parse(legend, map).expect("the map is valid");
        let mut world = World::new();
        component::register(&mut world);
        let ears = world.spawn();
        world
            .insert(ears, Listener::default())
            .expect("the listener is registered");
        Room {
            at: grid.centre(grid.marked("start")[0]),
            grid,
            world,
            ears,
            mover: Mover {
                yaw: ACROSS_THE_ROOM,
                ..Mover::default()
            },
            sound_rng: component::audio_rng(seed),
            takes: TakeHistory::new(),
        }
    }
}

impl Sim for Room {
    type Input = Command;

    fn step(&mut self, _tick: u64, inputs: &[InputEvent<Command>], _rng: &mut Rng) {
        component::clear(&mut self.world);
        for event in inputs {
            match event.input {
                Command::Walk { forward, right } => {
                    self.mover.forward = forward.signum();
                    self.mover.right = right.signum();
                }
                Command::Look { yaw, pitch } => self.mover.turn(&WALKER, yaw, pitch),
            }
        }
        let stride = self.mover.step(&WALKER, &self.grid, self.at);
        self.at = stride.to;
        if let Some(listener) = self.world.get_mut::<Listener>(self.ears) {
            *listener = Listener {
                location: self.at,
                yaw: Fx::from_ratio(i64::from(self.mover.yaw), 100),
            };
        }
        if stride.footfall {
            let (bank, step) = &*SOUNDS;
            let (world, rng) = (&mut self.world, &mut self.sound_rng);
            component::play(world, bank, rng, &mut self.takes, *step, self.at)
                .expect("the step is in the bank");
        }
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        Component::hash_into(&self.at, hasher);
        self.mover.hash_into(hasher);
        self.world.hash_into(hasher);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.save(parts)?;
        parts.put("walk", &(self.at, self.mover))?;
        parts.put("sound", &(&self.takes, &self.sound_rng))
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.load(parts)?;
        (self.at, self.mover) = parts.take("walk")?;
        (self.takes, self.sound_rng) = parts.take("sound")?;
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Forward,
    Back,
    Left,
    Right,
}

const KEYS: [(KeyCode, Key); 4] = [
    (KeyCode::KeyW, Key::Forward),
    (KeyCode::KeyS, Key::Back),
    (KeyCode::KeyA, Key::Left),
    (KeyCode::KeyD, Key::Right),
];

struct OneRoom {
    stage: Stage<Room>,
    held: Held<Key>,
    look: MouseLook,
    sent: (i8, i8),
    before: Location,
    cube: Arc<Mesh>,
}

impl Game for OneRoom {
    type Sim = Room;

    const NAME: &'static str = "one_room";
    const TITLE: &'static str = "One room";
    const HELP: &'static str = "\nKeys: WASD walk, mouse look, Esc pause.";
    const SESSIONS: &'static str = "one-room";

    fn sim(seed: u64) -> Room {
        Room::new(seed, LEVELS[0].1)
    }

    fn starts(_: Option<&Path>) -> Vec<String> {
        LEVELS.map(|(name, _)| name.to_string()).to_vec()
    }

    fn level(place: Place) -> Option<Vec<u8>> {
        map(place.start).map(|map| map.as_bytes().to_vec())
    }

    fn sim_at(seed: u64, place: Place) -> Result<Room, String> {
        let map = map(place.start).ok_or_else(|| format!("there is no level {:?}", place.start))?;
        Ok(Room::new(seed, map))
    }

    fn new(seed: u64, options: &Options) -> Self {
        let start = options.start.as_deref();
        let room = Self::sim_at(seed, options.place()).expect("run checks the start first");
        let mut stage = Stage::new(room, seed);
        if let Some(start) = start {
            stage = stage.started_at(start);
        }
        OneRoom {
            before: stage.sim().at,
            stage,
            held: Held::default(),
            look: MouseLook::new(options.sensitivity.unwrap_or(1.0)),
            sent: (0, 0),
            cube: Arc::new(Mesh::from_glb("cube", CUBE).expect("the cube is a valid mesh")),
        }
    }

    fn stage(&self) -> &Stage<Room> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Room> {
        &mut self.stage
    }

    fn key(&mut self, input: KeyInput) -> Action {
        if let Some(action) = self.stage.escape(input) {
            return action;
        }
        if let Some(key) = bound(&KEYS, input.code) {
            self.held.set(key, input.pressed);
        }
        Action::Stay
    }

    fn mouse(&mut self, dx: f64, dy: f64) {
        self.look.moved(dx, dy);
    }

    fn tick(&mut self) -> bool {
        let mut commands = Vec::new();
        let walk = (
            self.held.axis(Key::Forward, Key::Back),
            self.held.axis(Key::Right, Key::Left),
        );
        if walk != self.sent {
            self.sent = walk;
            let (forward, right) = walk;
            commands.push(Command::Walk { forward, right });
        }
        if let Some((yaw, pitch)) = self.look.take() {
            commands.push(Command::Look { yaw, pitch });
        }
        self.before = self.stage.sim().at;
        self.stage.step(commands);
        false
    }

    fn draw(&self, width: u32, height: u32) -> Picture {
        let room = self.stage.sim();
        let alpha = self.stage.alpha();
        let between = |from: Fx, to: Fx| from.to_f64() + (to - from).to_f64() * alpha;
        let eye = [
            between(self.before.x, room.at.x),
            between(self.before.y, room.at.y),
            EYE_CM,
        ];
        let (yaw, pitch) = self.look.pending();
        let degrees = |hundredths: i32| f64::from(hundredths) / 100.0;
        let limit = degrees(WALKER.max_pitch);
        let facing = Rotator::new(
            degrees(room.mover.pitch + pitch).clamp(-limit, limit),
            degrees(room.mover.yaw + yaw),
            0.0,
        );
        let scene = Scene3 {
            background: [0, 0, 0, 255],
            ambient: [0.01; 3],
            exposure: 1.0,
            white_point: 11.2,
            instances: cubes(room, &self.cube),
            lights: vec![PointLight {
                location: [600.0, 600.0, 260.0],
                color: [1.0, 0.78, 0.5],
                intensity: 1.6,
                attenuation_radius: 900.0,
                falloff_pow: 1.0,
                specular_color: None,
                cast_specular: true,
                affected_by_ssao: false,
                kept_in: None,
            }],
            spots: Vec::new(),
            textures: BTreeMap::new(),
            gobos: BTreeMap::new(),
            materials: BTreeMap::new(),
            sampling: Default::default(),
            fog: Default::default(),
            post: Default::default(),
            effects: Default::default(),
            tick: self.stage.ticks(),
            ..Scene3::new(PerspectiveCamera::new(eye, facing, 80.0).expect("the eye is finite"))
        };
        let mut canvas = Canvas::new(width, height);
        if !self.running() {
            canvas.veil([0, 0, 0, 120]);
            let face = font::face(Metrics::new(width, height).body);
            centred(&mut canvas, face, "PAUSED", height as i32 / 2, 0, TEXT);
        }
        Picture::new(scene, canvas.rects)
    }

    fn sound() -> Option<Sound<Room>> {
        let bank = SOUNDS.0.clone();
        let mixer = Mixer::new(AudioFormat::DEFAULT, bank, MixGraph::default());
        Some(Sound {
            mixer: mixer.expect("the bank feeds the master"),
            render: |mixer, room| mixer.render(&room.world),
        })
    }
}

fn cubes(room: &Room, cube: &Arc<Mesh>) -> Vec<MeshInstance> {
    let place = |x: Fx, y: Fx, z: f64, color| MeshInstance {
        scale: f64::from(TILE_CM) / 100.0,
        color: Some(color),
        ..MeshInstance::new(cube.clone(), [x.to_f64(), y.to_f64(), z])
    };
    let tile = f64::from(TILE_CM);
    room.grid
        .tiles()
        .flat_map(|at| {
            let centre = room.grid.centre(at);
            let column = if room.grid.blocks_walking(at) {
                vec![(tile / 2.0, STONE), (tile * 1.5, STONE)]
            } else {
                let floor = if (at.row + at.column) % 2 == 0 {
                    PALE
                } else {
                    DARK
                };
                vec![(-tile / 2.0, floor), (tile * 2.0, STONE)]
            };
            column
                .into_iter()
                .map(move |(z, color)| place(centre.x, centre.y, z, color))
        })
        .collect()
}

fn main() -> ExitCode {
    tickora_app::run::<OneRoom>()
}
