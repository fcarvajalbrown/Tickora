#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::LazyLock;

use common::Folder;
use egui::{Color32, Event, FontFamily, Key, Modifiers, PointerButton, Pos2, Rect};
use serde_json::{Value, json};
use tickora_editor::layout::LayoutFile;
use tickora_editor::look::{BUILT_IN, Look, ThemeFile};
use tickora_editor::open::OpenProject;
use tickora_editor::picture::{Screenless, ShownText};
use tickora_project::ObjectId;
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{AdapterChoice, GraphicsDevice, Image, PerspectiveCamera, Rotator};

const SIZE: (u32, u32) = (1920, 1080);
const A_SIGN: std::ops::RangeInclusive<char> = '\u{E000}'..='\u{F8FF}';
const LEAST_CONTRAST: f64 = 4.5;
const LEAST_DIFFERENCE: f64 = 20.0;

static GRAPHICS: LazyLock<GraphicsDevice> =
    LazyLock::new(|| GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap());
static CELLAR: LazyLock<Folder> = LazyLock::new(|| {
    let folder = Folder::new("look-cellar");
    cellar::write(folder.path()).unwrap();
    folder
});

fn theme(folder: &Folder, value: &Value) -> ThemeFile {
    let file = folder.file("theme.json");
    std::fs::write(&file, value.to_string()).unwrap();
    ThemeFile::open(&file)
}

fn editor(theme: &ThemeFile, size: (u32, u32), with_project: bool) -> Screenless {
    let project = with_project.then(|| OpenProject::open(CELLAR.path()).unwrap());
    let editor = Screenless::new(&GRAPHICS, LayoutFile::none(), project, size).unwrap();
    let mut editor = editor.with_theme(theme);
    idle(&mut editor, 5);
    editor
}

fn idle(editor: &mut Screenless, frames: usize) {
    for _ in 0..frames {
        editor.frame(Vec::new());
    }
}

fn click(editor: &mut Screenless, at: Pos2) {
    editor.frame(vec![Event::PointerMoved(at)]);
    for pressed in [true, false] {
        editor.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    idle(editor, 4);
}

fn press(editor: &mut Screenless, key: Key, modifiers: Modifiers) {
    editor.frame(vec![Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }]);
    idle(editor, 4);
}

fn find(editor: &Screenless, text: &str) -> Rect {
    let mut texts = editor.texts().into_iter();
    let found = texts.find(|shown| shown.text == text);
    found.unwrap_or_else(|| panic!("no {text:?}")).place
}

fn brightness(color: [f64; 3]) -> f64 {
    let [r, g, b] = color.map(|part| {
        let part = part / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(one: [f64; 3], other: [f64; 3]) -> f64 {
    let (one, other) = (brightness(one), brightness(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

fn behind(image: &Image, words: Rect) -> [u8; 4] {
    let place = words.expand(2.0);
    let mut counts = BTreeMap::new();
    let across = place.left().max(0.0) as u32..(place.right().ceil() as u32).min(image.width);
    for x in across {
        let down = place.top().max(0.0) as u32..(place.bottom().ceil() as u32).min(image.height);
        for y in down {
            if words.contains(Pos2::new(x as f32 + 0.5, y as f32 + 0.5)) {
                continue;
            }
            *counts.entry(image.pixel(x, y)).or_insert(0) += 1;
        }
    }
    let most = counts.into_iter().max_by_key(|(_, count)| *count);
    most.expect("a text covers a pixel").0
}

fn seen_contrast(image: &Image, text: &ShownText) -> f64 {
    let under = behind(image, text.place).map(f64::from);
    let under = [under[0], under[1], under[2]];
    let [r, g, b, a] = text.color.to_array().map(f64::from);
    let over = [r, g, b];
    let seen = [0, 1, 2].map(|at| over[at] + under[at] * (1.0 - a / 255.0));
    contrast(seen, under)
}

fn selected_text(editor: &Screenless, look: &Look) -> f64 {
    let image = editor.picture().unwrap();
    let accent = look.colors.accent.to_array();
    let field = find(editor, "1.25");
    let shown = (0..image.width)
        .flat_map(|x| (0..image.height).map(move |y| (x, y)))
        .filter(|(x, y)| field.contains(Pos2::new(*x as f32, *y as f32)))
        .filter(|(x, y)| image.pixel(*x, *y) == accent);
    assert!(shown.count() > 20, "the number is not selected");
    let rgb = |[r, g, b, _]: [u8; 4]| [r, g, b].map(f64::from);
    contrast(rgb(accent), rgb(look.colors.on_accent.to_array()))
}

fn too_faint(editor: &Screenless, state: &str, checked: &mut usize) -> Vec<String> {
    let image = editor.picture().unwrap();
    let view = editor.app().view().place();
    let covered = |text: &&ShownText| view.is_none_or(|view| !view.contains_rect(text.place));
    let texts = editor.texts();
    let texts = texts.iter().filter(covered);
    texts
        .inspect(|_| *checked += 1)
        .filter_map(|text| {
            let contrast = seen_contrast(&image, text);
            let words = format!("{state}: {:?} has {contrast:.2}", text.text);
            (contrast < LEAST_CONTRAST).then_some(words)
        })
        .collect()
}

#[test]
fn every_text_of_every_theme_stands_out_by_at_least_4_5_to_1() {
    let mut faint = Vec::new();
    for (name, _) in BUILT_IN {
        let theme = ThemeFile::named(name).unwrap();
        let mut checked = 0;
        let mut check = |editor: &Screenless, state: &str| {
            let state = format!("{name}, {state}");
            faint.extend(too_faint(editor, &state, &mut checked));
        };
        check(&editor(&theme, SIZE, false), "no project");
        let mut editor = editor(&theme, SIZE, true);
        editor.app_mut().tools_mut().icons = false;
        idle(&mut editor, 2);
        check(&editor, "nothing selected");
        for menu in ["File", "Edit", "View", "Add", "Window", "Help"] {
            let at = find(&editor, menu).center();
            click(&mut editor, at);
            check(&editor, menu);
            press(&mut editor, Key::Escape, Modifiers::NONE);
        }
        for (keys, words) in [
            ((Key::F1, Modifiers::NONE), "Fly forward"),
            ((Key::Comma, Modifiers::COMMAND), "Preferences"),
            ((Key::N, Modifiers::COMMAND), "New Level"),
        ] {
            press(&mut editor, keys.0, keys.1);
            find(&editor, words);
            check(&editor, words);
            press(&mut editor, Key::Escape, Modifiers::NONE);
        }
        let version = find(&editor, concat!("Tickora ", env!("CARGO_PKG_VERSION"))).center();
        click(&mut editor, version);
        find(&editor, "Licences");
        check(&editor, "the About window");
        press(&mut editor, Key::Escape, Modifiers::NONE);
        let head = find(&editor, "Head").center();
        click(&mut editor, head);
        assert!(editor.app().selected().is_some());
        check(&editor, "the pointer on a selected line");
        let line = find(&editor, "Ladder").center();
        editor.frame(vec![Event::PointerMoved(line)]);
        idle(&mut editor, 3);
        check(&editor, "the pointer on another line");
        let section = find(&editor, "Transform").center();
        editor.frame(vec![Event::PointerMoved(section)]);
        idle(&mut editor, 3);
        check(&editor, "the pointer on a section");
        let steps = find(&editor, "10 cm").center();
        click(&mut editor, steps);
        check(&editor, "a list of steps");
        press(&mut editor, Key::Escape, Modifiers::NONE);
        let field = find(&editor, "1.25").center();
        click(&mut editor, field);
        assert!(selected_text(&editor, theme.look()) >= LEAST_CONTRAST);
        press(&mut editor, Key::End, Modifiers::NONE);
        check(&editor, "a number being written");
        editor.frame(vec![Event::Text("x".to_string())]);
        press(&mut editor, Key::Enter, Modifiers::NONE);
        find_part(&editor, "Not changed");
        check(&editor, "a refused number");
        let light = ObjectId::new("point_light-cld4").unwrap();
        editor.app_mut().select_all(&[light]);
        idle(&mut editor, 4);
        check(&editor, "a light");
        press(&mut editor, Key::Delete, Modifiers::NONE);
        editor.app_mut().select(None);
        idle(&mut editor, 4);
        check(&editor, "a change to save");
        for (folder, file) in [("assets/meshes", "crates"), ("assets/audio", "lamp")] {
            editor.app_mut().browser_mut().go_to(folder);
            idle(&mut editor, 4);
            check(&editor, folder);
            let tile = find(&editor, file).center();
            click(&mut editor, tile);
            check(&editor, "a chosen file");
        }
        editor.ask_to_close();
        idle(&mut editor, 4);
        find(&editor, "Save the changes before leaving?");
        check(&editor, "the question");
        assert!(checked > 500, "only {checked} texts were checked");
    }
    assert!(faint.is_empty(), "{}", faint.join("\n"));
}

fn find_part(editor: &Screenless, part: &str) -> ShownText {
    let mut texts = editor.texts().into_iter();
    let found = texts.find(|shown| shown.text.contains(part));
    found.unwrap_or_else(|| {
        let texts: Vec<_> = editor.texts().into_iter().map(|text| text.text).collect();
        panic!("no {part:?} in {texts:?}")
    })
}

fn lab(color: Color32) -> [f64; 3] {
    let [r, g, b, _] = color.to_array().map(|part| {
        let part = f64::from(part) / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    let curve = |part: f64| {
        if part > 0.008_856 {
            part.cbrt()
        } else {
            7.787 * part + 16.0 / 116.0
        }
    };
    let x = curve((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047);
    let y = curve(0.2126 * r + 0.7152 * g + 0.0722 * b);
    let z = curve((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

#[test]
fn in_the_default_look_no_colour_with_a_meaning_is_taken_for_another() {
    let look = Look::default();
    assert_eq!(look.name, "Ash");
    let colors = &look.colors;
    let known = [
        ("selection box", colors.outline),
        ("warning", colors.warning),
        ("accent", colors.accent),
        ("held handle", colors.held_handle),
        ("X handle", colors.first_handle),
        ("Y handle", colors.second_handle),
        ("Z handle", colors.third_handle),
    ];
    for (at, (one, color)) in known.iter().enumerate() {
        for (other, beside) in &known[..at] {
            let (a, b) = (lab(*color), lab(*beside));
            let apart = (0..3).map(|part| (a[part] - b[part]).powi(2)).sum::<f64>();
            assert!(
                apart.sqrt() > LEAST_DIFFERENCE,
                "{one} and {other}: {}",
                apart.sqrt()
            );
        }
    }
}

#[test]
fn every_sign_comes_from_the_icon_font_and_no_word_does() {
    for size in [SIZE, (640, 360)] {
        let mut editor = editor(&ThemeFile::default(), size, true);
        let head = ObjectId::new("mesh-head").unwrap();
        editor.app_mut().select_all(&[head]);
        idle(&mut editor, 4);
        let mut signs = 0;
        for shown in editor.texts() {
            let sign = shown.text.chars().any(|letter| A_SIGN.contains(&letter));
            let icons = shown.font.family == FontFamily::Name("Phosphor".into());
            assert_eq!(sign, icons, "{shown:?}");
            signs += usize::from(sign);
        }
        assert!(signs > 10, "only {signs} icons");
    }
}

#[test]
fn a_changed_colour_in_the_file_changes_the_picture() {
    let folder = Folder::new("look-colour");
    let own = json!({"format": "tickora-theme 0", "colors": {"panel": "#402010"}});
    let before = editor(&ThemeFile::default(), SIZE, true);
    let after = editor(&theme(&folder, &own), SIZE, true);
    let panel = Look::default().colors.panel;
    let (old, new) = (before.picture().unwrap(), after.picture().unwrap());
    let at = |image: &Image| {
        let [r, g, b, _] = image.pixel(1700, 1000);
        Color32::from_rgb(r, g, b)
    };
    assert_eq!(at(&old), panel);
    assert_eq!(at(&new), Color32::from_rgb(0x40, 0x20, 0x10));
    assert_eq!(before.app().view().place(), after.app().view().place());
}

fn colors(look: &Value) -> Vec<String> {
    let colors = look["colors"].as_object().unwrap();
    colors.keys().cloned().collect()
}

#[test]
fn every_colour_and_size_of_a_theme_is_used() {
    let folder = Folder::new("look-used");
    let size = (1100, 1200);
    let id = ObjectId::new("mesh-head").unwrap();
    let light = ObjectId::new("point_light-cld4").unwrap();
    let states = |theme: &ThemeFile| -> Vec<Image> {
        let mut editor = editor(theme, size, true);
        let from_above = Rotator::new(-16.0, -39.0, 0.0);
        let camera = PerspectiveCamera::new([-420.0, 330.0, 230.0], from_above, DEFAULT_FOV);
        editor.app_mut().view_mut().stand_at(camera.unwrap());
        editor.app_mut().select_all(std::slice::from_ref(&light));
        idle(&mut editor, 4);
        let mut pictures = vec![editor.picture().unwrap()];
        editor.app_mut().select_all(std::slice::from_ref(&id));
        idle(&mut editor, 4);
        pictures.push(editor.picture().unwrap());
        let row = find(&editor, "Flask").center();
        editor.frame(vec![Event::PointerMoved(row)]);
        idle(&mut editor, 3);
        pictures.push(editor.picture().unwrap());
        let section = find(&editor, "Transform").center();
        editor.frame(vec![Event::PointerMoved(section)]);
        idle(&mut editor, 3);
        pictures.push(editor.picture().unwrap());
        let menu = find(&editor, "Edit").center();
        click(&mut editor, menu);
        pictures.push(editor.picture().unwrap());
        press(&mut editor, Key::Escape, Modifiers::NONE);
        editor.app_mut().tools_mut().tool = tickora_editor::tools::Tool::Size;
        idle(&mut editor, 3);
        let middle = editor.app().view().sight().unwrap();
        let level = editor.app().project().unwrap().level().unwrap();
        let place = level.object(&id).unwrap().at;
        let place = place.map(tickora_project::Hundredths::to_f64);
        editor.frame(vec![Event::PointerMoved(middle.point(place).unwrap())]);
        idle(&mut editor, 3);
        pictures.push(editor.picture().unwrap());
        pictures
    };
    let normal = states(&ThemeFile::default());
    let whole: Value = serde_json::from_str(BUILT_IN[0].1).unwrap();
    let mut unused = Vec::new();
    for name in colors(&whole) {
        let own = json!({"format": "tickora-theme 0", "colors": {&name: "#FF00FF"}});
        if states(&theme(&folder, &own)) == normal {
            unused.push(name);
        }
    }
    for part in ["sizes", "handles"] {
        for (name, size) in whole[part].as_object().unwrap() {
            let larger =
                (size.as_f64().unwrap() * 1.5).min(20.0_f64.max(size.as_f64().unwrap() + 8.0));
            let own = json!({"format": "tickora-theme 0", part: {name: larger}});
            let theme = theme(&folder, &own);
            assert_eq!(theme.problem(), None);
            if states(&theme) == normal {
                unused.push(format!("{part}.{name}"));
            }
        }
    }
    assert_eq!(
        unused,
        ["sizes.least_number", "sizes.question", "handles.reach"]
    );
}

#[test]
fn a_file_that_cannot_be_read_is_told_and_not_used() {
    let folder = Folder::new("look-bad");
    let format = "tickora-theme 0";
    let bad = [
        (json!([]), "not a list"),
        (json!({}), "format"),
        (json!({"format": "tickora-theme 9"}), "format"),
        (
            json!({"format": format, "colors": {"pannel": "#000000"}}),
            "pannel",
        ),
        (
            json!({"format": format, "colors": {"panel": "red"}}),
            "\"red\"",
        ),
        (json!({"format": format, "colors": {"panel": 3}}), "3"),
        (json!({"format": format, "sizes": {"text": 2}}), "text is 2"),
        (json!({"format": format, "sizes": {"row": 0}}), "row is 0"),
        (json!({"format": format, "sizes": {"row": 1e40}}), "row is"),
        (json!({"format": format, "faded": 0}), "faded is 0"),
        (json!({"format": format, "based_on": "rust"}), "rust"),
        (json!({"format": format, "based_on": 3}), "based_on"),
    ];
    for (value, reason) in &bad {
        let theme = theme(&folder, value);
        let problem = theme
            .problem()
            .unwrap_or_else(|| panic!("{value} was taken"));
        assert!(problem.contains(reason), "{value}: {problem}");
        assert_eq!(theme.look(), &Look::default());
    }
    std::fs::write(folder.file("theme.json"), "{").unwrap();
    for name in ["theme.json", "none.json"] {
        let theme = ThemeFile::open(&folder.file(name));
        let editor = editor(&theme, SIZE, false);
        let told = find_part(&editor, "was not used");
        assert!(told.text.contains(name), "{}", told.text);
        assert_eq!(told.color, Look::default().colors.warning);
    }
    let theme = ThemeFile::open_if_there(&folder.file("none.json"));
    assert_eq!(theme.problem(), None);
}

#[test]
fn a_file_can_start_from_another_theme() {
    let folder = Folder::new("look-based");
    let own = json!({
        "format": "tickora-theme 0", "based_on": "iron", "name": "Mine", "sizes": {"row": 30}
    });
    let theme = theme(&folder, &own);
    assert_eq!(theme.problem(), None);
    let iron = Look::built_in("iron").unwrap();
    let look = theme.look();
    assert_eq!((look.name.as_str(), look.sizes.row), ("Mine", 30.0));
    assert_eq!(look.colors, iron.colors);
    assert_ne!(look.colors, Look::default().colors);
}

#[test]
fn the_smallest_and_largest_sizes_do_not_stop_the_editor() {
    let folder = Folder::new("look-limits");
    let whole: Value = serde_json::from_str(BUILT_IN[0].1).unwrap();
    for largest in [false, true] {
        let mut own = whole.clone();
        for part in ["sizes", "handles"] {
            for (name, size) in own[part].as_object_mut().unwrap() {
                *size = match (name.as_str(), largest) {
                    ("text", false) => json!(8),
                    ("text", true) => json!(40),
                    ("round", false) => json!(0),
                    ("round", true) => json!(20),
                    (_, false) => json!(1),
                    (_, true) => json!(400),
                };
            }
        }
        let theme = theme(&folder, &own);
        assert_eq!(theme.problem(), None);
        for size in [SIZE, (640, 360)] {
            let mut editor = editor(&theme, size, true);
            editor
                .app_mut()
                .select_all(&[ObjectId::new("mesh-head").unwrap()]);
            idle(&mut editor, 4);
            editor.picture().unwrap();
        }
    }
}

#[test]
fn a_display_with_twice_the_pixels_shows_the_same_places_and_cuts_no_word() {
    for (name, _) in BUILT_IN {
        let theme = ThemeFile::named(name).unwrap();
        let places = |size, scale| {
            let mut editor = editor(&theme, size, true);
            editor.set_scale(scale);
            let head = ObjectId::new("mesh-head").unwrap();
            editor.app_mut().select_all(&[head]);
            idle(&mut editor, 5);
            assert_eq!(editor.cut_texts(), Vec::<String>::new(), "{name} {scale}");
            let texts = editor.texts().into_iter();
            let mut view = editor.app().view().place().unwrap();
            view.max.y = view.max.y.round();
            let texts = texts.filter(|text| !view.contains(text.place.center()));
            let places: Vec<_> = texts.map(|text| (text.text, text.place)).collect();
            (places, view)
        };
        let (once, view) = places(SIZE, 1.0);
        let (twice, double) = places((SIZE.0 * 2, SIZE.1 * 2), 2.0);
        for (text, place) in once.iter().filter(|(_, place)| place.height() > 6.0) {
            let same = twice.iter().any(|(other, there)| {
                text == other && place.center().distance(there.center()) <= 2.0
            });
            assert!(same, "{name}: {text:?} is not at {place:?}");
        }
        assert!((view.size() - double.size()).length() <= 2.0, "{name}");
    }
}

#[test]
fn the_program_takes_a_theme_by_name_or_file_and_a_scale() {
    let folder = Folder::new("look-program");
    let own = json!({"format": "tickora-theme 0", "colors": {"panel": "#402010"}});
    std::fs::write(folder.file("own.json"), own.to_string()).unwrap();
    let draw = |words: &str| {
        let done = Command::new(env!("CARGO_BIN_EXE_tickora-editor"))
            .args(words.split(' ').chain(["--picture", "a.png"]))
            .current_dir(folder.path())
            .output()
            .unwrap();
        assert!(done.status.success(), "{done:?}");
        Image::from_png(&std::fs::read(folder.file("a.png")).unwrap()).unwrap()
    };
    let panel = |name: &str| {
        let [r, g, b, _] = Look::built_in(name).unwrap().colors.panel.to_array();
        [r, g, b]
    };
    let at = |image: &Image, x, y| {
        let [r, g, b, _] = image.pixel(x, y);
        [r, g, b]
    };
    for (name, _) in BUILT_IN {
        let image = draw(&format!("--theme {name}"));
        assert_eq!(at(&image, 100, 200), panel(name), "{name}");
    }
    assert_eq!(draw("--size 1920x1080"), draw("--theme ash"));
    assert_eq!(at(&draw("--theme own.json"), 100, 200), [0x40, 0x20, 0x10]);
    let double = draw("--theme canary --size 3840x2160 --scale 2");
    assert_eq!((double.width, double.height), (3840, 2160));
    let bar = Look::built_in("canary").unwrap().colors.bar.to_array();
    assert_eq!(double.pixel(2000, 40), bar);
}
