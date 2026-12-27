#![doc = include_str!("../README.md")]

mod file;
mod model;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use tickora_assets::{AssetPath, AssetSource, read_model};
use tickora_core::noise::Location;
use tickora_physics::level::LevelWarning;
use tickora_physics::{Axes, CollisionLevel, CollisionProfile, Form, LevelPart, PhysicalMaterial};
use tickora_project::{Kinds, Level, Object, Value};
use tickora_render::Imported;
use tickora_shapes::{Shape, Shapes, is_shape};

pub use file::{
    ENDING, LEVEL_ENDING, Opened, SolidFile, has_solids, is_solid, open, replace, stamp,
};

use model::{Loaded, MANY_TRIANGLES, Placing};

#[derive(Clone, Debug, Default)]
pub struct Built {
    pub level: CollisionLevel,
    pub faults: Vec<LevelWarning>,
    pub warnings: Vec<LevelWarning>,
    pub slow: Vec<LevelWarning>,
}

type Models = BTreeMap<String, Result<Loaded, String>>;

const TELL_EVERY: Duration = Duration::from_secs(1);
const TELL_FROM_TRIANGLES: usize = 30_000;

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

fn what_it_is(
    object: &Object,
    kinds: &Kinds,
) -> Result<(CollisionProfile, PhysicalMaterial), String> {
    let profile = text(object, kinds, "collision_profile")?;
    let profile = CollisionProfile::known(profile)
        .ok_or_else(|| format!("has the unknown profile {profile:?}"))?;
    let material = text(object, kinds, "physical_material")?;
    let material = PhysicalMaterial::known(material)
        .ok_or_else(|| format!("is made of the unknown {material:?}"))?;
    Ok((profile, material))
}

fn part_of_a_shape(
    object: &Object,
    kinds: &Kinds,
    shapes: &Shapes,
) -> Result<Option<LevelPart>, String> {
    let shape = Shape::of(object, kinds).ok_or("has settings that do not fit its kind")?;
    let Some(solid) = shapes.solid(object, kinds) else {
        return Ok(None);
    };
    if solid.is_cut_away() {
        return Ok(None);
    }
    let (profile, material) = what_it_is(object, kinds)?;
    let triangles = solid
        .triangles()
        .map(|corners| corners.map(|corner| shape.placed(corner)));
    Ok(Some(LevelPart {
        name: title(object),
        form: Form::Triangles(triangles.collect()),
        material,
        profile,
    }))
}

fn parts_of(
    object: &Object,
    kinds: &Kinds,
    source: &dyn AssetSource,
    models: &mut Models,
    uses: &BTreeMap<&str, usize>,
    slow: &mut Vec<LevelWarning>,
) -> Result<Vec<LevelPart>, String> {
    let way = text(object, kinds, "collision")?;
    if way == "none" {
        return Ok(Vec::new());
    }
    let (profile, material) = what_it_is(object, kinds)?;
    let Some(Value::Fixed(scale)) = object.get(kinds, "scale") else {
        return Err("has no \"scale\"".to_string());
    };
    let file = text(object, kinds, "mesh")?;
    let model = models
        .entry(file.to_string())
        .or_insert_with(|| {
            let placed = uses.get(file).copied().unwrap_or(1);
            Ok(Loaded::new(load(source, file)?, placed))
        })
        .as_mut()
        .map_err(|reason| reason.clone())?;
    let [x, y, z] = object.at.map(|part| part.to_fx());
    let [pitch, yaw, roll] = object.turn.map(|part| part.to_fx());
    let placing = Placing {
        at: Location::new(x, y, z),
        axes: Axes::from_degrees(pitch, yaw, roll),
        scale: scale.to_fx(),
    };
    let title = title(object);
    let forms = model::forms(model, way, &placing)?;
    let count = model.triangle_count();
    let by_triangles = forms
        .iter()
        .any(|(_, form)| !matches!(form, Form::Solid(..)));
    if by_triangles && count > MANY_TRIANGLES && !slow.iter().any(|one| one.part == file) {
        slow.push(LevelWarning {
            part: file.to_string(),
            reason: format!(
                "has {count} triangles, and each one near the player costs time; add simple shapes \
                 named UCX_ to the model, or set collision to box or convex"
            ),
        });
    }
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
    build_telling(level, kinds, source, &mut |_| {})
}

#[derive(Clone, Debug, Default)]
pub struct Parts {
    pub parts: Vec<LevelPart>,
    pub faults: Vec<LevelWarning>,
    pub warnings: Vec<LevelWarning>,
    pub slow: Vec<LevelWarning>,
}

pub fn parts(level: &Level, kinds: &Kinds, source: &dyn AssetSource) -> Parts {
    parts_telling(level, kinds, source, &mut |_| {})
}

fn parts_telling(
    level: &Level,
    kinds: &Kinds,
    source: &dyn AssetSource,
    tell: &mut dyn FnMut(String),
) -> Parts {
    let solid = level.objects().filter(|object| is_solid(object, kinds));
    let mut uses: BTreeMap<&str, usize> = BTreeMap::new();
    for file in solid.filter_map(|object| text(object, kinds, "mesh").ok()) {
        *uses.entry(file).or_default() += 1;
    }
    let all: usize = uses.values().sum();
    let mut done = 0;
    let mut told = Instant::now();
    let mut slow = Vec::new();
    let shapes = Shapes::read(level, kinds);
    let mut models = Models::new();
    let mut parts = Vec::new();
    let mut faults = Vec::new();
    let mut warnings = Vec::new();
    for object in level.objects() {
        let about = |reason: String| LevelWarning {
            part: title(object),
            reason,
        };
        match object.base_kind(kinds) {
            "mesh" => {
                match parts_of(object, kinds, source, &mut models, &uses, &mut slow) {
                    Ok(found) => parts.extend(found),
                    Err(reason) => faults.push(about(reason)),
                }
                done += usize::from(is_solid(object, kinds));
                if told.elapsed() >= TELL_EVERY {
                    told = Instant::now();
                    tell(format!("{done} of {all} things read"));
                }
            }
            base if is_shape(base) => match part_of_a_shape(object, kinds, &shapes) {
                Ok(part) => parts.extend(part),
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
    Parts {
        parts,
        faults,
        warnings,
        slow,
    }
}

pub fn build_telling(
    level: &Level,
    kinds: &Kinds,
    source: &dyn AssetSource,
    tell: &mut dyn FnMut(String),
) -> Built {
    let Parts {
        parts,
        mut faults,
        mut warnings,
        slow,
    } = parts_telling(level, kinds, source, tell);
    let count: usize = parts.iter().map(|part| triangles_to_sort(&part.form)).sum();
    if count > TELL_FROM_TRIANGLES {
        tell(format!("sorting {count} triangles, which can take a while"));
    }
    let built = CollisionLevel::build(&parts);
    faults.extend(built.faults);
    warnings.extend(built.warnings);
    Built {
        level: built.level,
        faults,
        warnings,
        slow,
    }
}

fn triangles_to_sort(form: &Form) -> usize {
    match form {
        Form::Triangles(triangles) | Form::BothSides(triangles) => triangles.len(),
        Form::Copy { .. } | Form::Solid(..) => 0,
    }
}
