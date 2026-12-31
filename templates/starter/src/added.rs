use std::collections::BTreeMap;

use tickora_assets::AssetPath;
use tickora_level::{Added, Source};
use tickora_project::{Hundredths, Object, ObjectId, Value, Warning};
use tickora_render::{MeshInstance, Rotator};

use crate::hanging::{Hanging, What};
use crate::level::Plan;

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
    let plan = Plan::of(source.level.clone(), source.kinds.clone(), None);
    let warnings = match plan {
        Ok(plan) => {
            let ways = plan.about_the_ways_of_the_creatures();
            plan.warnings.into_iter().chain(ways).collect()
        }
        Err(reason) => vec![Warning {
            object: None,
            reason: format!("the game cannot play this level: {reason}"),
        }],
    };
    Added {
        meshes: hanging_lamps(source),
        warnings,
    }
}
