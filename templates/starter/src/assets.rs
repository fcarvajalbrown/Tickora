use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use tickora_assets::{AssetPath, AssetSet, Folder};
use tickora_objects::ticks_of_seconds;

const INSIDE: [&str; 2] = ["manifest.json", "meshes"];

pub static ASSETS: LazyLock<AssetSet> = LazyLock::new(|| {
    let folder = Folder::open(folder()).unwrap_or_else(|error| panic!("{error}"));
    let set = AssetSet::load_what_works(&folder).with_normal_maps();
    for warning in set.warnings() {
        eprintln!("{warning}");
    }
    set
});

pub fn folder() -> PathBuf {
    find().unwrap_or_else(|| {
        panic!(
            "The folder \"assets\" is missing. It belongs beside {}. Bring it back, or unpack the game again.",
            program().display()
        )
    })
}

fn program() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

pub fn find() -> Option<PathBuf> {
    let run_by_cargo = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let program = program();
    let around_the_program = program.ancestors().skip(1).map(Path::to_path_buf);
    let beside_the_program = around_the_program.clone().take(1);
    beside_the_program
        .chain(run_by_cargo)
        .chain(around_the_program)
        .map(|folder| folder.join("assets"))
        .find(|assets| INSIDE.iter().any(|inside| assets.join(inside).exists()))
}

pub fn ticks_of_an_animation(file: &str, animation: &str) -> Option<u32> {
    let file = AssetPath::new(file).ok()?;
    ticks_of_seconds(ASSETS.animation_seconds(&file, animation)?)
}

pub fn text_of_a_tree(file: &str) -> Option<String> {
    let file = AssetPath::new(file).ok()?;
    std::fs::read_to_string(folder().join(file.as_str())).ok()
}
