use std::path::PathBuf;
use std::sync::LazyLock;

use tickora_assets::AssetSet;

pub static ASSETS: LazyLock<AssetSet> = LazyLock::new(|| {
    AssetSet::from_folder(folder())
        .unwrap_or_else(|error| panic!("{error}"))
        .with_normal_maps()
});

pub fn folder() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|program| Some(program.parent()?.join("assets")))
        .filter(|beside| beside.is_dir())
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets"))
}
