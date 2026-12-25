use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};

use tickora_assets::Folder;
use tickora_collision::ENDING;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_level::{Parts, Source};
use tickora_physics::CollisionLevel;
use tickora_play::Grid;
use tickora_play::mover::is_free;
use tickora_project::folder::PROJECT_FILE;
use tickora_project::project::{LEVEL_ENDING, LEVEL_FOLDER};
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId, ProjectFile, Saving, Value};
use tickora_render::{PerspectiveCamera, Scene3};

use crate::assets::{self, ASSETS};
use crate::layout::{self, START};
use crate::solid::Solids;
use crate::tuning::{START_YAW, TILE_CM, WALKER};

const FLOOR: &str = "meshes/floor.glb";

static KINDS: LazyLock<Kinds> = LazyLock::new(Kinds::engine);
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
    pub save_places: Vec<Location>,
    pub checkpoints: Vec<Checkpoint>,
    level: Level,
    parts: OnceLock<Parts>,
}

impl Plan {
    pub fn read(bytes: &[u8]) -> Result<Plan, String> {
        Plan::kept_in(bytes, None)
    }

    fn kept_in(bytes: &[u8], solids: Option<&Path>) -> Result<Plan, String> {
        let level = Level::read(&KINDS, bytes).map_err(|error| error.to_string())?;
        if !tickora_collision::has_solids(&level, &KINDS) {
            return Plan::new(level, None);
        }
        let folder = Folder::open(assets::folder()).map_err(|error| error.to_string())?;
        let opened = tickora_collision::open(solids, &level, &KINDS, &folder);
        for note in &opened.notes {
            eprintln!("{}: {note}", level.name);
        }
        Plan::new(level, Some(opened.level))
    }

    fn new(level: Level, solid: Option<CollisionLevel>) -> Result<Plan, String> {
        let start = only(&level, "start")?;
        let (grid, start, facing) = match (only(&level, "tiles")?, start) {
            (Some(tiles), None) => {
                let grid = drawn_with_letters(tiles)?;
                let start = grid.centre(grid.marked(START)[0]);
                (grid, start, START_YAW)
            }
            (None, Some(start)) => {
                let floors = floors(&level);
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
        let (start, solids) = match solid {
            Some(solid) => {
                let (solids, start) = Solids::new(solid, has_letters.then_some(&grid), start)?;
                (start, Some(solids))
            }
            None if is_free(&grid, WALKER.half_width_cm, start.x, start.y) => {
                (Location::new(start.x, start.y, Fx::ZERO), None)
            }
            None => {
                return Err("the player starts inside a wall or beside the floor".to_string());
            }
        };
        let lights = level
            .objects()
            .filter(|object| matches!(object.kind(), "point_light" | "spot_light"));
        Ok(Plan {
            lamps: lights.map(place).collect(),
            has_letters,
            solids,
            saving: Saving::default(),
            save_places: of_kind(&level, "save_place").map(place).collect(),
            checkpoints: checkpoints(&level)?,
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

fn checkpoints(level: &Level) -> Result<Vec<Checkpoint>, String> {
    let read = |object: &Object| {
        let id = object.id();
        if object.turn != [Hundredths::ZERO; 3] {
            return Err(format!("{id}: a checkpoint cannot be turned in this game"));
        }
        let Some(Value::Vector(size)) = object.get(&KINDS, "size") else {
            return Err(format!("{id} has no size"));
        };
        Ok(Checkpoint {
            id: id.to_string(),
            middle: place(object),
            half: size.map(|side| side.to_fx() / Fx::from_int(2)),
        })
    };
    of_kind(level, "checkpoint").map(read).collect()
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

fn floors(level: &Level) -> Vec<[i64; 2]> {
    let floor = Value::Text(FLOOR.to_string());
    level
        .objects()
        .filter(|object| object.get(&KINDS, "mesh") == Some(&floor))
        .filter(|object| object.at[2] == Hundredths::ZERO)
        .map(|object| [object.at[0], object.at[1]].map(|part| part.to_fx().floor_to_int()))
        .collect()
}

fn place(object: &Object) -> Location {
    let [x, y, z] = object.at.map(Hundredths::to_fx);
    Location::new(x, y, z)
}

fn yaw(object: &Object) -> i32 {
    object.turn[1].count().rem_euclid(36_000) as i32
}

fn project() -> PathBuf {
    assets::find()
        .and_then(|assets| assets.parent().map(Path::to_path_buf))
        .unwrap_or_default()
}

fn file(name: &str) -> String {
    format!("{LEVEL_FOLDER}{name}{LEVEL_ENDING}")
}

fn first(project: &[u8], names: &[String]) -> Result<Option<String>, String> {
    let about = ProjectFile::read(project).map_err(|error| format!("{PROJECT_FILE}: {error}"))?;
    let Some(wanted) = about.first_level else {
        return Ok(names.first().cloned());
    };
    let found = names.iter().find(|name| file(name) == wanted.as_str());
    match found {
        Some(name) => Ok(Some(name.clone())),
        None => Err(format!(
            "{PROJECT_FILE} starts with {wanted}, which is not there"
        )),
    }
}

fn saving() -> Result<Saving, String> {
    let about = ProjectFile::read(&read(PROJECT_FILE)?);
    let about = about.map_err(|error| format!("{PROJECT_FILE}: {error}"))?;
    Ok(about.saving.unwrap_or_default())
}

fn read(inside: &str) -> Result<Vec<u8>, String> {
    let path = project().join(inside);
    std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn names() -> Vec<String> {
    let entries = std::fs::read_dir(project().join(LEVEL_FOLDER));
    let mut names: Vec<String> = entries
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(LEVEL_ENDING).map(str::to_string))
        .collect();
    names.sort();
    names
}

pub fn bytes(name: Option<&str>) -> Result<(String, Vec<u8>), String> {
    let names = names();
    let name = match name {
        Some(name) => names.iter().find(|known| *known == name).cloned(),
        None => first(&read(PROJECT_FILE)?, &names)?,
    };
    let file = file(&name.ok_or_else(|| {
        let known = names.join(", ");
        format!("there is no such level in {LEVEL_FOLDER}; there is {known}")
    })?);
    read(&file).map(|bytes| (file, bytes))
}

fn solid_file(level: &str) -> String {
    let stem = level.strip_suffix(LEVEL_ENDING).unwrap_or(level);
    format!("{stem}{ENDING}")
}

pub fn saved_with(name: Option<&str>) -> Option<Vec<u8>> {
    let (file, mut bytes) = bytes(name).ok()?;
    let level = Level::read(&KINDS, &bytes).ok()?;
    if tickora_collision::has_solids(&level, &KINDS) {
        bytes.extend(read(&solid_file(&file)).unwrap_or_default());
    }
    Some(bytes)
}

pub fn open(name: Option<&str>) -> Result<Plan, String> {
    let (file, bytes) = bytes(name)?;
    let solids = project().join(solid_file(&file));
    let plan = Plan::kept_in(&bytes, Some(&solids)).map_err(|error| format!("{file}: {error}"))?;
    Ok(Plan {
        saving: saving()?,
        ..plan
    })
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
