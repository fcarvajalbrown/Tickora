use std::collections::HashMap;
use std::sync::Arc;

use super::sight::{Sight, Solid};
use crate::camera::PerspectiveCamera;
use crate::scene::ViewMode;
use crate::scene3::Scene3;

pub const CULLS: bool = true;

pub fn skipped(scene: &Scene3, camera: &PerspectiveCamera, size: (u32, u32)) -> Vec<bool> {
    let sight = Sight::of(scene, camera, size, ViewMode::Lit);
    let mut solids: HashMap<usize, Vec<Solid>> = HashMap::new();
    let instances = scene.instances.iter();
    instances
        .map(|instance| {
            let mesh = Arc::as_ptr(&instance.mesh) as usize;
            let solids = solids.entry(mesh).or_insert_with(|| {
                let primitives = instance.mesh.primitives.iter();
                primitives.filter_map(Solid::of).collect()
            });
            let model = instance.model();
            !solids
                .iter()
                .any(|solid| sight.reaches(&solid.placed(&model)))
        })
        .collect()
}
