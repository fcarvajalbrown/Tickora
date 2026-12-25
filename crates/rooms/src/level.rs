use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};

use tickora_assets::Folder;
use tickora_collision::ENDING;
use tickora_core::noise::Location;
use tickora_level::{NOTHING_ADDED, Parts, Source};
use tickora_physics::{CollisionLevel, PhysicsWorld};
use tickora_project::project::{LEVEL_ENDING, LEVEL_FOLDER};
use tickora_project::{Kinds, Level, Object, ObjectId};
use tickora_render::{PerspectiveCamera, Scene3};

use crate::assets::{self, ASSETS};

const NAME: &str = "rooms";

static KINDS: LazyLock<Kinds> = LazyLock::new(Kinds::engine);
static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

pub struct Plan {
    pub start: Location,
    pub facing: i32,
    level: Level,
    solid: CollisionLevel,
    parts: OnceLock<Parts>,
}

impl Plan {
    pub fn new(level: Level, solid: CollisionLevel) -> Result<Plan, String> {
        let starts: Vec<&Object> = level
            .objects()
            .filter(|object| object.kind() == "start")
            .collect();
        let [start] = starts[..] else {
            return Err("the level needs one object of the kind start".to_string());
        };
        let [x, y, z] = start.at.map(|part| part.to_fx());
        let start_at = Location::new(x, y, z);
        let facing = start.turn[1].count().rem_euclid(36_000) as i32;
        Ok(Plan {
            start: start_at,
            facing,
            level,
            solid,
            parts: OnceLock::new(),
        })
    }

    pub fn open() -> Result<Plan, String> {
        let file = path(LEVEL_ENDING);
        let level = Level::read(&KINDS, &read(&file)?)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let folder = Folder::open(assets::folder()).map_err(|error| error.to_string())?;
        let opened = tickora_collision::open(Some(&path(ENDING)), &level, &KINDS, &folder);
        for note in &opened.notes {
            eprintln!("{NAME}: {note}");
        }
        Plan::new(level, opened.level)
    }

    pub fn physics(&self) -> PhysicsWorld {
        let mut world = PhysicsWorld::new();
        world
            .set_level(Some(self.solid.clone()))
            .expect("the collision file was checked when it was read");
        world
    }

    pub fn parts(&self) -> &Parts {
        self.parts.get_or_init(|| {
            let parts = self.source().parts();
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

fn path(ending: &str) -> PathBuf {
    assets::find()
        .and_then(|assets| assets.parent().map(Path::to_path_buf))
        .unwrap_or_default()
        .join(LEVEL_FOLDER)
        .join(format!("{NAME}{ending}"))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn bytes() -> Result<Vec<u8>, String> {
    let mut bytes = read(&path(LEVEL_ENDING))?;
    bytes.extend(read(&path(ENDING))?);
    Ok(bytes)
}
