use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_render::{
    Mesh, MeshInstance, PerspectiveCamera, PointLight, Primitive, Rotator, Scene3,
};

use crate::component::{Lamp, Player};
use crate::grid::{CEILING_CM, TILE_CM};
use crate::sim::Mine;

pub const EYE_HEIGHT_CM: f64 = 170.0;
pub const FOV: f64 = 80.0;
pub const DRAW_DISTANCE_CM: f64 = 3_600.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub location: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
}

impl Eye {
    pub fn camera(self) -> PerspectiveCamera {
        PerspectiveCamera::new(self.location, Rotator::new(self.pitch, self.yaw, 0.0), FOV)
            .expect("the player's eye is a valid camera")
    }
}

pub fn eye(mine: &Mine) -> Eye {
    let at = mine.location(mine.player());
    let player: &Player = mine.get(mine.player());
    Eye {
        location: [at.x.to_f64(), at.y.to_f64(), EYE_HEIGHT_CM],
        yaw: f64::from(player.yaw) / 100.0,
        pitch: f64::from(player.pitch) / 100.0,
    }
}

pub fn scene3(mine: &Mine, tick: u64, eye: Eye) -> Scene3 {
    let near =
        |x: f64, y: f64| (x - eye.location[0]).hypot(y - eye.location[1]) <= DRAW_DISTANCE_CM;
    let slab = Arc::new(box_mesh([f64::from(TILE_CM), f64::from(TILE_CM), 10.0]));
    let rock = Arc::new(box_mesh([
        f64::from(TILE_CM),
        f64::from(TILE_CM),
        f64::from(CEILING_CM),
    ]));
    let grid = mine.grid();
    let mut instances = Vec::new();
    for tile in grid.tiles() {
        let centre = grid.centre(tile);
        let (x, y) = (centre.x.to_f64(), centre.y.to_f64());
        if !near(x, y) {
            continue;
        }
        if grid.is_rock(tile) {
            instances.push(MeshInstance::new(rock.clone(), [x, y, 0.0]));
        } else {
            instances.push(MeshInstance::new(slab.clone(), [x, y, -10.0]));
            instances.push(MeshInstance::new(
                slab.clone(),
                [x, y, f64::from(CEILING_CM)],
            ));
        }
    }
    let lamp: &Lamp = mine.get(mine.player());
    Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.02; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances,
        lights: vec![PointLight {
            location: eye.location,
            color: [1.0, 0.85, 0.6],
            intensity: if lamp.on { 4.0 } else { 1.0 },
            attenuation_radius: 1_200.0,
            falloff_pow: 2.0,
            specular_color: None,
            cast_specular: true,
        }],
        spots: Vec::new(),
        textures: BTreeMap::new(),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        tick,
        camera: eye.camera(),
    }
}

pub fn box_mesh(size: [f64; 3]) -> Mesh {
    let half = [size[0] / 2.0, size[1] / 2.0];
    let mut primitive = Primitive {
        material: "grey".to_string(),
        base_color: [0.4, 0.4, 0.42, 1.0],
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
    };
    for axis in 0..3 {
        for sign in [-1.0_f64, 1.0] {
            let mut normal = [0.0_f32; 3];
            normal[axis] = sign as f32;
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let first = primitive.positions.len() as u32;
            for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut unit = [0.0_f64; 3];
                unit[axis] = sign;
                unit[a] = u;
                unit[b] = v;
                primitive.positions.push([
                    (unit[0] * half[0]) as f32,
                    (unit[1] * half[1]) as f32,
                    ((unit[2] + 1.0) / 2.0 * size[2]) as f32,
                ]);
                primitive.normals.push(normal);
                primitive
                    .uvs
                    .push([(u as f32 + 1.0) / 2.0, (v as f32 + 1.0) / 2.0]);
            }
            primitive
                .indices
                .extend([0, 1, 2, 0, 2, 3].map(|index| first + index));
        }
    }
    Mesh {
        name: "box".to_string(),
        primitives: vec![primitive],
    }
}
