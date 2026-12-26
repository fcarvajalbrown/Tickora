use tickora_app::screens::Look;
use tickora_app::settings::{Field, ViewWidths};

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
];

pub const VIEW_WIDTHS: ViewWidths = ViewWidths {
    least: 60,
    usual: FIELD_OF_VIEW as i32,
    most: 100,
};
