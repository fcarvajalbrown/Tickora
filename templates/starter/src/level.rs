use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};

use tickora_app::Place;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_level::{NOTHING_ADDED, Parts, Source};
use tickora_play::Grid;
use tickora_play::mover::is_free;
use tickora_project::folder::PROJECT_FILE;
use tickora_project::project::LEVEL_FOLDER;
use tickora_project::{
    Hundredths, Kinds, Level, Object, ObjectId, ProjectFile, Value, Warning, level_file,
    level_names,
};
use tickora_render::{PerspectiveCamera, Scene3};

use crate::assets::{self, ASSETS};
use crate::layout::{self, START};
use crate::tuning::{START_YAW, TILE_CM, WALKER};

const FLOOR: &str = "meshes/floor.glb";
const A_STEP_CM: i64 = 10;

static KINDS: LazyLock<Kinds> = LazyLock::new(Kinds::engine);
static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

pub struct Plan {
    pub grid: Grid,
    pub start: Location,
    pub facing: i32,
    pub lamps: Vec<Location>,
    pub has_letters: bool,
    pub warnings: Vec<Warning>,
    level: Level,
    parts: OnceLock<Parts>,
}

impl Plan {
    pub fn read(bytes: &[u8]) -> Result<Plan, String> {
        let level = Level::read(&KINDS, bytes).map_err(|error| error.to_string())?;
        Plan::new(level)
    }

    pub fn new(level: Level) -> Result<Plan, String> {
        let start = only(&level, "start")?;
        let (grid, start, facing) = match (only(&level, "tiles")?, start) {
            (Some(tiles), None) => {
                let grid = drawn_with_letters(tiles)?;
                let start = grid.centre(grid.marked(START)[0]);
                (grid, start, START_YAW)
            }
            (None, Some(start)) => {
                let grid = layout::around(&floors(&level))?;
                (grid, on_the_ground(start), yaw(start))
            }
            (Some(_), Some(start)) => {
                return Err(format!(
                    "the letter S already says where the player starts, so {} has to go",
                    start.id()
                ));
            }
            (None, None) => return Err("the level has no start".to_string()),
        };
        if !is_free(&grid, WALKER.half_width_cm, start.x, start.y) {
            return Err("the player starts inside a wall or beside the floor".to_string());
        }
        let lights = level
            .objects()
            .filter(|object| matches!(object.kind(), "point_light" | "spot_light"));
        Ok(Plan {
            lamps: lights.map(on_the_ground).collect(),
            has_letters: only(&level, "tiles")?.is_some(),
            warnings: about_floors(&level, only(&level, "tiles")?),
            grid,
            start,
            facing,
            level,
            parts: OnceLock::new(),
        })
    }

    pub fn parts(&self) -> &Parts {
        self.parts.get_or_init(|| {
            let mut parts = self.source().parts();
            let tiles = only(&self.level, "tiles").ok().flatten();
            let tiles = tiles.map(|tiles| tiles.id().to_string());
            parts
                .warnings
                .retain(|warning| tiles.is_none() || warning.object != tiles);
            parts.warnings.extend(self.warnings.iter().cloned());
            for warning in &parts.warnings {
                eprintln!("{}: {warning}", self.level.name);
            }
            parts
        })
    }

    pub fn empty_scene(&self, camera: PerspectiveCamera) -> Scene3 {
        self.source().empty_scene(camera).0
    }

    fn source(&self) -> Source<'_> {
        Source {
            level: &self.level,
            kinds: &KINDS,
            assets: &ASSETS,
            hidden: &NOTHING_HIDDEN,
            added: &NOTHING_ADDED,
        }
    }
}

fn only<'a>(level: &'a Level, kind: &str) -> Result<Option<&'a Object>, String> {
    let mut found = level.objects().filter(|object| object.kind() == kind);
    let first = found.next();
    match found.next() {
        None => Ok(first),
        Some(second) => Err(format!(
            "the level can have one object of the kind {kind}, and {} is one too many",
            second.id()
        )),
    }
}

fn drawn_with_letters(tiles: &Object) -> Result<Grid, String> {
    let id = tiles.id();
    if tiles.at != [Hundredths::ZERO; 3] || tiles.turn != [Hundredths::ZERO; 3] {
        return Err(format!("{id} should stay at 0, 0, 0 and not be turned"));
    }
    if tiles.get(&KINDS, "tile") != Some(&Value::Whole(TILE_CM.into())) {
        return Err(format!("{id}: this game's tiles are {TILE_CM} cm wide"));
    }
    let Some(Value::Lines(rows)) = tiles.get(&KINDS, "rows") else {
        return Err(format!("{id} has no rows"));
    };
    layout::parse(&rows.join("\n")).map_err(|error| format!("{id}: {error}"))
}

fn floor_meshes(level: &Level) -> impl Iterator<Item = &Object> {
    let floor = Value::Text(FLOOR.to_string());
    let objects = level.objects();
    objects.filter(move |object| object.get(&KINDS, "mesh") == Some(&floor))
}

fn is_at_the_height_of_the_ground(floor: &Object) -> bool {
    floor.at[2].count().abs() <= A_STEP_CM * Hundredths::whole(1).count()
}

fn floors(level: &Level) -> Vec<[i64; 2]> {
    floor_meshes(level)
        .filter(|floor| is_at_the_height_of_the_ground(floor))
        .map(|floor| [floor.at[0], floor.at[1]].map(|part| part.to_fx().floor_to_int()))
        .collect()
}

fn about_floors(level: &Level, letters: Option<&Object>) -> Vec<Warning> {
    let tile = i64::from(TILE_CM) * Hundredths::whole(1).count();
    let reason = |floor: &Object| {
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
    let warnings = floor_meshes(level).filter_map(|floor| {
        Some(Warning {
            object: Some(floor.id().to_string()),
            reason: reason(floor)?,
        })
    });
    warnings.collect()
}

fn on_the_ground(object: &Object) -> Location {
    let [x, y, _] = object.at.map(Hundredths::to_fx);
    Location::new(x, y, Fx::ZERO)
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

pub fn open(place: Place) -> Result<Plan, String> {
    let (file, bytes) = bytes(place)?;
    Plan::read(&bytes).map_err(|error| format!("{file}: {error}"))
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
