use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

use tickora_core::fx::Fx;
use tickora_render::{Image, Material, Mesh, MeshInstance, PointLight, Rotator, Scene3};

use crate::component::{Lamp, Outcome, Player};
use crate::grid::Grid;
use crate::look::Eye;
use crate::movement::{RUN_STRIDE_CM, WALK_STRIDE_CM};
use crate::objects::{self, FRESH_WOOD};
use crate::power::BREACH_TUNING;
use crate::shared;
use crate::sim::{Mine, RELEASE_TICKS, THROW_TICKS};

pub const SCALE: f64 = 0.34;
pub const LAMP_EASE_TICKS: u32 = 18;
pub const REACH_TICKS: u32 = 30;
pub const GAIT_TICKS: u32 = 12;
pub const FALL_TICKS: u32 = 24;
pub const BEAM_NEAR_CM: f64 = 30.0;
const BEAM_MIN_FORWARD_CM: f64 = 0.0;
const ROCK_RELIEF_CM: f64 = 32.0;

const LAMP_REST: [f64; 3] = [44.0, -21.5, -12.0];
const LAMP_LOWERED: [f64; 3] = [-1.0, -1.0, -8.0];
const CAN_REST: [f64; 3] = [45.0, 15.0, -7.5];
const CAN_REACH: [f64; 3] = [9.0, -6.0, 4.0];
const CAN_SET_DOWN: [f64; 3] = [0.0, 2.0, -45.0];
const PICK_ARM_YAW: f64 = -106.0;
const PICK_WRIST_PART: f64 = 0.35;
const PICK_LIFT_PART: f64 = 0.62;
const CRANK_CIRCLE: f64 = 6.0;
const CRANK_LIFT: f64 = 3.0;
const PICK_HIDDEN: [f64; 3] = [49.5, 15.0, -61.0];
const PICK_READY: [f64; 3] = [49.5, 14.0, -14.0];
const PICK_RAISED: [f64; 3] = [50.0, 16.0, 2.0];
const PICK_STRUCK: [f64; 3] = [47.0, 9.0, -9.0];
const PICK_READY_PITCH: f64 = -12.0;
const PICK_RAISED_PITCH: f64 = 2.0;
const PICK_STRUCK_PITCH: f64 = -66.0;
const PROP_REST: [f64; 3] = [48.0, 15.0, -12.0];
const PROP_REACH: [f64; 3] = [2.0, -4.0, 8.0];
const PROP_GIRTH: f64 = 0.3;
const PROP_LENGTH: f64 = 0.42;
const PROP_BESIDE_THE_PALM: [f64; 2] = [0.0, 0.0];
const THROW_BACK: [f64; 3] = [49.5, 16.0, 0.0];
const THROW_FORWARD: [f64; 3] = [52.0, 5.0, -4.0];
const THROW_FORWARD_PART: f64 = 0.35;
const LUMP_SCALE: f64 = 0.62;
const LUMP_IN_FIST: [f64; 3] = [0.0, 0.0, 2.5];
const REACH_HIDDEN: [f64; 3] = [30.0, 19.0, -34.0];
const REACH_OUT: [f64; 3] = [46.0, 9.0, -11.0];
const FLAME_LOCAL: [f64; 3] = [25.0, 0.0, -1.5];
const BEAM_LOCAL: [f64; 3] = [10.0, 0.4, 9.6];
const GLOW_FROM_FLAME: [f64; 3] = [-11.0, 9.0, 15.0];
const GLOW_INTENSITY: f32 = 1.9;
const GLOW_RADIUS_CM: f64 = 15.0;
const FLAME_LIT: [f32; 4] = [12.0, 7.0, 2.2, 1.0];
const FLAME_OUT: [f32; 4] = [0.02, 0.015, 0.01, 1.0];
const LAMP_ROLL: f64 = 12.0;
const LAMP_PITCH: f64 = 8.0;
const REACH_ROLL: f64 = 28.0;
const REACH_PITCH: f64 = 8.0;
const REACH_YAW: f64 = 22.0;
const PICK_SCALE: f64 = 0.7;
const CAN_SCALE: f64 = 0.8;
const CAN_HANDLE: [f64; 3] = [-3.0, 0.0, 43.0];
const CREASE_COSINE: f32 = 0.25;
const FALL_CM: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub lamp: [f64; 3],
    pub carrying: Option<[f64; 3]>,
    pub reaching: Option<[f64; 3]>,
    pub throwing: Option<([f64; 3], bool)>,
    pub propping: Option<[f64; 3]>,
    pub swinging: Option<([f64; 3], f64)>,
    pub shown: bool,
}

pub fn pose(mine: &Mine, tick: u64, lamp_on: bool) -> Pose {
    let player: &Player = mine.get(mine.player());
    let lamp: &Lamp = mine.get(mine.player());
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
    let pick = pick_swing(mine, reach);
    let crank = crank_turn(mine).map(|turn| {
        [
            0.0,
            -CRANK_CIRCLE * reach * turn.sin(),
            reach * (CRANK_LIFT + CRANK_CIRCLE * turn.cos()),
        ]
    });
    let circle = crank.unwrap_or_default();
    let can_reach = if crank.is_some() || pick.is_some() {
        CAN_SET_DOWN
    } else {
        CAN_REACH
    };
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
    let throwing = throw_swing(mine);
    let carrying = (player.cans > 0 && throwing.is_none() && !mine.has_prop())
        .then(|| [0, 1, 2].map(|i| CAN_REST[i] + right[i] + can_reach[i] * reach));
    let propping = mine
        .has_prop()
        .then(|| [0, 1, 2].map(|i| PROP_REST[i] + right[i] + PROP_REACH[i] * reach));
    let free = throwing.is_none()
        && pick.is_none()
        && propping.is_none()
        && (player.cans == 0 || crank.is_some());
    let reaching = (free && player.reach > 0).then(|| {
        [0, 1, 2].map(|i| {
            REACH_HIDDEN[i] + (REACH_OUT[i] - REACH_HIDDEN[i]) * reach + right[i] + circle[i]
        })
    });
    Pose {
        lamp: [0, 1, 2].map(|i| LAMP_REST[i] + lowered[i] + left[i]),
        carrying,
        propping,
        throwing: throwing.map(|(at, held)| ([0, 1, 2].map(|i| at[i] + right[i]), held)),
        reaching,
        swinging: pick.map(|(at, pitch)| ([0, 1, 2].map(|i| at[i] + right[i]), pitch)),
        shown: mine.outcome() == Outcome::Playing || fallen < 1.0,
    }
}

fn pick_swing(mine: &Mine, reach: f64) -> Option<([f64; 3], f64)> {
    mine.at_a_weak_wall().filter(|_| reach > 0.0)?;
    let swing = mine.swing().map_or(0, |wall| wall.swing);
    let strike = f64::from(BREACH_TUNING.strike_at);
    let whole = f64::from(BREACH_TUNING.swing_ticks);
    let now = f64::from(swing);
    let lift = strike * PICK_LIFT_PART;
    let between = |from: ([f64; 3], f64), to: ([f64; 3], f64), part: f64| {
        let part = part.clamp(0.0, 1.0);
        let mixed = |a: f64, b: f64| a + (b - a) * part;
        (
            [0, 1, 2].map(|i| mixed(from.0[i], to.0[i])),
            mixed(from.1, to.1),
        )
    };
    let ready = (PICK_READY, PICK_READY_PITCH);
    let raised = (PICK_RAISED, PICK_RAISED_PITCH);
    let struck = (PICK_STRUCK, PICK_STRUCK_PITCH);
    let swung = if now < lift {
        between(ready, raised, smooth(now / lift))
    } else if now <= strike {
        let fall = (now - lift) / (strike - lift);
        between(raised, struck, fall * fall)
    } else {
        between(struck, ready, smooth((now - strike) / (whole - strike)))
    };
    Some(between(
        (PICK_HIDDEN, PICK_READY_PITCH),
        swung,
        smooth(reach),
    ))
}

fn throw_swing(mine: &Mine) -> Option<([f64; 3], bool)> {
    let left = mine.belt().throwing;
    if left == 0 {
        return None;
    }
    let mixed = |from: [f64; 3], to: [f64; 3], part: f64| {
        let part = smooth(part);
        [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * part)
    };
    let held = left > RELEASE_TICKS;
    let at = if held {
        let part = f64::from(THROW_TICKS - left) / f64::from(THROW_TICKS - RELEASE_TICKS);
        mixed(PICK_HIDDEN, THROW_BACK, part * 1.4)
    } else {
        let part = f64::from(RELEASE_TICKS - left) / f64::from(RELEASE_TICKS);
        if part < THROW_FORWARD_PART {
            mixed(THROW_BACK, THROW_FORWARD, part / THROW_FORWARD_PART)
        } else {
            let rest = (part - THROW_FORWARD_PART) / (1.0 - THROW_FORWARD_PART);
            mixed(THROW_FORWARD, REACH_HIDDEN, rest)
        }
    };
    Some((at, held))
}

fn crank_turn(mine: &Mine) -> Option<f64> {
    let crank = mine.crank();
    let used = crank.turned > 0 && mine.by_the_lift();
    used.then(|| objects::crank_roll(*crank).to_radians())
}

pub fn beam_origin(mine: &Mine, tick: u64, eye: Eye) -> [f64; 3] {
    let mut pose = pose(mine, tick, true);
    let player: &Player = mine.get(mine.player());
    pose.lamp[2] += FALL_CM * fallen(player, tick);
    let lens = tilted(BEAM_LOCAL);
    let mut at = [0, 1, 2].map(|i| (pose.lamp[i] + lens[i]) * SCALE);
    while at[0] > BEAM_MIN_FORWARD_CM && near_rock(mine.grid(), world(eye, at), eye) {
        at[0] -= 1.0;
    }
    world(eye, at)
}

fn near_rock(grid: &Grid, at: [f64; 3], eye: Eye) -> bool {
    let (sin, cos) = eye.yaw.to_radians().sin_cos();
    let beyond =
        |value: f64, step: f64| Fx::from_int((value + step * ROCK_RELIEF_CM).floor() as i32);
    grid.is_rock(grid.tile_at(beyond(at[0], cos), beyond(at[1], sin)))
}

pub fn add(scene: &mut Scene3, mine: &Mine, tick: u64, eye: Eye, lamp_on: bool) {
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
    if let Some((offset, pitch)) = pose.swinging {
        scene.instances.extend([
            held_at(&assets.pick_arm, offset, pitch * PICK_WRIST_PART),
            held_at(&assets.pick, offset, pitch),
        ]);
    }
    if let Some(offset) = pose.propping {
        scene.instances.extend([
            held_at(&assets.pick_arm, offset, 0.0),
            MeshInstance {
                color: Some(FRESH_WOOD),
                ..held_at(&assets.prop, offset, 0.0)
            },
        ]);
    }
    if let Some((offset, held)) = pose.throwing {
        let arm = if held {
            &assets.pick_arm
        } else {
            &assets.reach_arm
        };
        scene.instances.push(held_at(arm, offset, 0.0));
        if held {
            let fist = [0, 1, 2].map(|i| offset[i] + LUMP_IN_FIST[i]);
            scene.instances.push(held_at(&assets.lump, fist, 0.0));
        }
    }
    let mut place = |mesh: &Arc<Mesh>, offset: [f64; 3], color: Option<[f32; 4]>| {
        let mut instance = held_at(mesh, offset, 0.0);
        instance.color = color;
        scene.instances.push(instance);
    };
    let held = mine.has_lamp();
    let shining = held && lamp_on && mine.lamp_charge().0 > 0;
    let brightness = crate::look::lamp_brightness(mine.lamp_charge().0);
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
        place(&assets.flame, pose.lamp, Some(flame));
    }
    if let Some(offset) = pose.carrying {
        for mesh in carried_can() {
            place(mesh, offset, None);
        }
    }
    if let Some(offset) = pose.reaching {
        place(&assets.reach_arm, offset, None);
    }
    if shining {
        let glow = [0, 1, 2].map(|i| (pose.lamp[i] + FLAME_LOCAL[i] + GLOW_FROM_FLAME[i]) * SCALE);
        let player: &Player = mine.get(mine.player());
        let fading = 1.0 - fallen(player, tick) as f32;
        scene.lights.push(PointLight {
            location: world(eye, glow),
            color: [1.0, 0.8, 0.52],
            intensity: GLOW_INTENSITY * brightness * fading,
            attenuation_radius: GLOW_RADIUS_CM,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: true,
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
        &assets.flame,
        &assets.can_arm,
        &assets.can,
        &assets.reach_arm,
        &assets.pick_arm,
        &assets.pick,
        &assets.prop,
        &assets.lump,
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
    flame: Arc<Mesh>,
    can_arm: Arc<Mesh>,
    can: Arc<Mesh>,
    reach_arm: Arc<Mesh>,
    pick_arm: Arc<Mesh>,
    pick: Arc<Mesh>,
    prop: Arc<Mesh>,
    lump: Arc<Mesh>,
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

macro_rules! texture {
    ($name:literal) => {
        (
            $name.to_string(),
            shared::png(
                $name,
                include_bytes!(concat!("../../../assets/gen/mine/textures/", $name, ".png")),
            ),
        )
    };
}

fn rig(name: &str, bytes: &[u8], turn: fn([f64; 3]) -> [f64; 3]) -> Arc<Mesh> {
    let mut mesh =
        Mesh::from_glb(name, bytes).unwrap_or_else(|e| panic!("embedded {name}.glb: {e}"));
    for primitive in &mut mesh.primitives {
        shared::normal_map(primitive);
        smooth_normals(&primitive.positions, &mut primitive.normals);
        for position in &mut primitive.positions {
            *position = turn(position.map(f64::from)).map(|v| v as f32);
        }
        let origin = turn([0.0; 3]);
        for normal in &mut primitive.normals {
            let moved = turn(normal.map(f64::from));
            let direction = [0, 1, 2].map(|i| moved[i] - origin[i]);
            let length = direction.iter().map(|v| v * v).sum::<f64>().sqrt();
            *normal = direction.map(|v| (v / length.max(1e-9)) as f32);
        }
        let rotated = |v: [f32; 3]| {
            let moved = turn(v.map(f64::from));
            [0, 1, 2].map(|i| (moved[i] - origin[i]) as f32)
        };
        if let Some(map) = &mut primitive.normal_map {
            for tangent in &mut map.tangents {
                let [x, y, z, hand] = *tangent;
                let [x, y, z] = rotated([x, y, z]);
                let length = x.hypot(y).hypot(z).max(1e-9);
                *tangent = [x / length, y / length, z / length, hand];
            }
        }
        let shade: [f32; 3] = match primitive.material.as_str() {
            "flesh" => [0.92, 0.9, 0.9],
            "nail" => [1.15, 1.1, 1.08],
            "wrap" => [0.68, 0.68, 0.66],
            "sleeve" => [0.3, 0.3, 0.3],
            _ => [1.0; 3],
        };
        for (channel, factor) in primitive.base_color.iter_mut().zip(shade) {
            *channel *= factor;
        }
    }
    Arc::new(mesh)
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
    let (sin, cos) = PICK_ARM_YAW.to_radians().sin_cos();
    [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos, p[2]]
}

fn held_by_the_haft(p: [f64; 3]) -> [f64; 3] {
    p.map(|v| v * PICK_SCALE)
}

fn in_the_fist(p: [f64; 3]) -> [f64; 3] {
    p.map(|v| v * LUMP_SCALE)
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

fn material(name: &str, specular: f32, power: f32) -> (String, Material) {
    let shine = Material {
        specular: [specular; 3],
        specular_power: power,
    };
    (name.to_string(), shine)
}

fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| Assets {
        lamp_arm: rig!("hand_lamp", upright),
        flame: rig!("hand_lamp_flame", upright),
        can_arm: rig!("hand_can", gripping_the_handle),
        can: rig!("fuel_can", hanging_can),
        reach_arm: rig!("hand_reach", open_palm),
        pick_arm: rig!("hand_can", behind_the_haft),
        pick: rig!("pickaxe", held_by_the_haft),
        prop: rig!("prop", hugged),
        lump: rig!("coal_lump", in_the_fist),
        textures: BTreeMap::from([texture!("flesh"), texture!("sleeve"), texture!("wrap")]),
        materials: BTreeMap::from([
            material("flesh", 0.03, 0.4),
            material("sleeve", 0.004, 0.2),
            material("wrap", 0.004, 0.2),
        ]),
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
    const ARM_TRIANGLES: usize = 1_600;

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

    const COAL: &str = "########\n#Su...L#\n#####G##\n########\n#M######\n########\n";
    const QUARRY: &str = "########\n#SpW.L##\n##G#####\n#M######\n########\n";

    fn digging(ticks: u32) -> Runner<Mine> {
        played_on(
            QUARRY,
            &[
                (75, vec![turn(), Command::Lamp, walk(1)]),
                (40, vec![walk(0), Command::Use]),
                (ticks, vec![Command::Use, Command::Hold(true)]),
            ],
        )
    }

    fn throwing(ticks: u32) -> Runner<Mine> {
        played_on(
            COAL,
            &[
                (75, vec![turn(), Command::Lamp, walk(1)]),
                (40, vec![walk(0), Command::Use]),
                (ticks, vec![Command::Throw]),
            ],
        )
    }

    #[test]
    fn the_lump_is_in_the_hand_until_it_is_thrown() {
        let held_after = |ticks: u32| {
            let runner = throwing(ticks);
            let pose = pose(runner.sim(), runner.tick(), true);
            pose.throwing.map(|(_, held)| held)
        };
        assert_eq!(held_after(5), Some(true));
        assert_eq!(held_after(THROW_TICKS - RELEASE_TICKS + 1), Some(false));
        assert_eq!(held_after(THROW_TICKS + 1), None);
    }

    #[test]
    fn the_pickaxe_is_lifted_then_comes_down_as_it_strikes() {
        let pitch_after = |ticks: u32| {
            let runner = digging(ticks);
            let pose = pose(runner.sim(), runner.tick(), true);
            assert!(pose.reaching.is_none());
            pose.swinging.expect("the player swings the pickaxe").1
        };
        let whole = BREACH_TUNING.swing_ticks;
        let raised = pitch_after(whole + BREACH_TUNING.strike_at / 2);
        let struck = pitch_after(whole + BREACH_TUNING.strike_at);
        assert!(raised > PICK_READY_PITCH && struck < PICK_STRUCK_PITCH + 5.0);
    }

    #[test]
    fn the_right_hand_goes_round_with_the_crank_and_the_can_is_set_down() {
        let turn = crate::power::CRANK_TUNING.turn_ticks;
        let poses: Vec<Pose> = [turn, turn + turn / 2]
            .map(|ticks| {
                let runner = cranking(ticks);
                assert!(runner.sim().crank().turning);
                pose(runner.sim(), runner.tick(), false)
            })
            .to_vec();
        let [top, bottom] = [0, 1].map(|i| poses[i].reaching.expect("the hand is on the crank"));
        assert!(top[2] > bottom[2] + CRANK_CIRCLE);
        let can = poses[0].carrying.expect("the player still has the can");
        assert!(can[2] < CAN_REST[2] - 30.0);
    }

    fn rig_of(scene: &Scene3) -> Vec<&MeshInstance> {
        let assets = assets();
        let meshes = [
            &assets.lamp_arm,
            &assets.flame,
            &assets.can_arm,
            &assets.can,
            &assets.reach_arm,
            &assets.pick_arm,
            &assets.pick,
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
        let turned = [1, 8, 20, 44, 68, 92, 116].map(|ticks| (vec![], cranking(ticks)));
        let all = scripts()
            .into_iter()
            .map(|script| (script.clone(), played(&script)))
            .chain(turned)
            .chain((1..60).step_by(4).map(|ticks| (vec![], digging(ticks))))
            .chain((1..32).step_by(3).map(|ticks| (vec![], throwing(ticks))));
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
                        assert!(across < f64::from(HALF_WIDTH_CM), "{across} cm, {script:?}");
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
                (1_600, vec![Command::Use]),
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
                .filter(|p| ["flesh", "wrap", "sleeve"].contains(&p.material.as_str()))
                .map(|p| p.indices.len() / 3)
                .sum();
            assert!(arm > 1_000 && arm <= ARM_TRIANGLES, "{}: {arm}", mesh.name);
        }
    }
}
