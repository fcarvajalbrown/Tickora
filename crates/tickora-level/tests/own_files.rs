use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tickora_level::{Lens, LevelView, NOTHING_ADDED, ProjectAssets, Source};
use tickora_project::{Kinds, Level};
use tickora_render::{PerspectiveCamera, Rotator};

const LEVEL: &str = r#"{
    "format": "tickora-level 0",
    "objects": [
        {"id": "mesh-good", "kind": "mesh", "at": [300, -100, 0], "set": {"mesh": "meshes/crates.glb"}},
        {"id": "mesh-bad", "kind": "mesh", "at": [300, 100, 0], "set": {"mesh": "meshes/rigged.glb"}},
        {"id": "mesh-gltf", "kind": "mesh", "at": [600, 0, 0], "set": {"mesh": "meshes/own/lamp.gltf"}}
    ]
}"#;
const LAMP: &str = r#"{"asset": {"version": "2.0"}, "scenes": [{"nodes": []}]}"#;

fn project(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    let meshes = root.join("assets/meshes");
    fs::create_dir_all(meshes.join("own")).unwrap();
    let starter = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter/assets");
    fs::copy(starter.join("meshes/crates.glb"), meshes.join("crates.glb")).unwrap();
    fs::write(meshes.join("rigged.glb"), b"broken").unwrap();
    fs::write(meshes.join("own/lamp.gltf"), LAMP).unwrap();
    root
}

#[test]
fn one_broken_model_leaves_the_others_in_view_and_a_placeholder_in_its_place() {
    let root = project("own-files");
    let mut assets = ProjectAssets::default();
    assets.refresh(&root);
    assert_eq!(assets.problem(), None);
    let warnings: Vec<String> = assets.warnings().collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("meshes/rigged.glb"), "{warnings:?}");

    let kinds = Kinds::engine();
    let level = Level::read(&kinds, LEVEL.as_bytes()).unwrap();
    let hidden = BTreeSet::new();
    let source = Source {
        level: &level,
        kinds: &kinds,
        assets: assets.set(),
        hidden: &hidden,
        added: &NOTHING_ADDED,
    };
    let camera = PerspectiveCamera::new([0.0, 0.0, 100.0], Rotator::default(), 90.0).unwrap();
    let view = LevelView::new(source, Lens::new(camera, 320, 180));
    let names: Vec<&str> = view
        .scene()
        .instances
        .iter()
        .map(|instance| instance.mesh.name.as_str())
        .collect();
    assert_eq!(names, ["placeholder", "crates"]);
    assert_eq!(view.warnings().len(), 1, "{:?}", view.warnings());
    fs::remove_dir_all(&root).unwrap();
}
