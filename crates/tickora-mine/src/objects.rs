use std::sync::Arc;

use tickora_render::{Image, Material, Mesh, MeshInstance, PointLight, Rotator};

use crate::component::{Crank, Generator};
use crate::look::{load_mesh, load_texture, material, near};
use crate::power::{CRANK_TUNING, MAX_FUEL};

const WHEEL_CM: [f64; 3] = [70.0, -36.0, 52.0];
const GAUGE_CM: [f64; 3] = [-36.0, -30.0, 98.0];
const STATUS_LAMP_CM: [f64; 3] = [-58.0, -30.0, 98.0];
const CRANK_AXLE_CM: [f64; 3] = [147.0, -122.0, 94.0];
const CRANK_GRIP_CM: [f64; 3] = [15.0, 0.0, 24.0];
#[cfg(test)]
pub(crate) const FILLER_CM: [f64; 3] = [-55.0, 13.0, 129.5];
const DIAL_SWEEP: f64 = 60.0;
const WHEEL_DEGREES_PER_TICK: u32 = 7;
const RUNNING_LAMP: [f32; 4] = [0.25, 3.2, 0.7, 1.0];
const STOPPED_LAMP: [f32; 4] = [5.0, 0.18, 0.12, 1.0];
const PILOT_LIGHT_CM: [f64; 3] = [10.0, -70.0, 75.0];
const PILOT_LIGHT_RADIUS_CM: f64 = 240.0;
const PILOT_LIGHT_FALLOFF: f32 = 2.0;
const RUNNING_PILOT: ([f32; 3], f32) = ([0.6, 1.0, 0.7], 5.0);
const STOPPED_PILOT: ([f32; 3], f32) = ([1.0, 0.15, 0.1], 1.5);

pub const FRESH_WOOD: [f32; 4] = [2.1, 1.75, 1.25, 1.0];

pub struct Objects {
    pub status_lamp: Arc<Mesh>,
    pub lift: Arc<Mesh>,
    pub lift_landing: Arc<Mesh>,
    pub lift_gate: Arc<Mesh>,
    pub crank: Arc<Mesh>,
    pub crank_handle: Arc<Mesh>,
    pub prop: Arc<Mesh>,
    pub prop_set: Arc<Mesh>,
}

macro_rules! object {
    ($name:literal) => {
        load_mesh(
            $name,
            include_bytes!(concat!("../../../assets/gen/mine/meshes/", $name, ".glb")),
        )
    };
}

macro_rules! texture {
    ($name:literal) => {
        (
            $name.to_string(),
            load_texture(
                $name,
                include_bytes!(concat!("../../../assets/gen/mine/textures/", $name, ".png")),
            ),
        )
    };
}

pub fn load() -> Objects {
    Objects {
        status_lamp: object!("generator_led"),
        lift: object!("lift"),
        lift_landing: object!("lift_landing"),
        lift_gate: object!("lift_gate"),
        crank: object!("lift_crank"),
        crank_handle: object!("lift_crank_handle"),
        prop: object!("prop"),
        prop_set: object!("prop_set"),
    }
}

pub fn textures() -> [(String, Arc<Image>); 7] {
    [
        texture!("brass"),
        texture!("dial"),
        texture!("enamel"),
        texture!("iron"),
        texture!("nail"),
        texture!("tread"),
        texture!("yellow"),
    ]
}

pub fn materials() -> [(String, Material); 9] {
    [
        material("brass", 0.45, 0.62),
        material("dial", 0.02, 0.3),
        material("enamel", 0.14, 0.6),
        material("iron", 0.22, 0.55),
        material("nail", 0.09, 0.6),
        material("tread", 0.12, 0.5),
        material("yellow", 0.07, 0.45),
        material("wrap", 0.004, 0.2),
        material("void", 0.0, 0.1),
    ]
}

pub fn needle_pitch(fuel: u32) -> f64 {
    let fraction = f64::from(fuel.min(MAX_FUEL)) / f64::from(MAX_FUEL);
    DIAL_SWEEP * (2.0 * fraction - 1.0)
}

pub fn wheel_pitch(fuel: u32) -> f64 {
    -f64::from((fuel % 360) * WHEEL_DEGREES_PER_TICK % 360)
}

pub fn crank_roll(crank: Crank) -> f64 {
    let (done, turn) = crank.part_of_a_turn(&CRANK_TUNING);
    360.0 * f64::from(done) / f64::from(turn)
}

fn placed(mesh: &Arc<Mesh>, location: [f64; 3], yaw: f64, pitch: f64) -> MeshInstance {
    let mut instance = MeshInstance::new(mesh.clone(), location);
    instance.rotation = Rotator::new(pitch, yaw, 0.0);
    instance
}

fn offset(at: [f64; 2], yaw: f64, local: [f64; 3]) -> [f64; 3] {
    let (sin, cos) = yaw.to_radians().sin_cos();
    [
        at[0] + cos * local[0] - sin * local[1],
        at[1] + sin * local[0] + cos * local[1],
        local[2],
    ]
}

pub struct Grip {
    pub at: [f64; 3],
    pub along: [f64; 3],
}

pub fn crank_grip(at: [f64; 2], yaw: f64, crank: Crank) -> Grip {
    let axle = offset(at, yaw, CRANK_AXLE_CM);
    let axes = Rotator::new(0.0, yaw, crank_roll(crank)).axes();
    let out = |i: usize| {
        (0..3)
            .map(|axis| axes[axis][i] * CRANK_GRIP_CM[axis])
            .sum::<f64>()
    };
    Grip {
        at: [0, 1, 2].map(|i| axle[i] + out(i)),
        along: axes[0],
    }
}

impl Objects {
    pub fn hand_winch(&self, at: [f64; 2], yaw: f64, crank: Crank) -> [MeshInstance; 2] {
        let mut handle = placed(&self.crank_handle, offset(at, yaw, CRANK_AXLE_CM), yaw, 0.0);
        handle.rotation.roll = crank_roll(crank);
        [placed(&self.crank, [at[0], at[1], 0.0], yaw, 0.0), handle]
    }

    pub fn generator(
        &self,
        at: [f64; 2],
        yaw: f64,
        away_cm: f64,
        state: Generator,
    ) -> ([MeshInstance; 4], PointLight) {
        let near = near::near();
        let wheel = placed(
            near.generator_wheel.seen_from(away_cm),
            offset(at, yaw, WHEEL_CM),
            yaw,
            wheel_pitch(state.fuel),
        );
        let needle = placed(
            &near.generator_needle,
            offset(at, yaw, GAUGE_CM),
            yaw,
            needle_pitch(state.fuel),
        );
        let mut lamp = placed(&self.status_lamp, offset(at, yaw, STATUS_LAMP_CM), yaw, 0.0);
        let (shine, (colour, intensity)) = if state.running {
            (RUNNING_LAMP, RUNNING_PILOT)
        } else {
            (STOPPED_LAMP, STOPPED_PILOT)
        };
        lamp.color = Some(shine);
        let panel = PointLight {
            location: offset(at, yaw, PILOT_LIGHT_CM),
            color: colour,
            intensity,
            attenuation_radius: PILOT_LIGHT_RADIUS_CM,
            falloff_pow: PILOT_LIGHT_FALLOFF,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: false,
            kept_in: None,
        };
        let body = near.generator.seen_from(away_cm);
        let body = placed(body, [at[0], at[1], 0.0], yaw, 0.0);
        ([body, wheel, needle, lamp], panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(mesh: &Mesh) -> impl Iterator<Item = [f64; 3]> {
        (mesh.primitives.iter())
            .flat_map(|part| &part.positions)
            .map(|at| at.map(f64::from))
    }

    #[test]
    fn the_filler_is_open_and_ends_where_the_spout_comes() {
        let near = near::near();
        for mesh in [&near.generator.close, &near.generator.far] {
            let above: Vec<[f64; 3]> = points(mesh)
                .filter(|at| (at[0] - FILLER_CM[0]).hypot(at[1] - FILLER_CM[1]) < 7.0)
                .collect();
            let top = above.iter().map(|at| at[2]).fold(f64::MIN, f64::max);
            assert!((top - FILLER_CM[2]).abs() < 0.1, "{}: {top}", mesh.name);
            let rim: Vec<_> = above.iter().filter(|at| top - at[2] < 0.1).collect();
            for axis in 0..2 {
                let ends = |sign: f64| {
                    let along = rim.iter().map(|at| sign * (at[axis] - FILLER_CM[axis]));
                    along.fold(f64::MIN, f64::max)
                };
                for reach in [ends(1.0), ends(-1.0)] {
                    assert!((5.5..6.5).contains(&reach), "{}: {reach}", mesh.name);
                }
            }
            let covered =
                (rim.iter()).any(|at| (at[0] - FILLER_CM[0]).hypot(at[1] - FILLER_CM[1]) < 4.0);
            assert!(!covered, "{}", mesh.name);
        }
    }

    #[test]
    fn wheel_needle_and_lamp_sit_free_before_the_new_body() {
        let near = near::near();
        let body: Vec<[f64; 3]> = points(&near.generator.close).collect();
        let within = |middle: [f64; 3], reach: f64| {
            body.iter()
                .filter(move |at| (at[0] - middle[0]).hypot(at[2] - middle[2]) < reach)
                .map(|at| at[1])
                .fold(f64::MAX, f64::min)
        };
        let dial = within(GAUGE_CM, 12.9);
        let needle = points(&near.generator_needle).map(|at| GAUGE_CM[1] + at[1]);
        assert!(needle.fold(f64::MIN, f64::max) < dial - 0.3, "{dial}");
        assert!((GAUGE_CM[1] - dial).abs() < 1.0, "{dial}");
        let glass = within(STATUS_LAMP_CM, 3.0);
        let objects = load();
        let lamp = points(&objects.status_lamp).map(|at| STATUS_LAMP_CM[1] + at[1]);
        assert!(lamp.fold(f64::MAX, f64::min) < glass - 1.0, "{glass}");
        let rim = body.iter().filter(|at| {
            let away = (at[0] - WHEEL_CM[0]).hypot(at[2] - WHEEL_CM[2]);
            (30.0..39.5).contains(&away) && (at[1] - WHEEL_CM[1]).abs() < 4.8
        });
        assert_eq!(rim.count(), 0);
        assert!(
            within(WHEEL_CM, 5.0) < WHEEL_CM[1],
            "the shaft reaches the hub"
        );
    }

    #[test]
    fn the_needle_sweeps_from_empty_to_full_and_the_wheel_stops_with_the_fuel() {
        assert_eq!(needle_pitch(0), -DIAL_SWEEP);
        assert_eq!(needle_pitch(MAX_FUEL / 2), 0.0);
        assert_eq!(needle_pitch(MAX_FUEL), DIAL_SWEEP);
        assert_ne!(wheel_pitch(100), wheel_pitch(99));
        assert_eq!(wheel_pitch(0), 0.0);
    }
}
