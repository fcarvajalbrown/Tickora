use std::path::PathBuf;
use std::sync::LazyLock;

use starter_game::level::home;
use tickora_app::Place;

static FOLDER: LazyLock<PathBuf> = LazyLock::new(|| home().join("tests/letters"));

pub fn the_old_cellar() -> Place<'static> {
    Place {
        project: Some(FOLDER.as_path()),
        start: None,
    }
}
