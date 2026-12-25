use tickora_render::{Fog, MeshInstance, PointLight, Rotator, Scene3};

use super::dream::ending_pieces;
use super::surface::LIT_LANTERN;
use super::{Eye, assets, staged};
use crate::component::Generator;
use crate::sim::Mine;

const DAWN: [u8; 4] = [176, 186, 200, 255];
const DAWN_AMBIENT: [f32; 3] = [0.075, 0.086, 0.104];
const DAWN_FOG: [f32; 3] = [0.050, 0.058, 0.070];
const EYE: Eye = Eye {
    location: [-3_030.0, 1_030.0, 655.0],
    yaw: 19.0,
    pitch: -6.0,
};
const APPROACH_CM: f64 = 110.0;
const APPROACH_TICKS: f64 = 900.0;
const CAGE: [f64; 3] = [-2_110.0, 985.0, 500.0];
const CAGE_YAW: f64 = 180.0;
const CLEARED_CM: f64 = 330.0;
const GROUND_CM: f64 = 502.5;
const HALTER: [f64; 3] = [-2_665.0, 1_195.0, GROUND_CM];
const HALTER_YAW: f64 = 65.0;
const LEATHER: [f32; 4] = [0.34, 0.2, 0.12, 1.0];
const WET: [f32; 4] = [0.8, 0.95, 1.1, 1.0];
const HIS_FLAME: [f32; 4] = [15.0, 9.5, 4.2, 1.0];
const TRACKS: [[f64; 3]; 14] = [
    [-2_300.0, 838.0, 186.0],
    [-2_322.0, 886.0, 181.0],
    [-2_378.0, 850.0, 178.0],
    [-2_404.0, 900.0, 175.0],
    [-2_452.0, 868.0, 172.0],
    [-2_484.0, 922.0, 168.0],
    [-2_534.0, 892.0, 166.0],
    [-2_560.0, 946.0, 166.0],
    [-2_612.0, 912.0, 170.0],
    [-2_640.0, 962.0, 172.0],
    [-2_694.0, 922.0, 176.0],
    [-2_722.0, 970.0, 178.0],
    [-2_776.0, 926.0, 181.0],
    [-2_802.0, 974.0, 183.0],
];
const HIS_LANTERN: [f64; 3] = [-2_135.0, 1_880.0, 712.0];

thread_local! {
    static YARD: Mine = Mine::with_the_lamp_room_open();
}

fn light(location: [f64; 3], color: [f32; 3], intensity: f32, radius: f64) -> PointLight {
    PointLight {
        location,
        color,
        intensity,
        attenuation_radius: radius,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
    }
}

pub(super) fn scene(beast_fell: bool, since: u64, tick: u64) -> Scene3 {
    let part = (since as f64 / APPROACH_TICKS).min(1.0);
    let nearer = APPROACH_CM * part * (2.0 - part);
    let (sin, cos) = EYE.yaw.to_radians().sin_cos();
    let mut eye = EYE;
    eye.location[0] += nearer * cos;
    eye.location[1] += nearer * sin;
    let asleep = Generator {
        running: false,
        fuel: 0,
    };
    let mut scene = YARD.with(|yard| staged(yard, tick, eye, asleep, false));
    scene.background = DAWN;
    scene.ambient = DAWN_AMBIENT;
    scene.fog = Fog {
        color: DAWN_FOG,
        density: scene.fog.density * 0.8,
        ..scene.fog
    };
    let in_the_way = |instance: &MeshInstance| {
        instance.mesh.name.starts_with("cart")
            && (instance.location[0] - CAGE[0]).abs() < CLEARED_CM
            && (instance.location[1] - CAGE[1]).abs() < CLEARED_CM
    };
    scene.instances.retain(|instance| !in_the_way(instance));
    for instance in &mut scene.instances {
        if instance.color == Some(LIT_LANTERN) {
            instance.color = Some(HIS_FLAME);
        }
    }
    let mut stand = |mesh, at: [f64; 3], yaw: f64, color| {
        let mut instance = MeshInstance::new(mesh, at);
        instance.rotation = Rotator::new(0.0, yaw, 0.0);
        instance.color = color;
        scene.instances.push(instance);
    };
    stand(assets().objects.lift.clone(), CAGE, CAGE_YAW, None);
    if !beast_fell {
        let [halter, track] = ending_pieces();
        stand(halter, HALTER, HALTER_YAW, Some(LEATHER));
        for [x, y, yaw] in TRACKS {
            stand(
                track.clone(),
                [x + 60.0, y + 118.0, GROUND_CM],
                yaw,
                Some(WET),
            );
        }
    }
    scene.lights.extend([
        light(HIS_LANTERN, [1.0, 0.66, 0.32], 9.0, 760.0),
        light([-2_900.0, 700.0, 1_100.0], [0.62, 0.74, 1.0], 7.0, 1_900.0),
        light(
            [CAGE[0] + 60.0, CAGE[1], CAGE[2] + 190.0],
            [0.6, 0.74, 1.0],
            2.2,
            520.0,
        ),
    ]);
    scene
}
