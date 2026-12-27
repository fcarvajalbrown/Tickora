use std::collections::BTreeSet;

use tickora_app::bindings::Act;
use tickora_app::screens::Look;
use tickora_app::settings::{Field, ViewWidths};

use crate::game::Key;
use crate::look::FIELD_OF_VIEW;

pub const LOOK: Look = Look::PLAIN;

pub const SETTINGS: &[Field] = &[
    Field::Volume,
    Field::Brightness,
    Field::ViewWidth,
    Field::Fullscreen,
    Field::VSync,
    Field::FrameLimit,
    Field::Sensitivity,
    Field::InvertY,
    Field::HeadMovement,
    Field::ColourBlind,
    Field::Subtitles,
    Field::TextSize,
    Field::Language,
];

pub const A_WAY_OUT: &str = "Get out through the hatch.";
pub const A_CREATURE: &str = "It can hear you.";
pub const SAVED: &str = "Saved.";
pub const SAVING: &str = "Saving...";
pub const FROM_BEFORE_A_CHANGE: &str =
    "This save is from before the level or the game was changed, so it cannot be loaded.";
pub const LOADING: &str = "Loading";
pub const ESCAPED: &str = "You are out.";
pub const CAUGHT: &str = "It found you.";
pub const TO_START_AGAIN: &str = "{1} to start again";
pub const FOR_THE_MENU: &str = "{1} for the menu";

const WORDS: [&str; 13] = [
    A_WAY_OUT,
    A_CREATURE,
    SAVED,
    SAVING,
    FROM_BEFORE_A_CHANGE,
    LOADING,
    ESCAPED,
    CAUGHT,
    TO_START_AGAIN,
    FOR_THE_MENU,
    "Not saved: {1}",
    "climb out",
    "something is in the doorway",
];

pub fn words() -> BTreeSet<String> {
    let keys = Key::ALL.iter().map(|key| key.label());
    let layouts = Key::LAYOUTS.iter().map(|(name, _)| *name);
    let engine = tickora_app::words::SHOWN.iter().copied();
    let objects = tickora_objects::SHOWN.iter().copied();
    let all = WORDS.into_iter().chain(keys).chain(layouts);
    all.chain(engine)
        .chain(objects)
        .map(str::to_string)
        .collect()
}

pub const VIEW_WIDTHS: ViewWidths = ViewWidths {
    least: 60,
    usual: FIELD_OF_VIEW as i32,
    most: 100,
};
