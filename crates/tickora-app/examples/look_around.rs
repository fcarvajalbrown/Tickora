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
            ..Scene3::new(camera)
        };
        Picture::new(scene, Vec::new())
    }
}

fn main() -> ExitCode {
    tickora_app::run::<LookAround>()
}
