use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use tickora_assets::AssetSet;

const LIST: &str = "manifest.json";

pub static ASSETS: LazyLock<AssetSet> = LazyLock::new(|| {
    AssetSet::from_folder(folder())
        .unwrap_or_else(|error| panic!("{error}"))
        .with_normal_maps()
});

pub fn folder() -> PathBuf {
    let run_by_cargo = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let program = std::env::current_exe().unwrap_or_default();
    let around_the_program = program.ancestors().skip(1).map(Path::to_path_buf);
    let beside_the_program = around_the_program.clone().take(1);
    beside_the_program
        .chain(run_by_cargo)
        .chain(around_the_program)
        .map(|folder| folder.join("assets"))
        .find(|assets| assets.join(LIST).is_file())
        .unwrap_or_else(|| {
            panic!(
                "The folder \"assets\" is missing. It belongs beside {}. Unpack the whole game again.",
                program.display()
            )
        })
}
