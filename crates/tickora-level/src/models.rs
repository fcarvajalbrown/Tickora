use std::collections::BTreeSet;

use tickora_assets::{AssetPath, Pose, placeholder};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_objects::{Drawn, Objects, Setup};
use tickora_project::{Items, ObjectId, Saving, Warning, WhileReading};
use tickora_render::{MeshInstance, Rotator};

use crate::parts::Added;
use crate::rigging::rigging;
use crate::view::Source;

type Rigged = Vec<(ObjectId, MeshInstance)>;

fn drawn(source: Source) -> (Vec<Drawn>, Rigged) {
    let setup = Setup {
        level: source.level,
        kinds: source.kinds,
        reading: WhileReading::default(),
        saving: Saving::default(),
        sound_ticks: &|_| None,
        animation_ticks: &|_, _| None,
        tree_text: &|_| None,
        nowhere: &BTreeSet::new(),
        file: "",
        items: &Items::default(),
    };
    let mut world = World::new();
    match Objects::open(&setup, &mut world) {
        Ok(objects) => (
            objects.drawn(&world).collect(),
            rigging(source, &objects, &world),
        ),
        Err(_) => Default::default(),
    }
}

fn about(id: &str, reason: String) -> Warning {
    Warning {
        object: Some(id.to_string()),
        reason,
    }
}

pub fn add_placed_models(source: Source, added: &mut Added) {
    let drawn_by_the_game: BTreeSet<ObjectId> = added.meshes.keys().cloned().collect();
    let (things, rigged) = drawn(source);
    for (id, instance) in rigged {
        if !drawn_by_the_game.contains(&id) {
            added.meshes.entry(id).or_default().push(instance);
        }
    }
    for thing in things.iter().filter(|thing| thing.glow.is_none()) {
        let Ok(id) = ObjectId::new(&thing.id) else {
            continue;
        };
        if drawn_by_the_game.contains(&id) {
            continue;
        }
        let mesh = AssetPath::new(&thing.file).and_then(|file| {
            let poses = thing.poses.iter().map(|pose| Pose {
                animation: &pose.animation,
                seconds: pose.seconds(),
                weight: pose.share.to_f32(),
            });
            if !thing.poses.is_empty()
                && let Some(posed) = source.assets.posed(&file, poses)
            {
                return Ok(posed);
            }
            source
                .assets
                .mesh_in(&file)
                .cloned()
                .map_err(|it| it.to_string())
        });
        let mesh = mesh.unwrap_or_else(|error| {
            let reason = format!("is drawn as a placeholder: {error}");
            added.warnings.push(about(&thing.id, reason));
            placeholder()
        });
        let at = [thing.at.x, thing.at.y, thing.at.z].map(Fx::to_f64);
        let [pitch, yaw, roll] = thing.turn.map(Fx::to_f64);
        let mut instance = MeshInstance::new(mesh, at);
        instance.rotation = Rotator::new(pitch, yaw, roll);
        instance.scale = thing.scale.to_f64();
        added.meshes.entry(id).or_default().push(instance);
    }
}

#[cfg(test)]
mod tests {
    use tickora_project::{Hundredths, Kinds, Level, Object, Value};
    use tickora_render::PerspectiveCamera;

    use super::*;
    use crate::{Lens, LevelView, NOTHING_ADDED, ProjectAssets};

    fn object(id: &str, setting: &str, value: Value, kinds: &Kinds) -> Object {
        let kind = id.split('-').next().unwrap();
        let at = [300, 0, 0].map(Hundredths::whole);
        let mut object = Object::new(ObjectId::new(id).unwrap(), kind, at);
        object.set(kinds, setting, value).unwrap();
        object
    }

    #[test]
    fn doors_and_lamps_show_their_models_and_a_lamp_that_starts_out_gives_no_light() {
        let kinds = Kinds::engine();
        let model = || Value::Text("meshes/there_is_none.glb".to_string());
        let mut level = Level::new("Room");
        for object in [
            object("door-aaaa", "model", model(), &kinds),
            object("point_light-aaaa", "model", model(), &kinds),
            object("point_light-bbbb", "lit", Value::Flag(false), &kinds),
        ] {
            level.insert(&kinds, object).unwrap();
        }
        let (assets, hidden) = (ProjectAssets::default(), BTreeSet::new());
        let source = |added| Source {
            level: &level,
            kinds: &kinds,
            assets: assets.set(),
            hidden: &hidden,
            added,
        };
        let mut added = Added::default();
        add_placed_models(source(&NOTHING_ADDED), &mut added);
        let ids: Vec<&str> = added.meshes.keys().map(ObjectId::as_str).collect();
        assert_eq!(ids, ["door-aaaa", "point_light-aaaa"]);
        add_placed_models(source(&NOTHING_ADDED), &mut added);
        assert!(added.meshes.values().all(|meshes| meshes.len() == 1));
        assert_eq!(added.warnings.len(), 2);
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let view = LevelView::new(source(&added), Lens::new(camera, 640, 360));
        assert_eq!(view.scene().instances.len(), 2);
        assert_eq!(view.scene().lights.len(), 1);
        assert_eq!(view.marks().len(), 2);
    }
}
