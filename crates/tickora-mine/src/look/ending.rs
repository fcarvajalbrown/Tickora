use tickora_render::{Fog, MeshInstance, PointLight, Rotator, Scene3};

use super::dream::ending_pieces;
use super::surface::LIT_LANTERN;
use super::{Eye, assets, staged};
use crate::component::Generator;
use crate::sim::Mine;

const DAWN: [u8; 4] = [176, 186, 200, 255];
const DAWN_AMBIENT: [f32; 3] = [0.034, 0.039, 0.047];
const DAWN_FOG: [f32; 3] = [0.022, 0.026, 0.031];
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
const HALTER: [f64; 3] = [-2_545.0, 1_190.0, GROUND_CM];
const HALTER_YAW: f64 = 70.0;
const LEATHER: [f32; 4] = [0.34, 0.2, 0.12, 1.0];
const WET: [f32; 4] = [2.7, 2.95, 3.3, 1.0];
const HIS_FLAME: [f32; 4] = [15.0, 9.5, 4.2, 1.0];
const TRACKS: [[f64; 3]; 20] = [
    [-2_328.0, 994.0, 188.0],
    [-2_377.0, 975.0, 177.0],
    [-2_416.0, 994.0, 178.0],
    [-2_465.0, 977.0, 171.0],
    [-2_498.0, 1_002.0, 171.0],
    [-2_552.0, 997.0, 159.0],
    [-2_579.0, 1_034.0, 153.0],
    [-2_621.0, 1_038.0, 144.0],
    [-2_637.0, 1_093.0, 125.0],
    [-2_666.0, 1_112.0, 118.0],
    [-2_664.0, 1_164.0, 103.0],
    [-2_682.0, 1_197.0, 98.0],
    [-2_668.0, 1_246.0, 84.0],
    [-2_678.0, 1_290.0, 79.0],
    [-2_651.0, 1_325.0, 74.0],
    [-2_661.0, 1_382.0, 61.0],
    [-2_626.0, 1_404.0, 60.0],
    [-2_625.0, 1_457.0, 52.0],
    [-2_581.0, 1_471.0, 54.0],
    [-2_574.0, 1_525.0, 45.0],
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
        kept_in: None,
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
            stand(track.clone(), [x, y, GROUND_CM], yaw, Some(WET));
        }
    }
    scene.lights.extend([
        light(HIS_LANTERN, [1.0, 0.66, 0.32], 4.0, 760.0),
        light([-2_900.0, 700.0, 1_100.0], [0.62, 0.74, 1.0], 3.2, 1_900.0),
        light(
            [CAGE[0] + 60.0, CAGE[1], CAGE[2] + 190.0],
            [0.6, 0.74, 1.0],
            1.0,
            520.0,
        ),
    ]);
    scene
}
