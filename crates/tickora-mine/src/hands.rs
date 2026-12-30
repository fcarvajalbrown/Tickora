use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

use tickora_assets::{AssetSet, Embedded};
use tickora_core::fx::Fx;
use tickora_render::scene3::MAX_LIGHTS;
use tickora_render::{
    Image, Material, Mesh, MeshInstance, PointLight, Primitive, Rotator, Scene3, SpotLight,
    SpotShape,
};

use crate::component::{Brace, Lamp, Outcome, Player};
use crate::dream::Dream;
use crate::look::{Eye, keep_or_add, near};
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
const LANTERN_MIDDLE: [f64; 3] = [25.0, 0.0, 0.0];
const LANTERN_TURNS: f64 = 15.0;
const LAMP_LOWERED: [f64; 3] = [-1.0, -1.0, -8.0];
const CAN_REST: [f64; 3] = [57.0, 19.0, -19.0];
const CAN_LEANS: f64 = 24.0;
const CAN_TURNS: f64 = -22.0;
const CAN_REACH: [f64; 3] = [9.0, -6.0, 4.0];
const CAN_SET_DOWN: [f64; 3] = [-23.0, -11.0, -39.0];
const CAN_YAW: f64 = -100.0;
const CAN_AT_THE_FILLER: [f64; 3] = [9.0, 0.4, 20.3];
const CAN_POURS: f64 = 58.0;
const CAN_LEANS_POURED: f64 = 36.0;
const LAMP_BELOW: [f64; 3] = [0.0, 0.0, -45.0];
const PROP_BELOW: [f64; 3] = [0.0, 6.0, -78.0];
const HAFT_ARM_YAW: f64 = -106.0;
const SHOULDER: [f64; 3] = [14.0, 28.0, -52.0];
const HAND_AT_REST: [f64; 3] = [22.0, 26.0, -92.0];
const ELBOW_LEANS: [f64; 3] = [-0.3, 1.0, -0.5];
const FOREARM_CM: f64 = 35.0;
const UPPER_ARM_CM: f64 = 36.0;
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
const BARE_FLAME_FROM_FLAME: [f64; 3] = [-13.0, 19.0, 27.0];
const BARE_FLAME_INTENSITY: f32 = 36.0;
const BARE_FLAME_RADIUS_CM: f64 = 16.0;
const LAMP_OUTSHINES_THE_FLAME: f32 = 4.0;
const METAL_BY_A_BARE_FLAME: f32 = 0.16;
const BESIDE_THE_POURED_CAN: [f64; 3] = [51.0, 50.0, -31.0];
const POURED_CAN_INTENSITY: f32 = 3.0;
const POURED_CAN_RADIUS_CM: f64 = 24.0;
const FLAME: &str = "hand_flame";
const FLAME_LIT: [f32; 3] = [13.0, 6.4, 1.5];
const FLAME_OUT: [f32; 3] = [0.004, 0.003, 0.002];
const LAMP_ROLL: f64 = 12.0;
const LAMP_PITCH: f64 = 8.0;
const REACH_ROLL: f64 = 28.0;
const REACH_PITCH: f64 = 8.0;
const REACH_YAW: f64 = 22.0;
const CAN_SCALE: f64 = 0.8;
const CAN_HANDLE: [f64; 3] = [-1.6, 0.3, 44.2];
const CREASE_COSINE: f32 = 0.25;
const SHUTTER_SLIDES_CM: f64 = 9.0;
const SHUTTER_METAL: [f32; 4] = [0.5, 0.42, 0.34, 1.0];
const METAL_WHEN_CLOSED: f32 = 0.28;
const SLEEVE: &str = "hand_sleeve";
const SLEEVE_ELBOW: f64 = 0.75;
const SLEEVE_BEYOND_CM: f64 = 72.0;
const HELD_SLEEVE_BEYOND_CM: f64 = 20.0;
const UPPER_ARM_GIRTH_CM: f64 = 5.4;
const BEHIND_THE_SHOULDER_CM: f64 = 20.0;
const FALL_CM: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    TakeTheLamp,
    TakeTheCan,
    Pour,
    TakeTheProp,
    SetTheProp,
    DropTheProp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub lamp: [f64; 3],
    pub carrying: Option<[f64; 3]>,
    pub pouring: f64,
    pub leaning: f64,
    pub turning: f64,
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
    fn deed(&self) -> Option<Deed>;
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

    fn deed(&self) -> Option<Deed> {
        self.last_deed()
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

    fn deed(&self) -> Option<Deed> {
        None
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
    let deed = mine
        .deed()
        .filter(|deed| player.reach > 0 || *deed == Deed::DropTheProp);
    let done = match deed {
        Some(Deed::DropTheProp) => hurry,
        _ => 1.0 - f64::from(player.reach.min(REACH_TICKS)) / f64::from(REACH_TICKS),
    };
    let still_below = 1.0 - smooth(done / 0.8);
    let only_can = player.cans == 1;
    let last_poured = deed == Some(Deed::Pour) && player.cans == 0;
    let at_the_filler = smooth(done / 0.3) * (1.0 - smooth((done - 0.7) / 0.3));
    let (can_below, can_ahead, pouring) = match deed {
        Some(Deed::TakeTheCan) if only_can => (still_below, [0.0; 3], 0.0),
        Some(Deed::TakeTheCan) => (reach, [0.0; 3], 0.0),
        Some(Deed::SetTheProp | Deed::DropTheProp) => (still_below, [0.0; 3], 0.0),
        Some(Deed::Pour) => (
            if last_poured {
                smooth((done - 0.65) / 0.35)
            } else {
                0.0
            },
            CAN_AT_THE_FILLER.map(|v| v * at_the_filler),
            CAN_POURS * at_the_filler,
        ),
        _ => (0.0, CAN_REACH.map(|v| v * reach), 0.0),
    };
    let set_down = grasp.max(can_below);
    let hangs = (3.0 * set_down).max(pouring / CAN_POURS).max(0.4 * reach);
    let carried = (1.0 - hangs).max(0.0);
    let leaning = CAN_LEANS * carried + CAN_LEANS_POURED * pouring / CAN_POURS;
    let turning = CAN_TURNS * carried;
    let carrying = ((player.cans > 0 || last_poured) && !mine.carries_a_prop()).then(|| {
        [0, 1, 2].map(|i| CAN_REST[i] + right[i] + can_ahead[i] + CAN_SET_DOWN[i] * set_down)
    });
    let (prop_below, prop_reach) = match deed {
        Some(Deed::TakeTheProp) => (still_below, 0.0),
        Some(Deed::DropTheProp) => (1.0 - still_below, 0.0),
        _ => (fallen, reach),
    };
    let falling = deed == Some(Deed::DropTheProp);
    let propping = (mine.carries_a_prop() || falling).then(|| {
        [0, 1, 2].map(|i| {
            PROP_REST[i] + right[i] + PROP_REACH[i] * prop_reach + PROP_BELOW[i] * prop_below
        })
    });
    let busy = propping.is_none() && player.reach > 0 && deed != Some(Deed::TakeTheLamp);
    let cranking = (propping.is_none() && grasp > 0.0).then_some(grasp);
    let stretched = if deed == Some(Deed::SetTheProp) {
        still_below
    } else {
        reach
    };
    let reaching = (busy && cranking.is_none() && carrying.is_none()).then(|| {
        [0, 1, 2].map(|i| REACH_HIDDEN[i] + (REACH_OUT[i] - REACH_HIDDEN[i]) * stretched + right[i])
    });
    let lamp_below = if deed == Some(Deed::TakeTheLamp) {
        still_below
    } else {
        0.0
    };
    Pose {
        lamp: [0, 1, 2].map(|i| LAMP_REST[i] + lowered[i] + left[i] + LAMP_BELOW[i] * lamp_below),
        carrying,
        pouring,
        leaning,
        turning,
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
        instance.rotation = rotation_of([forward, right, up]);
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
    let sleeve = sleeve_of(arm).expect("the arm has a sleeve");
    let elbow = middle_of(sleeve, &ring_at(&rings(sleeve), SLEEVE_ELBOW).1);
    let bar = [0.0, 0.0, 1.0];
    let axes = axes_along(unit(elbow.map(|v| -v)));
    let forward = axes[0];
    let aimed = aimed(arm, axes);
    let longer = FOREARM_CM - dot(elbow, elbow).sqrt();
    let forearm = resleeved(&aimed, |ring| {
        let along = ring.part / SLEEVE_ELBOW;
        let straight = smooth(along);
        let cap = quarter_turn((ring.part - SLEEVE_ELBOW) / (1.0 - SLEEVE_ELBOW));
        let on_the_way = ring.middle[0].max(-FOREARM_CM) - longer * straight;
        Laid {
            middle: [
                if along < 1.0 { on_the_way } else { -FOREARM_CM } - ring.girth * cap.sin(),
                ring.middle[1] * (1.0 - straight),
                ring.middle[2] * (1.0 - straight),
            ],
            straight,
            girth: ring.girth * cap.cos(),
            cap: -cap,
        }
    });
    let far = UPPER_ARM_CM + BEHIND_THE_SHOULDER_CM;
    let mut upper = resleeved(&aimed, |ring| {
        let front = quarter_turn(1.0 - (ring.part - 0.07) / 0.15);
        let back = quarter_turn((ring.part - 0.92) / 0.08);
        let along = ((ring.part - 0.22) / 0.7).clamp(0.0, 1.0);
        Laid {
            middle: [
                UPPER_ARM_GIRTH_CM * (front.sin() - back.sin()) - far * along,
                0.0,
                0.0,
            ],
            straight: 1.0,
            girth: UPPER_ARM_GIRTH_CM * front.cos() * back.cos(),
            cap: front - back,
        }
    });
    upper.name = format!("{}_upper", arm.name);
    upper.primitives.retain(|part| part.material == SLEEVE);
    CrankArm {
        forearm: Arc::new(forearm),
        upper: Arc::new(upper),
        leans_back: dot(bar, forward) > 0.0,
    }
}

fn axes_along(forward: [f64; 3]) -> [[f64; 3]; 3] {
    let up = across([0.0, 0.0, 1.0], forward);
    [forward, cross(up, forward), up]
}

fn quarter_turn(part: f64) -> f64 {
    part.clamp(0.0, 1.0) * PI / 2.0
}

fn sleeve_of(arm: &Mesh) -> Option<&Primitive> {
    arm.primitives.iter().find(|part| part.material == SLEEVE)
}

fn rings(sleeve: &Primitive) -> Vec<(f64, Vec<usize>)> {
    let mut rings: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (vertex, uv) in sleeve.uvs.iter().enumerate() {
        let part = 1.0 - f64::from(uv[1]);
        rings
            .entry((part * 5_000.0).round() as i64)
            .or_default()
            .push(vertex);
    }
    rings
        .into_values()
        .map(|mut ring| {
            ring.sort_by(|a, b| sleeve.uvs[*a][0].total_cmp(&sleeve.uvs[*b][0]));
            (1.0 - f64::from(sleeve.uvs[ring[0]][1]), ring)
        })
        .collect()
}

fn ring_at(rings: &[(f64, Vec<usize>)], part: f64) -> &(f64, Vec<usize>) {
    rings
        .iter()
        .min_by(|(a, _), (b, _)| (a - part).abs().total_cmp(&(b - part).abs()))
        .expect("the sleeve has rings")
}

fn middle_of(sleeve: &Primitive, ring: &[usize]) -> [f64; 3] {
    let once: Vec<usize> = ring
        .iter()
        .copied()
        .filter(|vertex| sleeve.uvs[*vertex][0] < 0.999)
        .collect();
    let count = once.len().max(1) as f64;
    [0, 1, 2].map(|i| {
        let along = once
            .iter()
            .map(|vertex| f64::from(sleeve.positions[*vertex][i]));
        along.sum::<f64>() / count
    })
}

fn girth_of(sleeve: &Primitive, ring: &[usize], middle: [f64; 3]) -> f64 {
    let far = ring.iter().map(|vertex| {
        let spoke = [0, 1, 2].map(|i| f64::from(sleeve.positions[*vertex][i]) - middle[i]);
        dot(spoke, spoke).sqrt()
    });
    far.sum::<f64>() / ring.len() as f64
}

struct Ring {
    part: f64,
    middle: [f64; 3],
    girth: f64,
}

struct Laid {
    middle: [f64; 3],
    straight: f64,
    girth: f64,
    cap: f64,
}

fn resleeved(arm: &Mesh, laid: impl Fn(&Ring) -> Laid) -> Mesh {
    let mut mesh = arm.clone();
    let Some(sleeve) = mesh
        .primitives
        .iter_mut()
        .find(|part| part.material == SLEEVE)
    else {
        return mesh;
    };
    let rings = rings(sleeve);
    let middles: Vec<[f64; 3]> = rings
        .iter()
        .map(|(_, ring)| middle_of(sleeve, ring))
        .collect();
    for (index, (part, ring)) in rings.iter().enumerate() {
        let middle = middles[index];
        let (before, after) = (index.max(4) - 4, (index + 4).min(rings.len() - 1));
        let leads = unit([0, 1, 2].map(|i| middles[after][i] - middles[before][i]));
        let from_the_middle = |vertex: usize, at: &[[f32; 3]]| {
            [0, 1, 2].map(|i| f64::from(at[vertex][i]) - middle[i])
        };
        let girth = girth_of(sleeve, ring, middle);
        let to = laid(&Ring {
            part: *part,
            middle,
            girth,
        });
        let wanted = unit(
            [0, 1, 2].map(|i| leads[i] * (1.0 - to.straight) + [-1.0, 0.0, 0.0][i] * to.straight),
        );
        let [now, then] = [leads, wanted].map(|along| {
            let up = across([0.0, 0.0, 1.0], along);
            [along, cross(up, along), up]
        });
        let swung = |v: [f64; 3]| turned_by(then, now.map(|axis| dot(axis, v)));
        for &vertex in ring {
            let size = to.girth / girth.max(1e-9);
            let spoke = swung(from_the_middle(vertex, &sleeve.positions)).map(|v| v * size);
            sleeve.positions[vertex] = [0, 1, 2].map(|i| (to.middle[i] + spoke[i]) as f32);
            let normal = swung(sleeve.normals[vertex].map(f64::from));
            let (sin, cos) = to.cap.sin_cos();
            let ahead = [sin, 0.0, 0.0];
            sleeve.normals[vertex] =
                unit([0, 1, 2].map(|i| normal[i] * cos + ahead[i])).map(|v| v as f32);
            if let Some(map) = &mut sleeve.normal_map {
                let [x, y, z, hand] = map.tangents[vertex];
                let [x, y, z] = swung([x, y, z].map(f64::from)).map(|v| v as f32);
                map.tangents[vertex] = [x, y, z, hand];
            }
        }
    }
    mesh
}

fn aimed(arm: &Mesh, axes: [[f64; 3]; 3]) -> Mesh {
    let mut mesh = arm.clone();
    let aimed = |v: [f32; 3]| axes.map(|axis| dot(axis, v.map(f64::from)));
    for primitive in &mut mesh.primitives {
        for position in &mut primitive.positions {
            *position = aimed(*position).map(|v| v as f32);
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

fn leading_out_of_view(mut arm: Mesh, beyond_cm: f64) -> Mesh {
    let Some(sleeve) = arm
        .primitives
        .iter_mut()
        .find(|part| part.material == SLEEVE)
    else {
        return arm;
    };
    let rings = rings(sleeve);
    let last = rings.len() - 1;
    let (part, edge) = &rings[last];
    let end = middle_of(sleeve, edge);
    let before = middle_of(sleeve, &rings[last - 4].1);
    let leads = unit([0, 1, 2].map(|i| end[i] - before[i]));
    let start = sleeve.positions.len();
    let point = [0, 1, 2].map(|i| (end[i] + leads[i] * beyond_cm) as f32);
    for &vertex in edge {
        let uv = sleeve.uvs[vertex];
        sleeve.positions.push(point);
        sleeve.normals.push(sleeve.normals[vertex]);
        sleeve.uvs.push([uv[0], (1.0 - part + SLEEVE_ELBOW) as f32]);
        if !sleeve.colors.is_empty() {
            sleeve.colors.push(sleeve.colors[vertex]);
        }
        if let Some(map) = &mut sleeve.normal_map {
            map.tangents.push(map.tangents[vertex]);
        }
    }
    for (index, near) in edge.windows(2).enumerate() {
        let face = facing_out(sleeve, [near[0], near[1], start + index]);
        sleeve.indices.extend(face.map(|vertex| vertex as u32));
    }
    arm
}

fn facing_out(sleeve: &Primitive, face: [usize; 3]) -> [usize; 3] {
    let sample = [0, 1, 2].map(|corner| sleeve.indices[corner] as usize);
    let turns = |face: [usize; 3]| {
        let [a, b, c] = face.map(|vertex| sleeve.positions[vertex].map(f64::from));
        let edge = |to: [f64; 3]| [0, 1, 2].map(|i| to[i] - a[i]);
        let normal = sleeve.normals[face[0]].map(f64::from);
        dot(cross(edge(b), edge(c)), normal) > 0.0
    };
    if turns(face) == turns(sample) {
        face
    } else {
        [face[0], face[2], face[1]]
    }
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
    let held_at = |mesh: &Arc<Mesh>, offset: [f64; 3]| {
        let mut instance = MeshInstance::new(mesh.clone(), world(eye, offset.map(|v| v * SCALE)));
        instance.rotation = Rotator::new(eye.pitch, eye.yaw, 0.0);
        instance.scale = SCALE;
        instance
    };
    if let Some(offset) = pose.propping {
        scene.instances.extend([
            held_at(&assets.prop_arm, offset),
            MeshInstance {
                color: Some(FRESH_WOOD),
                ..held_at(&assets.prop, offset)
            },
        ]);
    }
    if let Some(offset) = pose.carrying.filter(|_| pose.cranking != Some(1.0)) {
        scene.instances.extend(carried_can().map(|mesh| {
            let mut instance = held_at(mesh, offset);
            instance.rotation = held_so(eye, held_can(&pose));
            instance
        }));
    }
    let mut place = |mesh: &Arc<Mesh>, offset: [f64; 3], color: Option<[f32; 4]>| {
        let mut instance = held_at(mesh, offset);
        instance.color = color;
        scene.instances.push(instance);
    };
    let held = mine.lamp().held;
    let shining = held && lamp_on && mine.lamp().charge > 0;
    let brightness = crate::look::lamp_brightness(mine.lamp().charge);
    let flame = if shining {
        FLAME_LIT.map(|part| part * brightness)
    } else {
        FLAME_OUT
    };
    scene.materials.insert(FLAME.to_string(), burning(flame));
    if held {
        let shut = mine.lamp().shut_part();
        let bare = if shining {
            bare_part(eye, pose.lamp, &scene.spots, shut)
        } else {
            0.0
        };
        let own = |mesh: &Mesh| mesh.primitives[0].base_color;
        place(&assets.lamp_arm, pose.lamp, None);
        let metal = behind_its_own_flame(own(&assets.lantern), bare);
        place(&assets.lantern, pose.lamp, Some(metal));
        place(&assets.flame, pose.lamp, None);
        let open = SHUTTER_SLIDES_CM * (1.0 - smooth(shut));
        let at = [pose.lamp[0], pose.lamp[1], pose.lamp[2] - open];
        let tin = behind_its_own_flame(tin_in_the_hand(shut), bare);
        place(&assets.shutter, at, Some(tin));
        if shut > 0.0 {
            place(&assets.lower_tin, pose.lamp, Some(tin));
        }
    }
    if let Some(offset) = pose.reaching {
        place(&assets.reach_arm, offset, None);
    }
    if let Some(reach) = pose.cranking {
        scene.instances.extend(arm_at_the_crank(mine, eye, reach));
    }
    if shining {
        let player = mine.body();
        let fading = 1.0 - fallen(player, tick) as f32;
        if pose.carrying.is_some() && pose.pouring > 0.0 {
            scene.lights.truncate(MAX_LIGHTS - 3);
            let tipped = (pose.pouring / CAN_POURS) as f32;
            scene
                .lights
                .push(back_from_the_walls(eye, tipped * brightness * fading));
        }
        scene.lights.truncate(MAX_LIGHTS - 1);
        scene.lights.push(flame_on_the_hand(
            eye,
            pose.lamp,
            &scene.spots,
            mine.lamp().shut_part(),
            brightness * fading,
        ));
    }
}

fn beside_the_flame(eye: Eye, lamp: [f64; 3], part: f64) -> [f64; 3] {
    let local: [f64; 3] = std::array::from_fn(|i| {
        let away = GLOW_FROM_FLAME[i] + (BARE_FLAME_FROM_FLAME[i] - GLOW_FROM_FLAME[i]) * part;
        (lamp[i] + FLAME_LOCAL[i] + away) * SCALE
    });
    world(eye, local)
}

fn bare_part(eye: Eye, lamp: [f64; 3], spots: &[SpotLight], shut: f64) -> f32 {
    let overhead = spots
        .iter()
        .filter(|spot| spot.shape == SpotShape::Square)
        .map(|spot| crate::look::lit_by(spot, beside_the_flame(eye, lamp, 0.0)))
        .fold(0.0, f32::max);
    let open = 1.0 - smooth(shut) as f32;
    open * (1.0 - overhead / LAMP_OUTSHINES_THE_FLAME).clamp(0.0, 1.0)
}

fn tin_in_the_hand(shut: f64) -> [f32; 4] {
    let kept = 1.0 + (METAL_WHEN_CLOSED - 1.0) * smooth(shut) as f32;
    darker(SHUTTER_METAL, kept)
}

fn darker([red, green, blue, cover]: [f32; 4], kept: f32) -> [f32; 4] {
    [red * kept, green * kept, blue * kept, cover]
}

fn behind_its_own_flame(color: [f32; 4], bare: f32) -> [f32; 4] {
    let kept = 1.0 + (METAL_BY_A_BARE_FLAME - 1.0) * bare;
    darker(color, kept)
}

fn burning(glow: [f32; 3]) -> Material {
    Material {
        color: [0.0; 3],
        ..Material::MATTE
    }
    .glowing(glow)
}

fn flame_on_the_hand(
    eye: Eye,
    lamp: [f64; 3],
    spots: &[SpotLight],
    shut: f64,
    brightness: f32,
) -> PointLight {
    let bare = bare_part(eye, lamp, spots, shut);
    PointLight {
        location: beside_the_flame(eye, lamp, f64::from(bare)),
        color: [1.0, 0.8, 0.52],
        intensity: (GLOW_INTENSITY + (BARE_FLAME_INTENSITY - GLOW_INTENSITY) * bare) * brightness,
        attenuation_radius: GLOW_RADIUS_CM
            + (BARE_FLAME_RADIUS_CM - GLOW_RADIUS_CM) * f64::from(bare),
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in: None,
    }
}

fn back_from_the_walls(eye: Eye, share: f32) -> PointLight {
    PointLight {
        location: world(eye, BESIDE_THE_POURED_CAN.map(|v| v * SCALE)),
        color: [1.0, 0.78, 0.58],
        intensity: POURED_CAN_INTENSITY * share,
        attenuation_radius: POURED_CAN_RADIUS_CM,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: false,
        affected_by_ssao: false,
        kept_in: None,
    }
}

pub fn carried_can() -> [&'static Arc<Mesh>; 2] {
    let assets = assets();
    [&assets.can_arm, &assets.can]
}

pub(crate) fn stock(scene: &mut Scene3) {
    let assets = assets();
    scene.textures.extend(assets.textures.clone());
    keep_or_add(&mut scene.materials, &assets.materials);
    (scene.materials).insert(FLAME.to_string(), burning(FLAME_OUT));
    let meshes = [
        &assets.lamp_arm,
        &assets.lantern,
        &assets.flame,
        &assets.shutter,
        &assets.lower_tin,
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

fn rotation_of([forward, right, up]: [[f64; 3]; 3]) -> Rotator {
    Rotator::new(
        forward[2].clamp(-1.0, 1.0).asin().to_degrees(),
        forward[1].atan2(forward[0]).to_degrees(),
        (-right[2]).atan2(up[2]).to_degrees(),
    )
}

fn held_so(eye: Eye, turned: [[f64; 3]; 3]) -> Rotator {
    let seen = Rotator::new(eye.pitch, eye.yaw, 0.0).axes();
    rotation_of(turned.map(|axis| turned_by(seen, axis)))
}

fn held_can(pose: &Pose) -> [[f64; 3]; 3] {
    let tipped = Rotator::new(0.0, 0.0, -pose.pouring).axes();
    let held = Rotator::new(pose.leaning, pose.turning, 0.0).axes();
    held.map(|axis| turned_by(tipped, axis))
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

fn yawed(p: [f64; 3], degrees: f64) -> [f64; 3] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos, p[2]]
}

fn tilted(p: [f64; 3]) -> [f64; 3] {
    pitched(rolled(p, LAMP_ROLL), LAMP_PITCH)
}

struct Assets {
    lamp_arm: Arc<Mesh>,
    lantern: Arc<Mesh>,
    flame: Arc<Mesh>,
    shutter: Arc<Mesh>,
    lower_tin: Arc<Mesh>,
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
        "materials/hand_grip.material.json",
        "materials/hand_lantern.material.json",
        "materials/hand_shutter.material.json",
        "materials/hand_flesh.material.json",
        "materials/hand_sleeve.material.json",
        "meshes/hand_can.glb",
        "meshes/hand_carry.glb",
        "meshes/hand_lamp.glb",
        "meshes/hand_lamp_flame.glb",
        "meshes/hand_lamp_lower_tin.glb",
        "meshes/hand_lamp_shutter.glb",
        "meshes/hand_lantern.glb",
        "meshes/hand_reach.glb",
        "normals/hand_grip.jpg",
        "normals/hand_lantern.jpg",
        "normals/hand_shutter.jpg",
        "normals/hand_flesh.jpg",
        "normals/hand_sleeve.jpg",
        "textures/hand_glass.png",
        "textures/hand_grip.jpg",
        "textures/hand_grip_surface.jpg",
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

fn turned_whole(mesh: &Mesh, turn: fn([f64; 3]) -> [f64; 3]) -> Arc<Mesh> {
    let mut mesh = mesh.clone();
    for primitive in &mut mesh.primitives {
        turned(primitive, turn);
    }
    Arc::new(mesh)
}

fn arm(set: &AssetSet, name: &str, turn: fn([f64; 3]) -> [f64; 3]) -> Arc<Mesh> {
    let arm = Arc::unwrap_or_clone(held(set, name, turn));
    Arc::new(leading_out_of_view(arm, SLEEVE_BEYOND_CM))
}

fn held_arm(set: &AssetSet, name: &str) -> Arc<Mesh> {
    let arm = Arc::unwrap_or_clone(held(set, name, upright));
    Arc::new(leading_out_of_view(arm, HELD_SLEEVE_BEYOND_CM))
}

fn all_of(mesh: &Mesh, material: &str) -> Arc<Mesh> {
    let mut mesh = mesh.clone();
    for primitive in &mut mesh.primitives {
        primitive.material = material.to_string();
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

fn upright(p: [f64; 3]) -> [f64; 3] {
    p
}

fn across_the_palm(p: [f64; 3]) -> [f64; 3] {
    let [ahead, aside, _] = LANTERN_MIDDLE;
    let [x, y, z] = yawed([p[0] - ahead, p[1] - aside, p[2]], LANTERN_TURNS);
    [x + ahead, y + aside, z]
}

fn behind_the_haft(p: [f64; 3]) -> [f64; 3] {
    yawed(p, HAFT_ARM_YAW)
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
    yawed(
        [0, 1, 2].map(|i| (p[i] - CAN_HANDLE[i]) * CAN_SCALE),
        CAN_YAW,
    )
}

fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| {
        let set = AssetSet::load_what_works(&HANDS).with_normal_maps();
        let textures = set.textures.iter();
        Assets {
            lamp_arm: held_arm(&set, "hand_lamp"),
            lantern: held(&set, "hand_lantern", across_the_palm),
            flame: all_of(&held(&set, "hand_lamp_flame", upright), FLAME),
            shutter: held(&set, "hand_lamp_shutter", upright),
            lower_tin: held(&set, "hand_lamp_lower_tin", upright),
            can_arm: held_arm(&set, "hand_carry"),
            can: turned_whole(&near::near().can.close, hanging_can),
            reach_arm: arm(&set, "hand_reach", open_palm),
            crank_arm: crank_arm(&held(&set, "hand_can", upright)),
            prop_arm: arm(&set, "hand_can", behind_the_haft),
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
    use std::collections::BTreeSet;
    use tickora_core::input::InputLog;
    use tickora_core::rng::Rng;
    use tickora_core::sim::Runner;
    use tickora_render::LampBox;
    use tickora_render::camera::NEAR_PLANE;

    const YARD: &str = "#########\n#S.F..L.#\n#######.#\n#G.....M#\n#########\n";
    const SHAFT: &str = "######\n#FSL##\n##G###\n#M####\n######\n";
    const ARM_TRIANGLES: usize = 8_000;
    const LANTERN_TRIANGLES: usize = 8_600;

    type Place = fn([f64; 3]) -> [f64; 3];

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
                            "{} {across} cm, pitch {pitch}, {script:?}",
                            instance.mesh.name
                        );
                        let dot = |axis: [f64; 3]| (0..3).map(|i| from[i] * axis[i]).sum::<f64>();
                        let depth = dot(forward);
                        if depth < NEAR_PLANE {
                            let on_screen = depth > 0.0
                                && dot(right).abs() < depth * half_width
                                && dot(up).abs() < depth * half_height;
                            assert!(
                                !on_screen,
                                "{} at {depth} cm, pitch {pitch}, {script:?}",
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
    fn an_open_flame_lights_the_hand_unless_a_lamp_overhead_does_and_a_shut_one_never() {
        let eye = Eye {
            location: [600.0, 900.0, 170.0],
            yaw: 40.0,
            pitch: -6.0,
        };
        let shut = flame_on_the_hand(eye, LAMP_REST, &[], 1.0, 1.0);
        let open = flame_on_the_hand(eye, LAMP_REST, &[], 0.0, 1.0);
        assert_eq!(shut.intensity, GLOW_INTENSITY);
        assert_eq!(shut.attenuation_radius, GLOW_RADIUS_CM);
        assert_eq!(open.intensity, BARE_FLAME_INTENSITY);
        assert_eq!(open.attenuation_radius, BARE_FLAME_RADIUS_CM);
        assert_ne!(open.location, shut.location);
        let half = flame_on_the_hand(eye, LAMP_REST, &[], 0.5, 1.0);
        assert!(half.intensity > shut.intensity && half.intensity < open.intensity);
        let low = flame_on_the_hand(eye, LAMP_REST, &[], 0.0, 0.25);
        assert_eq!(low.intensity, BARE_FLAME_INTENSITY * 0.25);
        let [x, y, z] = shut.location;
        let mut overhead = SpotLight::new([x, y, z + 20.0], Rotator::new(-90.0, 0.0, 0.0));
        overhead.shape = SpotShape::Square;
        overhead.intensity = 50.0;
        overhead.attenuation_radius = 500.0;
        overhead.fov = 150.0;
        assert_eq!(
            flame_on_the_hand(eye, LAMP_REST, &[overhead.clone()], 0.0, 1.0),
            shut
        );
        overhead.kept_in = Some(LampBox::between(
            [x - 100.0, y - 100.0, z - 100.0],
            [x + 100.0, y + 100.0, z + 100.0],
        ));
        assert_eq!(
            flame_on_the_hand(eye, LAMP_REST, &[overhead.clone()], 0.0, 1.0),
            shut
        );
        overhead.kept_in = Some(LampBox::between(
            [x + 50.0, y - 100.0, z - 100.0],
            [x + 200.0, y + 100.0, z + 100.0],
        ));
        assert_eq!(
            flame_on_the_hand(eye, LAMP_REST, &[overhead.clone()], 0.0, 1.0),
            open
        );
        overhead.kept_in = None;
        overhead.location[0] += 300.0;
        assert_eq!(
            flame_on_the_hand(eye, LAMP_REST, &[overhead.clone()], 0.0, 1.0),
            open
        );
        overhead.shape = SpotShape::Cone;
        overhead.location[0] = x;
        assert_eq!(
            flame_on_the_hand(eye, LAMP_REST, &[overhead], 0.0, 1.0),
            open
        );
    }

    #[test]
    fn the_flame_is_as_bright_wherever_it_burns_and_its_own_metal_stays_dark() {
        let runner = played(&[(40, vec![Command::Lamp, Command::Shutter])]);
        let mine = runner.sim();
        assert!(mine.lamp().shut_part() < 0.01);
        let eye = look::eye(mine);
        let lamp = pose(mine, runner.tick(), true).lamp;
        let mut dark = look::scene3(mine, runner.tick(), eye);
        dark.instances.clear();
        dark.spots.clear();
        let mut lit = dark.clone();
        let mut overhead = SpotLight::new(
            beside_the_flame(eye, [lamp[0], lamp[1], lamp[2] + 300.0], 0.0),
            Rotator::new(-90.0, 0.0, 0.0),
        );
        overhead.shape = SpotShape::Square;
        overhead.intensity = 50.0;
        overhead.attenuation_radius = 500.0;
        overhead.fov = 150.0;
        lit.spots.push(overhead);
        let colour = |scene: &Scene3, of: &Arc<Mesh>| {
            let mut found = scene.instances.iter();
            found.find(|at| Arc::ptr_eq(&at.mesh, of)).unwrap().color
        };
        for scene in [&mut dark, &mut lit] {
            add(scene, mine, runner.tick(), eye, true);
            assert_eq!(colour(scene, &assets().flame), None);
            let flame = scene.materials[FLAME];
            assert_eq!(flame.color, [0.0; 3]);
            assert_eq!(flame.glow, FLAME_LIT);
        }
        let [by_the_flame, by_a_lamp] =
            [&dark, &lit].map(|scene| colour(scene, &assets().shutter).unwrap()[0]);
        assert_eq!(by_a_lamp, SHUTTER_METAL[0]);
        assert!(by_the_flame < 0.2 * by_a_lamp, "{by_the_flame}");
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

    fn open_edges(sleeve: &Primitive) -> Vec<[f64; 3]> {
        let key = |vertex: u32| {
            sleeve.positions[vertex as usize].map(|v| (f64::from(v) * 1_000.0).round() as i64)
        };
        let mut edges: BTreeMap<[[i64; 3]; 2], (u32, u32)> = BTreeMap::new();
        for face in sleeve.indices.chunks(3) {
            for (from, to) in [(face[0], face[1]), (face[1], face[2]), (face[2], face[0])] {
                let mut ends = [key(from), key(to)];
                ends.sort();
                if ends[0] != ends[1] {
                    edges.entry(ends).or_insert((0, from)).0 += 1;
                }
            }
        }
        edges
            .into_values()
            .filter(|(faces, _)| *faces == 1)
            .map(|(_, vertex)| sleeve.positions[vertex as usize].map(f64::from))
            .collect()
    }

    #[test]
    fn a_sleeve_is_open_only_at_its_cuff() {
        let assets = assets();
        for arm in [
            &assets.lamp_arm,
            &assets.can_arm,
            &assets.reach_arm,
            &assets.prop_arm,
            &assets.crank_arm.forearm,
        ] {
            let sleeve = sleeve_of(arm).unwrap();
            let cuff = middle_of(sleeve, &rings(sleeve)[0].1);
            let open = open_edges(sleeve);
            assert!(!open.is_empty(), "{}", arm.name);
            for at in open {
                let away = [0, 1, 2].map(|i| at[i] - cuff[i]);
                assert!(dot(away, away).sqrt() < 6.0, "{}: {away:?}", arm.name);
            }
        }
    }

    #[test]
    fn no_groove_runs_across_a_held_sleeve_at_the_elbow() {
        const FROM: f64 = 0.45;
        const STEEPEST: f64 = 0.4;
        for arm in [&assets().lamp_arm, &assets().can_arm] {
            let sleeve = sleeve_of(arm).unwrap();
            let bends: Vec<(f64, Vec<usize>)> = (rings(sleeve).into_iter())
                .filter(|(part, _)| *part > FROM)
                .collect();
            assert!(bends.len() > 10, "{}: {}", arm.name, bends.len());
            for pair in bends.windows(2) {
                let [near, far] = [&pair[0].1, &pair[1].1];
                let middles = [near, far].map(|ring| middle_of(sleeve, ring));
                let apart = [0, 1, 2].map(|i| middles[1][i] - middles[0][i]);
                let long = dot(apart, apart).sqrt();
                assert_eq!(near.len(), far.len(), "{}", arm.name);
                for (one, other) in near.iter().zip(far) {
                    let [from, to] =
                        [(one, middles[0]), (other, middles[1])].map(|(at, middle)| {
                            let at = sleeve.positions[*at].map(f64::from);
                            let spoke = [0, 1, 2].map(|i| at[i] - middle[i]);
                            dot(spoke, spoke).sqrt()
                        });
                    let steep = (to - from).abs() / long;
                    assert!(steep < STEEPEST, "{}: {steep} at {}", arm.name, pair[0].0);
                }
            }
        }
    }

    #[test]
    fn folds_break_the_outline_of_a_held_sleeve_at_wrist_and_elbow() {
        const BESIDE: f64 = 2.5 / 28.8;
        const HILL_TO_HOLLOW_CM: f64 = 0.5;
        let arms: [(&Arc<Mesh>, Place); 2] = [
            (&assets().lamp_arm, |at| {
                [0, 1, 2].map(|i| LAMP_REST[i] + at[i])
            }),
            (&assets().can_arm, carried),
        ];
        for (arm, placed) in arms {
            let sleeve = sleeve_of(arm).unwrap();
            let round: Vec<(f64, Vec<[f64; 3]>)> = (rings(sleeve).into_iter())
                .filter(|(_, ring)| ring.len() > 20)
                .map(|(part, ring)| {
                    let at = |vertex: usize| placed(sleeve.positions[vertex].map(f64::from));
                    (part, ring.into_iter().map(at).collect())
                })
                .collect();
            let middles: Vec<[f64; 3]> = (round.iter())
                .map(|(_, ring)| {
                    [0, 1, 2].map(|i| ring.iter().map(|at| at[i]).sum::<f64>() / ring.len() as f64)
                })
                .collect();
            let reach = |index: usize, side: f64| {
                let ends = [index.max(4) - 4, (index + 4).min(round.len() - 1)];
                let along = [0, 1, 2].map(|i| middles[ends[1]][i] - middles[ends[0]][i]);
                let beside = unit(cross(along, middles[index])).map(|v| v * side);
                -least(&round[index].1, |at| {
                    -dot([0, 1, 2].map(|i| at[i] - middles[index][i]), beside)
                })
            };
            for side in [1.0, -1.0] {
                let outline: Vec<(f64, f64)> = (0..round.len())
                    .map(|index| (round[index].0, reach(index, side)))
                    .collect();
                let near = |part: f64| {
                    let away = |at: &&(f64, f64)| (at.0 - part).abs();
                    let nearest = outline.iter().min_by(|a, b| away(a).total_cmp(&away(b)));
                    nearest.expect("the sleeve has an outline").1
                };
                for (from, to) in [(0.02, 0.4), (0.45, 0.9)] {
                    let hills: Vec<f64> = (outline.iter())
                        .filter(|(part, _)| (from..to).contains(part))
                        .map(|(part, out)| {
                            out - f64::midpoint(near(part - BESIDE), near(part + BESIDE))
                        })
                        .collect();
                    let high = hills.iter().copied().fold(f64::MIN, f64::max);
                    let low = hills.iter().copied().fold(f64::MAX, f64::min);
                    assert!(
                        high - low > HILL_TO_HOLLOW_CM,
                        "{} from {from}: {low} to {high}",
                        arm.name
                    );
                }
            }
        }
    }

    #[test]
    fn the_cuff_of_a_held_sleeve_hangs_open_below_the_wrist() {
        const HANGS_CM: f64 = 0.15;
        for arm in [&assets().lamp_arm, &assets().can_arm] {
            let sleeve = sleeve_of(arm).unwrap();
            let rings = rings(sleeve);
            let (_, cuff) = &rings[0];
            let middle = middle_of(sleeve, cuff);
            let high = |vertex: &usize| f64::from(sleeve.positions[*vertex][2]) - middle[2];
            let below = cuff.iter().map(|at| -high(at)).fold(f64::MIN, f64::max);
            let above = cuff.iter().map(high).fold(f64::MIN, f64::max);
            assert!(below - above > HANGS_CM, "{}: {below} {above}", arm.name);
        }
    }

    #[test]
    fn the_hand_holds_the_can_by_its_handle_and_no_part_of_the_arm_is_in_the_can() {
        let [arm, can] = carried_can();
        let points = |mesh: &Mesh| -> Vec<[f64; 3]> {
            mesh.primitives
                .iter()
                .flat_map(|part| part.positions.iter().map(|p| p.map(f64::from)))
                .collect()
        };
        let body: Vec<[f64; 3]> = points(can).into_iter().filter(|p| p[2] < -8.0).collect();
        let end = |axis: usize, start: f64, of: fn(f64, f64) -> f64| {
            body.iter().map(|p| p[axis]).fold(start, of)
        };
        let low = [0, 1, 2].map(|axis| end(axis, f64::MAX, f64::min));
        let high = [0, 1, 2].map(|axis| end(axis, f64::MIN, f64::max));
        let arm = points(arm);
        for at in &arm {
            let inside = (0..3).all(|axis| at[axis] > low[axis] && at[axis] < high[axis]);
            assert!(!inside, "{at:?} is in the can, {low:?} to {high:?}");
        }
        let round_the_handle = |side: fn(&[f64; 3]) -> bool| {
            arm.iter()
                .any(|p| p[0].hypot(p[2]) < 5.0 && p[1].abs() < 5.0 && side(p))
        };
        assert!(round_the_handle(|p| p[2] > 1.0));
        assert!(round_the_handle(|p| p[2] < -1.0));
        assert!(round_the_handle(|p| p[0] > 1.0));
    }

    #[test]
    fn the_fist_is_closed_round_the_bar_of_the_can_and_not_through_it() {
        let [arm, _] = carried_can();
        let bar = yawed([1.0, 0.0, 0.0], CAN_YAW);
        let beside = [bar[1], -bar[0], 0.0];
        let flesh = arm.primitives.iter().find(|p| p.material == "hand_flesh");
        let round: Vec<[f64; 2]> = (flesh.unwrap().positions.iter())
            .map(|at| at.map(f64::from))
            .filter(|at| dot(*at, bar).abs() < 3.0)
            .map(|at| [dot(at, beside), at[2]])
            .collect();
        let nearest = round.iter().map(|[x, z]| x.hypot(*z));
        let nearest = nearest.fold(f64::MAX, f64::min);
        assert!(nearest > 0.35, "{nearest} cm from the middle of the bar");
        for (name, side) in [
            ("over", [0.0, 1.0]),
            ("under", [0.0, -1.0]),
            ("before", [1.0, 0.0]),
            ("behind", [-1.0, 0.0]),
        ] {
            let held = round.iter().any(|[x, z]| {
                let out = x.hypot(*z);
                out < 2.4 && x * side[0] + z * side[1] > 0.8 * out
            });
            assert!(held, "nothing of the hand {name} the bar");
        }
    }

    struct Bar {
        along: [f64; 3],
        ahead: [f64; 3],
        middle: [f64; 2],
        half: [f64; 2],
    }

    impl Bar {
        fn of(can: &Mesh) -> Self {
            const ROUND_PART_CM: f64 = 3.0;
            let along = yawed([1.0, 0.0, 0.0], CAN_YAW);
            let ahead = [-along[1], along[0], 0.0];
            let section: Vec<[f64; 2]> = (can.primitives.iter())
                .flat_map(|part| part.positions.iter().map(|p| p.map(f64::from)))
                .filter(|at| dot(*at, along).abs() < ROUND_PART_CM)
                .map(|at| [dot(at, ahead), at[2]])
                .filter(|[beside, high]| beside.abs() < 2.5 && *high > -2.0)
                .collect();
            let ends = [0, 1].map(|axis| {
                let values = section.iter().map(|at| at[axis]);
                let low = values.clone().fold(f64::MAX, f64::min);
                (low, values.fold(f64::MIN, f64::max))
            });
            Self {
                along,
                ahead,
                middle: ends.map(|(low, high)| f64::midpoint(low, high)),
                half: ends.map(|(low, high)| (high - low) / 2.0),
            }
        }

        fn seen(&self, at: [f64; 3]) -> [f64; 3] {
            [
                dot(at, self.along),
                dot(at, self.ahead) - self.middle[0],
                at[2] - self.middle[1],
            ]
        }

        fn gap(&self, [_, beside, high]: [f64; 3]) -> f64 {
            let out = beside.hypot(high);
            out - out / (beside / self.half[0]).hypot(high / self.half[1])
        }
    }

    fn pieces_below(
        flesh: &Primitive,
        seen_from: impl Fn([f64; 3]) -> [f64; 3],
    ) -> Vec<Vec<[f64; 3]>> {
        let key = |vertex: u32| flesh.positions[vertex as usize].map(|v| (v * 1_000.0) as i64);
        let seen = |vertex: u32| seen_from(flesh.positions[vertex as usize].map(f64::from));
        let mut piece_of: BTreeMap<[i64; 3], usize> = BTreeMap::new();
        let mut pieces: Vec<BTreeMap<[i64; 3], [f64; 3]>> = Vec::new();
        for face in flesh.indices.chunks(3) {
            if face.iter().any(|vertex| seen(*vertex)[2] > 0.0) {
                continue;
            }
            let mut whole: BTreeMap<_, _> = face.iter().map(|v| (key(*v), seen(*v))).collect();
            let met: BTreeSet<usize> = (whole.keys())
                .filter_map(|at| piece_of.get(at).copied())
                .collect();
            for index in met {
                whole.append(&mut pieces[index]);
            }
            piece_of.extend(whole.keys().map(|at| (*at, pieces.len())));
            pieces.push(whole);
        }
        (pieces.into_iter())
            .filter(|piece| !piece.is_empty())
            .map(|piece| piece.into_values().collect())
            .collect()
    }

    fn carried(at: [f64; 3]) -> [f64; 3] {
        let at = yawed(pitched(at, -CAN_LEANS), CAN_TURNS);
        [0, 1, 2].map(|i| CAN_REST[i] + at[i])
    }

    fn poured(at: [f64; 3]) -> [f64; 3] {
        rolled(pitched(at, -CAN_LEANS_POURED), -CAN_POURS)
    }

    fn poured_at_the_filler(at: [f64; 3]) -> [f64; 3] {
        let at = poured(at);
        [0, 1, 2].map(|i| CAN_REST[i] + CAN_AT_THE_FILLER[i] + at[i])
    }

    fn before_the_eye([depth, right, up]: [f64; 3]) -> [f64; 3] {
        [right / depth, up / depth, 1.0 / depth]
    }

    struct Seen {
        faces: Vec<[[f64; 3]; 3]>,
    }

    impl Seen {
        fn of<'a>(
            parts: impl Iterator<Item = &'a Primitive>,
            placed: impl Fn([f64; 3]) -> [f64; 3],
        ) -> Self {
            let mut faces = Vec::new();
            for part in parts {
                let corner = |vertex: u32| {
                    before_the_eye(placed(part.positions[vertex as usize].map(f64::from)))
                };
                faces.extend(
                    part.indices
                        .chunks(3)
                        .map(|face| [0, 1, 2].map(|i| corner(face[i]))),
                );
            }
            Self { faces }
        }

        fn hides(&self, at: [f64; 3], in_front_cm: f64) -> bool {
            self.faces.iter().any(|[a, b, c]| {
                let twice = |p: &[f64; 3], q: &[f64; 3], r: &[f64; 3]| {
                    (q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1])
                };
                let whole = twice(a, b, c);
                if whole.abs() < 1e-9 {
                    return false;
                }
                let shares = [twice(&at, b, c), twice(a, &at, c), twice(a, b, &at)];
                let shares = shares.map(|share| share / whole);
                let nearness = shares[0] * a[2] + shares[1] * b[2] + shares[2] * c[2];
                shares.iter().all(|share| *share >= 0.0)
                    && 1.0 / nearness < 1.0 / at[2] - in_front_cm
            })
        }
    }

    fn flesh_of(arm: &Mesh) -> &Primitive {
        (arm.primitives.iter())
            .find(|part| part.material == "hand_flesh")
            .expect("the arm has a hand")
    }

    #[test]
    fn four_fingers_side_by_side_touch_the_bar_and_come_back_under_it() {
        const LONG_FINGERS: std::ops::RangeInclusive<usize> = 1..=2;
        const THUMB_COMES_FROM_BEHIND_CM: f64 = -2.6;
        let [arm, can] = carried_can();
        let bar = Bar::of(can);
        assert!(bar.half.iter().all(|half| (0.7..1.3).contains(half)));
        let under = |at: &[f64; 3]| at[1].abs() < bar.half[0] && at[2] < -bar.half[1];
        let mut fingers: Vec<(f64, f64, f64, f64)> = pieces_below(flesh_of(arm), |at| bar.seen(at))
            .into_iter()
            .filter(|piece| piece.iter().any(under))
            .map(|piece| {
                let least =
                    |of: &dyn Fn(&[f64; 3]) -> f64| piece.iter().map(of).fold(f64::MAX, f64::min);
                let across = piece.iter().map(|at| at[0]).sum::<f64>() / piece.len() as f64;
                let gap = least(&|at| bar.gap(*at));
                (across, gap, least(&|at| at[1]), -least(&|at| -at[1]))
            })
            .filter(|(_, _, behind, _)| *behind > THUMB_COMES_FROM_BEHIND_CM)
            .collect();
        fingers.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(fingers.len(), 4, "{fingers:?}");
        for (finger, (_, gap, behind, before)) in fingers.iter().enumerate() {
            assert!((-0.35..0.3).contains(gap), "{fingers:?}");
            assert!(*before > bar.half[0], "{fingers:?}");
            let long = LONG_FINGERS.contains(&finger);
            assert!(!long || *behind < -0.3, "{fingers:?}");
        }
        for pair in fingers.windows(2) {
            let apart = pair[1].0 - pair[0].0;
            assert!((1.2..2.8).contains(&apart), "{fingers:?}");
        }
    }

    #[test]
    fn no_finger_and_no_thumb_goes_into_the_bar() {
        let [arm, can] = carried_can();
        let bar = Bar::of(can);
        let deepest = (flesh_of(arm).positions.iter())
            .map(|at| bar.seen(at.map(f64::from)))
            .filter(|at| (-3.0..5.3).contains(&at[0]))
            .map(|at| bar.gap(at))
            .fold(f64::MAX, f64::min);
        assert!(deepest > -0.35, "{deepest} cm");
    }

    #[test]
    fn the_arm_that_pours_is_cut_outside_the_picture() {
        let half_width = (40.0_f64).to_radians().tan();
        let half_height = half_width * 9.0 / 16.0;
        let [arm, _] = carried_can();
        for step in 0..=10 {
            let share = f64::from(step) / 10.0;
            let hand = [0, 1, 2].map(|i| CAN_REST[i] + CAN_AT_THE_FILLER[i] * share);
            for at in arm.primitives.iter().flat_map(|part| &part.positions) {
                let leans = CAN_LEANS * (1.0 - share) + CAN_LEANS_POURED * share;
                let at = yawed(
                    pitched(at.map(f64::from), -leans),
                    CAN_TURNS * (1.0 - share),
                );
                let at = rolled(at, -CAN_POURS * share);
                let [depth, right, up] = [0, 1, 2].map(|i| (hand[i] + at[i]) * SCALE);
                let on_screen = (0.0..NEAR_PLANE).contains(&depth)
                    && right.abs() < depth * half_width
                    && up.abs() < depth * half_height;
                assert!(!on_screen, "{share}: {right} {up} at {depth} cm");
            }
        }
    }

    #[test]
    fn the_wrist_over_the_can_is_nearly_straight() {
        const MOST_DEGREES: f64 = 30.0;
        let [arm, can] = carried_can();
        let bar = Bar::of(can);
        let flesh = flesh_of(arm);
        let slice = |near: f64, far: f64| {
            let chosen: Vec<[f64; 3]> = (flesh.positions.iter())
                .map(|at| at.map(f64::from))
                .filter(|at| {
                    let [across, beside, high] = bar.seen(*at);
                    high > 0.0 && across.abs() < 4.5 && (near..far).contains(&-beside)
                })
                .collect();
            let count = chosen.len().max(1) as f64;
            [0, 1, 2].map(|i| chosen.iter().map(|at| at[i]).sum::<f64>() / count)
        };
        let [knuckles, heel] = [slice(1.0, 3.0), slice(7.0, 9.0)];
        let sleeve = sleeve_of(arm).unwrap();
        let rings = rings(sleeve);
        let [cuff, further] = [0.05, 0.35].map(|part| middle_of(sleeve, &ring_at(&rings, part).1));
        let hand = unit([0, 1, 2].map(|i| knuckles[i] - heel[i]));
        let forearm = unit([0, 1, 2].map(|i| cuff[i] - further[i]));
        let bend = dot(hand, forearm).clamp(-1.0, 1.0).acos().to_degrees();
        assert!(bend < MOST_DEGREES, "the wrist bends {bend} degrees");
    }

    fn surface(part: &Primitive, steps: u32) -> Vec<[f64; 3]> {
        let mut points = Vec::new();
        for face in part.indices.chunks(3) {
            let corners = [0, 1, 2].map(|i| part.positions[face[i] as usize].map(f64::from));
            for (first, second) in (0..=steps).flat_map(|a| (0..=steps - a).map(move |b| (a, b))) {
                let [a, b] = [first, second].map(|part| f64::from(part) / f64::from(steps));
                let shares = [a, b, 1.0 - a - b];
                points.push([0, 1, 2].map(|i| (0..3).map(|k| corners[k][i] * shares[k]).sum()));
            }
        }
        points
    }

    struct Wire {
        middle: Vec<[f64; 3]>,
    }

    impl Wire {
        const TOP_PART_CM: f64 = 4.0;
        const HALF_WIDE_CM: f64 = 3.4;
        const STEP_CM: f64 = 0.3;

        fn brass(lantern: &Mesh) -> &Primitive {
            (lantern.primitives.iter())
                .find(|part| part.material == "hand_lantern")
                .expect("the lantern has its brass")
        }

        fn of(lantern: &Mesh) -> Self {
            let points = surface(Self::brass(lantern), 8);
            let top = points.iter().map(|at| at[2]).fold(f64::MIN, f64::max);
            let mut slices: BTreeMap<i64, ([f64; 3], [f64; 3])> = BTreeMap::new();
            for at in points {
                if at[2] < top - Self::TOP_PART_CM || at[1].abs() > Self::HALF_WIDE_CM {
                    continue;
                }
                let slice = (at[1] / Self::STEP_CM).round() as i64;
                let (low, high) = slices.entry(slice).or_insert((at, at));
                *low = [0, 1, 2].map(|i| low[i].min(at[i]));
                *high = [0, 1, 2].map(|i| high[i].max(at[i]));
            }
            let middle = (slices.into_values())
                .map(|(low, high)| [0, 1, 2].map(|i| f64::midpoint(low[i], high[i])))
                .collect();
            Self { middle }
        }

        fn seen(&self, at: [f64; 3]) -> [f64; 3] {
            let apart = |middle: &[f64; 3]| (middle[1] - at[1]).abs();
            let near = (self.middle.iter())
                .min_by(|a, b| apart(a).total_cmp(&apart(b)))
                .expect("the wire has a middle");
            [at[1], at[0] - near[0], at[2] - near[2]]
        }
    }

    fn least(points: &[[f64; 3]], of: impl Fn([f64; 3]) -> f64) -> f64 {
        points.iter().map(|at| of(*at)).fold(f64::MAX, f64::min)
    }

    struct Handle {
        middle: [f64; 2],
        half: f64,
    }

    impl Handle {
        fn part(arm: &Mesh) -> &Primitive {
            (arm.primitives.iter())
                .find(|part| part.material == "hand_grip")
                .expect("the hand holds the handle of the lantern")
        }

        fn of(arm: &Mesh) -> Self {
            let points = surface(Self::part(arm), 2);
            let ends = [0, 2].map(|i| (least(&points, |at| at[i]), -least(&points, |at| -at[i])));
            Self {
                middle: ends.map(|(low, high)| f64::midpoint(low, high)),
                half: ends.map(|(low, high)| (high - low) / 2.0)[1],
            }
        }

        fn off(&self, at: [f64; 3]) -> [f64; 2] {
            [at[0] - self.middle[0], at[2] - self.middle[1]]
        }

        fn gap(&self, at: [f64; 3]) -> f64 {
            let [ahead, high] = self.off(at);
            ahead.hypot(high) - self.half
        }
    }

    #[test]
    fn four_fingers_close_round_the_handle_of_the_lantern() {
        const FINGERS_CM: [f64; 4] = [-2.6, -0.9, 1.0, 2.6];
        const LONG_FINGERS: std::ops::RangeInclusive<usize> = 1..=2;
        const HALF_A_FINGER_CM: f64 = 0.7;
        const AS_FAR_AS_CM: f64 = 3.5;
        const MOST_TO_ONE_SIDE: f64 = 0.8;
        const TOUCHES_CM: std::ops::Range<f64> = -0.35..0.3;
        let [arm, _] = across_the_picture();
        let handle = Handle::of(&arm);
        assert!((0.7..1.4).contains(&handle.half), "{}", handle.half);
        let skin = surface(flesh_of(&arm), 4);
        for (index, finger) in FINGERS_CM.into_iter().enumerate() {
            let strip: Vec<[f64; 3]> = (skin.iter().copied())
                .filter(|at| (at[1] - finger).abs() < HALF_A_FINGER_CM)
                .collect();
            let gap = least(&strip, |at| handle.gap(at));
            assert!(TOUCHES_CM.contains(&gap), "{finger}: {gap}");
            for (name, side) in [
                ("over", [0.0, 1.0]),
                ("before", [1.0, 0.0]),
                ("under", [0.0, -1.0]),
                ("behind", [-1.0, 0.0]),
            ] {
                if name == "behind" && !LONG_FINGERS.contains(&index) {
                    continue;
                }
                let held = strip.iter().any(|at| {
                    let [ahead, high] = handle.off(*at);
                    let out = ahead.hypot(high);
                    let towards = ahead * side[0] + high * side[1];
                    out < AS_FAR_AS_CM && towards > MOST_TO_ONE_SIDE * out
                });
                assert!(held, "nothing at {finger} is {name} the handle");
            }
        }
    }

    fn turned_back(p: [f64; 3]) -> [f64; 3] {
        let [ahead, aside, _] = LANTERN_MIDDLE;
        let [x, y, z] = yawed([p[0] - ahead, p[1] - aside, p[2]], -LANTERN_TURNS);
        [x + ahead, y + aside, z]
    }

    fn across_the_picture() -> [Arc<Mesh>; 2] {
        [&assets().lamp_arm, &assets().lantern].map(|mesh| turned_whole(mesh, turned_back))
    }

    #[test]
    fn from_the_eye_a_leg_of_the_wire_comes_out_of_each_end_of_the_handle() {
        const NEAR_LEG_CM: f64 = 1.0;
        const LEG_CM: f64 = 6.0;
        const IN_FRONT_CM: f64 = 0.05;
        const HIDDEN_CM: f64 = 2.0;
        const WHERE_IT_LEAVES_CM: f64 = 0.4;
        const LEGS: [(f64, std::ops::Range<f64>); 2] = [(-1.0, 0.0..0.4), (1.0, 0.6..1.0)];
        let assets = assets();
        let placed = |at: [f64; 3]| [0, 1, 2].map(|i| LAMP_REST[i] + at[i]);
        let handle = surface(Handle::part(&assets.lamp_arm), 2);
        let right = -least(&handle, |at| -before_the_eye(placed(at))[0]);
        let left = least(&handle, |at| before_the_eye(placed(at))[0]);
        let wire = surface(Wire::brass(&assets.lantern), 8);
        let top = -least(&wire, |at| -at[2]);
        let seen = Seen::of(assets.lamp_arm.primitives.iter(), placed);
        for (side, part_of_the_handle) in LEGS {
            let shown: Vec<[f64; 3]> = (wire.iter().copied())
                .filter(|at| at[2] > top - LEG_CM && turned_back(*at)[1] * side > NEAR_LEG_CM)
                .filter(|at| !seen.hides(before_the_eye(placed(*at)), IN_FRONT_CM))
                .collect();
            let leaves = -least(&shown, |at| -at[2]);
            assert!(
                top - leaves > HIDDEN_CM,
                "the leg at {side} is seen up to {leaves} of {top}"
            );
            let ends: Vec<f64> = (shown.iter())
                .filter(|at| at[2] > leaves - WHERE_IT_LEAVES_CM)
                .map(|at| before_the_eye(placed(*at))[0])
                .collect();
            let at = ends.iter().sum::<f64>() / ends.len() as f64;
            let share = (at - left) / (right - left);
            assert!(part_of_the_handle.contains(&share), "{side}: {share}");
        }
    }

    #[test]
    fn no_finger_and_no_thumb_goes_into_the_handle_of_the_lantern() {
        const HALF_LONG_CM: f64 = 4.6;
        let [arm, _] = across_the_picture();
        let handle = Handle::of(&arm);
        let skin: Vec<[f64; 3]> = (surface(flesh_of(&arm), 4).into_iter())
            .filter(|at| at[1].abs() < HALF_LONG_CM)
            .collect();
        let deepest = least(&skin, |at| handle.gap(at));
        assert!(deepest > -0.35, "{deepest} cm");
    }

    #[test]
    fn from_the_eye_the_handle_comes_out_beside_the_first_finger() {
        const BESIDE_CM: f64 = 3.5;
        const POINTS: usize = 12;
        const IN_FRONT_CM: f64 = 0.05;
        let assets = assets();
        let placed = |at: [f64; 3]| [0, 1, 2].map(|i| LAMP_REST[i] + at[i]);
        let seen = Seen::of(std::iter::once(flesh_of(&assets.lamp_arm)), placed);
        let shown = (surface(Handle::part(&assets.lamp_arm), 2).into_iter())
            .filter(|at| turned_back(*at)[1] > BESIDE_CM)
            .filter(|at| !seen.hides(before_the_eye(placed(*at)), IN_FRONT_CM))
            .count();
        assert!(shown > POINTS, "{shown}");
    }

    #[test]
    fn the_wrist_under_the_lantern_is_nearly_straight() {
        const MOST_DEGREES: f64 = 35.0;
        const BACK_OF_THE_HAND_CM: f64 = 1.5;
        let [arm, lantern] = across_the_picture();
        let wire = Wire::of(&lantern);
        let skin = surface(flesh_of(&arm), 2);
        let slice = |near: f64, far: f64| {
            let chosen: Vec<[f64; 3]> = (skin.iter().copied())
                .filter(|at| (near..far).contains(&-wire.seen(*at)[1]))
                .collect();
            let top = -least(&chosen, |at| -at[2]);
            let back: Vec<[f64; 3]> = (chosen.into_iter())
                .filter(|at| at[2] > top - BACK_OF_THE_HAND_CM)
                .collect();
            [0, 1, 2].map(|i| back.iter().map(|at| at[i]).sum::<f64>() / back.len() as f64)
        };
        let [knuckles, heel] = [slice(1.0, 2.0), slice(6.0, 7.0)];
        let sleeve = sleeve_of(&arm).unwrap();
        let rings = rings(sleeve);
        let [cuff, further] = [0.05, 0.35].map(|part| middle_of(sleeve, &ring_at(&rings, part).1));
        let hand = unit([0, 1, 2].map(|i| knuckles[i] - heel[i]));
        let forearm = unit([0, 1, 2].map(|i| cuff[i] - further[i]));
        let bend = dot(hand, forearm).clamp(-1.0, 1.0).acos().to_degrees();
        assert!(bend < MOST_DEGREES, "the wrist bends {bend} degrees");
    }

    #[test]
    fn the_sleeve_of_the_lamp_hand_is_cut_outside_the_picture() {
        let half_width = (40.0_f64).to_radians().tan();
        let half_height = half_width * 9.0 / 16.0;
        let near = NEAR_PLANE / SCALE;
        let sleeve = sleeve_of(&assets().lamp_arm).unwrap();
        for lowered in [0.0, 0.5, 1.0] {
            let hand = [0, 1, 2].map(|i| LAMP_REST[i] + LAMP_LOWERED[i] * lowered);
            let placed = |vertex: u32| {
                let at = sleeve.positions[vertex as usize].map(f64::from);
                [0, 1, 2].map(|i| hand[i] + at[i])
            };
            for face in sleeve.indices.chunks(3) {
                for (from, to) in [(face[0], face[1]), (face[1], face[2]), (face[2], face[0])] {
                    let [from, to] = [placed(from), placed(to)];
                    if (from[0] < near) == (to[0] < near) {
                        continue;
                    }
                    let share = (near - from[0]) / (to[0] - from[0]);
                    let [right, up] = [1, 2].map(|i| from[i] + (to[i] - from[i]) * share);
                    let on_screen =
                        right.abs() < near * half_width && up.abs() < near * half_height;
                    assert!(!on_screen, "{lowered}: cut at {right} {up}");
                }
            }
        }
    }

    #[test]
    fn at_least_three_fingers_on_the_can_are_seen_carrying_and_pouring() {
        const POINTS_OF_A_FINGER: usize = 3;
        const IN_FRONT_CM: f64 = 0.15;
        let [arm, can] = carried_can();
        let bar = Bar::of(can);
        let flesh = flesh_of(arm);
        let under = |at: &[f64; 3]| at[1].abs() < bar.half[0] && at[2] < -bar.half[1];
        let fingers: Vec<f64> = pieces_below(flesh, |at| bar.seen(at))
            .into_iter()
            .filter(|piece| piece.iter().any(under))
            .map(|piece| piece.iter().map(|at| at[0]).sum::<f64>() / piece.len() as f64)
            .collect();
        for placed in [carried, poured_at_the_filler] {
            let seen = Seen::of(arm.primitives.iter().chain(&can.primitives), placed);
            let points: Vec<usize> = (fingers.iter())
                .map(|across| {
                    (flesh.positions.iter())
                        .map(|at| at.map(f64::from))
                        .filter(|at| {
                            let [along, beside, high] = bar.seen(*at);
                            (along - across).abs() < 1.0 && beside > 0.6 && high > -1.0
                        })
                        .filter(|at| !seen.hides(before_the_eye(placed(*at)), IN_FRONT_CM))
                        .count()
                })
                .collect();
            let shown = points.iter().filter(|seen| **seen >= POINTS_OF_A_FINGER);
            assert!(shown.count() >= 3, "{points:?}");
        }
    }

    #[test]
    fn the_forearm_that_pours_comes_up_from_the_side_and_not_level() {
        const MOST_RISE: f64 = -0.3;
        let [arm, _] = carried_can();
        let sleeve = sleeve_of(arm).unwrap();
        let rings = rings(sleeve);
        let [cuff, further] = [0.05, 0.5].map(|part| {
            let middle = middle_of(sleeve, &ring_at(&rings, part).1);
            before_the_eye(poured_at_the_filler(middle))
        });
        let [right, up] = [0, 1].map(|i| further[i] - cuff[i]);
        assert!(right > 0.0 && up < right * MOST_RISE, "{right} {up}");
    }

    #[test]
    fn the_eye_looks_along_the_handle_and_sees_the_fingers_from_the_side() {
        const ALONG: f64 = 0.7;
        let runner = played(&[
            (120, vec![turn(), walk(1)]),
            (20, vec![walk(0)]),
            (200, vec![Command::Use]),
        ]);
        let mine = runner.sim();
        let eye = look::eye(mine);
        let scene = look::scene3(mine, runner.tick(), eye);
        let [arm, _] = carried_can();
        let held = (scene.instances.iter())
            .find(|instance| Arc::ptr_eq(&instance.mesh, arm))
            .expect("the player carries the can");
        let bar = turned_by(held.rotation.axes(), yawed([1.0, 0.0, 0.0], CAN_YAW));
        let sight = unit([0, 1, 2].map(|i| held.location[i] - eye.location[i]));
        let level = |v: [f64; 3]| unit([v[0], v[1], 0.0]);
        let along = dot(level(bar), level(sight));
        assert!(along < -ALONG, "{along}");
    }

    #[test]
    fn the_side_of_the_poured_can_that_the_eye_sees_is_lit() {
        const LEAST: f64 = 0.15;
        let eye = Eye {
            location: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
        };
        let light = back_from_the_walls(eye, 1.0);
        let [_, can] = carried_can();
        let ahead = yawed([0.0, 1.0, 0.0], CAN_YAW);
        let turned = |at: [f64; 3]| {
            let at = poured_at_the_filler(at);
            let hand = poured_at_the_filler([0.0; 3]);
            [0, 1, 2].map(|i| at[i] - hand[i])
        };
        let mut lit = Vec::new();
        for part in &can.primitives {
            for (at, normal) in part.positions.iter().zip(&part.normals) {
                let normal = normal.map(f64::from);
                if dot(normal, ahead).abs() < 0.97 {
                    continue;
                }
                let at = poured_at_the_filler(at.map(f64::from));
                let normal = turned(normal);
                if dot(normal, at) > 0.0 {
                    continue;
                }
                let to_light = [0, 1, 2].map(|i| light.location[i] - at[i] * SCALE);
                let away = dot(to_light, to_light).sqrt();
                let falloff = (1.0 - away / light.attenuation_radius).max(0.0);
                lit.push(dot(normal, to_light).max(0.0) / away * falloff);
            }
        }
        assert!(lit.len() > 20, "{}", lit.len());
        let mean = lit.iter().sum::<f64>() / lit.len() as f64;
        assert!(mean > LEAST, "{mean}");
    }

    #[test]
    fn the_spout_is_over_the_filler_when_the_can_is_poured() {
        use crate::objects::FILLER_CM;
        const SPOUT_CM: [f64; 3] = [14.0, -3.6, 43.0];
        const NEAREST_CM: f64 = 150.0 + HALF_WIDTH_CM as f64;
        let hand = [0, 1, 2].map(|i| CAN_REST[i] + CAN_AT_THE_FILLER[i]);
        let tip = poured(hanging_can(SPOUT_CM));
        let [ahead, right, up] = [0, 1, 2].map(|i| hand[i] + tip[i]);
        for stands in [NEAREST_CM, f64::from(crate::power::GENERATOR_REACH_CM)] {
            let away = stands + FILLER_CM[1];
            let aside = right / ahead + FILLER_CM[0] / away;
            let above = up / ahead - (FILLER_CM[2] - look::EYE_HEIGHT_CM) / away;
            assert!(aside.abs() < 0.03, "{stands}: {aside}");
            assert!((0.0..0.05).contains(&above), "{stands}: {above}");
        }
    }

    #[test]
    fn the_cap_of_the_can_is_one_round_lid_without_spikes() {
        const MIDDLE: [f64; 3] = [13.6, -3.6, 41.5];
        const SECTORS: usize = 24;
        const MOST_UNEVEN_CM: f64 = 0.5;
        let up = unit([0.277, 0.0, 0.961]);
        let ahead = [up[2], 0.0, -up[0]];
        for mesh in [&near::near().can.close, &near::near().can.far] {
            let mut highest = [f64::MIN; SECTORS];
            for at in surface(&mesh.primitives[0], 6) {
                let off = [0, 1, 2].map(|i| at[i] - MIDDLE[i]);
                let [x, y, high] = [dot(off, ahead), off[1], dot(off, up)];
                if (2.0..2.4).contains(&x.hypot(y)) && x.abs() > 0.8 {
                    let turn = (y.atan2(x) / TAU).rem_euclid(1.0);
                    let sector = &mut highest[(turn * SECTORS as f64) as usize % SECTORS];
                    *sector = sector.max(high);
                }
            }
            let seen = highest.iter().filter(|high| **high > f64::MIN);
            let low = seen.clone().copied().fold(f64::MAX, f64::min);
            let top = seen.clone().copied().fold(f64::MIN, f64::max);
            assert!(seen.count() > SECTORS / 2, "{}: {highest:?}", mesh.name);
            assert!(low > 0.0, "{}: {highest:?}", mesh.name);
            assert!(top - low < MOST_UNEVEN_CM, "{}: {highest:?}", mesh.name);
        }
    }

    #[test]
    fn a_can_comes_from_below_and_is_poured_before_it_goes() {
        let fetch = |ticks| {
            played(&[
                (120, vec![turn(), walk(1)]),
                (20, vec![walk(0)]),
                (ticks, vec![Command::Use]),
            ])
        };
        let height = |ticks| {
            let runner = fetch(ticks);
            pose(runner.sim(), runner.tick(), false).carrying.unwrap()[2]
        };
        assert!(height(1) < CAN_REST[2] + CAN_SET_DOWN[2] + 2.0);
        for ticks in 1..REACH_TICKS {
            let step = height(ticks + 1) - height(ticks);
            assert!((-1.0..7.0).contains(&step), "{ticks}: {step}");
        }
        assert!((height(REACH_TICKS + 1) - CAN_REST[2]).abs() < 1.0);
        let runner = fetch(60);
        let carrier = *runner.sim().body();
        assert_eq!(carrier.cans, 1);
        let at = |left: u32| {
            let poured = Player {
                cans: 0,
                reach: left,
                ..carrier
            };
            pose(&Holding(runner.sim(), poured), 200, false)
        };
        assert!(at(REACH_TICKS).pouring.abs() < 1.0);
        assert!(at(REACH_TICKS / 2).pouring > CAN_POURS * 0.9);
        assert!(at(1).carrying.unwrap()[2] < CAN_REST[2] + CAN_SET_DOWN[2] + 2.0);
        assert!(at(0).carrying.is_none());
    }

    struct Holding<'a>(&'a Mine, Player);

    impl Bearer for Holding<'_> {
        fn body(&self) -> &Player {
            &self.1
        }

        fn lamp(&self) -> &Lamp {
            Bearer::lamp(self.0)
        }

        fn arms(&self) -> &Brace {
            self.0.arms()
        }

        fn carries_a_prop(&self) -> bool {
            false
        }

        fn deed(&self) -> Option<Deed> {
            Some(Deed::Pour)
        }

        fn grip(&self) -> Grip {
            self.0.grip()
        }

        fn station_yaw(&self) -> Option<f64> {
            None
        }

        fn is_rock(&self, _: Fx, _: Fx) -> bool {
            false
        }
    }

    #[test]
    fn the_tin_round_the_lantern_is_dented_between_its_rib_and_its_rims() {
        const MIDDLE_CM: [f64; 2] = [25.0, -12.5];
        const PLAIN_CM: f64 = 7.55;
        const DENT_CM: f64 = 0.25;
        const BANDS_CM: [[f64; 2]; 2] = [[7.5, 11.1], [12.5, 16.2]];
        for [low, high] in BANDS_CM {
            let mut dented = BTreeSet::new();
            for at in &assets().shutter.primitives[0].positions {
                let [x, y, z] = at.map(f64::from);
                let [x, z] = [x - MIDDLE_CM[0], z - MIDDLE_CM[1]];
                if (low..high).contains(&z) && x.hypot(y) < PLAIN_CM - DENT_CM {
                    dented.insert((y.atan2(x).to_degrees() / 25.0).round() as i64);
                }
            }
            assert!(dented.len() >= 3, "{low} to {high}: {dented:?}");
        }
    }

    #[test]
    fn the_closed_tins_hide_the_foot_of_the_lantern_and_overlap_and_the_open_one_stands_alone() {
        let heights = |mesh: &Mesh| {
            let all = mesh.primitives.iter().flat_map(|part| &part.positions);
            let heights = all.map(|at| f64::from(at[2]));
            heights.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], z| {
                [low.min(z), high.max(z)]
            })
        };
        let assets = assets();
        let [foot, _] = heights(&assets.lantern);
        let [low, high] = heights(&assets.lower_tin);
        let [rim, _] = heights(&assets.shutter);
        assert!(low < foot && high > rim + 1.0, "{low} {foot} {high} {rim}");
        assert!(low > rim - SHUTTER_SLIDES_CM - 0.2);
        for (shut, shown) in [(true, true), (false, false)] {
            let mine = Mine::starting(7, crate::Start::Underground).with_the_shutter(shut);
            let scene = look::scene3(&mine, 0, look::eye(&mine));
            let drawn = |mesh: &Arc<Mesh>| {
                (scene.instances.iter()).any(|instance| Arc::ptr_eq(&instance.mesh, mesh))
            };
            assert!(drawn(&assets.shutter));
            assert_eq!(drawn(&assets.lower_tin), shown);
        }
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
        let lantern: usize = [
            &assets.lantern,
            &assets.shutter,
            &assets.lower_tin,
            &assets.flame,
        ]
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
