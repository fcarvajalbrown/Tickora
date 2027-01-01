use std::path::PathBuf;
use std::process::Command as Process;
use std::sync::Arc;

use starter_game::assets::ASSETS;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::{Plan, home};
use starter_game::look::{self, Eye};
use tickora_app::Place;
use tickora_audio::component::audio_rng;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_level::Baking;
use tickora_mcp::Playable;
use tickora_project::{Kinds, Level};
use tickora_render::{AdapterChoice, Display, Image, Indirect, Renderer, Scene3, ViewMode};

const SEED: u64 = 1;
const LEVEL: &str = "stone_hall";
const SIZE: (u32, u32) = (640, 360);
const ECHO: &str = r#""amount": 70"#;
const NO_ECHO: &str = r#""amount": 0"#;
const LAST_DRY_X: f64 = 430.0;
const FIRST_WET_X: f64 = 460.0;
const A_SECOND: u64 = 60;
const ACROSS_THE_HALL: Eye = Eye {
    at: [500.0, 60.0, 165.0],
    yaw: 32.0,
    pitch: 2.0,
    movement: 1.0,
};
const BEFORE_THE_STOVE: Eye = Eye {
    at: [700.0, 600.0, 165.0],
    yaw: 90.0,
    pitch: 0.0,
    movement: 1.0,
};
const BEFORE_THE_BOARDS: Eye = Eye {
    at: [240.0, 410.0, 165.0],
    yaw: 65.0,
    pitch: -14.0,
    movement: 1.0,
};

fn room() -> Runner<Cellar> {
    let cellar = Cellar::at(SEED, Place::named(LEVEL)).unwrap_or_else(|error| panic!("{error}"));
    Runner::new(cellar, SEED)
}

fn with_his_lamp_out() -> Runner<Cellar> {
    let mut game = room();
    let mut log = InputLog::new();
    log.push(0, Command::Lamp);
    game.step(&log);
    assert!(!game.sim().lamp_shines());
    game
}

fn without_the_echo() -> Runner<Cellar> {
    let levels = home().join("levels");
    let text = std::fs::read_to_string(levels.join("stone_hall.level.json")).unwrap();
    assert!(text.contains(ECHO));
    let kinds = Kinds::engine();
    let level = Level::read(&kinds, text.replace(ECHO, NO_ECHO).as_bytes()).unwrap();
    let plan = Plan::of(level, kinds, Some(&levels.join("stone_hall.tkc"))).unwrap();
    Runner::new(Cellar::new(Arc::new(plan), audio_rng(SEED)), SEED)
}

fn seen(game: &Runner<Cellar>, eye: Eye) -> Scene3 {
    let mut scene = look::scene(game.sim(), 0, eye);
    scene.post.grain = 0.0;
    scene.post.smooth_edges = false;
    scene
}

fn draw(scene: &Scene3, name: &str) -> Image {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let (width, height) = SIZE;
    let display = Display::default();
    let drawn = renderer.render3(scene, &scene.camera, ViewMode::Lit, &display, width, height);
    let image = drawn.unwrap().0;
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("stone-hall");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{name}.png"));
    std::fs::write(file, image.to_png().unwrap()).unwrap();
    image
}

fn brightness(image: &Image) -> f64 {
    let pixels = image.pixels.chunks_exact(4);
    let sum: f64 = pixels.map(|it| f64::from(it[0])).sum();
    sum / f64::from(image.width * image.height)
}

fn darkened(stained: &Image, bare: &Image) -> usize {
    let pixels = stained
        .pixels
        .chunks_exact(4)
        .zip(bare.pixels.chunks_exact(4));
    pixels
        .filter(|(with, without)| with[0] + 4 < without[0])
        .count()
}

fn bare(scene: &Scene3) -> Scene3 {
    let mut bare = scene.clone();
    for instance in &mut bare.instances {
        instance.marks = None;
    }
    bare
}

#[test]
fn the_light_beside_the_hall_is_the_light_of_this_hall() {
    let kinds = Kinds::engine();
    let levels = home().join("levels");
    let text = std::fs::read(levels.join("stone_hall.level.json")).unwrap();
    let level = Level::read(&kinds, &text).unwrap();
    let light = std::fs::read(levels.join("stone_hall.light.tkp")).unwrap();
    let baking = Baking::of(&level, &kinds, &ASSETS).unwrap();
    assert!(baking.is_of(&light).unwrap(), "bake the hall again");
}

#[test]
fn the_hall_is_lighter_with_its_baked_light_than_without() {
    let game = with_his_lamp_out();
    let baked = seen(&game, ACROSS_THE_HALL);
    let mut plain = baked.clone();
    plain.indirect = Indirect::default();
    let with = brightness(&draw(&baked, "baked"));
    let without = brightness(&draw(&plain, "not-baked"));
    println!("baked {with} not baked {without}");
    assert!(with > without * 1.2, "{with} {without}");
}

#[test]
fn soot_and_hands_are_seen_on_the_walls_of_the_game() {
    let game = room();
    for (name, eye) in [("soot", BEFORE_THE_STOVE), ("hands", BEFORE_THE_BOARDS)] {
        let scene = seen(&game, eye);
        let (stained, bare) = (
            draw(&scene, name),
            draw(&bare(&scene), &format!("no-{name}")),
        );
        let count = darkened(&stained, &bare);
        println!("{name}: {count} pixels");
        assert!(count > 200, "{name}: {count}");
    }
}

fn energy(one: &[[i32; 2]], other: &[[i32; 2]]) -> f64 {
    let pairs = one.iter().flatten().zip(other.iter().flatten());
    pairs
        .map(|(one, other)| f64::from(one - other).powi(2))
        .sum()
}

#[test]
fn his_steps_ring_in_the_hall_and_not_in_the_small_room() {
    let (mut hall, mut dry) = (room(), without_the_echo());
    let mut mixers = [Cellar::mixer(), Cellar::mixer()];
    let mut log = InputLog::new();
    let ahead = |forward| Command::Move { forward, right: 0 };
    log.push(0, ahead(1));
    let stops_at = 4 * A_SECOND;
    log.push(stops_at, ahead(0));
    let (mut small_room, mut in_the_hall, mut after_the_last_step) = (0.0, 0.0, 0.0);
    for tick in 0..stops_at + 2 * A_SECOND {
        for game in [&mut hall, &mut dry] {
            game.step(&log);
        }
        assert_eq!(hall.sim().eye(), dry.sim().eye());
        let wet = Cellar::sound(&mut mixers[0], hall.sim());
        let plain = Cellar::sound(&mut mixers[1], dry.sim());
        let echo = energy(&wet.frames, &plain.frames);
        let x = hall.sim().eye().x.to_f64();
        if x < LAST_DRY_X {
            small_room += echo;
        } else if x > FIRST_WET_X {
            in_the_hall += echo;
        }
        if tick >= stops_at + A_SECOND {
            after_the_last_step += echo;
        }
    }
    println!("small room {small_room}, hall {in_the_hall}, a second later {after_the_last_step}");
    assert_eq!(small_room, 0.0);
    assert!(in_the_hall > 0.0);
    assert!(after_the_last_step > 0.0);
}

#[test]
fn the_scenario_of_the_stone_hall_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/stone_hall.json"])
        .output()
        .expect("the scenario runner starts");
    let said = [run.stdout, run.stderr].map(|text| String::from_utf8_lossy(&text).into_owned());
    assert!(run.status.success(), "{}", said.concat());
}
