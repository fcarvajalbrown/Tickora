use std::sync::Arc;

use tickora_render::{Layer, Mesh, SkinnedMesh};

use crate::path::AssetPath;
use crate::set::AssetSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose<'a> {
    pub animation: &'a str,
    pub seconds: f32,
    pub weight: f32,
}

impl AssetSet {
    pub fn moving_in(&self, file: &AssetPath) -> Option<&Arc<SkinnedMesh>> {
        self.moving.get(self.mesh_files.get(file)?)
    }

    pub fn animation_seconds(&self, file: &AssetPath, animation: &str) -> Option<f32> {
        let model = self.moving_in(file)?;
        model
            .clip_or_first(animation)
            .map(|clip| model.seconds(clip))
    }

    pub fn posed<'a>(
        &self,
        file: &AssetPath,
        poses: impl Iterator<Item = Pose<'a>>,
    ) -> Option<Arc<Mesh>> {
        let model = self.moving_in(file)?;
        let layers = poses.filter_map(|pose| {
            Some(Layer {
                clip: model.clip_or_first(pose.animation)?,
                seconds: pose.seconds,
                weight: pose.weight,
            })
        });
        Some(Arc::new(model.posed(&layers.collect::<Vec<_>>())))
    }
}
