use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tickora_assets::{AssetError, AssetPath, AssetSet, Folder, Problem, pack};
use tickora_audio::Pick;
use tickora_render::{Drawn, Image, Material};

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
        ..Material::MATTE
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
        (
            "audio/hit.wav",
            "textures/stone.png",
            "is not a WAV, OGG Vorbis, MP3 or FLAC",
        ),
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

type Edit = fn(&mut Files);

fn forgiven(name: &str, edit: impl FnOnce(&mut Files)) -> AssetSet {
    let mut files = whole();
    edit(&mut files);
    let root = on_disk(name, &files);
    let set = AssetSet::load_what_works(&Folder::open(&root).unwrap());
    fs::remove_dir_all(&root).unwrap();
    set
}

fn told(notes: &[AssetError], words: &[&str]) {
    let found = notes.iter().map(ToString::to_string);
    let found: Vec<String> = found.collect();
    let all = |note: &String| words.iter().all(|word| note.contains(word));
    assert!(found.iter().any(all), "{words:?}: {found:?}");
}

#[test]
fn one_bad_file_never_takes_the_others_down() {
    let bad: [(&str, &str, Edit); 9] = [
        ("manifest.json", "is not valid JSON", |files| {
            files.insert(path("manifest.json"), b"{".to_vec());
        }),
        ("meshes/cube.glb", "is not a GLB", |files| {
            files.insert(path("meshes/cube.glb"), b"nonsense".to_vec());
        }),
        ("meshes/new.glb", "is not a GLB", |files| {
            files.insert(path("meshes/new.glb"), b"nonsense".to_vec());
        }),
        ("textures/stone.png", "is not a PNG", |files| {
            files.insert(path("textures/stone.png"), b"nonsense".to_vec());
        }),
        ("textures/materials.json", "is not valid JSON", |files| {
            files.insert(path("textures/materials.json"), b"{".to_vec());
        }),
        ("normals/stone.png", "is not a PNG", |files| {
            files.insert(path("normals/stone.png"), b"nonsense".to_vec());
        }),
        ("gobos/blink_1.png", "is not a PNG", |files| {
            files.insert(path("gobos/blink_1.png"), b"nonsense".to_vec());
        }),
        ("audio/hit.wav", "is not a WAV", |files| {
            files.insert(path("audio/hit.wav"), b"nonsense".to_vec());
        }),
        ("audio/hit.wav", "does not exist", |files| {
            files.remove(&path("audio/hit.wav"));
        }),
    ];
    for (at, (file, reason, edit)) in bad.into_iter().enumerate() {
        let set = forgiven(&format!("forgiven-{at}"), edit);
        assert_eq!(set.faults.len(), 1, "{file}: {:?}", set.faults);
        told(&set.faults, &[file, reason]);
        assert!(set.mesh("cube").is_ok(), "{file}");
        let cube = AssetPath::new("meshes/cube.glb").unwrap();
        assert!(set.mesh_in(&cube).is_ok(), "{file}");
        assert!(set.texture("stone").is_ok(), "{file}");
        let sound = set.sound_source("hit", Pick::default()).unwrap();
        assert!(sound.pcm(0).is_some_and(|(samples, _)| !samples.is_empty()));
        let is_stand_in = set.mesh("cube").unwrap().name == "placeholder";
        assert_eq!(is_stand_in, file == "meshes/cube.glb", "{file}");
    }
}

#[test]
fn a_whole_folder_loads_the_same_whether_forgiving_or_strict() {
    let root = on_disk("same", &whole());
    let strict = AssetSet::from_folder(&root).unwrap();
    assert_eq!(
        strict,
        AssetSet::load_what_works(&Folder::open(&root).unwrap())
    );
    assert_eq!(strict.warnings().count(), 0);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_material_file_decides_and_one_with_a_mistake_is_named_and_left_out() {
    let mut files = whole();
    let stone = files[&path("textures/stone.png")].clone();
    files.insert(path("textures/stone#surface.png"), stone);
    let polished = r#"{"format": "tickora-material", "version": 0, "metal": 1, "rough": 0.25,
        "glow_picture": "textures/gone.png"}"#;
    files.insert(path("materials/stone.material.json"), polished.into());
    files.insert(path("materials/wet.material.json"), b"{".to_vec());
    let root = on_disk("material-files", &files);
    let set = AssetSet::load_what_works(&Folder::open(&root).unwrap());
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(
        set.material("stone").unwrap(),
        &Material::surface(1.0, 0.25)
    );
    assert_eq!(set.material("wet").unwrap().specular, [0.1, 0.2, 0.3]);
    assert!(set.texture("stone#surface").is_ok());
    assert_eq!(set.faults.len(), 2, "{:?}", set.faults);
    told(
        &set.faults,
        &["textures/gone.png", "materials/stone.material.json"],
    );
    told(
        &set.faults,
        &["materials/wet.material.json", "not readable JSON"],
    );
}

fn with_layers(names: &str) -> AssetSet {
    let mut files = whole();
    let stone = files[&path("textures/stone.png")].clone();
    files.insert(path("textures/dust.png"), stone.clone());
    files.insert(path("textures/rough.png"), stone.clone());
    files.insert(path("normals/broken.png"), stone);
    for (name, text) in [
        (
            "stone",
            format!(r#""drawn": "layers", "smoothness": 0.5, "layers": {names}"#),
        ),
        (
            "broken",
            r#""rough": 0.5, "surface_picture": "textures/rough.png""#.to_string(),
        ),
        (
            "again",
            r#""drawn": "layers", "layers": ["broken", "dust", "broken"]"#.to_string(),
        ),
    ] {
        let text = format!(r#"{{"format": "tickora-material", "version": 0, {text}}}"#);
        files.insert(
            path(&format!("materials/{name}.material.json")),
            text.into(),
        );
    }
    let root = on_disk(&format!("layers-{}", names.len()), &files);
    let set = AssetSet::load_what_works(&Folder::open(&root).unwrap());
    fs::remove_dir_all(&root).unwrap();
    set
}

#[test]
fn a_material_of_layers_brings_the_pictures_and_numbers_of_its_three_materials() {
    let set = with_layers(r#"["broken", "dust", "broken"]"#);
    assert_eq!(set.faults, Vec::new());
    let mixing = set.material("stone").unwrap();
    assert_eq!((mixing.drawn, mixing.smoothness), (Drawn::Layers, 0.5));
    assert_eq!(set.material("stone#layer1").unwrap().rough, 0.5);
    assert_eq!(set.material("stone#layer3").unwrap().rough, 0.5);
    let dust = set.texture("dust").unwrap();
    assert!(Arc::ptr_eq(
        &set.texture("stone#layer2").unwrap().image,
        &dust.image
    ));
    for picture in [
        "stone#layer1#surface",
        "stone#layer1#bumps",
        "stone#layer3#bumps",
    ] {
        assert!(set.texture(picture).is_ok(), "{picture}");
    }
    assert!(set.texture("stone#layer2#bumps").is_err());
    told(
        &set.dropped,
        &["cube.glb", "no colour painted", "\"stone\""],
    );
    let set = set.with_normal_maps();
    let cube = set.mesh("cube").unwrap();
    let stone = cube.primitives.iter().find(|part| part.material == "stone");
    assert!(stone.unwrap().normal_map.is_some());
}

#[test]
fn a_layer_that_is_not_there_is_named_and_another_layer_stands_in() {
    let set = with_layers(r#"["gone", "again", "broken"]"#);
    assert_eq!(set.faults.len(), 2, "{:?}", set.faults);
    told(
        &set.faults,
        &[
            "materials/stone.material.json",
            "its layer 1 is the material \"gone\", which does not exist",
            "\"broken\" is shown in its place",
        ],
    );
    told(
        &set.faults,
        &["layer 2", "\"again\"", "made of layers itself"],
    );
    assert_eq!(set.material("stone#layer1").unwrap().rough, 0.5);
    let none = with_layers(r#"["gone", "gone", "gone!"]"#);
    told(&none.faults, &["that part is drawn white"]);
}

#[test]
fn files_that_no_list_names_are_found_in_folders_and_packs() {
    let mut files = whole();
    let cube = files[&path("meshes/cube.glb")].clone();
    let stone = files[&path("textures/stone.png")].clone();
    let hit = files[&path("audio/hit.wav")].clone();
    for table in [
        "manifest.json",
        "textures/materials.json",
        "audio/manifest.json",
    ] {
        files.remove(&path(table));
    }
    for (file, bytes) in [
        ("meshes/lamps/Old Lamp (1).GLB", &cube),
        ("meshes/a/scene.glb", &cube),
        ("meshes/b/scene.glb", &cube),
        ("textures/wood.png", &stone),
        ("audio/music/theme.wav", &hit),
        ("audio/step_1.wav", &hit),
        ("audio/step_2.wav", &hit),
    ] {
        files.insert(path(file), bytes.clone());
    }
    let root = on_disk("found", &files);
    let set = AssetSet::load_what_works(&Folder::open(&root).unwrap());
    fs::remove_dir_all(&root).unwrap();
    assert_eq!(set.warnings().collect::<Vec<_>>(), Vec::<String>::new());
    let names: Vec<&str> = set.meshes.keys().map(String::as_str).collect();
    assert_eq!(names, ["Old Lamp (1)", "b/scene", "cube", "scene"]);
    let lamp = AssetPath::new("meshes/lamps/Old Lamp (1).GLB").unwrap();
    assert_eq!(set.mesh_in(&lamp).unwrap().triangle_count(), 12);
    assert!(set.texture("wood").is_ok() && set.texture("stone").is_ok());
    assert_eq!(set.recordings("theme").unwrap().len(), 1);
    assert_eq!(set.recordings("step").unwrap().len(), 2);
    files.insert(path("manifest.json"), b"{}".to_vec());
    assert_eq!(from_pack(&files).unwrap(), set);
}

#[test]
fn a_file_saved_in_another_format_takes_the_place_of_the_listed_one() {
    let set = forgiven("instead", |files| {
        files.remove(&path("audio/hit.wav"));
        let flac = include_bytes!("../../tickora-audio/tests/files/two_tones.flac");
        files.insert(path("audio/hit.flac"), flac.to_vec());
    });
    told(&set.dropped, &["audio/hit.wav", "audio/hit.flac is used"]);
    assert!(set.faults.is_empty() && set.sounds.len() == 1);
    let sound = set.sound_source("hit", Pick::default()).unwrap();
    assert!(matches!(
        sound,
        tickora_audio::Source::Stereo { rate: 48_000, .. }
    ));
}

#[test]
fn a_model_of_a_kind_that_is_not_read_is_named_with_the_way_out() {
    let set = forgiven("unread", |files| {
        files.insert(path("meshes/chair.fbx"), b"Kaydara".to_vec());
        files.insert(path("audio/song.m4a"), b"ftyp".to_vec());
    });
    told(&set.dropped, &["meshes/chair.fbx", "save it as GLB"]);
    told(&set.dropped, &["audio/song.m4a", "MP3 or FLAC"]);
}

#[test]
fn a_changed_model_is_used_even_when_the_list_describes_the_old_one() {
    let set = forgiven("changed", |files| manifest("12}", "13}")(files));
    told(&set.dropped, &["meshes/cube.glb", "lists 13"]);
    assert_eq!(set.mesh("cube").unwrap().triangle_count(), 12);
}

fn dressed(picture: &str) -> Vec<u8> {
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"TEXCOORD_0":1}},"material":0}}]}}],
        "materials":[{{"name":"Material","pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}],
        "textures":[{{"source":0}}],"images":[{{"uri":"{picture}"}}],
        "buffers":[{{"uri":"triangle.bin","byteLength":60}}],
        "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":24}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}},
        {{"bufferView":1,"componentType":5126,"count":3,"type":"VEC2"}}]}}"#
    )
    .into_bytes()
}

#[test]
fn two_models_with_a_material_of_one_name_keep_their_own_pictures() {
    let corners: [f32; 15] = [
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0,
    ];
    let set = forgiven("same_name", |files| {
        let bytes = corners.into_iter().flat_map(f32::to_le_bytes).collect();
        files.insert(path("meshes/triangle.bin"), bytes);
        for (model, picture) in [
            ("one", "render_fixtures/textures/checker.png"),
            ("two", "lighting/gobos/flicker_0.png"),
        ] {
            let name = format!("{model}.png");
            files.insert(path(&format!("meshes/{model}.gltf")), dressed(&name));
            files.insert(path(&format!("meshes/{name}")), generated(picture));
        }
    });
    let picture = |model: &str| {
        let mesh = set.mesh(model).unwrap();
        set.texture(&mesh.primitives[0].material)
            .unwrap()
            .image
            .clone()
    };
    assert_eq!(set.faults, []);
    assert_ne!(picture("one"), picture("two"));
}

fn material_of(members: &str) -> Vec<u8> {
    format!(r#"{{"format": "tickora-material", "version": 0, {members}}}"#).into_bytes()
}

#[test]
fn materials_that_name_one_picture_share_it_whatever_they_use_it_for() {
    let mut files = whole();
    let stone = files[&path("textures/stone.png")].clone();
    files.insert(path("textures/copy.png"), stone);
    for (name, members) in [
        (
            "red",
            r#""color": [1, 0, 0], "color_picture": "textures/stone.png""#,
        ),
        (
            "blue",
            r#""color": [0, 0, 1], "color_picture": "textures/stone.png""#,
        ),
        (
            "lit",
            r#""rough": 1, "glow_picture": "textures/copy.png", "surface_picture": "textures/stone.png""#,
        ),
    ] {
        let file = format!("materials/{name}.material.json");
        files.insert(path(&file), material_of(members));
    }
    let root = on_disk("shared", &files);
    let load = || AssetSet::load_what_works(&Folder::open(&root).unwrap());
    let users = ["stone", "blue", "lit#glow", "lit#surface"];
    let same = |set: &AssetSet| {
        assert_eq!(set.warnings().collect::<Vec<_>>(), Vec::<String>::new());
        let red = set.texture("red").unwrap().image.clone();
        for user in users {
            assert!(
                Arc::ptr_eq(&red, &set.texture(user).unwrap().image),
                "{user}"
            );
        }
        red
    };
    let set = load();
    let before = same(&set);
    assert_eq!(set.material("red").unwrap().color, [1.0, 0.0, 0.0]);
    assert_eq!(set.material("blue").unwrap().color, [0.0, 0.0, 1.0]);
    let changed = Image::new(1, 1, vec![9, 8, 7, 255]).unwrap();
    for file in ["textures/stone.png", "textures/copy.png"] {
        fs::write(root.join(file), changed.to_png().unwrap()).unwrap();
    }
    let after = same(&load());
    fs::remove_dir_all(&root).unwrap();
    assert_ne!(before, after);
    assert_eq!(*after, changed);
}

#[test]
fn a_picture_that_cannot_be_used_is_told_once_and_harms_only_its_users() {
    let set = forgiven("told-once", |files| {
        files.insert(path("textures/broken.png"), b"nonsense".to_vec());
        for (name, picture) in [
            ("a", "gone"),
            ("b", "gone"),
            ("c", "broken"),
            ("d", "broken"),
            ("e", "stone"),
        ] {
            let members = format!(r#""color_picture": "textures/{picture}.png""#);
            let file = format!("materials/{name}.material.json");
            files.insert(path(&file), material_of(&members));
        }
    });
    assert_eq!(set.faults.len(), 2, "{:?}", set.faults);
    told(
        &set.faults,
        &[
            "textures/gone.png",
            "materials/a.material",
            "materials/b.material",
        ],
    );
    told(
        &set.faults,
        &[
            "textures/broken.png",
            "materials/c.material",
            "materials/d.material",
        ],
    );
    for name in ["a", "b", "c", "d"] {
        assert!(set.texture(name).is_err() && set.material(name).is_ok());
    }
    let stone = &set.texture("stone").unwrap().image;
    assert!(Arc::ptr_eq(stone, &set.texture("e").unwrap().image));
}

#[test]
fn a_height_picture_reaches_its_material_and_the_layers_that_use_it() {
    let mut files = whole();
    let stone = files[&path("textures/stone.png")].clone();
    files.insert(path("heights/stone.png"), stone);
    let even = Image::new(2, 2, vec![90; 16]).unwrap().to_png().unwrap();
    files.insert(path("heights/even.png"), even);
    let wasted = r#""rough": 1, "bumps_picture": "textures/stone.png", "height_picture": "heights/even.png""#;
    files.insert(path("materials/wasted.material.json"), material_of(wasted));
    let raised = r#""rough": 1, "bumps_picture": "textures/stone.png", "height_picture": "heights/stone.png", "depth": 2"#;
    files.insert(path("materials/raised.material.json"), material_of(raised));
    let mixed = r#""drawn": "layers", "layers": ["raised", "stone", "raised"]"#;
    files.insert(path("materials/mixed.material.json"), material_of(mixed));
    let root = on_disk("heights", &files);
    let set = AssetSet::load_what_works(&Folder::open(&root).unwrap());
    fs::remove_dir_all(&root).unwrap();
    for name in ["raised", "mixed#layer1", "mixed#layer3"] {
        assert!(set.texture(&format!("{name}#height")).is_ok(), "{name}");
        assert_eq!(set.material(name).unwrap().depth, 2.0, "{name}");
    }
    assert!(set.texture("mixed#layer2#height").is_err());
    let warnings: Vec<String> = set.warnings().map(|one| one.to_string()).collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("one height everywhere"),
        "{warnings:?}"
    );
}
