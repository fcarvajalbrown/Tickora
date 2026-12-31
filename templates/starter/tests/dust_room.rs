use std::path::PathBuf;
use std::process::Command as Process;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::look::{self, Eye};
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_objects::Emitting;
use tickora_render::{AdapterChoice, Display, Image, ParticleCount, Renderer, Scene3, ViewMode};

const SEED: u64 = 1;
const LEVEL: &str = "dust_room";
const SIZE: (u32, u32) = (640, 360);
const CABLE: &str = "sparks-ds15";
const PIPE: &str = "steam-ds18";
const BEAM_X: f64 = 420.0;
const DUST_ALONE: usize = 1;
const TICKS_AFTER_THE_BURST: u32 = 12;
const SECONDS_OF_STEAM: f64 = 5.0;
const BEFORE_THE_LAMP: Eye = Eye {
    at: [90.0, 250.0, 165.0],
    yaw: 0.0,
    pitch: 0.0,
    movement: 1.0,
};

fn room() -> Runner<Cellar> {
    let cellar = Cellar::at(SEED, Place::named(LEVEL)).unwrap_or_else(|error| panic!("{error}"));
    Runner::new(cellar, SEED)
}

fn ahead() -> InputLog<Command> {
    let mut log = InputLog::new();
    let ahead = Command::Move {
        forward: 1,
        right: 0,
    };
    log.push(0, ahead);
    log
}

fn walked(ticks: u32) -> Runner<Cellar> {
    let (mut game, log) = (room(), ahead());
    for _ in 0..ticks {
        game.step(&log);
    }
    game
}

fn amid_the_sparks() -> Runner<Cellar> {
    let (mut game, log) = (room(), ahead());
    while told(&game, CABLE).bursts.is_empty() {
        assert!(
            game.tick() < 600,
            "nothing makes the cable throw its sparks"
        );
        game.step(&log);
    }
    for _ in 0..TICKS_AFTER_THE_BURST {
        game.step(&log);
    }
    game
}

fn told(game: &Runner<Cellar>, id: &str) -> Emitting {
    let cellar = game.sim();
    let all = cellar.things().objects().emitting(cellar.what_there_is());
    all.into_iter().find(|it| it.id == id).unwrap()
}

fn draw(scene: &Scene3, particles: ParticleCount) -> Image {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let display = Display {
        particles,
        ..Display::default()
    };
    let (width, height) = SIZE;
    renderer
        .render3(scene, &scene.camera, ViewMode::Lit, &display, width, height)
        .unwrap()
        .0
}

fn keep(image: &Image, name: &str) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("dust-room");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{name}.png"));
    std::fs::write(file, image.to_png().unwrap()).unwrap();
}

fn before_the_lamp() -> Scene3 {
    let mut scene = look::scene(room().sim(), 0, BEFORE_THE_LAMP);
    scene.post.grain = 0.0;
    scene.post.smooth_edges = false;
    scene.post.bloom.strength = 0.0;
    scene
}

fn changed(one: &Image, other: &Image) -> Vec<(u32, u32)> {
    let pixels = one.pixels.chunks_exact(4).zip(other.pixels.chunks_exact(4));
    let places = (0_u32..).zip(pixels);
    let places = places.filter(|(_, (one, other))| one != other);
    places.map(|(at, _)| (at % SIZE.0, at / SIZE.0)).collect()
}

#[test]
fn dust_is_seen_in_the_beam_of_the_lamp() {
    let whole = before_the_lamp();
    keep(&draw(&whole, ParticleCount::All), "before_the_lamp");
    let mut scene = whole;
    scene.emitters = vec![scene.emitters.remove(DUST_ALONE)];
    assert_eq!(scene.emitters[0].at[0], BEAM_X);
    scene.lights.clear();
    scene.spots.retain(|spot| spot.location[0] == BEAM_X);
    assert_eq!(scene.spots.len(), 1);
    let with = draw(&scene, ParticleCount::All);
    keep(&with, "dust_alone");
    let half = draw(&scene, ParticleCount::Half);
    scene.emitters.clear();
    let without = draw(&scene, ParticleCount::All);
    keep(&without, "without_dust");
    let specks = changed(&with, &without);
    assert!(specks.len() > 60, "{} pixels", specks.len());
    let middle = specks
        .iter()
        .filter(|(x, _)| x.abs_diff(SIZE.0 / 2) < SIZE.0 / 5);
    let (middle, all) = (middle.count(), specks.len());
    assert!(middle * 10 > all * 6, "{middle} of {all}");
    assert!(changed(&half, &without).len() < all);
}

#[test]
fn the_cable_throws_its_sparks_once_and_the_pipe_leaks_for_a_while() {
    let start = walked(1);
    assert!(told(&start, CABLE).bursts.is_empty() && told(&start, PIPE).runs.is_empty());
    let after = walked(1_000);
    assert_eq!(told(&after, CABLE).bursts.len(), 1);
    let runs = told(&after, PIPE).runs;
    assert_eq!(runs.len(), 1);
    let [from, to] = runs[0];
    assert!((to - from - SECONDS_OF_STEAM).abs() < 0.1, "{runs:?}");
}

#[test]
fn the_same_tick_gives_the_same_picture_and_sparks_are_seen_in_the_dark() {
    let (game, again) = (amid_the_sparks(), amid_the_sparks());
    let eye = || Eye {
        at: [180.0, 250.0, 165.0],
        yaw: 55.0,
        pitch: 5.0,
        movement: 1.0,
    };
    let picture = |game: &Runner<Cellar>| {
        draw(
            &look::scene(game.sim(), game.tick(), eye()),
            ParticleCount::All,
        )
    };
    let one = picture(&game);
    keep(&one, "sparks");
    assert!(one == picture(&again));
    let mut dark = look::scene(game.sim(), game.tick(), eye());
    dark.lights.clear();
    dark.spots.clear();
    dark.ambient = [0.0; 3];
    let with = draw(&dark, ParticleCount::All);
    dark.emitters.retain(|emitter| emitter.catches_light);
    assert!(changed(&with, &draw(&dark, ParticleCount::All)).len() > 20);
}

#[test]
fn the_scenario_of_the_dust_room_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/dust_room.json"])
        .output()
        .expect("the scenario runner starts");
    let said = [run.stdout, run.stderr].map(|text| String::from_utf8_lossy(&text).into_owned());
    assert!(run.status.success(), "{}", said.concat());
}
