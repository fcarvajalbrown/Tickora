use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

use tickora_assets::{AssetSet, Embedded};
use tickora_core::fx::Fx;
use tickora_render::scene3::MAX_LIGHTS;
use tickora_render::{Image, Material, Mesh, MeshInstance, PointLight, Primitive, Rotator, Scene3};

use crate::component::{Brace, Lamp, Outcome, Player};
use crate::dream::Dream;
use crate::look::Eye;
use crate::movement::{RUN_STRIDE_CM, STATION_TUNING, WALK_STRIDE_CM};
use crate::objects::{FRESH_WOOD, Grip};
use crate::shared;
use crate::sim::Mine;

pub const SCALE: f64 = 0.34;
pub const LAMP_EASE_TICKS: u32 = 18;
pub const REACH_TICKS: u32 = 30;
pub const GAIT_TICKS: u32 = 12;
pub const FALL_TICKS: u32 = 24;
pub const BEAM_NEAR_CM: f64 = 30.0;
const BEAM_MIN_FORWARD_CM: f64 = 0.0;
const ROCK_RELIEF_CM: f64 = 32.0;
const FLAME_STEP: f64 = 0.03;
const FLAME_CLEAR_CM: f64 = 70.0;

const LAMP_REST: [f64; 3] = [44.0, -21.5, -12.0];
const LAMP_LOWERED: [f64; 3] = [-1.0, -1.0, -8.0];
const CAN_REST: [f64; 3] = [45.0, 15.0, -7.5];
const CAN_REACH: [f64; 3] = [9.0, -6.0, 4.0];
const CAN_SET_DOWN: [f64; 3] = [0.0, 2.0, -45.0];
const HAFT_ARM_YAW: f64 = -106.0;
const SHOULDER: [f64; 3] = [14.0, 24.0, -42.0];
const HAND_AT_REST: [f64; 3] = [22.0, 26.0, -92.0];
const ELBOW_LEANS: [f64; 3] = [-0.3, 1.0, -0.5];
const FIST_CM: f64 = 16.0;
const FOREARM_CM: f64 = 35.0;
const UPPER_ARM_CM: f64 = 36.0;
const ELBOW_CM: f64 = 5.0;
pub const ARM_CM: f64 = FOREARM_CM + UPPER_ARM_CM;
const PROP_REST: [f64; 3] = [48.0, 15.0, -12.0];
const PROP_REACH: [f64; 3] = [2.0, -4.0, 8.0];
const PROP_GIRTH: f64 = 0.3;
const PROP_LENGTH: f64 = 0.42;
const PROP_BESIDE_THE_PALM: [f64; 2] = [0.0, 0.0];
const REACH_HIDDEN: [f64; 3] = [30.0, 19.0, -34.0];
const REACH_OUT: [f64; 3] = [46.0, 9.0, -11.0];
const FLAME_LOCAL: [f64; 3] = [25.0, 0.0, -1.5];
const BEAM_LOCAL: [f64; 3] = [10.0, 0.4, 9.6];
const GLOW_FROM_FLAME: [f64; 3] = [-11.0, 9.0, 15.0];
const GLOW_INTENSITY: f32 = 0.8;
const GLOW_RADIUS_CM: f64 = 15.0;
const FLAME_LIT: [f32; 4] = [12.0, 7.0, 2.2, 1.0];
const FLAME_OUT: [f32; 4] = [0.02, 0.015, 0.01, 1.0];
const LAMP_ROLL: f64 = 12.0;
const LAMP_PITCH: f64 = 8.0;
const REACH_ROLL: f64 = 28.0;
const REACH_PITCH: f64 = 8.0;
const REACH_YAW: f64 = 22.0;
const CAN_SCALE: f64 = 0.8;
const CAN_HANDLE: [f64; 3] = [-3.0, 0.0, 43.0];
const CREASE_COSINE: f32 = 0.25;
const SHUTTER_SLIDES_CM: f64 = 9.0;
const SHUTTER_METAL: [f32; 4] = [0.5, 0.42, 0.34, 1.0];
const SLEEVE: &str = "hand_sleeve";
const FALL_CM: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub lamp: [f64; 3],
    pub carrying: Option<[f64; 3]>,
    pub reaching: Option<[f64; 3]>,
    pub propping: Option<[f64; 3]>,
    pub cranking: Option<f64>,
    pub shown: bool,
}

pub trait Bearer {
    fn body(&self) -> &Player;
    fn lamp(&self) -> &Lamp;
    fn arms(&self) -> &Brace;
    fn carries_a_prop(&self) -> bool;
    fn grip(&self) -> Grip;
    fn station_yaw(&self) -> Option<f64>;
    fn is_rock(&self, x: Fx, y: Fx) -> bool;
}

impl Bearer for Mine {
    fn body(&self) -> &Player {
        self.get(self.player())
    }

    fn lamp(&self) -> &Lamp {
        self.get(self.player())
    }

    fn arms(&self) -> &Brace {
        self.brace()
    }

    fn carries_a_prop(&self) -> bool {
        self.has_prop()
    }

    fn grip(&self) -> Grip {
        crate::look::crank_grip(self)
    }

    fn station_yaw(&self) -> Option<f64> {
        self.crank_station()
            .map(|station| f64::from(station.yaw) / 100.0)
    }

    fn is_rock(&self, x: Fx, y: Fx) -> bool {
        self.grid().is_rock(self.grid().tile_at(x, y))
    }
}

impl Bearer for Dream {
    fn body(&self) -> &Player {
        self.get(self.player())
    }

    fn lamp(&self) -> &Lamp {
        Dream::lamp(self)
    }

    fn arms(&self) -> &Brace {
        self.brace()
    }

    fn carries_a_prop(&self) -> bool {
        false
    }

    fn grip(&self) -> Grip {
        crate::look::dream::crank_grip(self)
    }

    fn station_yaw(&self) -> Option<f64> {
        Some(f64::from(self.crank_station().yaw) / 100.0)
    }

    fn is_rock(&self, x: Fx, y: Fx) -> bool {
        self.grid().blocks_sight(self.grid().tile_at(x, y))
    }
}

pub fn pose(mine: &impl Bearer, tick: u64, lamp_on: bool) -> Pose {
    let player = mine.body();
    let lamp = mine.lamp();
    let eased = smooth(f64::from(lamp.easing) / f64::from(LAMP_EASE_TICKS));
    let raised = if lamp_on { 1.0 - eased } else { eased };
    let gait = smooth(f64::from(player.gait) / f64::from(GAIT_TICKS));
    let hurry = smooth(f64::from(player.hurry) / f64::from(GAIT_TICKS));
    let stride = if player.run {
        RUN_STRIDE_CM
    } else {
        WALK_STRIDE_CM
    };
    let phase = TAU * player.stride.to_f64() / f64::from(stride);
    let reach = (PI * f64::from(REACH_TICKS - player.reach.min(REACH_TICKS))
        / f64::from(REACH_TICKS))
    .sin();
    let reach = if player.reach == 0 { 0.0 } else { reach };
    let brace = mine.arms();
    let grasp = smooth(f64::from(brace.grasp) / f64::from(STATION_TUNING.grasp_ticks));
    let fallen = fallen(player, tick);
    let time = tick as f64;
    let swing = gait * (0.9 + 1.4 * hurry);
    let body = |side: f64| {
        let idle = [
            0.0,
            0.2 * (time / 71.0 + side).sin(),
            0.3 * (time / 47.0 + side * 2.0).sin(),
        ];
        [
            idle[0] + swing * 0.5 * side * phase.sin() - 2.0 * hurry,
            idle[1] + swing * 0.6 * phase.sin(),
            idle[2] - swing * phase.cos() - 5.0 * hurry - FALL_CM * fallen,
        ]
    };
    let lowered = LAMP_LOWERED.map(|v| v * (1.0 - raised));
    let left = body(-1.0);
    let right = body(1.0);
    let carrying = (player.cans > 0 && !mine.carries_a_prop()).then(|| {
        [0, 1, 2].map(|i| CAN_REST[i] + right[i] + CAN_REACH[i] * reach + CAN_SET_DOWN[i] * grasp)
    });
    let propping = mine
        .carries_a_prop()
        .then(|| [0, 1, 2].map(|i| PROP_REST[i] + right[i] + PROP_REACH[i] * reach));
    let busy = propping.is_none() && player.reach > 0;
    let cranking = (propping.is_none() && grasp > 0.0).then_some(grasp);
    let reaching = (busy && cranking.is_none() && player.cans == 0).then(|| {
        [0, 1, 2].map(|i| REACH_HIDDEN[i] + (REACH_OUT[i] - REACH_HIDDEN[i]) * reach + right[i])
    });
    Pose {
        lamp: [0, 1, 2].map(|i| LAMP_REST[i] + lowered[i] + left[i]),
        carrying,
        propping,
        reaching,
        cranking,
        shown: player.outcome == Outcome::Playing || fallen < 1.0,
    }
}

fn arm_at_the_crank(mine: &impl Bearer, eye: Eye, reach: f64) -> [MeshInstance; 2] {
    let grip = mine.grip();
    let facing = mine.station_yaw().unwrap_or(eye.yaw);
    let body = Rotator::new(0.0, facing, 0.0).axes();
    let handle = [0, 1, 2].map(|i| grip.at[i] - eye.location[i]);
    let shoulder = turned_by(body, SHOULDER);
    let rest = turned_by(body, HAND_AT_REST);
    let wanted = [0, 1, 2].map(|i| rest[i] + (handle[i] - rest[i]) * reach);
    let joints = bent_arm(shoulder, wanted, turned_by(body, ELBOW_LEANS));
    let arm = &assets().crank_arm;
    let out_of_the_fist = if arm.leans_back { -1.0 } else { 1.0 };
    let along = grip.along.map(|v| v * out_of_the_fist);
    let limb = |mesh: &Arc<Mesh>, from: [f64; 3], to: [f64; 3]| {
        let forward = unit([0, 1, 2].map(|i| to[i] - from[i]));
        let up = across(along, forward);
        let right = cross(up, forward);
        let near = [0, 1, 2].map(|i| eye.location[i] + to[i] * SCALE);
        let mut instance = MeshInstance::new(mesh.clone(), near);
        instance.rotation = Rotator::new(
            forward[2].asin().to_degrees(),
            forward[1].atan2(forward[0]).to_degrees(),
            (-right[2]).atan2(up[2]).to_degrees(),
        );
        instance.scale = SCALE;
        instance
    };
    [
        limb(&arm.forearm, joints.elbow, joints.fist),
        limb(&arm.upper, shoulder, joints.elbow),
    ]
}

struct Joints {
    elbow: [f64; 3],
    fist: [f64; 3],
}

fn bent_arm(shoulder: [f64; 3], wanted: [f64; 3], leans: [f64; 3]) -> Joints {
    let apart = [0, 1, 2].map(|i| wanted[i] - shoulder[i]);
    let out = unit(apart);
    let length = dot(apart, apart).sqrt().min(ARM_CM);
    let along = (length * length + UPPER_ARM_CM * UPPER_ARM_CM - FOREARM_CM * FOREARM_CM)
        / (2.0 * length.max(1.0));
    let aside = (UPPER_ARM_CM * UPPER_ARM_CM - along * along)
        .max(0.0)
        .sqrt();
    let bend = across(leans, out);
    Joints {
        elbow: [0, 1, 2].map(|i| shoulder[i] + out[i] * along + bend[i] * aside),
        fist: [0, 1, 2].map(|i| shoulder[i] + out[i] * length),
    }
}

fn turned_by(axes: [[f64; 3]; 3], local: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| (0..3).map(|axis| axes[axis][i] * local[axis]).sum())
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let length = dot(v, v).sqrt().max(1e-9);
    v.map(|part| part / length)
}

fn across(v: [f64; 3], forward: [f64; 3]) -> [f64; 3] {
    let along = dot(v, forward);
    unit([0, 1, 2].map(|i| v[i] - forward[i] * along))
}

struct CrankArm {
    forearm: Arc<Mesh>,
    upper: Arc<Mesh>,
    leans_back: bool,
}

fn crank_arm(arm: &Mesh) -> CrankArm {
    let sleeve: Vec<[f64; 3]> = arm
        .primitives
        .iter()
        .filter(|primitive| primitive.material == SLEEVE)
        .flat_map(|primitive| primitive.positions.iter().map(|p| p.map(f64::from)))
        .collect();
    let count = sleeve.len().max(1) as f64;
    let middle = [0, 1, 2].map(|i| sleeve.iter().map(|p| p[i]).sum::<f64>() / count);
    let forward = unit(middle.map(|v| -v));
    let bar = [0.0, 0.0, 1.0];
    let up = across(bar, forward);
    let axes = [forward, cross(up, forward), up];
    let behind = sleeve.iter().map(|p| -dot(*p, forward));
    let cuff = behind.clone().fold(f64::MAX, f64::min);
    let end = behind.fold(FIST_CM + 1.0, f64::max);
    let shorter = (FOREARM_CM + ELBOW_CM - FIST_CM) / (end - FIST_CM);
    let longer = (UPPER_ARM_CM + 2.0 * ELBOW_CM) / (end - cuff).max(1.0);
    let forearm = reshaped(arm, axes, |x| {
        x.max(-FIST_CM) + (x + FIST_CM).min(0.0) * shorter
    });
    let mut upper = reshaped(arm, axes, |x| ELBOW_CM + (x + cuff) * longer);
    upper.name = format!("{}_upper", arm.name);
    upper.primitives.retain(|part| part.material == SLEEVE);
    CrankArm {
        forearm: Arc::new(forearm),
        upper: Arc::new(upper),
        leans_back: dot(bar, forward) > 0.0,
    }
}

fn reshaped(arm: &Mesh, axes: [[f64; 3]; 3], along: impl Fn(f64) -> f64) -> Mesh {
    let mut mesh = arm.clone();
    let aimed = |v: [f32; 3]| axes.map(|axis| dot(axis, v.map(f64::from)));
    for primitive in &mut mesh.primitives {
        for position in &mut primitive.positions {
            let [x, y, z] = aimed(*position);
            *position = [along(x), y, z].map(|v| v as f32);
        }
        for normal in &mut primitive.normals {
            *normal = aimed(*normal).map(|v| v as f32);
        }
        if let Some(map) = &mut primitive.normal_map {
            for tangent in &mut map.tangents {
                let [x, y, z] = aimed([tangent[0], tangent[1], tangent[2]]).map(|v| v as f32);
                *tangent = [x, y, z, tangent[3]];
            }
        }
    }
    mesh
}

pub fn beam_origin(mine: &impl Bearer, tick: u64, eye: Eye) -> [f64; 3] {
    let mut pose = pose(mine, tick, true);
    let player = mine.body();
    pose.lamp[2] += FALL_CM * fallen(player, tick);
    let lens = tilted(BEAM_LOCAL);
    let mut at = [0, 1, 2].map(|i| (pose.lamp[i] + lens[i]) * SCALE);
    while at[0] > BEAM_MIN_FORWARD_CM && near_rock(mine, world(eye, at), eye) {
        at[0] -= 1.0;
    }
    world(eye, at)
}

pub fn flame_place(mine: &impl Bearer, tick: u64, eye: Eye) -> [f64; 3] {
    let mut pose = pose(mine, tick, true);
    pose.lamp[2] += FALL_CM * fallen(mine.body(), tick);
    let flame = [0, 1, 2].map(|i| pose.lamp[i] + FLAME_LOCAL[i]);
    let at = |size: f64| world(eye, flame.map(|value| value * size));
    let mut size = 1.0;
    while size > SCALE && beside_rock(mine, at(size)) {
        size -= FLAME_STEP;
    }
    at(size.max(SCALE))
}

fn beside_rock(mine: &impl Bearer, at: [f64; 3]) -> bool {
    let beyond =
        |value: f64, step: f64| Fx::from_int((value + step * FLAME_CLEAR_CM).floor() as i32);
    [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
        .iter()
        .any(|(x, y)| mine.is_rock(beyond(at[0], *x), beyond(at[1], *y)))
}

fn near_rock(mine: &impl Bearer, at: [f64; 3], eye: Eye) -> bool {
    let (sin, cos) = eye.yaw.to_radians().sin_cos();
    let beyond =
        |value: f64, step: f64| Fx::from_int((value + step * ROCK_RELIEF_CM).floor() as i32);
    mine.is_rock(beyond(at[0], cos), beyond(at[1], sin))
}

pub fn add(scene: &mut Scene3, mine: &impl Bearer, tick: u64, eye: Eye, lamp_on: bool) {
    let pose = pose(mine, tick, lamp_on);
    if !pose.shown {
        return;
    }
    let assets = assets();
    scene.textures.extend(assets.textures.clone());
    scene.materials.extend(assets.materials.clone());
    let held_at = |mesh: &Arc<Mesh>, offset: [f64; 3], pitch: f64| {
        let mut instance = MeshInstance::new(mesh.clone(), world(eye, offset.map(|v| v * SCALE)));
        instance.rotation = Rotator::new(eye.pitch + pitch, eye.yaw, 0.0);
        instance.scale = SCALE;
        instance
    };
    if let Some(offset) = pose.propping {
        scene.instances.extend([
            held_at(&assets.prop_arm, offset, 0.0),
            MeshInstance {
                color: Some(FRESH_WOOD),
                ..held_at(&assets.prop, offset, 0.0)
            },
        ]);
    }
    let mut place = |mesh: &Arc<Mesh>, offset: [f64; 3], color: Option<[f32; 4]>| {
        let mut instance = held_at(mesh, offset, 0.0);
        instance.color = color;
        scene.instances.push(instance);
    };
    let held = mine.lamp().held;
    let shining = held && lamp_on && mine.lamp().charge > 0;
    let brightness = crate::look::lamp_brightness(mine.lamp().charge);
    let flame = if shining {
        [0, 1, 2, 3].map(|i| {
            if i < 3 {
                FLAME_LIT[i] * brightness
            } else {
                FLAME_LIT[i]
            }
        })
    } else {
        FLAME_OUT
    };
    if held {
        place(&assets.lamp_arm, pose.lamp, None);
        place(&assets.lantern, pose.lamp, None);
        place(&assets.flame, pose.lamp, Some(flame));
        let open = SHUTTER_SLIDES_CM * (1.0 - smooth(mine.lamp().shut_part()));
        let at = [pose.lamp[0], pose.lamp[1], pose.lamp[2] - open];
        place(&assets.shutter, at, Some(SHUTTER_METAL));
    }
    if let Some(offset) = pose.carrying {
        for mesh in carried_can() {
            place(mesh, offset, None);
        }
    }
    if let Some(offset) = pose.reaching {
        place(&assets.reach_arm, offset, None);
    }
    if let Some(reach) = pose.cranking {
        scene.instances.extend(arm_at_the_crank(mine, eye, reach));
    }
    if shining {
        let glow = [0, 1, 2].map(|i| (pose.lamp[i] + FLAME_LOCAL[i] + GLOW_FROM_FLAME[i]) * SCALE);
        let player = mine.body();
        let fading = 1.0 - fallen(player, tick) as f32;
        scene.lights.truncate(MAX_LIGHTS - 1);
        scene.lights.push(PointLight {
            location: world(eye, glow),
            color: [1.0, 0.8, 0.52],
            intensity: GLOW_INTENSITY * brightness * fading,
            attenuation_radius: GLOW_RADIUS_CM,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: false,
            kept_in: None,
        });
    }
}

pub fn carried_can() -> [&'static Arc<Mesh>; 2] {
    let assets = assets();
    [&assets.can_arm, &assets.can]
}

pub(crate) fn stock(scene: &mut Scene3) {
    let assets = assets();
    scene.textures.extend(assets.textures.clone());
    scene.materials.extend(assets.materials.clone());
    let meshes = [
        &assets.lamp_arm,
        &assets.lantern,
        &assets.flame,
        &assets.shutter,
        &assets.can_arm,
        &assets.can,
        &assets.reach_arm,
        &assets.crank_arm.forearm,
        &assets.crank_arm.upper,
        &assets.prop_arm,
        &assets.prop,
    ];
    scene
        .instances
        .extend(meshes.map(|mesh| MeshInstance::new(mesh.clone(), [0.0; 3])));
}

fn fallen(player: &Player, tick: u64) -> f64 {
    if player.ended == 0 {
        return 0.0;
    }
    smooth(tick.saturating_sub(player.ended) as f64 / f64::from(FALL_TICKS))
}

fn world(eye: Eye, local: [f64; 3]) -> [f64; 3] {
    let [forward, right, up] = Rotator::new(eye.pitch, eye.yaw, 0.0).axes();
    [0, 1, 2]
        .map(|i| eye.location[i] + forward[i] * local[0] + right[i] * local[1] + up[i] * local[2])
}

fn smooth(value: f64) -> f64 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

fn rolled(p: [f64; 3], degrees: f64) -> [f64; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [p[0], p[1] * cos + p[2] * sin, p[2] * cos - p[1] * sin]
}

fn pitched(p: [f64; 3], degrees: f64) -> [f64; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [p[0] * cos + p[2] * sin, p[1], p[2] * cos - p[0] * sin]
}

fn tilted(p: [f64; 3]) -> [f64; 3] {
    pitched(rolled(p, LAMP_ROLL), LAMP_PITCH)
}

struct Assets {
    lamp_arm: Arc<Mesh>,
    lantern: Arc<Mesh>,
    flame: Arc<Mesh>,
    shutter: Arc<Mesh>,
    can_arm: Arc<Mesh>,
    can: Arc<Mesh>,
    reach_arm: Arc<Mesh>,
    crank_arm: CrankArm,
    prop_arm: Arc<Mesh>,
    prop: Arc<Mesh>,
    textures: BTreeMap<String, Arc<Image>>,
    materials: BTreeMap<String, Material>,
}

macro_rules! rig {
    ($name:literal, $turn:expr) => {
        rig(
            $name,
            include_bytes!(concat!("../../../assets/gen/mine/meshes/", $name, ".glb")),
            $turn,
        )
    };
}

macro_rules! embedded {
    ($($file:literal,)*) => {
        &[$((
            $file,
            include_bytes!(concat!("../../../assets/gen/hand/", $file)).as_slice(),
        ),)*]
    };
}

const HANDS: Embedded = Embedded {
    label: "the player's hands",
    files: embedded![
        "materials/hand_glass.material.json",
        "materials/hand_lantern.material.json",
        "materials/hand_shutter.material.json",
        "materials/hand_flesh.material.json",
        "materials/hand_sleeve.material.json",
        "meshes/hand_can.glb",
        "meshes/hand_lamp.glb",
        "meshes/hand_lamp_flame.glb",
        "meshes/hand_lamp_shutter.glb",
        "meshes/hand_lantern.glb",
        "meshes/hand_reach.glb",
        "normals/hand_lantern.jpg",
        "normals/hand_shutter.jpg",
        "normals/hand_flesh.jpg",
        "normals/hand_sleeve.jpg",
        "textures/hand_glass.png",
        "textures/hand_lantern.jpg",
        "textures/hand_lantern_surface.jpg",
        "textures/hand_shutter.jpg",
        "textures/hand_shutter_surface.jpg",
        "textures/hand_flesh.jpg",
        "textures/hand_flesh_surface.jpg",
        "textures/hand_sleeve.jpg",
        "textures/hand_sleeve_surface.jpg",
    ],
};

fn held(set: &AssetSet, name: &str, turn: fn([f64; 3]) -> [f64; 3]) -> Arc<Mesh> {
    let mesh = set
        .mesh(name)
        .unwrap_or_else(|e| panic!("embedded {name}.glb: {e}"));
    let mut mesh = Mesh::clone(mesh);
    for primitive in &mut mesh.primitives {
        shared::normal_map(primitive);
        turned(primitive, turn);
    }
    Arc::new(mesh)
}

fn rig(name: &str, bytes: &[u8], turn: fn([f64; 3]) -> [f64; 3]) -> Arc<Mesh> {
    let mut mesh =
        Mesh::from_glb(name, bytes).unwrap_or_else(|e| panic!("embedded {name}.glb: {e}"));
    for primitive in &mut mesh.primitives {
        shared::normal_map(primitive);
        smooth_normals(&primitive.positions, &mut primitive.normals);
        turned(primitive, turn);
    }
    Arc::new(mesh)
}

fn turned(primitive: &mut Primitive, turn: fn([f64; 3]) -> [f64; 3]) {
    for position in &mut primitive.positions {
        *position = turn(position.map(f64::from)).map(|v| v as f32);
    }
    let origin = turn([0.0; 3]);
    let rotated = |v: [f32; 3]| {
        let moved = turn(v.map(f64::from));
        [0, 1, 2].map(|i| (moved[i] - origin[i]) as f32)
    };
    for normal in &mut primitive.normals {
        let [x, y, z] = rotated(*normal);
        let length = x.hypot(y).hypot(z).max(1e-9);
        *normal = [x / length, y / length, z / length];
    }
    if let Some(map) = &mut primitive.normal_map {
        for tangent in &mut map.tangents {
            let [x, y, z, hand] = *tangent;
            let [x, y, z] = rotated([x, y, z]);
            let length = x.hypot(y).hypot(z).max(1e-9);
            *tangent = [x / length, y / length, z / length, hand];
        }
    }
}

pub(crate) fn smooth_normals(positions: &[[f32; 3]], normals: &mut [[f32; 3]]) {
    let key = |p: [f32; 3]| p.map(|v| (v * 1_000.0).round() as i64);
    let mut shared: BTreeMap<[i64; 3], Vec<[f32; 3]>> = BTreeMap::new();
    for (&position, &normal) in positions.iter().zip(normals.iter()) {
        shared.entry(key(position)).or_default().push(normal);
    }
    for (&position, normal) in positions.iter().zip(normals.iter_mut()) {
        let flat = *normal;
        let mut sum = [0.0_f32; 3];
        for other in &shared[&key(position)] {
            let cosine: f32 = (0..3).map(|i| flat[i] * other[i]).sum();
            if cosine > CREASE_COSINE {
                for i in 0..3 {
                    sum[i] += other[i];
                }
            }
        }
        let length = sum.iter().map(|v| v * v).sum::<f32>().sqrt();
        if length > 0.0 {
            *normal = sum.map(|v| v / length);
        }
    }
}

fn gripping_the_handle(p: [f64; 3]) -> [f64; 3] {
    [p[0], -p[2], p[1]]
}

fn upright(p: [f64; 3]) -> [f64; 3] {
    p
}

fn behind_the_haft(p: [f64; 3]) -> [f64; 3] {
    let (sin, cos) = HAFT_ARM_YAW.to_radians().sin_cos();
    [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos, p[2]]
}

fn hugged(p: [f64; 3]) -> [f64; 3] {
    [
        p[0] * PROP_GIRTH + PROP_BESIDE_THE_PALM[0],
        p[1] * PROP_GIRTH + PROP_BESIDE_THE_PALM[1],
        p[2] * PROP_LENGTH,
    ]
}

fn open_palm(p: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = pitched(rolled(p, REACH_ROLL), REACH_PITCH);
    let (sin, cos) = REACH_YAW.to_radians().sin_cos();
    [x * cos + y * sin, y * cos - x * sin, z]
}

fn hanging_can(p: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = [0, 1, 2].map(|i| (p[i] - CAN_HANDLE[i]) * CAN_SCALE);
    [-y, x, z]
}

fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| {
        let set = AssetSet::load_what_works(&HANDS).with_normal_maps();
        let textures = set.textures.iter();
        Assets {
            lamp_arm: held(&set, "hand_lamp", upright),
            lantern: held(&set, "hand_lantern", upright),
            flame: held(&set, "hand_lamp_flame", upright),
            shutter: held(&set, "hand_lamp_shutter", upright),
            can_arm: held(&set, "hand_can", gripping_the_handle),
            can: rig!("fuel_can", hanging_can),
            reach_arm: held(&set, "hand_reach", open_palm),
            crank_arm: crank_arm(&held(&set, "hand_can", upright)),
            prop_arm: held(&set, "hand_can", behind_the_haft),
            prop: rig!("prop", hugged),
            textures: textures
                .map(|(name, texture)| (name.clone(), texture.image.clone()))
                .collect(),
            materials: set.materials.clone(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::grid::Grid;
    use crate::look;
    use crate::movement::HALF_WIDTH_CM;
    use tickora_core::input::InputLog;
    use tickora_core::rng::Rng;
    use tickora_core::sim::Runner;
    use tickora_render::camera::NEAR_PLANE;

    const YARD: &str = "#########\n#S.F..L.#\n#######.#\n#G.....M#\n#########\n";
    const SHAFT: &str = "######\n#FSL##\n##G###\n#M####\n######\n";
    const ARM_TRIANGLES: usize = 6_500;
    const LANTERN_TRIANGLES: usize = 8_600;

    fn played(script: &[(u32, Vec<Command>)]) -> Runner<Mine> {
        played_on(YARD, script)
    }

    fn played_on(layout: &str, script: &[(u32, Vec<Command>)]) -> Runner<Mine> {
        let grid = Grid::parse(layout).unwrap();
        let mut runner = Runner::new(Mine::with_grid(grid, Rng::from_seed(1)), 1);
        let mut log = InputLog::new();
        for (ticks, commands) in script {
            for &command in commands {
                log.push(runner.tick(), command);
            }
            for _ in 0..*ticks {
                runner.step(&log);
            }
        }
        runner
    }

    fn walk(forward: i8) -> Command {
        Command::Move { forward, right: 0 }
    }

    fn turn() -> Command {
        Command::Look {
            yaw: 9_000,
            pitch: 0,
        }
    }

    fn scripts() -> Vec<Vec<(u32, Vec<Command>)>> {
        let fetch = [
            (120, vec![turn(), Command::Lamp, walk(1)]),
            (20, vec![walk(0)]),
        ];
        let then = |more: &[(u32, Vec<Command>)]| [&fetch[..], more].concat();
        let mut all = vec![
            vec![(1, vec![])],
            vec![(5, vec![Command::Lamp])],
            vec![(40, vec![Command::Lamp])],
            vec![(40, vec![Command::Lamp]), (7, vec![Command::Lamp])],
            then(&[(1, vec![Command::Use]), (40, vec![])]),
        ];
        for ticks in [1, 8, 15, 22, 29] {
            all.push(then(&[(ticks, vec![Command::Use])]));
            all.push(then(&[
                (40, vec![Command::Use]),
                (ticks, vec![Command::Use]),
            ]));
        }
        for ticks in (20..80).step_by(7) {
            all.push(vec![(ticks, vec![turn(), Command::Lamp, walk(1)])]);
            all.push(vec![(
                ticks,
                vec![turn(), Command::Lamp, Command::Run(true), walk(1)],
            )]);
        }
        all
    }

    fn cranking(ticks: u32) -> Runner<Mine> {
        let west = Command::Look {
            yaw: -9_000,
            pitch: 0,
        };
        played_on(
            SHAFT,
            &[
                (40, vec![west, walk(1)]),
                (1, vec![walk(0), Command::Use]),
                (115, vec![walk(-1)]),
                (1_200, vec![walk(0)]),
                (ticks, vec![Command::Use, Command::Hold(true)]),
            ],
        )
    }

    fn until_the_hand_is_on_the_handle() -> u32 {
        (1..200)
            .find(|ticks| cranking(*ticks).sim().crank().turning)
            .expect("the player takes hold")
    }

    #[test]
    fn an_arm_of_a_persons_length_keeps_the_fist_on_the_handle_all_round() {
        let turn = crate::power::CRANK_TUNING.turn_ticks;
        let held = until_the_hand_is_on_the_handle();
        let mut heights = Vec::new();
        for ticks in (held..held + turn).step_by(8) {
            let runner = cranking(ticks);
            let mine = runner.sim();
            assert!(mine.crank().turning);
            let eye = look::eye(mine);
            let grip = look::crank_grip(mine).at;
            let handle = [0, 1, 2].map(|i| grip[i] - eye.location[i]);
            let [forearm, upper] = arm_at_the_crank(mine, eye, 1.0);
            let from_eye = |limb: &MeshInstance| {
                [0, 1, 2].map(|i| (limb.location[i] - eye.location[i]) / SCALE)
            };
            let (fist, elbow) = (from_eye(&forearm), from_eye(&upper));
            let apart = |a: [f64; 3], b: [f64; 3]| {
                let gap = [0, 1, 2].map(|i| a[i] - b[i]);
                dot(gap, gap).sqrt()
            };
            assert!(apart(fist, handle) < 0.5, "{} cm off", apart(fist, handle));
            assert!((apart(fist, elbow) - FOREARM_CM).abs() < 1e-6);
            heights.push(grip[2]);
            let can = pose(mine, runner.tick(), false).carrying;
            assert!(can.expect("the player still has the can")[2] < CAN_REST[2] - 30.0);
        }
        let spread = heights.iter().copied().fold(f64::MIN, f64::max)
            - heights.iter().copied().fold(f64::MAX, f64::min);
        assert!(spread > 45.0, "{spread}");
    }

    #[test]
    fn the_handle_stays_in_the_picture_while_it_turns() {
        let turn = crate::power::CRANK_TUNING.turn_ticks;
        let held = until_the_hand_is_on_the_handle();
        let half_width = (40.0_f64).to_radians().tan();
        for ticks in (held..held + turn).step_by(8) {
            let runner = cranking(ticks);
            let eye = look::eye(runner.sim());
            let grip = look::crank_grip(runner.sim()).at;
            let axes = Rotator::new(eye.pitch, eye.yaw, 0.0).axes();
            let seen = axes.map(|axis| dot(axis, [0, 1, 2].map(|i| grip[i] - eye.location[i])));
            let [across, up] = [seen[1] / seen[0], seen[2] / seen[0]];
            assert!(across.abs() < half_width * 0.8, "{ticks}: {across}");
            assert!(up.abs() < half_width * 9.0 / 16.0 * 0.95, "{ticks}: {up}");
        }
    }

    fn rig_of(scene: &Scene3) -> Vec<&MeshInstance> {
        let assets = assets();
        let meshes = [
            &assets.lamp_arm,
            &assets.lantern,
            &assets.flame,
            &assets.can_arm,
            &assets.can,
            &assets.reach_arm,
            &assets.crank_arm.forearm,
            &assets.crank_arm.upper,
            &assets.prop_arm,
        ];
        scene
            .instances
            .iter()
            .filter(|instance| meshes.iter().any(|mesh| Arc::ptr_eq(mesh, &instance.mesh)))
            .collect()
    }

    fn vertices(instance: &MeshInstance) -> impl Iterator<Item = [f64; 3]> {
        let model = instance.model();
        instance
            .mesh
            .primitives
            .iter()
            .flat_map(|primitive| primitive.positions.iter())
            .map(move |p| {
                let p = p.map(f64::from);
                let world = model.apply([p[0], p[1], p[2], 1.0]);
                [world[0], world[1], world[2]]
            })
    }

    #[test]
    fn the_arms_stay_inside_the_body_and_are_never_cut_open_by_the_near_plane() {
        let half_width = (40.0_f64).to_radians().tan();
        let half_height = half_width * 9.0 / 16.0;
        let turned = [1, 8, 20, 44, 60, 68, 92, 116, 140].map(|ticks| (vec![], cranking(ticks)));
        let all = scripts()
            .into_iter()
            .map(|script| (script.clone(), played(&script)))
            .chain(turned);
        for (script, runner) in all {
            let mine = runner.sim();
            let mut eye = look::eye(mine);
            for pitch in [-80.0, -30.0, 0.0, 45.0, 80.0] {
                eye.pitch = pitch;
                let scene = look::scene3(mine, runner.tick(), eye);
                let rig = rig_of(&scene);
                assert!(rig.len() >= 2, "{script:?}");
                let [forward, right, up] = Rotator::new(eye.pitch, eye.yaw, 0.0).axes();
                for instance in rig {
                    for at in vertices(instance) {
                        let from = [0, 1, 2].map(|i| at[i] - eye.location[i]);
                        let across = from[0].hypot(from[1]);
                        let arm = &assets().crank_arm;
                        let reaches_out = [&arm.forearm, &arm.upper]
                            .iter()
                            .any(|limb| Arc::ptr_eq(&instance.mesh, limb));
                        assert!(
                            reaches_out || across < f64::from(HALF_WIDTH_CM),
                            "{across} cm, {script:?}"
                        );
                        let dot = |axis: [f64; 3]| (0..3).map(|i| from[i] * axis[i]).sum::<f64>();
                        let depth = dot(forward);
                        if depth < NEAR_PLANE {
                            let on_screen = depth > 0.0
                                && dot(right).abs() < depth * half_width
                                && dot(up).abs() < depth * half_height;
                            assert!(
                                !on_screen,
                                "{} at {depth} cm, {script:?}",
                                instance.mesh.name
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_same_state_draws_the_same_scene() {
        let script = [(50, vec![turn(), Command::Lamp, walk(1)])];
        let (a, b) = (played(&script), played(&script));
        let draw = |runner: &Runner<Mine>| {
            look::scene3(runner.sim(), runner.tick(), look::eye(runner.sim()))
        };
        assert_eq!(draw(&a), draw(&b));
    }

    #[test]
    fn the_lamp_hand_sinks_when_the_lamp_is_off_and_the_right_hand_only_shows_when_busy() {
        let on = played(&[(40, vec![Command::Lamp])]);
        let off = played(&[(40, vec![])]);
        let raised = pose(on.sim(), on.tick(), true);
        let lowered = pose(off.sim(), off.tick(), false);
        assert!(raised.lamp[2] > lowered.lamp[2] + 6.0);
        assert!(lowered.reaching.is_none() && lowered.carrying.is_none());
        let fetch = [
            (120, vec![turn(), walk(1)]),
            (20, vec![walk(0)]),
            (40, vec![Command::Use]),
        ];
        let carrying = played(&fetch);
        assert!(
            pose(carrying.sim(), carrying.tick(), false)
                .carrying
                .is_some()
        );
    }

    #[test]
    fn the_hands_drop_out_of_view_after_the_end() {
        let west = Command::Look {
            yaw: -9_000,
            pitch: 0,
        };
        let escaped = played_on(
            SHAFT,
            &[
                (40, vec![west, Command::Lamp, walk(1)]),
                (1, vec![walk(0), Command::Use]),
                (40, vec![walk(-1)]),
                (1, vec![walk(0), Command::Use]),
                (75, vec![walk(-1)]),
                (950, vec![Command::Use]),
            ],
        );
        assert_eq!(escaped.sim().outcome(), Outcome::Escaped);
        let scene = look::scene3(escaped.sim(), escaped.tick(), look::eye(escaped.sim()));
        assert!(rig_of(&scene).is_empty());
    }

    #[test]
    fn each_arm_keeps_to_its_triangle_budget() {
        let assets = assets();
        for mesh in [&assets.lamp_arm, &assets.can_arm, &assets.reach_arm] {
            let arm: usize = mesh
                .primitives
                .iter()
                .filter(|p| ["hand_flesh", SLEEVE].contains(&p.material.as_str()))
                .map(|p| p.indices.len() / 3)
                .sum();
            assert!(arm > 1_000 && arm <= ARM_TRIANGLES, "{}: {arm}", mesh.name);
        }
        let lantern: usize = [&assets.lantern, &assets.shutter, &assets.flame]
            .iter()
            .flat_map(|mesh| mesh.primitives.iter())
            .map(|p| p.indices.len() / 3)
            .sum();
        assert!(lantern <= LANTERN_TRIANGLES, "{lantern}");
    }

    #[test]
    fn no_material_of_the_hand_is_taken_for_another_surface() {
        for name in assets().materials.keys() {
            assert_eq!(look::real_surface(name), None, "{name}");
        }
    }
}
