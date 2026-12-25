#[allow(dead_code)]
mod common;

use std::path::Path;

use common::Folder;
use eframe::App;
use egui::accesskit::Role;
use egui::{Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tickora_editor::SMALLEST_WINDOW;
use tickora_editor::app::EditorApp;
use tickora_editor::layout::{Layout, LayoutFile};
use tickora_editor::panel::Panel;

const LONG_ENOUGH_TO_SAVE: usize = 90;

fn window(file: LayoutFile) -> Harness<'static, EditorApp> {
    let mut harness = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_accessibility_check(false)
        .with_step_dt(1.0 / 60.0)
        .build_eframe(|creation| EditorApp::new(&creation.egui_ctx, file));
    harness.run_steps(4);
    harness
}

fn opened(path: &Path) -> Harness<'static, EditorApp> {
    window(LayoutFile::open(path))
}

fn tab(harness: &Harness<'static, EditorApp>, panel: Panel) -> Rect {
    harness
        .get_by_role_and_label(Role::Tab, panel.name())
        .rect()
}

fn body(harness: &Harness<'static, EditorApp>, panel: Panel) -> Rect {
    harness.get_by_label(panel.empty_text()).rect()
}

fn places(harness: &Harness<'static, EditorApp>) -> Vec<(Panel, Rect)> {
    Panel::ALL
        .into_iter()
        .filter(|panel| harness.state().is_open(*panel))
        .map(|panel| (panel, tab(harness, panel)))
        .collect()
}

fn drag(harness: &mut Harness<'static, EditorApp>, from: egui::Pos2, to: egui::Pos2) {
    harness.hover_at(from);
    harness.run_steps(2);
    harness.drag_at(from);
    harness.run_steps(2);
    for part in 1..=8 {
        harness.hover_at(from.lerp(to, part as f32 / 8.0));
        harness.run_steps(2);
    }
    harness.run_steps(30);
    harness.drop_at(to);
    harness.run_steps(4);
}

fn choose_in_window_menu(harness: &mut Harness<'static, EditorApp>, name: &str, role: Role) {
    harness.get_by_label("Window").click();
    harness.run_steps(4);
    harness.get_by_role_and_label(role, name).click();
    harness.run_steps(4);
}

#[test]
fn every_panel_is_found_by_name_in_its_place() {
    let harness = window(LayoutFile::none());
    for panel in Panel::ALL {
        assert!(tab(&harness, panel).is_positive(), "{}", panel.name());
        assert!(body(&harness, panel).is_positive(), "{}", panel.name());
    }
    let toolbar = harness
        .get_by_role_and_label(Role::Toolbar, "Toolbar")
        .rect();
    let [view, outliner, details, files, terminal] = Panel::ALL.map(|panel| tab(&harness, panel));
    assert!(toolbar.bottom() <= view.top() && toolbar.width() > 1900.0);
    assert!(view.left() < 10.0 && outliner.left() > 1920.0 * 0.75);
    assert!(details.top() > outliner.bottom() && details.left() == outliner.left());
    assert!(files.top() > 1080.0 * 0.6 && files.left() < 10.0);
    assert!(terminal.top() == view.top() && terminal.left() > files.right());
}

#[test]
fn a_panel_that_was_closed_comes_back_to_its_place() {
    let mut harness = window(LayoutFile::none());
    for panel in [Panel::Terminal, Panel::ContentBrowser] {
        choose_in_window_menu(&mut harness, panel.name(), Role::CheckBox);
        assert_ne!(harness.state().layout(), Layout::default());
        choose_in_window_menu(&mut harness, panel.name(), Role::CheckBox);
        assert_eq!(harness.state().layout(), Layout::default());
    }
}

#[test]
fn buttons_that_do_nothing_yet_cannot_be_pressed() {
    let harness = window(LayoutFile::none());
    for name in ["Save", "Undo", "Redo", "Play", "Stop"] {
        let button = harness.get_by_role_and_label(Role::Button, name);
        assert!(button.accesskit_node().is_disabled(), "{name}");
    }
}

#[test]
fn closing_and_opening_gives_the_same_layout() {
    let folder = Folder::new("same");
    let file = folder.file("new/editor-layout.json");
    let mut first = opened(&file);
    first.run_steps(LONG_ENOUGH_TO_SAVE);
    assert!(!file.exists(), "an untouched layout was written");

    let seam = pos2(tab(&first, Panel::Outliner).left() - 1.5, 300.0);
    drag(&mut first, seam, seam - vec2(200.0, 0.0));
    let moved = tab(&first, Panel::Outliner).left() - (seam.x + 1.5);
    assert!((moved + 200.0).abs() < 8.0, "the seam moved by {moved}");
    choose_in_window_menu(&mut first, Panel::Terminal.name(), Role::CheckBox);
    let onto_the_outliner = tab(&first, Panel::Outliner).center();
    let details = tab(&first, Panel::Details).left_center() + vec2(20.0, 0.0);
    drag(&mut first, details, onto_the_outliner);
    assert_eq!(
        tab(&first, Panel::Details).top(),
        tab(&first, Panel::Outliner).top()
    );
    assert_ne!(first.state().layout(), Layout::default());
    first.run_steps(LONG_ENOUGH_TO_SAVE);

    let second = opened(&file);
    assert_eq!(second.state().layout(), first.state().layout());
    assert_eq!(places(&second), places(&first));
    assert_eq!(places(&second).len(), 4);
    assert!(
        second
            .query_by_label(Panel::Terminal.empty_text())
            .is_none()
    );
}

#[test]
fn leaving_right_after_a_change_keeps_it() {
    let folder = Folder::new("leaving");
    let file = folder.file("editor-layout.json");
    let mut first = opened(&file);
    choose_in_window_menu(&mut first, Panel::Outliner.name(), Role::CheckBox);
    assert!(!file.exists());
    first.state_mut().on_exit();
    assert!(!opened(&file).state().is_open(Panel::Outliner));
}

#[test]
fn a_panel_pulled_out_stays_where_it_was_put_however_often_it_is_opened() {
    let folder = Folder::new("floating");
    let file = folder.file("editor-layout.json");
    let mut first = opened(&file);
    let layout = Layout::read(
        r#"{"format": "tickora-layout 0",
            "docked": {"panels": ["viewport"], "shown": "viewport"},
            "floating": [{"at": [700, 300], "size": [420, 360],
                          "area": {"panels": ["details", "outliner"], "shown": "outliner"}}]}"#,
    )
    .unwrap();
    std::fs::write(&file, layout.write()).unwrap();
    first = {
        drop(first);
        opened(&file)
    };
    let place = tab(&first, Panel::Details);
    assert!(
        Rect::from_min_size(pos2(700.0, 300.0), vec2(420.0, 60.0)).contains_rect(place),
        "{place:?}"
    );
    first.run_steps(LONG_ENOUGH_TO_SAVE);
    let (kept, shown) = (first.state().layout(), places(&first));
    drop(first);
    for time in 0..5 {
        let mut again = opened(&file);
        assert_eq!(places(&again), shown, "opening {time}");
        again.run_steps(LONG_ENOUGH_TO_SAVE);
        assert_eq!(again.state().layout(), kept, "opening {time}");
        again.state_mut().on_exit();
    }
}

#[test]
fn a_panel_pulled_out_and_moved_by_hand_is_found_there_again() {
    let folder = Folder::new("ejected");
    let file = folder.file("editor-layout.json");
    let mut first = opened(&file);
    first
        .get_by_role_and_label(Role::Tab, Panel::Terminal.name())
        .click_secondary();
    first.run_steps(4);
    first.get_by_label("Eject").click();
    first.run_steps(30);
    let before = tab(&first, Panel::Terminal);
    let grip = before.right_center() + vec2(60.0, 0.0);
    drag(&mut first, grip, grip + vec2(-150.0, 120.0));
    let after = tab(&first, Panel::Terminal);
    let moved = after.min - before.min;
    assert!(
        (moved - vec2(-150.0, 120.0)).length() < 8.0,
        "{before:?} {after:?}"
    );
    assert_eq!(first.state().layout().floating.len(), 1);
    first.run_steps(LONG_ENOUGH_TO_SAVE);
    let second = opened(&file);
    assert_eq!(places(&second), places(&first));
    assert_eq!(second.state().layout(), first.state().layout());
}

#[test]
fn every_panel_can_be_closed_and_opened_again() {
    let mut harness = window(LayoutFile::none());
    for panel in Panel::ALL {
        choose_in_window_menu(&mut harness, panel.name(), Role::CheckBox);
        assert!(!harness.state().is_open(panel));
    }
    assert!(places(&harness).is_empty());
    for panel in Panel::ALL {
        choose_in_window_menu(&mut harness, panel.name(), Role::CheckBox);
        assert!(body(&harness, panel).is_positive(), "{}", panel.name());
    }
    choose_in_window_menu(&mut harness, "Reset Layout", Role::Button);
    assert_eq!(harness.state().layout(), Layout::default());
}

#[test]
fn a_layout_that_cannot_be_read_is_told_and_the_editor_still_opens() {
    let folder = Folder::new("unreadable");
    let file = folder.file("editor-layout.json");
    std::fs::write(&file, "{\"format\": \"tickora-layout 9\"}").unwrap();
    let harness = opened(&file);
    assert_eq!(harness.state().layout(), Layout::default());
    harness.get_by_label_contains("was not used");
}

#[test]
fn a_layout_that_cannot_be_saved_is_told() {
    let folder = Folder::new("unsaved");
    let mut harness = opened(folder.path());
    harness.get_by_label_contains("was not used");
    choose_in_window_menu(&mut harness, Panel::Terminal.name(), Role::CheckBox);
    harness.run_steps(LONG_ENOUGH_TO_SAVE);
    harness.get_by_label_contains("is not saved");
    let left = std::fs::read_dir(folder.path()).unwrap().count();
    assert_eq!(left, 0, "a half written file was left");
}

#[test]
fn every_tool_can_be_reached_in_the_smallest_window() {
    for [width, height] in [SMALLEST_WINDOW, [900.0, 600.0], [1920.0, 1080.0]] {
        let mut harness = window(LayoutFile::none());
        harness.set_size(vec2(width, height));
        harness.run_steps(4);
        let toolbar = harness
            .get_by_role_and_label(Role::Toolbar, "Toolbar")
            .rect();
        let names = [
            "Save",
            "Undo",
            "Redo",
            "Move",
            "Turn",
            "Size",
            "World",
            "Lit",
            "Grid",
            "Icons",
            "Play",
            "Stop",
            "Move in steps",
            "Turn in steps",
            "Size in steps",
        ];
        let mut places: Vec<Rect> = names
            .iter()
            .map(|name| harness.get_by_role_and_label(Role::Button, name).rect())
            .collect();
        let boxes = harness.get_all_by_role(Role::ComboBox);
        let boxes: Vec<Rect> = boxes.map(|it| it.rect()).collect();
        assert_eq!(boxes.len(), 3);
        places.extend(boxes);
        let inside = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height)).intersect(toolbar);
        for (at, place) in places.iter().enumerate() {
            assert!(inside.contains_rect(*place), "{width}: {at} at {place:?}");
            let others = places[..at].iter();
            assert!(
                others
                    .clone()
                    .all(|other| !other.shrink(1.0).intersects(*place))
            );
        }
        assert_eq!(toolbar.height() > 41.0, width < 700.0);
    }
}
