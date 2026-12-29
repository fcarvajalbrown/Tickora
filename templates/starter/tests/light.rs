use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use starter_game::assets::ASSETS;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::home;
use starter_game::look::{self, Eye};
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_level::Baking;
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId, Value};
use tickora_render::bake::Progress;
use tickora_render::{AdapterChoice, Display, Image, Renderer, ViewMode};

const SEED: u64 = 1;
const LEVEL: &str = "levels/small_room.level.json";
const LIGHT: &str = "levels/small_room.light.tkp";
const SIZE: (u32, u32) = (640, 360);
const CELL: u32 = 40;
const DOWN: [f64; 3] = [0.0, 0.0, -1.0];
const CORNER: Eye = Eye {
    at: [500.0, 500.0, 160.0],
    yaw: 45.0,
    pitch: 12.0,
    movement: 1.0,
};
const BEYOND_THE_DOOR: Eye = Eye {
    at: [900.0, 300.0, 160.0],
    yaw: 0.0,
    pitch: 0.0,
    movement: 1.0,
};

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn project(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    for folder in ["levels", "items", "languages"] {
        copy(&home().join(folder), &root.join(folder));
    }
    fs::copy(home().join("tickora.json"), root.join("tickora.json")).unwrap();
    let kinds = Kinds::engine();
    let mut level = Level::read(&kinds, &fs::read(root.join(LEVEL)).unwrap()).unwrap();
    let id = ObjectId::new("light_box-room").unwrap();
    let mut around = Object::new(id, "light_box", [400, 400, 125].map(Hundredths::whole));
    let size = Value::Vector([800, 800, 250].map(Hundredths::whole));
    around.set(&kinds, "size", size).unwrap();
    level.insert(&kinds, around).unwrap();
    fs::write(root.join(LEVEL), level.write()).unwrap();
    root
}

fn bake(root: &Path) {
    let kinds = Kinds::engine();
    let level = Level::read(&kinds, &fs::read(root.join(LEVEL)).unwrap()).unwrap();
    let baking = Baking::of(&level, &kinds, &ASSETS).unwrap();
    let light = baking.bake(2, &Progress::default()).unwrap();
    fs::write(root.join(LIGHT), light).unwrap();
}

fn open(root: &Path) -> Cellar {
    let place = Place {
        project: Some(root),
        start: Some("small_room"),
    };
    Cellar::at(SEED, place).unwrap_or_else(|error| panic!("{error}"))
}

fn with_the_lamp_out(root: &Path) -> Runner<Cellar> {
    let mut game = Runner::new(open(root), SEED);
    let mut log = InputLog::new();
    log.push(0, Command::Lamp);
    game.step(&log);
    assert!(!game.sim().lamp_shines());
    game
}

fn picture(cellar: &Cellar, eye: Eye, name: &str) -> Image {
    let mut scene = look::scene(cellar, 0, eye);
    scene.post.smooth_edges = false;
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let (width, height) = SIZE;
    let display = Display::default();
    let drawn = renderer.render3(
        &scene,
        &scene.camera,
        ViewMode::Lit,
        &display,
        width,
        height,
    );
    let picture = drawn.unwrap().0;
    if let Some(folder) = std::env::var_os("STARTER_SCREENS") {
        fs::create_dir_all(&folder).unwrap();
        let file = Path::new(&folder).join(name).with_extension("png");
        fs::write(file, picture.to_png().unwrap()).unwrap();
    }
    picture
}

fn mean(picture: &Image, columns: Range<u32>, rows: Range<u32>) -> [f64; 3] {
    let pixels = f64::from(columns.end - columns.start) * f64::from(rows.end - rows.start);
    let mut sum = [0.0; 3];
    for row in rows {
        for column in columns.clone() {
            let start = ((row * picture.width + column) * 4) as usize;
            for (sum, part) in sum.iter_mut().zip(&picture.pixels[start..start + 3]) {
                *sum += f64::from(*part);
            }
        }
    }
    sum.map(|part| part / pixels)
}

fn print_brightness(name: &str, picture: &Image) {
    println!("{name}");
    for row in (0..picture.height).step_by(CELL as usize) {
        let cells = (0..picture.width).step_by(CELL as usize).map(|column| {
            let [red, _, _] = mean(picture, column..column + CELL, row..row + CELL);
            format!("{red:4.0}")
        });
        println!("{}", cells.collect::<String>());
    }
}

#[test]
fn a_baked_corner_is_brighter_and_warm_and_all_else_is_as_it_was() {
    let root = project("baked-light");
    let dark = with_the_lamp_out(&root);
    let before = picture(dark.sim(), CORNER, "light-corner-before");
    let beyond = picture(dark.sim(), BEYOND_THE_DOOR, "light-beyond-before");
    bake(&root);
    let lit = with_the_lamp_out(&root);
    let after = picture(lit.sim(), CORNER, "light-corner-after");
    print_brightness("before", &before);
    print_brightness("after", &after);
    let corner = |picture: &Image| mean(picture, 280..360, 100..160);
    let (dark, light) = (corner(&before), corner(&after));
    println!("corner {dark:?} {light:?}");
    let [red, green, blue] = [0, 1, 2].map(|part| light[part] - dark[part]);
    assert!(red > 2.0, "{red} {green} {blue}");
    assert!(red > green && green > blue, "{red} {green} {blue}");
    let darker = before
        .pixels
        .iter()
        .zip(&after.pixels)
        .filter(|(before, after)| after < before);
    assert_eq!(darker.count(), 0);
    assert!(beyond == picture(lit.sim(), BEYOND_THE_DOOR, "light-beyond-after"));
}

#[test]
fn the_bounced_light_goes_out_with_its_lamp_and_the_game_does_not_know_of_it() {
    let root = project("light-out");
    let dark = open(&root);
    bake(&root);
    let mut games = [dark, open(&root)].map(|cellar| Runner::new(cellar, SEED));
    let mut log = InputLog::new();
    log.push(
        0,
        Command::Look {
            yaw: 2_660,
            pitch: 0,
        },
    );
    let ahead = |forward| Command::Move { forward, right: 0 };
    log.push(0, ahead(1));
    log.push(121, ahead(0));
    let roof = |game: &Runner<Cellar>| {
        let scene = look::scene(game.sim(), game.tick(), look::eye(game.sim()));
        scene.indirect.light_at([400.0, 400.0, 240.0], DOWN)[0]
    };
    let at_first = roof(&games[1]);
    assert_eq!(roof(&games[0]), 0.0);
    for _ in 0..240 {
        for game in &mut games {
            game.step(&log);
        }
        assert_eq!(games[0].state_hash(), games[1].state_hash());
    }
    let at_last = roof(&games[1]);
    assert!(at_first > 0.0);
    assert_eq!(at_last, 0.0);
}

#[test]
fn a_file_that_is_no_light_is_told_and_the_level_plays_without_it() {
    let root = project("torn-light");
    fs::write(root.join(LIGHT), b"TKPR").unwrap();
    let cellar = open(&root);
    assert!(cellar.plan().light.is_none());
    let mut told = cellar.plan().warnings.iter().map(ToString::to_string);
    assert!(told.any(|said| said.contains("levels/small_room.light.tkp is not used")));
}
