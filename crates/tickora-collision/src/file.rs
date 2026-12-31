use std::borrow::Cow;
use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use tickora_assets::{
    AssetError, AssetPath, AssetSource, Found, read_model, reading::read_readings,
};
use tickora_core::hash::StateHasher;
use tickora_physics::CollisionLevel;
use tickora_project::{Kinds, Level, Object, Value};
use tickora_shapes::{Form, Shape};

use crate::{build_telling, text};

pub const LEVEL_ENDING: &str = ".level.json";
pub const ENDING: &str = ".tkc";

const MAGIC: &[u8; 4] = b"TKS0";
const BUILDER: u32 = 2;
const HEAD: usize = MAGIC.len() + size_of::<u64>();
const SETTINGS: [&str; 4] = [
    "mesh",
    "collision",
    "collision_profile",
    "physical_material",
];

static WRITTEN: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Debug)]
pub struct SolidFile {
    pub stamp: u64,
    pub level: CollisionLevel,
}

#[derive(Clone, Debug, Default)]
pub struct Opened {
    pub level: CollisionLevel,
    pub notes: Vec<String>,
    pub renewed: bool,
}

struct Recorder<'a> {
    source: &'a dyn AssetSource,
    seen: RefCell<StateHasher>,
}

impl AssetSource for Recorder<'_> {
    fn label(&self) -> String {
        self.source.label()
    }

    fn read(&self, file: &AssetPath) -> Result<Cow<'_, [u8]>, AssetError> {
        let bytes = self.source.read(file)?;
        self.seen.borrow_mut().write_len_prefixed(&bytes);
        Ok(bytes)
    }

    fn list(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        self.source.list(folder)
    }

    fn find(&self, folder: &str) -> Found {
        self.source.find(folder)
    }
}

impl SolidFile {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(self.stamp.to_le_bytes());
        bytes.extend(self.level.to_bytes());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<SolidFile, String> {
        let old = "is not a collision file of this version; build it again";
        let head = bytes.get(MAGIC.len()..HEAD).ok_or(old)?;
        if !bytes.starts_with(MAGIC) {
            return Err(old.to_string());
        }
        let stamp = u64::from_le_bytes(head.try_into().map_err(|_| old)?);
        let level =
            CollisionLevel::from_bytes(&bytes[HEAD..]).map_err(|error| error.to_string())?;
        Ok(SolidFile { stamp, level })
    }
}

pub fn is_solid(object: &Object, kinds: &Kinds) -> bool {
    is_a_solid_model(object, kinds) || Shape::of(object, kinds).is_some_and(|shape| !shape.hole)
}

fn is_a_solid_model(object: &Object, kinds: &Kinds) -> bool {
    object.base_kind(kinds) == "mesh"
        && text(object, kinds, "collision").is_ok_and(|way| way != "none")
}

fn write_the_shapes(hasher: &mut StateHasher, level: &Level, kinds: &Kinds) {
    for object in level.objects() {
        let Some(shape) = Shape::of(object, kinds) else {
            continue;
        };
        let words = [object.id().as_str(), object.name.as_str()];
        let settings = ["collision_profile", "physical_material"];
        let settings = settings.map(|name| text(object, kinds, name).unwrap_or_default());
        for word in words.into_iter().chain(settings) {
            hasher.write_len_prefixed(word.as_bytes());
        }
        let (form, parts) = match shape.form {
            Form::Box => (0, 0),
            Form::Wedge => (1, 0),
            Form::Stairs { steps } => (2, steps),
            Form::Cylinder { sides } => (3, sides),
        };
        hasher.write_u32(form);
        hasher.write_u32(parts);
        hasher.write_bool(shape.hole);
        for part in shape.size.iter().chain(&object.at).chain(&object.turn) {
            hasher.write_i64(part.count());
        }
    }
}

pub fn has_solids(level: &Level, kinds: &Kinds) -> bool {
    level.objects().any(|object| is_solid(object, kinds))
}

fn read_all(file: &str, source: &Recorder) {
    let Ok(path) = AssetPath::new(file) else {
        return;
    };
    let Ok(bytes) = source.read(&path) else {
        return;
    };
    if file.ends_with(".glb") {
        let _ = read_readings(source);
    } else {
        let _ = read_model(source, file, &path, &bytes);
    }
}

pub fn stamp(level: &Level, kinds: &Kinds, source: &dyn AssetSource) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write_u32(BUILDER);
    let mut models: Vec<&str> = Vec::new();
    for object in level
        .objects()
        .filter(|object| is_a_solid_model(object, kinds))
    {
        for word in [object.id().as_str(), object.name.as_str()] {
            hasher.write_len_prefixed(word.as_bytes());
        }
        for name in SETTINGS {
            let word = text(object, kinds, name).unwrap_or_default();
            hasher.write_len_prefixed(word.as_bytes());
        }
        for part in object.at.iter().chain(&object.turn) {
            hasher.write_i64(part.count());
        }
        if let Some(Value::Fixed(scale)) = object.get(kinds, "scale") {
            hasher.write_i64(scale.count());
        }
        models.extend(text(object, kinds, "mesh"));
    }
    write_the_shapes(&mut hasher, level, kinds);
    models.sort_unstable();
    models.dedup();
    let recorder = Recorder {
        source,
        seen: RefCell::new(hasher),
    };
    for model in models {
        recorder
            .seen
            .borrow_mut()
            .write_len_prefixed(model.as_bytes());
        read_all(model, &recorder);
    }
    recorder.seen.into_inner().finish()
}

pub fn replace(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let number = WRITTEN.fetch_add(1, Ordering::Relaxed);
    let fresh = file.with_extension(format!("tkc-{}-{number}", std::process::id()));
    fs::write(&fresh, bytes)
        .and_then(|()| fs::rename(&fresh, file))
        .map_err(|error| {
            let _ = fs::remove_file(&fresh);
            format!("cannot write {}: {error}", file.display())
        })
}

pub fn open(file: Option<&Path>, level: &Level, kinds: &Kinds, source: &dyn AssetSource) -> Opened {
    if !has_solids(level, kinds) {
        return Opened::default();
    }
    let stamp = stamp(level, kinds, source);
    let kept = file
        .and_then(|file| fs::read(file).ok())
        .and_then(|bytes| SolidFile::from_bytes(&bytes).ok())
        .filter(|kept| kept.stamp == stamp);
    if let Some(kept) = kept {
        return Opened {
            level: kept.level,
            ..Opened::default()
        };
    }
    let built = build_telling(level, kinds, source, &mut |about| {
        eprintln!("making the level solid, once for each change: {about}");
    });
    let mut notes: Vec<String> = built
        .faults
        .iter()
        .map(|fault| format!("not solid: {fault}"))
        .collect();
    let solid = SolidFile {
        stamp,
        level: built.level,
    };
    if let Some(file) = file.filter(|_| notes.is_empty()) {
        notes.extend(replace(file, &solid.to_bytes()).err());
    }
    notes.extend(built.slow.iter().map(|one| format!("slow: {one}")));
    Opened {
        level: solid.level,
        notes,
        renewed: true,
    }
}
