use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tickora_assets::{AssetError, AssetPath, AssetSet, Folder, Problem, pack};
use tickora_audio::Pick;
use tickora_render::Material;

type Files = BTreeMap<AssetPath, Vec<u8>>;

const MANIFEST: &str = r#"{
 "meshes": {"cube": {"files": ["meshes/cube.glb"], "materials": ["stone"], "triangles": 12}},
 "pieces": {"cube": ["cube"]},
 "materials": {"stone": {"specular": 0.035, "specular_power": 0.45}, "wet": {"specular": [0.1, 0.2, 0.3], "specular_power": 1}}
}"#;

fn generated(path: &str) -> Vec<u8> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/gen");
    fs::read(root.join(path)).unwrap()
}

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn whole() -> Files {
    BTreeMap::from([
        (path("manifest.json"), MANIFEST.into()),
        (
            path("meshes/cube.glb"),
            generated("render_fixtures/meshes/cube.glb"),
        ),
        (
            path("textures/materials.json"),
            br#"{"stone": {"alpha": false, "tile_m": 2}}"#.to_vec(),
        ),
        (
            path("textures/stone.png"),
            generated("render_fixtures/textures/checker.png"),
        ),
        (
            path("normals/stone.png"),
            generated("render_fixtures/textures/checker.png"),
        ),
        (
            path("gobos/blink_0.png"),
            generated("lighting/gobos/flicker_0.png"),
        ),
        (
            path("gobos/blink_1.png"),
            generated("lighting/gobos/flicker_1.png"),
        ),
        (
            path("audio/manifest.json"),
            br#"{"hit": {"file": "hit.wav"}}"#.to_vec(),
        ),
        (path("audio/hit.wav"), generated("audio/hit_01.wav")),
        (
            path("layout.csv"),
            b"piece,x_cm,y_cm,z_cm,yaw_deg,scale\ncube,1,2,3,90,2\n".to_vec(),
        ),
    ])
}

fn from_pack(files: &Files) -> Result<AssetSet, AssetError> {
    AssetSet::from_pack(pack::write(files).unwrap())
}

fn on_disk(name: &str, files: &Files) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    for (file, bytes) in files {
        let at = root.join(file.as_str());
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, bytes).unwrap();
    }
    root
}

fn refused(edit: impl FnOnce(&mut Files), problem: Problem, words: &[&str]) {
    let mut files = whole();
    edit(&mut files);
    let from_pack = from_pack(&files).unwrap_err();
    let root = on_disk(&format!("refused-{:x}", fingerprint(&files)), &files);
    let from_folder = AssetSet::from_folder(&root).unwrap_err();
    fs::remove_dir_all(&root).unwrap();
    for error in [&from_pack, &from_folder] {
        assert_eq!(error.problem, problem, "{error}");
        for word in words {
            assert!(error.to_string().contains(word), "{error} lacks {word:?}");
        }
    }
    assert_eq!(from_pack.reason, from_folder.reason);
}

fn fingerprint(files: &Files) -> u64 {
    let mut hasher = tickora_core::hash::StateHasher::new();
    for (file, bytes) in files {
        hasher.write_len_prefixed(file.as_str().as_bytes());
        hasher.write_len_prefixed(bytes);
    }
    hasher.finish()
}

fn text(file: &'static str, content: &'static str) -> impl FnOnce(&mut Files) {
    move |files| {
        files.insert(path(file), content.into());
    }
}

fn manifest(from: &'static str, to: &'static str) -> impl FnOnce(&mut Files) {
    move |files| {
        assert!(MANIFEST.contains(from), "{from}");
        files.insert(path("manifest.json"), MANIFEST.replacen(from, to, 1).into());
    }
}

#[test]
fn the_whole_set_loads_from_both_sources() {
    let files = whole();
    let set = from_pack(&files).unwrap();
    let root = on_disk("whole", &files);
    assert_eq!(set, AssetSet::from_folder(&root).unwrap());
    fs::remove_dir_all(&root).unwrap();
    let stone = Material {
        specular: [0.035; 3],
        specular_power: 0.45,
    };
    assert_eq!(set.material("stone").unwrap(), &stone);
    assert_eq!(set.material("wet").unwrap().specular, [0.1, 0.2, 0.3]);
    assert_eq!(set.gobo("blink").unwrap().len(), 2);
    assert!(set.normal_maps.contains_key("stone"));
    assert_eq!(set.instances().unwrap()[0].location, [1.0, 2.0, 3.0]);
    let error = set.mesh("sphere").unwrap_err();
    assert_eq!(
        error.to_string(),
        "sphere: the asset set has no such mesh",
        "{error}"
    );
    assert!(set.sound_source("miss", Pick::default()).is_err());
}

#[test]
fn a_missing_file_is_named_with_the_file_that_asked_for_it() {
    for (gone, words) in [
        ("manifest.json", &["manifest.json", "does not exist"][..]),
        ("meshes/cube.glb", &["cube.glb", "named by manifest.json"]),
        (
            "textures/stone.png",
            &["textures/stone.png", "named by textures/materials.json"],
        ),
        ("textures/materials.json", &["textures/materials.json"]),
        ("audio/manifest.json", &["audio/manifest.json"]),
        (
            "audio/hit.wav",
            &["audio/hit.wav", "named by audio/manifest.json"],
        ),
        ("gobos/blink_0.png", &["gobos/blink_0.png", "frame 1"]),
    ] {
        refused(
            |files| {
                files.remove(&path(gone)).unwrap();
            },
            Problem::Missing,
            words,
        );
    }
}

#[test]
fn a_cut_file_is_named_wherever_it_is_cut() {
    for file in [
        "manifest.json",
        "meshes/cube.glb",
        "textures/materials.json",
        "textures/stone.png",
        "normals/stone.png",
        "gobos/blink_1.png",
        "audio/manifest.json",
        "audio/hit.wav",
        "layout.csv",
    ] {
        let length = whole()[&path(file)].len();
        for kept in [0, 1, length / 3, length / 2] {
            refused(
                |files| files.get_mut(&path(file)).unwrap().truncate(kept),
                Problem::Malformed,
                &[file],
            );
        }
    }
}

#[test]
fn a_file_of_another_kind_is_refused() {
    let kinds = [
        ("meshes/cube.glb", "textures/stone.png", "is not a GLB"),
        ("textures/stone.png", "audio/hit.wav", "is not a PNG"),
        ("normals/stone.png", "meshes/cube.glb", "is not a PNG"),
        ("gobos/blink_1.png", "layout.csv", "is not a PNG"),
        ("audio/hit.wav", "textures/stone.png", "not a RIFF/WAVE"),
        ("manifest.json", "meshes/cube.glb", "is not valid JSON"),
        ("layout.csv", "audio/hit.wav", "is not UTF-8"),
    ];
    for (file, other, reason) in kinds {
        refused(
            |files| {
                let bytes = files[&path(other)].clone();
                files.insert(path(file), bytes);
            },
            Problem::Malformed,
            &[file, reason],
        );
    }
}

#[test]
fn an_oversized_picture_is_refused_before_it_is_decoded() {
    refused(
        |files| {
            let picture = files.get_mut(&path("textures/stone.png")).unwrap();
            picture[16..24].copy_from_slice(&[0x7F, 0xFF, 0xFF, 0xFF, 0x7F, 0xFF, 0xFF, 0xFF]);
        },
        Problem::Malformed,
        &["textures/stone.png", "2147483647x2147483647"],
    );
}

#[test]
fn a_wrong_type_or_value_in_a_table_is_named_with_its_place() {
    let malformed = Problem::Malformed;
    refused(
        manifest(r#"["meshes/cube.glb"]"#, "7"),
        malformed,
        &["manifest.json", r#""files""#, "a list, found a number"],
    );
    refused(
        manifest(r#"["meshes/cube.glb"]"#, "[7]"),
        malformed,
        &["item 0", "text, found a number"],
    );
    refused(
        manifest(r#"["meshes/cube.glb"]"#, "[]"),
        malformed,
        &["exactly one file"],
    );
    refused(
        manifest("12}", "13}"),
        malformed,
        &["meshes/cube.glb", "12 triangles", "lists 13"],
    );
    refused(
        manifest("12}", "-1}"),
        malformed,
        &["triangles", "whole number"],
    );
    refused(
        manifest(r#"["stone"]"#, r#"["wood"]"#),
        malformed,
        &["meshes/cube.glb", "wood"],
    );
    refused(
        manifest(r#"["cube"]"#, r#"["ball"]"#),
        malformed,
        &["pieces", "ball"],
    );
    refused(
        manifest("0.035", "-0.1"),
        malformed,
        &["specular", "at least 0"],
    );
    refused(
        manifest("0.035", "1e300"),
        malformed,
        &["specular", "at least 0"],
    );
    refused(
        manifest("0.45", "1.5"),
        malformed,
        &["specular_power", "from 0 to 1"],
    );
    refused(
        manifest("[0.1, 0.2, 0.3]", "[0.1]"),
        malformed,
        &["specular", "three numbers"],
    );
    refused(
        text("manifest.json", "[]"),
        malformed,
        &["manifest.json", "an object, found a list"],
    );
    refused(
        text("textures/materials.json", r#"{"stone": {"alpha": 1}}"#),
        malformed,
        &["textures/materials.json", "alpha"],
    );
    refused(
        shine_in_the_texture_table(2.0),
        malformed,
        &["textures/materials.json", "from 0 to 1"],
    );
    refused(
        text("audio/manifest.json", r#"{"hit": {}}"#),
        malformed,
        &["audio/manifest.json", r#"has no "file""#],
    );
    refused(
        text(
            "layout.csv",
            "piece,x_cm,y_cm,z_cm,yaw_deg,scale\nball,1,2,3,0,1\n",
        ),
        malformed,
        &["layout.csv", "ball"],
    );
}

fn shine_in_the_texture_table(power: f64) -> impl Fn(&mut Files) {
    move |files| {
        let cube =
            r#"{"meshes": {"cube": {"files": ["meshes/cube.glb"]}}, "pieces": {"cube": ["cube"]}}"#;
        let table = format!(
            r#"{{"stone": {{"specular": 0.1, "specular_power": {power}}}, "chalk": {{}}}}"#
        );
        let stone = files[&path("textures/stone.png")].clone();
        files.insert(path("manifest.json"), cube.into());
        files.insert(path("textures/materials.json"), table.into());
        files.insert(path("textures/chalk.png"), stone);
    }
}

#[test]
fn without_a_material_section_the_texture_table_gives_the_shine_it_has() {
    let mut files = whole();
    shine_in_the_texture_table(0.4)(&mut files);
    let root = on_disk("shine", &files);
    let set = AssetSet::from_folder(&root).unwrap();
    let stone = set.material("stone").unwrap();
    assert_eq!((stone.specular, stone.specular_power), ([0.1; 3], 0.4));
    assert!(set.material("chalk").is_err());
    let chalk = set.texture("chalk").unwrap();
    assert_eq!((chalk.alpha, chalk.tile_m), (false, None));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn an_entry_that_leaves_the_folder_is_refused() {
    for escape in [
        "../secret.glb",
        "/secret.glb",
        "C:/secret.glb",
        "meshes/../../secret.glb",
        "..\\\\secret.glb",
    ] {
        refused(
            |files| {
                let text = MANIFEST.replace("meshes/cube.glb", escape);
                files.insert(path("manifest.json"), text.into());
            },
            Problem::BadPath,
            &["manifest.json", "secret.glb"],
        );
    }
    refused(
        text(
            "audio/manifest.json",
            r#"{"hit": {"file": "../manifest.json"}}"#,
        ),
        Problem::BadPath,
        &["audio/manifest.json", "leaves the asset folder"],
    );
    refused(
        text("textures/materials.json", r#"{"../stone": {}}"#),
        Problem::BadPath,
        &["textures/materials.json", "leaves the asset folder"],
    );
}

#[test]
fn a_folder_that_is_missing_or_is_a_file_is_refused() {
    let root = on_disk("open", &whole());
    let missing = Folder::open(root.join("nowhere")).unwrap_err();
    assert_eq!(missing.problem, Problem::Missing);
    assert!(missing.to_string().contains("nowhere"));
    assert!(Folder::open(root.join("manifest.json")).is_err());
    fs::remove_file(root.join("meshes/cube.glb")).unwrap();
    fs::create_dir(root.join("meshes/cube.glb")).unwrap();
    let error = AssetSet::from_folder(&root).unwrap_err();
    assert!(error.to_string().contains("is not a file"), "{error}");
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(windows)]
#[test]
fn a_name_in_another_case_is_refused_where_the_disk_would_accept_it() {
    let mut files = whole();
    manifest("meshes/cube.glb", "meshes/Cube.glb")(&mut files);
    let root = on_disk("case", &files);
    let error = AssetSet::from_folder(&root).unwrap_err();
    assert_eq!(error.problem, Problem::BadPath);
    assert!(error.to_string().contains("is really"), "{error}");
    fs::remove_dir_all(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_folder_is_refused() {
    let root = on_disk("link", &whole());
    let outside = Path::new(env!("CARGO_TARGET_TMPDIR")).join("outside.glb");
    fs::rename(root.join("meshes/cube.glb"), &outside).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("meshes/cube.glb")).unwrap();
    let error = AssetSet::from_folder(&root).unwrap_err();
    assert_eq!(error.problem, Problem::BadPath);
    assert!(error.to_string().contains("link that leaves"), "{error}");
    fs::remove_dir_all(&root).unwrap();
    fs::remove_file(&outside).unwrap();
}
