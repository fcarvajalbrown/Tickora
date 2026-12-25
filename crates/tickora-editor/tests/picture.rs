#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;

use std::process::{Command, Output};

use common::Folder;
use tickora_editor::look::Look;
use tickora_render::Image;

fn editor(words: &[&str], folder: &Folder) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tickora-editor"))
        .args(words)
        .current_dir(folder.path())
        .output()
        .unwrap()
}

fn pixel(image: &Image, x: u32, y: u32) -> egui::Color32 {
    let [r, g, b, a] = image.pixel(x, y);
    egui::Color32::from_rgba_premultiplied(r, g, b, a)
}

#[test]
fn the_program_draws_the_same_picture_twice_and_opens_no_window() {
    let folder = Folder::new("picture");
    for name in ["one.png", "two.png"] {
        let done = editor(&["--picture", name], &folder);
        assert!(done.status.success(), "{done:?}");
    }
    let one = std::fs::read(folder.file("one.png")).unwrap();
    assert!(one == std::fs::read(folder.file("two.png")).unwrap());
    let image = Image::from_png(&one).unwrap();
    assert_eq!((image.width, image.height), (1920, 1080));
    assert_eq!(pixel(&image, 100, 200), Look::default().colors.panel);
    assert_eq!(pixel(&image, 1700, 10), Look::default().colors.bar);
    let white = |x: std::ops::Range<u32>, y: std::ops::Range<u32>| {
        x.flat_map(|x| y.clone().map(move |y| (x, y)))
            .filter(|(x, y)| image.pixel(*x, *y)[0] > 150)
            .count()
    };
    assert!(white(5..70, 70..95) > 50, "no name on the 3D view's tab");
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
}

#[test]
fn a_picture_shows_the_layout_it_is_given_and_leaves_the_file_alone() {
    let folder = Folder::new("given");
    let text = r#"{"format": "tickora-layout 0", "docked": null}"#;
    std::fs::write(folder.file("none.json"), text).unwrap();
    let words = "--layout none.json --size 800x450 --picture none.png";
    let done = editor(&words.split(' ').collect::<Vec<_>>(), &folder);
    assert!(done.status.success(), "{done:?}");
    let image = Image::from_png(&std::fs::read(folder.file("none.png")).unwrap()).unwrap();
    assert_eq!((image.width, image.height), (800, 450));
    let middle: Vec<_> = (0..800).map(|x| image.pixel(x, 200)).collect();
    assert!(middle.windows(2).all(|two| two[0] == two[1]));
    assert_eq!(
        std::fs::read_to_string(folder.file("none.json")).unwrap(),
        text
    );
}

#[test]
fn wrong_words_are_refused_before_a_window_could_open() {
    let folder = Folder::new("words");
    for words in [
        &["--pictures"][..],
        &["--layout"],
        &["one", "two"],
        &["--from", "0,0,0,0,0"],
        &["--picture", "a.png", "--from", "0,0,0,0"],
        &["--size", "10x10"],
        &["--scale", "2"],
        &["--picture", "a.png", "--scale", "0"],
        &["--picture", "a.png", "--scale", "NaN"],
        &["--picture", "a.png", "--theme", "rust"],
        &["--picture", "a.png", "--size", "10"],
        &["cellar", "--select", "world"],
        &["--picture", "a.png", "--terminal", "no such shell"],
        &["--picture", "a.png", "--line", "echo coal"],
        &["--picture", "a.png", "--menu"],
        &["--picture", "a.png", "--menu", "--select", "world"],
        &["--menu", "--select", "mesh-head"],
        &["--picture", "a.png", "--select", "Not An Id"],
        &["--picture", "a.png", "--size", "10x-1"],
    ] {
        assert_eq!(editor(words, &folder).status.code(), Some(2), "{words:?}");
    }
    for size in ["0x10", "4000000000x4000000000"] {
        let done = editor(&["--picture", "a.png", "--size", size], &folder);
        assert_eq!(done.status.code(), Some(1), "{size}");
    }
    assert!(!folder.file("a.png").exists());
}

#[test]
fn the_program_draws_a_project_and_refuses_a_folder_without_one() {
    let folder = Folder::new("project");
    cellar::write(&folder.file("cellar")).unwrap();
    let words = ["cellar", "--picture", "a.png", "--size", "960x540"];
    let done = editor(&words, &folder);
    assert!(done.status.success(), "{done:?}");
    let image = Image::from_png(&std::fs::read(folder.file("a.png")).unwrap()).unwrap();
    let view = (10..600).flat_map(|x| (100..350).map(move |y| (x, y)));
    let view = view.map(|(x, y)| image.pixel(x, y));
    assert!(view.collect::<std::collections::BTreeSet<_>>().len() > 100);
    let elsewhere = "cellar --from -420,330,230,-16,-39 --size 960x540 --picture c.png";
    let done = editor(&elsewhere.split(' ').collect::<Vec<_>>(), &folder);
    assert!(done.status.success(), "{done:?}");
    let other = Image::from_png(&std::fs::read(folder.file("c.png")).unwrap()).unwrap();
    assert_ne!(other, image);
    let chosen = "cellar --select point_light-cld4 --size 960x540 --picture d.png";
    let done = editor(&chosen.split(' ').collect::<Vec<_>>(), &folder);
    assert!(done.status.success(), "{done:?}");
    let chosen = Image::from_png(&std::fs::read(folder.file("d.png")).unwrap()).unwrap();
    let chosen_row = Look::default().colors.chosen_row;
    let marked = |image: &Image| {
        (770..960)
            .flat_map(|x| (90..260).map(move |y| (x, y)))
            .filter(|(x, y)| pixel(image, *x, *y) == chosen_row)
            .count()
    };
    assert!(marked(&chosen) > 1000 && marked(&image) == 0);
    for words in [
        &["--picture", "e.png", "--select", "world"][..],
        &["cellar", "--picture", "e.png", "--select", "mesh-none"],
    ] {
        assert_eq!(editor(words, &folder).status.code(), Some(1), "{words:?}");
    }
    assert!(!folder.file("e.png").exists());
    let done = editor(&["nowhere", "--picture", "b.png"], &folder);
    assert_eq!(done.status.code(), Some(1));
    let said = String::from_utf8_lossy(&done.stderr).into_owned();
    assert!(
        said.contains("nowhere") && said.contains("tickora.json"),
        "{said}"
    );
    assert!(!folder.file("b.png").exists());
}

#[test]
fn a_picture_shows_a_terminal_and_the_menu_of_an_object() {
    let folder = Folder::new("busy");
    cellar::write(&folder.file("cellar")).unwrap();
    let shells = tickora_editor::terminal::shells::local();
    let plain = ["Command Prompt", "bash", "sh"];
    let shell = shells
        .iter()
        .find(|shell| plain.contains(&shell.name.as_str()))
        .unwrap();
    let given = "cellar --from -420,330,230,-16,-39 --select mesh-head --picture";
    let given: Vec<&str> = given.split(' ').collect();
    let draw = |name: &str, more: &[&str]| {
        let words = [&given[..], &[name], more].concat();
        let done = editor(&words, &folder);
        assert!(done.status.success(), "{done:?}");
        Image::from_png(&std::fs::read(folder.file(name)).unwrap()).unwrap()
    };
    let bare = draw("bare.png", &[]);
    let menu = draw("menu.png", &["--menu"]);
    let words = ["--terminal", &shell.name, "--line", "echo coal"];
    let terminal = draw("terminal.png", &words);
    let changed = |other: &Image, across: std::ops::Range<u32>| {
        let pixels = across.flat_map(|x| (100..800).map(move |y| (x, y)));
        pixels
            .filter(|(x, y)| bare.pixel(*x, *y) != other.pixel(*x, *y))
            .count()
    };
    assert!(changed(&menu, 0..870) > 20_000);
    assert_eq!(changed(&terminal, 0..870), 0);
    assert!(changed(&terminal, 880..1530) > 300);
}
