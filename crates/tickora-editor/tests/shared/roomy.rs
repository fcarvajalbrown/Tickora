use tickora_editor::layout::{Area, Layout, LayoutFile, Split, WindowPlace};
use tickora_editor::panel::Panel;

pub fn layout() -> LayoutFile {
    let lower = Area::split(
        Split::SideBySide,
        0.55,
        Area::tabs(&[Panel::ContentBrowser]),
        Area::tabs(&[Panel::Terminal]),
    );
    let view = Area::tabs(&[Panel::Viewport]);
    let left = Area::split(Split::Stacked, 0.7, view, lower);
    let right = Area::split(
        Split::Stacked,
        0.45,
        Area::tabs(&[Panel::Outliner]),
        Area::tabs(&[Panel::Details]),
    );
    let docked = Area::split(Split::SideBySide, 0.8, left, right);
    LayoutFile::of(Layout::new(
        WindowPlace::default(),
        Some(docked),
        Vec::new(),
    ))
}
