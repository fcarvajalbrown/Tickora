use egui::Context;
use tickora_core::rng::Rng;
use tickora_editor::app::EditorApp;
use tickora_editor::layout::{Area, Floating, Layout, LayoutFile, Split, WindowPlace};
use tickora_editor::panel::Panel;

const LAYOUTS: usize = 2000;

fn below(rng: &mut Rng, limit: usize) -> usize {
    rng.below(limit as u32) as usize
}

fn random_area(rng: &mut Rng, panels: &[Panel]) -> Area {
    if panels.len() == 1 || below(rng, 3) == 0 {
        return Area::Tabs {
            panels: panels.to_vec(),
            shown: Some(panels[below(rng, panels.len())]),
        };
    }
    let (first, second) = panels.split_at(1 + below(rng, panels.len() - 1));
    let split = [Split::SideBySide, Split::Stacked][below(rng, 2)];
    let share = (500 + below(rng, 9000)) as f32 / 10_000.0;
    let first = random_area(rng, first);
    Area::split(split, share, first, random_area(rng, second))
}

fn random_layout(rng: &mut Rng) -> Layout {
    let mut panels = Panel::ALL.to_vec();
    for place in (1..panels.len()).rev() {
        panels.swap(place, below(rng, place + 1));
    }
    panels.truncate(below(rng, panels.len() + 1));
    let docked = below(rng, panels.len() + 1);
    let (docked, mut rest) = panels.split_at(docked);
    let mut floating = Vec::new();
    while !rest.is_empty() {
        let (here, later) = rest.split_at(1 + below(rng, rest.len()));
        floating.push(Floating {
            at: [below(rng, 900) as f32, below(rng, 600) as f32],
            size: [
                (100 + below(rng, 900)) as f32,
                (100 + below(rng, 600)) as f32,
            ],
            area: random_area(rng, here),
        });
        rest = later;
    }
    let window = WindowPlace {
        size: [
            (200 + below(rng, 3000)) as f32,
            (200 + below(rng, 2000)) as f32,
        ],
        maximized: below(rng, 2) == 0,
    };
    let docked = (!docked.is_empty()).then(|| random_area(rng, docked));
    Layout::new(window, docked, floating)
}

#[test]
fn random_layouts_come_back_from_their_text_and_from_the_window() {
    let mut rng = Rng::from_seed(6);
    let context = Context::default();
    let folder = std::env::temp_dir().join(format!("tickora-layouts-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("layout.json");
    for number in 0..LAYOUTS {
        let layout = random_layout(&mut rng);
        let text = layout.write();
        assert_eq!(
            Layout::read(&text).as_ref(),
            Ok(&layout),
            "{number}: {text}"
        );
        std::fs::write(&file, &text).unwrap();
        let app = EditorApp::new(&context, LayoutFile::open(&file));
        let shown = app.layout();
        assert_eq!(shown.docked, layout.docked, "{number}: {text}");
        assert_eq!(shown.window, layout.window, "{number}: {text}");
        let areas = |layout: &Layout| -> Vec<Area> {
            layout.floating.iter().map(|one| one.area.clone()).collect()
        };
        assert_eq!(areas(&shown), areas(&layout), "{number}: {text}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_layout_from_a_newer_editor_loses_only_what_is_unknown() {
    let read = Layout::read(
        r#"{"format": "tickora-layout 0", "docked": {
            "split": "side_by_side", "share": 0.7,
            "first": {"panels": ["blueprints"], "shown": "blueprints"},
            "second": {"split": "stacked", "share": 7.5,
                "first": {"panels": ["viewport", "mixer", "viewport"], "shown": "mixer"},
                "second": {"panels": ["viewport", "details"], "shown": "details"}}}}"#,
    )
    .unwrap();
    let wanted = Area::split(
        Split::Stacked,
        0.95,
        Area::tabs(&[Panel::Viewport]),
        Area::tabs(&[Panel::Details]),
    );
    assert_eq!(read.docked, Some(wanted));
    assert_eq!(read.window, WindowPlace::default());
}

#[test]
fn bad_layouts_are_refused_and_never_crash() {
    let whole = Layout::default().write();
    for bad in [
        "",
        "[]",
        "{}",
        r#"{"format": "tickora-layout 1", "docked": null}"#,
        r#"{"format": "tickora-layout 0", "docked": {"split": "diagonal"}}"#,
        r#"{"format": "tickora-layout 0", "docked": null,
            "window": {"size": [1e300, 10], "maximized": false}}"#,
    ] {
        assert!(Layout::read(bad).is_err(), "{bad}");
    }
    let deep = format!(
        r#"{{"format": "tickora-layout 0", "docked": {}null{}}}"#,
        r#"{"first": "#.repeat(100_000),
        "}".repeat(100_000)
    );
    assert!(Layout::read(&deep).is_err());
    for end in 0..whole.trim_end().len() {
        assert!(Layout::read(&whole[..end]).is_err(), "cut at {end}");
    }
}
