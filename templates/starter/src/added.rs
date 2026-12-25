use std::sync::Arc;

use tickora_audio::component::audio_rng;
use tickora_level::{Added, Source};
use tickora_project::Warning;

use crate::cellar::Cellar;
use crate::level::Plan;
use crate::look;

const SEED: u64 = 1;

pub fn to_the_level(source: Source) -> Added {
    let plan = match Plan::of(source.level.clone(), source.kinds.clone(), None) {
        Ok(plan) => plan,
        Err(reason) => {
            return Added {
                warnings: vec![Warning {
                    object: None,
                    reason: format!("the game cannot play this level: {reason}"),
                }],
                ..Added::default()
            };
        }
    };
    let warnings = plan.warnings.clone();
    let mut objects = source.level.objects();
    let letters = objects.find(|object| object.kind() == "tiles");
    let rooms = letters.map(|letters| {
        let cellar = Cellar::new(Arc::new(plan), audio_rng(SEED));
        let meshes = look::without_the_roof(&cellar, source.assets);
        (letters.id().clone(), meshes)
    });
    Added {
        too_dark_to_edit: rooms.is_some(),
        meshes: rooms.into_iter().collect(),
        warnings,
    }
}
