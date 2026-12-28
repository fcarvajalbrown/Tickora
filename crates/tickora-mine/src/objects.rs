use std::sync::Arc;

use tickora_render::{Image, Material, Mesh, MeshInstance, PointLight, Rotator};

use crate::component::{Crank, Generator};
use crate::look::{load_mesh, load_texture, material};
use crate::power::{CRANK_TUNING, MAX_FUEL};

const WHEEL_CM: [f64; 3] = [70.0, -36.0, 52.0];
const GAUGE_CM: [f64; 3] = [-36.0, -30.0, 98.0];
const STATUS_LAMP_CM: [f64; 3] = [-58.0, -30.0, 98.0];
const CRANK_AXLE_CM: [f64; 3] = [147.0, -122.0, 94.0];
const CRANK_GRIP_CM: [f64; 3] = [15.0, 0.0, 24.0];
const DIAL_SWEEP: f64 = 60.0;
const WHEEL_DEGREES_PER_TICK: u32 = 7;
const RUNNING_LAMP: [f32; 4] = [0.2, 7.0, 0.9, 1.0];
const STOPPED_LAMP: [f32; 4] = [5.0, 0.18, 0.12, 1.0];
const PILOT_LIGHT_CM: [f64; 3] = [10.0, -70.0, 75.0];
const PILOT_LIGHT_RADIUS_CM: f64 = 240.0;
const PILOT_LIGHT_FALLOFF: f32 = 2.0;
const RUNNING_PILOT: ([f32; 3], f32) = ([0.6, 1.0, 0.7], 5.0);
const STOPPED_PILOT: ([f32; 3], f32) = ([1.0, 0.15, 0.1], 1.5);

pub const FRESH_WOOD: [f32; 4] = [2.1, 1.75, 1.25, 1.0];

pub struct Objects {
    pub generator: Arc<Mesh>,
    pub wheel: Arc<Mesh>,
    pub needle: Arc<Mesh>,
    pub status_lamp: Arc<Mesh>,
    pub fuel_can: Arc<Mesh>,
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
        generator: object!("generator"),
        wheel: object!("generator_wheel"),
        needle: object!("generator_needle"),
        status_lamp: object!("generator_led"),
        fuel_can: object!("fuel_can"),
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
        state: Generator,
    ) -> ([MeshInstance; 4], PointLight) {
        let wheel = placed(
            &self.wheel,
            offset(at, yaw, WHEEL_CM),
            yaw,
            wheel_pitch(state.fuel),
        );
        let needle = placed(
            &self.needle,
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
        let body = placed(&self.generator, [at[0], at[1], 0.0], yaw, 0.0);
        ([body, wheel, needle, lamp], panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_needle_sweeps_from_empty_to_full_and_the_wheel_stops_with_the_fuel() {
        assert_eq!(needle_pitch(0), -DIAL_SWEEP);
        assert_eq!(needle_pitch(MAX_FUEL / 2), 0.0);
        assert_eq!(needle_pitch(MAX_FUEL), DIAL_SWEEP);
        assert_ne!(wheel_pitch(100), wheel_pitch(99));
        assert_eq!(wheel_pitch(0), 0.0);
    }
}
