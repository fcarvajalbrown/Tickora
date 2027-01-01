use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tickora_core::path::AssetPath;
use tickora_project::{
    Backups, Conversion, Kinds, Level, Object, Project, ProjectFolder, Value, Why,
    before_the_last_conversion, take_back,
};

const PROGRAM: &str = env!("CARGO_BIN_EXE_convert_project");
const CELLAR: &str = "levels/cellar.level.json";
const OLD_ONES: [&str; 2] = ["first", "last"];
const MODELS: [&str; 12] = [
    "barrels",
    "ceiling",
    "crates",
    "door_leaf",
    "doorway",
    "flask",
    "floor",
    "hatch",
    "ladder",
    "wall_a",
    "wall_b",
    "wall_c",
];

struct Scratch(PathBuf);

type Files = BTreeMap<String, Vec<u8>>;

fn copy_all(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_all(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

fn read_all(folder: &Path, inside: &str, files: &mut Files) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        let name = format!("{inside}{name}");
        if name == "work" {
            continue;
        }
        if path.is_dir() {
            read_all(&path, &format!("{name}/"), files);
        } else {
            files.insert(name, fs::read(&path).unwrap());
        }
    }
}

impl Scratch {
    fn without_models(old: &str, test: &str) -> Scratch {
        let name = format!("tickora-old-{test}-{old}-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&root);
        let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/old");
        copy_all(&kept.join(old), &root);
        Scratch(root)
    }

    fn new(old: &str, test: &str) -> Scratch {
        let scratch = Scratch::without_models(old, test);
        fs::create_dir_all(scratch.0.join("assets/meshes")).unwrap();
        for model in MODELS {
            fs::write(scratch.0.join(format!("assets/meshes/{model}.glb")), "").unwrap();
        }
        scratch
    }

    fn files(&self) -> Files {
        let mut files = Files::new();
        read_all(&self.0, "", &mut files);
        files
    }

    fn open(&self) -> (ProjectFolder, Project) {
        ProjectFolder::open(&self.0, Kinds::engine()).unwrap()
    }

    fn change_the_cellar(&self, from: &str, to: &str) {
        let path = self.0.join(CELLAR);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{from}");
        fs::write(path, text.replace(from, to)).unwrap();
    }

    fn runs(&self, words: &[&str]) -> (i32, String) {
        let mut program = Command::new(PROGRAM);
        let ran = program.args(words).arg(&self.0).output().unwrap();
        let said = [ran.stdout, ran.stderr].concat();
        (ran.status.code().unwrap(), String::from_utf8(said).unwrap())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cellar(project: &Project) -> &Level {
    project.level(&AssetPath::new(CELLAR).unwrap()).unwrap()
}

fn of_kind<'a>(level: &'a Level, kind: &'a str) -> Vec<&'a Object> {
    let objects = level.objects();
    objects.filter(|object| object.kind() == kind).collect()
}

fn placed(object: &Object) -> ([i64; 3], [i64; 3]) {
    let whole = |parts: [tickora_project::Hundredths; 3]| parts.map(|part| part.count() / 100);
    (whole(object.at), whole(object.turn))
}

fn with_model(level: &Level, model: &str) -> usize {
    let wanted = Value::Text(format!("meshes/{model}.glb"));
    let kinds = Kinds::engine();
    let meshes = of_kind(level, "mesh").into_iter();
    meshes
        .filter(|mesh| mesh.get(&kinds, "mesh") == Some(&wanted))
        .count()
}

#[test]
fn an_old_cellar_of_letters_becomes_the_same_rooms_from_placed_pieces() {
    for old in OLD_ONES {
        let scratch = Scratch::new(old, "rooms");
        let before = scratch.files();
        let found = Conversion::look(&scratch.0).unwrap();
        assert_eq!(scratch.files(), before, "looking changed a file");
        let files: Vec<&str> = found.files().map(AssetPath::as_str).collect();
        assert_eq!(files, [CELLAR]);
        assert!(found.left().is_empty());
        found.convert().unwrap();

        let (folder, project) = scratch.open();
        assert!(folder.warnings().is_empty(), "{:?}", folder.warnings());
        let level = cellar(&project);
        let warnings = level.warnings(project.kinds());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(of_kind(level, "tiles").len(), 0);
        for (kind, at, turn) in [
            ("start", [2500, 300, 0], [0, 150, 0]),
            ("creature", [900, 2500, 0], [0; 3]),
            ("door", [700, 900, 0], [0; 3]),
            ("exit", [300, 300, 100], [0; 3]),
            ("lamp_oil", [1900, 2900, 0], [0, 30, 0]),
        ] {
            let found: Vec<_> = of_kind(level, kind).into_iter().map(placed).collect();
            assert_eq!(found, [(at, turn)], "{kind}");
        }
        let counts = [
            ("floor", 97),
            ("ceiling", 96),
            ("hatch", 1),
            ("doorway", 1),
            ("ladder", 1),
            ("crates", 2),
            ("barrels", 5),
        ];
        for (model, count) in counts {
            assert_eq!(with_model(level, model), count, "{model}");
        }
        let walls = ["wall_a", "wall_b", "wall_c"];
        let walls = walls.map(|wall| with_model(level, wall));
        assert_eq!(walls.iter().sum::<usize>(), 138);
        let lamps = of_kind(level, "spot_light").into_iter();
        let hanging =
            lamps.filter(|it| it.get(project.kinds(), "hangs") == Some(&Value::Flag(true)));
        assert_eq!(hanging.count(), 2);
    }
}

#[test]
fn a_second_conversion_changes_nothing() {
    for old in OLD_ONES {
        let scratch = Scratch::new(old, "twice");
        Conversion::look(&scratch.0).unwrap().convert().unwrap();
        let once = scratch.files();
        let again = Conversion::look(&scratch.0).unwrap();
        assert!(!again.is_needed());
        assert!(again.changes().is_empty() && again.left().is_empty());
        assert_eq!(scratch.files(), once);
        let (_, project) = scratch.open();
        let text = fs::read_to_string(scratch.0.join(CELLAR)).unwrap();
        assert_eq!(cellar(&project).write(), text);
    }
}

#[test]
fn the_backup_has_every_file_and_brings_back_the_same_bytes() {
    for old in OLD_ONES {
        let scratch = Scratch::new(old, "back");
        let before = scratch.files();
        let backup = Conversion::look(&scratch.0).unwrap().convert().unwrap();
        let converted = scratch.files();
        assert_ne!(converted, before);
        assert_eq!(before_the_last_conversion(&scratch.0).unwrap(), backup);
        let kept: Files = backup.read_files().unwrap().into_iter().fold(
            Files::new(),
            |mut kept, (file, bytes)| {
                kept.insert(file.to_string(), bytes);
                kept
            },
        );
        let mut without_models = before.clone();
        without_models.retain(|file, _| !file.ends_with(".glb"));
        assert_eq!(kept, without_models);

        let later = take_back(&scratch.0, &backup).unwrap();
        assert_eq!(scratch.files(), before);
        assert_eq!(later.why(), Why::BringBack);
        take_back(&scratch.0, &later).unwrap();
        assert_eq!(scratch.files(), converted);
    }
}

#[test]
fn letters_the_chain_does_not_know_stay_and_are_told() {
    for (from, to, why) in [
        ("#S..#", "#S.Q#", "'Q' is not one of the letters"),
        ("#S..#", "#...#", "it needs one start, S, and has 0"),
        ("\"at\": [0, 0, 0]", "\"at\": [0, 0, 10]", "moved or turned"),
        (
            "\"kind\": \"checkpoint\"",
            "\"kind\": \"start\"",
            "a start of its own",
        ),
    ] {
        let scratch = Scratch::new("last", "unknown");
        scratch.change_the_cellar(from, to);
        let before = scratch.files();
        let found = Conversion::look(&scratch.0).unwrap();
        assert!(!found.is_needed());
        let [left] = found.left() else {
            panic!("{:?}", found.left());
        };
        assert!(left.to_string().contains(why), "{left}");
        assert_eq!(left.object.as_deref(), Some("tiles-abqy"));
        assert_eq!(scratch.files(), before);
    }
    let bare = Scratch::without_models("last", "bare");
    let found = Conversion::look(&bare.0).unwrap();
    assert!(!found.is_needed());
    assert!(found.left()[0].what.contains("meshes/wall_a.glb"));
}

#[test]
fn a_game_with_its_own_kind_of_that_name_is_left_alone() {
    let scratch = Scratch::new("last", "own");
    fs::create_dir_all(scratch.0.join("kinds")).unwrap();
    fs::write(
        scratch.0.join("kinds/tiles.kind.json"),
        r#"{"format": "tickora-kind 0", "name": "tiles", "from": "area"}"#,
    )
    .unwrap();
    let found = Conversion::look(&scratch.0).unwrap();
    assert!(!found.is_needed() && found.left().is_empty());
}

#[test]
fn a_project_of_a_newer_engine_is_refused_and_not_touched() {
    for (file, old, new) in [
        ("tickora.json", "tickora-project 0", "tickora-project 1"),
        (CELLAR, "tickora-level 0", "tickora-level 3"),
        (
            "levels/graph_room.graph.json",
            "tickora-graph 0",
            "tickora-graph 1",
        ),
    ] {
        let scratch = Scratch::new("last", "newer");
        let path = scratch.0.join(file);
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text.replace(old, new)).unwrap();
        let before = scratch.files();
        let told = Conversion::look(&scratch.0).unwrap_err();
        assert!(
            told.starts_with("a newer Tickora made this project"),
            "{told}"
        );
        assert!(told.contains(file) && told.contains("Nothing was changed"));
        let (code, said) = scratch.runs(&["--convert"]);
        assert!(code == 2 && said.contains("a newer Tickora"), "{said}");
        assert_eq!(scratch.files(), before);
        assert!(!scratch.0.join("work").exists());
    }
    let scratch = Scratch::new("last", "newer-material");
    let folder = scratch.0.join("assets/materials");
    fs::create_dir_all(&folder).unwrap();
    let material = r#"{"format": "tickora-material", "version": 1}"#;
    fs::write(folder.join("rock.material.json"), material).unwrap();
    let told = Conversion::look(&scratch.0).unwrap_err();
    assert!(told.contains("rock.material.json is a material of format 1"));
}

#[test]
fn the_command_lists_converts_and_takes_back() {
    let scratch = Scratch::new("first", "command");
    let before = scratch.files();
    let (code, said) = scratch.runs(&[]);
    assert!(code == 1 && said.contains("becomes"), "{said}");
    assert_eq!(scratch.files(), before);
    let (code, said) = scratch.runs(&["--convert"]);
    assert!(code == 0 && said.contains("before-converting"), "{said}");
    let converted = scratch.files();
    assert_ne!(converted, before);
    assert_eq!(scratch.runs(&["--convert"]).0, 0);
    assert_eq!(scratch.files(), converted);
    assert_eq!(Backups::listed(&scratch.0).unwrap().len(), 1);
    assert_eq!(scratch.runs(&["--take-back"]).0, 0);
    assert_eq!(scratch.files(), before);
    assert_eq!(scratch.runs(&["--wrong"]).0, 2);
}
