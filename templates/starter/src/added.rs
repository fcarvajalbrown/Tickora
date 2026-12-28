use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_assets::AssetPath;
use tickora_audio::component::audio_rng;
use tickora_level::{Added, Source};
use tickora_project::{Hundredths, Object, ObjectId, Value, Warning};
use tickora_render::{MeshInstance, Rotator};

use crate::cellar::Cellar;
use crate::hanging::{Hanging, What};
use crate::level::Plan;
use crate::look;

const SEED: u64 = 1;

fn its_own_model(source: Source, object: &Object) -> Option<MeshInstance> {
    let Some(Value::Text(file)) = object.get(source.kinds, "model") else {
        return None;
    };
    let file = AssetPath::new(file).ok()?;
    let mesh = source.assets.mesh_in(&file).ok()?;
    let mut model = MeshInstance::new(mesh.clone(), object.at.map(Hundredths::to_f64));
    let [pitch, yaw, roll] = object.turn.map(Hundredths::to_f64);
    model.rotation = Rotator::new(pitch, yaw, roll);
    Some(model)
}

fn hanging_lamps(source: Source) -> BTreeMap<ObjectId, Vec<MeshInstance>> {
    let lamps = source.level.objects().filter_map(|object| {
        let hanging = Hanging::of(object, source.kinds)?;
        let at = object.at.map(Hundredths::to_f64);
        let mut drawn = vec![hanging.placed(source.assets, at)];
        if hanging.what == What::OtherModel {
            drawn.push(its_own_model(source, object)?);
        }
        Some((object.id().clone(), drawn))
    });
    lamps.collect()
}

pub fn to_the_level(source: Source) -> Added {
    let mut meshes = hanging_lamps(source);
    let plan = match Plan::of(source.level.clone(), source.kinds.clone(), None) {
        Ok(plan) => plan,
        Err(reason) => {
            return Added {
                meshes,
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
    let too_dark_to_edit = letters.is_some();
    if let Some(letters) = letters {
        let cellar = Cellar::new(Arc::new(plan), audio_rng(SEED));
        let rooms = look::without_the_roof(&cellar, source.assets);
        meshes.insert(letters.id().clone(), rooms);
    }
    Added {
        too_dark_to_edit,
        meshes,
        warnings,
    }
}
