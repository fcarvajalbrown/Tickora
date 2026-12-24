use std::path::PathBuf;
use std::sync::LazyLock;

use tickora_assets::AssetSet;

pub static ASSETS: LazyLock<AssetSet> = LazyLock::new(|| {
    AssetSet::from_folder(folder())
        .unwrap_or_else(|error| panic!("{error}"))
        .with_normal_maps()
});

pub fn folder() -> PathBuf {
    let program = std::env::current_exe().ok();
    let beside_program = program.and_then(|file| Some(file.parent()?.to_path_buf()));
    let run_by_cargo = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    [beside_program, run_by_cargo]
        .into_iter()
        .flatten()
        .map(|folder| folder.join("assets"))
        .find(|assets| assets.is_dir())
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"))
}
