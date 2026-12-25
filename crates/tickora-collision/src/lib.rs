#![doc = include_str!("../README.md")]

mod file;
mod model;

use std::collections::BTreeMap;

use tickora_assets::{AssetPath, AssetSource, read_model};
use tickora_core::noise::Location;
use tickora_physics::level::LevelWarning;
use tickora_physics::{Axes, CollisionLevel, CollisionProfile, LevelPart, PhysicalMaterial};
use tickora_project::{Kinds, Level, Object, Value};
use tickora_render::Imported;

pub use file::{ENDING, LEVEL_ENDING, Opened, SolidFile, has_solids, open, replace, stamp};

use model::Placing;

#[derive(Clone, Debug, Default)]
pub struct Built {
    pub level: CollisionLevel,
    pub faults: Vec<LevelWarning>,
    pub warnings: Vec<LevelWarning>,
}

type Models = BTreeMap<String, Result<Imported, String>>;

fn title(object: &Object) -> String {
    match object.name.as_str() {
        "" => object.id().to_string(),
        name => format!("{} ({name})", object.id()),
    }
}

fn text<'a>(object: &'a Object, kinds: &'a Kinds, name: &str) -> Result<&'a str, String> {
    match object.get(kinds, name) {
        Some(Value::Text(text)) => Ok(text),
        _ => Err(format!("has no {name:?}")),
    }
}

fn load(source: &dyn AssetSource, file: &str) -> Result<Imported, String> {
    let path = AssetPath::new(file)?;
    let said = |error: tickora_assets::AssetError| error.to_string();
    let bytes = source.read(&path).map_err(said)?;
    read_model(source, file, &path, &bytes).map_err(said)
}

fn parts_of(
    object: &Object,
    kinds: &Kinds,
    source: &dyn AssetSource,
    models: &mut Models,
) -> Result<Vec<LevelPart>, String> {
    let way = text(object, kinds, "collision")?;
    if way == "none" {
        return Ok(Vec::new());
    }
    let profile = text(object, kinds, "collision_profile")?;
    let profile = CollisionProfile::known(profile)
        .ok_or_else(|| format!("has the unknown profile {profile:?}"))?;
    let material = text(object, kinds, "physical_material")?;
    let material = PhysicalMaterial::known(material)
        .ok_or_else(|| format!("is made of the unknown {material:?}"))?;
    let Some(Value::Fixed(scale)) = object.get(kinds, "scale") else {
        return Err("has no \"scale\"".to_string());
    };
    let file = text(object, kinds, "mesh")?;
    let model = models
        .entry(file.to_string())
        .or_insert_with(|| load(source, file))
        .as_ref()
        .map_err(String::clone)?;
    let [x, y, z] = object.at.map(|part| part.to_fx());
    let [pitch, yaw, roll] = object.turn.map(|part| part.to_fx());
    let placing = Placing {
        at: Location::new(x, y, z),
        axes: Axes::from_degrees(pitch, yaw, roll),
        scale: scale.to_fx(),
    };
    let title = title(object);
    let forms = model::forms(model, way, &placing)?;
    Ok(forms
        .into_iter()
        .map(|(piece, form)| LevelPart {
            name: piece.map_or_else(|| title.clone(), |piece| format!("{title}, {piece}")),
            form,
            material: material.clone(),
            profile,
        })
        .collect())
}

pub fn build(level: &Level, kinds: &Kinds, source: &dyn AssetSource) -> Built {
    let mut models = Models::new();
    let mut parts = Vec::new();
    let mut faults = Vec::new();
    let mut warnings = Vec::new();
    for object in level.objects() {
        let about = |reason: String| LevelWarning {
            part: title(object),
            reason,
        };
        match object.kind() {
            "mesh" => match parts_of(object, kinds, source, &mut models) {
                Ok(found) => parts.extend(found),
                Err(reason) => faults.push(about(reason)),
            },
            "tiles" => warnings.push(about(
                "is a tile map, which is not in the collision file yet".to_string(),
            )),
            "prefab" => warnings.push(about(
                "is a prefab, which is not made solid yet".to_string(),
            )),
            _ => {}
        }
    }
    let built = CollisionLevel::build(&parts);
    faults.extend(built.faults);
    warnings.extend(built.warnings);
    Built {
        level: built.level,
        faults,
        warnings,
    }
}
