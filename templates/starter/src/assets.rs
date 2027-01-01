use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use tickora_app::report::tell;
use tickora_assets::{AssetPath, AssetSet, Folder};
use tickora_objects::ticks_of_seconds;

const INSIDE: [&str; 2] = ["manifest.json", "meshes"];

struct Worn {
    folder: PathBuf,
    assets: Arc<AssetSet>,
}

thread_local! {
    static WORN: RefCell<Option<Worn>> = const { RefCell::new(None) };
}

pub static ASSETS: LazyLock<Arc<AssetSet>> = LazyLock::new(|| {
    let folder = Folder::open(own_folder()).unwrap_or_else(|error| panic!("{error}"));
    let set = AssetSet::load_what_works(&folder).with_normal_maps();
    for warning in set.warnings() {
        tell(warning);
    }
    Arc::new(set)
});

pub fn wear(folder: &Path, assets: &Arc<AssetSet>) {
    WORN.replace(Some(Worn {
        folder: folder.to_path_buf(),
        assets: assets.clone(),
    }));
}

pub fn now() -> Arc<AssetSet> {
    WORN.with_borrow(|worn| worn.as_ref().map(|worn| worn.assets.clone()))
        .unwrap_or_else(|| ASSETS.clone())
}

pub fn folder() -> PathBuf {
    WORN.with_borrow(|worn| worn.as_ref().map(|worn| worn.folder.clone()))
        .unwrap_or_else(own_folder)
}

fn own_folder() -> PathBuf {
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

pub fn ticks_of_an_animation(assets: &AssetSet, file: &str, animation: &str) -> Option<u32> {
    let file = AssetPath::new(file).ok()?;
    ticks_of_seconds(assets.animation_seconds(&file, animation)?)
}

pub fn text_of_a_tree(file: &str) -> Option<String> {
    let file = AssetPath::new(file).ok()?;
    std::fs::read_to_string(folder().join(file.as_str())).ok()
}
