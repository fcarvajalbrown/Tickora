use tickora_core::noise::Location;
use tickora_render::{
    MeshInstance, PerspectiveCamera, PointLight, Rotator, Scene3, ShadowResolution, SpotLight,
};

use crate::assets::ASSETS;
use crate::rooms::Rooms;
use crate::view::Player;

const FIELD_OF_VIEW: f64 = 78.0;
const BACKGROUND: [u8; 4] = [1, 1, 2, 255];
const LAMP_COLOR: [f32; 3] = [1.0, 0.62, 0.3];
const LAMP_AT: [f64; 3] = [12.0, 22.0, -20.0];

pub struct Eye {
    pub at: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
}

pub fn eye(rooms: &Rooms) -> Eye {
    let player: &Player = rooms.player();
    Eye {
        at: place(&rooms.eye()),
        yaw: degrees(player.yaw),
        pitch: degrees(player.pitch),
    }
}

pub fn scene(rooms: &Rooms, tick: u64, eye: Eye) -> Scene3 {
    let facing = Rotator::new(eye.pitch, eye.yaw, 0.0);
    let camera = PerspectiveCamera::new(eye.at, facing, FIELD_OF_VIEW).expect("the eye is finite");
    let plan = rooms.plan();
    let mut scene = plan.empty_scene(camera);
    scene.background = BACKGROUND;
    scene.tick = tick;
    let parts = plan.parts();
    scene
        .instances
        .extend(parts.meshes.iter().map(|(_, mesh)| mesh.clone()));
    scene
        .lights
        .extend(parts.points.iter().map(|(_, light)| *light));
    scene
        .spots
        .extend(parts.spots.iter().map(|(_, light)| light.clone()));
    place_the_bodies(&mut scene, rooms);
    if rooms.player::<Player>().lamp {
        carry_lamp(&mut scene);
    }
    scene
}

fn place_the_bodies(scene: &mut Scene3, rooms: &Rooms) {
    let Some(climbs) = rooms.climbs() else {
        return;
    };
    for (thing, model) in &climbs.drawn {
        let Some(body) = rooms.physics().body(*thing) else {
            continue;
        };
        let mesh = ASSETS.mesh_or_placeholder(model.mesh);
        let mut instance = MeshInstance::new(mesh, place(&body.place.at));
        let [pitch, yaw, roll] = body.place.turn.to_degrees().map(|part| part.to_f64());
        instance.rotation = Rotator::new(pitch, yaw, roll);
        instance.scale = model.scale;
        scene.instances.push(instance);
    }
}

fn carry_lamp(scene: &mut Scene3) {
    let eye = scene.camera.location;
    let facing = scene.camera.rotation;
    let [ahead, right, up] = facing.axes();
    let hand = [0, 1, 2].map(|axis| {
        eye[axis] + ahead[axis] * LAMP_AT[0] + right[axis] * LAMP_AT[1] + up[axis] * LAMP_AT[2]
    });
    scene.spots.push(SpotLight {
        color: LAMP_COLOR,
        intensity: 7.0,
        attenuation_radius: 1_100.0,
        falloff_pow: 2.0,
        fov: 82.0,
        cast_shadows: true,
        shadow_resolution: ShadowResolution::High,
        ..SpotLight::new(hand, Rotator::new(facing.pitch - 4.0, facing.yaw, 0.0))
    });
    scene.lights.push(PointLight {
        location: hand,
        color: LAMP_COLOR,
        intensity: 0.8,
        attenuation_radius: 420.0,
        falloff_pow: 2.0,
        specular_color: None,
        cast_specular: false,
        affected_by_ssao: false,
        kept_in: None,
    });
}

pub fn place(at: &Location) -> [f64; 3] {
    [at.x, at.y, at.z].map(|part| part.to_f64())
}

pub fn between(from: [f64; 3], to: [f64; 3], part: f64) -> [f64; 3] {
    [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * part)
}

pub fn degrees(hundredths: i32) -> f64 {
    f64::from(hundredths) / 100.0
}
