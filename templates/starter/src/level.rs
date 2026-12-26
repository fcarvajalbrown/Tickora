use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tickora_app::Place;
use tickora_assets::Folder;
use tickora_collision::ENDING;
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::path::AssetPath;
use tickora_level::{NOTHING_ADDED, Parts, Source};
use tickora_objects::{Objects, Setup, check, taken_while_playing};
use tickora_physics::CollisionLevel;
use tickora_play::Grid;
use tickora_project::folder::PROJECT_FILE;
use tickora_project::project::{LEVEL_ENDING, LEVEL_FOLDER};
use tickora_project::{
    Hundredths, Kinds, Level, Object, ObjectId, Project, ProjectFile, Saving, Value, Warning,
    WhileReading, kind_file, level_file, level_kinds, level_names, scripts_for,
};
use tickora_render::{PerspectiveCamera, Scene3};

use crate::assets::{self, ASSETS};
use crate::layout::{self, START};
use crate::solid::Solids;
use crate::sounds;
use crate::tuning::{START_YAW, TILE_CM};

const FLOOR: &str = "meshes/floor.glb";
const A_STEP_CM: i64 = 10;
const UNNAMED: &str = "unnamed";
const PLAYED_AMONG_LETTERS: [&str; 4] = ["point_light", "spot_light", "save_place", "checkpoint"];
const QUIET_AMONG_LETTERS: [&str; 12] = [
    "enabled",
    "times",
    "once",
    "sound",
    "model",
    "glow",
    "lit",
    "fade",
    "flicker",
    "by_hand",
    "light_sound",
    "out_sound",
];

static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

pub struct Checkpoint {
    pub id: String,
    middle: Location,
    half: [Fx; 3],
}

pub struct Plan {
    pub grid: Grid,
    pub start: Location,
    pub facing: i32,
    pub lamps: Vec<Location>,
    pub has_letters: bool,
    pub solids: Option<Solids>,
    pub saving: Saving,
    pub reading: WhileReading,
    pub save_places: Vec<Location>,
    pub checkpoints: Vec<Checkpoint>,
    pub warnings: Vec<Warning>,
    project: Project,
    file: AssetPath,
    parts: OnceLock<Parts>,
}

impl Plan {
    pub fn read(bytes: &[u8]) -> Result<Plan, String> {
        Plan::kept_in(bytes, Kinds::engine(), None)
    }

    fn kept_in(bytes: &[u8], kinds: Kinds, solids: Option<&Path>) -> Result<Plan, String> {
        let level = Level::read(&kinds, bytes).map_err(|error| error.to_string())?;
        Plan::of(level, kinds, solids)
    }

    pub fn of(level: Level, kinds: Kinds, solids: Option<&Path>) -> Result<Plan, String> {
        if !tickora_collision::has_solids(&level, &kinds) {
            return Plan::new(level, kinds, None);
        }
        let folder = Folder::open(assets::folder()).map_err(|error| error.to_string())?;
        let opened = tickora_collision::open(solids, &level, &kinds, &folder);
        for note in &opened.notes {
            eprintln!("{}: {note}", level.name);
        }
        Plan::new(level, kinds, Some(opened.level))
    }

    fn new(level: Level, kinds: Kinds, solid: Option<CollisionLevel>) -> Result<Plan, String> {
        let start = only(&level, "start")?;
        let (grid, start, facing) = match (only(&level, "tiles")?, start) {
            (Some(tiles), None) => {
                let grid = drawn_with_letters(tiles, &kinds)?;
                let start = grid.centre(grid.marked(START)[0]);
                (grid, start, START_YAW)
            }
            (None, Some(start)) => {
                let floors = floors(&level, &kinds);
                let grid = if floors.is_empty() && solid.is_some() {
                    layout::nothing()?
                } else {
                    layout::around(&floors)?
                };
                (grid, place(start), yaw(start))
            }
            (Some(_), Some(start)) => {
                return Err(format!(
                    "the letter S already says where the player starts, so {} has to go",
                    start.id()
                ));
            }
            (None, None) => return Err("the level has no start".to_string()),
        };
        let has_letters = only(&level, "tiles")?.is_some();
        let has_shapes = solid.is_some();
        let is_drawn = has_letters || solid.is_none();
        let solid = solid.or_else(|| (!has_letters).then(CollisionLevel::default));
        let (start, solids) = match solid {
            Some(solid) => {
                let (solids, start) =
                    Solids::new(solid, is_drawn.then_some(&grid), has_letters, start)?;
                (start, Some(solids))
            }
            None => (Location::new(start.x, start.y, Fx::ZERO), None),
        };
        let lights = level
            .objects()
            .filter(|object| matches!(object.base_kind(&kinds), "point_light" | "spot_light"));
        let mut warnings = about_floors(&level, &kinds, only(&level, "tiles")?, has_shapes);
        if has_letters {
            warnings.extend(without_effect(&level, &kinds));
        }
        let plan = Plan {
            lamps: lights.map(place).collect(),
            has_letters,
            warnings,
            solids,
            saving: Saving::default(),
            reading: WhileReading::default(),
            save_places: of_base(&level, &kinds, "save_place").map(place).collect(),
            checkpoints: if has_letters {
                checkpoints(&level, &kinds)?
            } else {
                Vec::new()
            },
            grid,
            start,
            facing,
            file: AssetPath::new(&level_file(UNNAMED))?,
            project: project(
                kinds,
                AssetPath::new(&level_file(UNNAMED))?,
                level,
                Vec::new(),
            )?,
            parts: OnceLock::new(),
        };
        if plan.solids.is_some() && !plan.has_letters {
            Objects::open(&plan.setup(), &mut World::new())?;
        }
        Ok(plan)
    }

    pub fn change(&mut self, place: Place) -> Result<(), String> {
        let (file, bytes) = bytes(place)?;
        let kinds = self.project.kinds().clone();
        let wanted = Level::read(&kinds, &bytes).map_err(|error| error.to_string())?;
        let (level, _) = taken_while_playing(self.level(), &wanted, &kinds);
        let (scripts, _) = scripts_for(&folder(place.project), &AssetPath::new(&file)?);
        self.project = project(kinds, self.file.clone(), level, scripts)?;
        self.parts = OnceLock::new();
        Ok(())
    }

    pub fn level(&self) -> &Level {
        let level = self.project.level(&self.file);
        level.expect("a plan is made with its level")
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn file(&self) -> &AssetPath {
        &self.file
    }

    pub fn setup(&self) -> Setup<'_> {
        Setup {
            level: self.level(),
            kinds: self.project.kinds(),
            reading: self.reading,
            saving: self.saving,
            sound_ticks: &sounds::ticks_of,
        }
    }

    pub fn parts(&self) -> &Parts {
        self.parts.get_or_init(|| {
            let mut parts = self.source().parts();
            let tiles = only(self.level(), "tiles").ok().flatten();
            let tiles = tiles.map(|tiles| tiles.id().to_string());
            parts
                .warnings
                .retain(|warning| tiles.is_none() || warning.object != tiles);
            parts.warnings.extend(self.warnings.iter().cloned());
            for warning in &parts.warnings {
                eprintln!("{}: {warning}", self.level().name);
            }
            parts
        })
    }

    pub fn empty_scene(&self, camera: PerspectiveCamera) -> Scene3 {
        self.source().empty_scene(camera).0
    }

    fn source(&self) -> Source<'_> {
        Source {
            level: self.level(),
            kinds: self.project.kinds(),
            assets: &ASSETS,
            hidden: &NOTHING_HIDDEN,
            added: &NOTHING_ADDED,
        }
    }
}

impl Checkpoint {
    pub fn holds(&self, at: Location) -> bool {
        let away = [
            at.x - self.middle.x,
            at.y - self.middle.y,
            at.z - self.middle.z,
        ];
        away.iter()
            .zip(self.half)
            .all(|(away, half)| away.abs() <= half)
    }
}

fn of_kind<'a>(level: &'a Level, kind: &'a str) -> impl Iterator<Item = &'a Object> {
    level.objects().filter(move |object| object.kind() == kind)
}

fn of_base<'a>(
    level: &'a Level,
    kinds: &'a Kinds,
    base: &'a str,
) -> impl Iterator<Item = &'a Object> {
    level
        .objects()
        .filter(move |object| object.base_kind(kinds) == base)
}

fn checkpoints(level: &Level, kinds: &Kinds) -> Result<Vec<Checkpoint>, String> {
    let read = |object: &Object| {
        let id = object.id();
        if object.turn != [Hundredths::ZERO; 3] {
            return Err(format!("{id}: a checkpoint cannot be turned in this game"));
        }
        let Some(Value::Vector(size)) = object.get(kinds, "size") else {
            return Err(format!("{id} has no size"));
        };
        Ok(Checkpoint {
            id: id.to_string(),
            middle: place(object),
            half: size.map(|side| side.to_fx() / Fx::from_int(2)),
        })
    };
    of_base(level, kinds, "checkpoint").map(read).collect()
}

fn plays_only_without_letters(object: &Object, kinds: &Kinds) -> bool {
    let kind = kinds.get(object.kind());
    kind.is_some_and(|kind| kind.is_working() && !PLAYED_AMONG_LETTERS.contains(&kind.base()))
}

fn quiet_parts(object: &Object, kinds: &Kinds) -> Vec<String> {
    let base = kinds.get(object.base_kind(kinds));
    let differs = |name: &&str| {
        let plain = base.and_then(|kind| kind.setting(name)?.default.as_ref());
        plain.is_some_and(|plain| object.get(kinds, name) != Some(plain))
    };
    let settings = QUIET_AMONG_LETTERS.into_iter().filter(differs);
    let has_lines = object.lines(kinds).next().is_some();
    settings
        .chain(has_lines.then_some("on"))
        .map(|name| format!("{name:?}"))
        .collect()
}

fn without_effect(level: &Level, kinds: &Kinds) -> Vec<Warning> {
    let about = |object: &Object| {
        if plays_only_without_letters(object, kinds) {
            return Some("does nothing here: a level drawn with letters plays only its letters, lights, save places and checkpoints".to_string());
        }
        let is_played = PLAYED_AMONG_LETTERS.contains(&object.base_kind(kinds));
        let quiet = quiet_parts(object, kinds);
        (is_played && !quiet.is_empty()).then(|| {
            format!(
                "is played here without its {}, which work only in a level without letters",
                quiet.join(", ")
            )
        })
    };
    let warnings = level.objects().filter_map(|object| {
        Some(Warning {
            object: Some(object.id().to_string()),
            reason: about(object)?,
        })
    });
    let of_the_level = (!level.on().is_empty()).then(|| Warning {
        object: None,
        reason: "the functions under \"on\" of the level do not run here: a level drawn with letters runs no functions".to_string(),
    });
    warnings.chain(of_the_level).collect()
}

fn project(
    kinds: Kinds,
    file: AssetPath,
    level: Level,
    scripts: Vec<(AssetPath, String)>,
) -> Result<Project, String> {
    Project::new(kinds, [(file, level)])
        .and_then(|project| project.with_scripts(scripts))
        .map_err(|refusal| refusal.to_string())
}

fn only<'a>(level: &'a Level, kind: &'a str) -> Result<Option<&'a Object>, String> {
    let mut found = of_kind(level, kind);
    let first = found.next();
    match found.next() {
        None => Ok(first),
        Some(second) => Err(format!(
            "the level can have one object of the kind {kind}, and {} is one too many",
            second.id()
        )),
    }
}

fn drawn_with_letters(tiles: &Object, kinds: &Kinds) -> Result<Grid, String> {
    let id = tiles.id();
    if tiles.at != [Hundredths::ZERO; 3] || tiles.turn != [Hundredths::ZERO; 3] {
        return Err(format!("{id} should stay at 0, 0, 0 and not be turned"));
    }
    if tiles.get(kinds, "tile") != Some(&Value::Whole(TILE_CM.into())) {
        return Err(format!("{id}: this game's tiles are {TILE_CM} cm wide"));
    }
    let Some(Value::Lines(rows)) = tiles.get(kinds, "rows") else {
        return Err(format!("{id} has no rows"));
    };
    layout::parse(&rows.join("\n")).map_err(|error| format!("{id}: {error}"))
}

fn floor_meshes<'a>(level: &'a Level, kinds: &'a Kinds) -> impl Iterator<Item = &'a Object> {
    let floor = Value::Text(FLOOR.to_string());
    let objects = level.objects();
    objects.filter(move |object| object.get(kinds, "mesh") == Some(&floor))
}

fn is_at_the_height_of_the_ground(floor: &Object) -> bool {
    floor.at[2].count().abs() <= A_STEP_CM * Hundredths::whole(1).count()
}

fn floors(level: &Level, kinds: &Kinds) -> Vec<[i64; 2]> {
    floor_meshes(level, kinds)
        .filter(|floor| is_at_the_height_of_the_ground(floor))
        .map(|floor| [floor.at[0], floor.at[1]].map(|part| part.to_fx().floor_to_int()))
        .collect()
}

fn about_floors(
    level: &Level,
    kinds: &Kinds,
    letters: Option<&Object>,
    by_shape: bool,
) -> Vec<Warning> {
    let tile = i64::from(TILE_CM) * Hundredths::whole(1).count();
    let reason = |floor: &Object| {
        if by_shape {
            let no_shape = !tickora_collision::is_solid(floor, kinds);
            return no_shape.then(|| {
                "is a floor nobody can walk on: its \"collision\" is \"none\"".to_string()
            });
        }
        if let Some(letters) = letters {
            return Some(format!(
                "is only seen: the letters of {} say where one can walk",
                letters.id()
            ));
        }
        let [x, y, z] = floor.at;
        if !is_at_the_height_of_the_ground(floor) {
            return Some(format!(
                "is a floor nobody can walk on: it lies at height {z} cm, and this game walks at 0"
            ));
        }
        let middle = [x, y].map(|at| at.count().div_euclid(tile) * tile + tile / 2);
        if middle == [x.count(), y.count()] {
            return None;
        }
        let [x, y] = middle.map(|at| at / Hundredths::whole(1).count());
        Some(format!(
            "is not walked on where it is seen: this game walks on squares of {TILE_CM} cm, \
             and this floor opens the one with its middle at {x}, {y}"
        ))
    };
    let warnings = floor_meshes(level, kinds).filter_map(|floor| {
        Some(Warning {
            object: Some(floor.id().to_string()),
            reason: reason(floor)?,
        })
    });
    warnings.collect()
}

fn place(object: &Object) -> Location {
    let [x, y, z] = object.at.map(Hundredths::to_fx);
    Location::new(x, y, z)
}

fn yaw(object: &Object) -> i32 {
    object.turn[1].count().rem_euclid(36_000) as i32
}

pub fn home() -> PathBuf {
    assets::find()
        .and_then(|assets| assets.parent().map(Path::to_path_buf))
        .unwrap_or_default()
}

fn first(project: &[u8], names: &[String]) -> Result<Option<String>, String> {
    let about = ProjectFile::read(project).map_err(|error| format!("{PROJECT_FILE}: {error}"))?;
    let Some(wanted) = about.first_level else {
        return Ok(names.first().cloned());
    };
    let found = names
        .iter()
        .find(|name| level_file(name) == wanted.as_str());
    match found {
        Some(name) => Ok(Some(name.clone())),
        None => Err(format!(
            "{PROJECT_FILE} starts with {wanted}, which is not there"
        )),
    }
}

fn folder(project: Option<&Path>) -> PathBuf {
    project.map_or_else(home, Path::to_path_buf)
}

fn about(project: Option<&Path>) -> Result<ProjectFile, String> {
    let about = ProjectFile::read(&read(project, PROJECT_FILE)?);
    about.map_err(|error| format!("{PROJECT_FILE}: {error}"))
}

fn read(project: Option<&Path>, inside: &str) -> Result<Vec<u8>, String> {
    let path = folder(project).join(inside);
    std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn names(project: Option<&Path>) -> Vec<String> {
    level_names(&folder(project)).unwrap_or_default()
}

pub fn bytes(place: Place) -> Result<(String, Vec<u8>), String> {
    let names = names(place.project);
    let name = match place.start {
        Some(name) => names.iter().find(|known| *known == name).cloned(),
        None => first(&read(place.project, PROJECT_FILE)?, &names)?,
    };
    let file = level_file(&name.ok_or_else(|| {
        let known = names.join(", ");
        format!("there is no such level in {LEVEL_FOLDER}; there is {known}")
    })?);
    read(place.project, &file).map(|bytes| (file, bytes))
}

fn solid_file(level: &str) -> String {
    let stem = level.strip_suffix(LEVEL_ENDING).unwrap_or(level);
    format!("{stem}{ENDING}")
}

pub fn saved_with(place: Place) -> Option<Vec<u8>> {
    let (file, mut bytes) = bytes(place).ok()?;
    let engine = Kinds::engine();
    let (kinds, _) = level_kinds(&folder(place.project), engine.clone(), &file, &bytes);
    let level = Level::read(&kinds, &bytes).ok()?;
    if tickora_collision::has_solids(&level, &kinds) {
        bytes.extend(read(place.project, &solid_file(&file)).unwrap_or_default());
    }
    let used: BTreeSet<&str> = level.objects().map(Object::kind).collect();
    for kind in used.into_iter().filter(|kind| engine.get(kind).is_none()) {
        bytes.extend(read(place.project, &kind_file(kind)).unwrap_or_default());
    }
    let (scripts, _) = scripts_for(&folder(place.project), &AssetPath::new(&file).ok()?);
    for (file, text) in scripts {
        bytes.extend(file.as_str().as_bytes());
        bytes.extend(text.as_bytes());
    }
    Some(bytes)
}

pub fn open(place: Place) -> Result<Plan, String> {
    let (file, bytes) = bytes(place)?;
    let solids = folder(place.project).join(solid_file(&file));
    let (kinds, told) = level_kinds(&folder(place.project), Kinds::engine(), &file, &bytes);
    let plan = Plan::kept_in(&bytes, kinds, Some(&solids));
    let mut plan = plan.map_err(|error| format!("{file}: {error}"))?;
    plan.warnings.extend(told);
    let about = about(place.project)?;
    plan.saving = about.saving.unwrap_or_default();
    plan.reading = about.reading.unwrap_or_default();
    let (kinds, level) = (plan.project.kinds().clone(), plan.level().clone());
    plan.file = AssetPath::new(&file)?;
    let (scripts, told) = scripts_for(&folder(place.project), &plan.file);
    plan.warnings.extend(told);
    plan.project = project(kinds, plan.file.clone(), level, scripts)?;
    let found = check(&plan.project, &plan.file, plan.saving).found;
    plan.warnings.extend(found.iter().map(|found| Warning {
        object: None,
        reason: found.to_string(),
    }));
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_project_says_which_level_comes_first() {
        let names = ["attic", "hall"].map(str::to_string);
        let first = |rest: &str| {
            let project = format!(r#"{{"format": "tickora-project 0", "name": "House"{rest}}}"#);
            first(project.as_bytes(), &names)
        };
        let hall = first(r#", "first_level": "levels/hall.level.json""#);
        assert_eq!(hall, Ok(Some("hall".to_string())));
        assert_eq!(first(""), Ok(Some("attic".to_string())));
        let gone = first(r#", "first_level": "levels/well.level.json""#).unwrap_err();
        assert!(gone.contains("levels/well.level.json"), "{gone}");
    }
}
