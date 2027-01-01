use std::path::PathBuf;
use std::time::Instant;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::look::{self, Eye};
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_render::{AdapterChoice, Display, Renderer, Scene3, ViewMode};

const USAGE: &str = "places (draw DIR | dark DIR | time [ROUNDS]) [WIDTH HEIGHT]\n\
places ticks [ROUNDS]\n\
Places of the starter, drawn without a window. \
draw writes one picture of each with the lamp lit, dark one with the lamp out; time prints the median and the 99th percentile of a frame of each. \
ticks prints the same of a tick of the cellar, for a player who waits a minute.";
const USUAL: (u32, u32) = (1920, 1080);
const WARMING_FRAMES: usize = 40;
const HELD_FRAMES: usize = 60;
const EYES_CM: f64 = 165.0;
const UNDER_WATER_CM: f64 = -150.0;
const TICKS_OF_A_MINUTE: u32 = 3_600;

struct View {
    name: &'static str,
    level: &'static str,
    at: [f64; 2],
    yaw: f64,
    pitch: f64,
    eye: f64,
}

const fn view(name: &'static str, level: &'static str, at: [f64; 2], yaw: f64, pitch: f64) -> View {
    View {
        name,
        level,
        at,
        yaw,
        pitch,
        eye: EYES_CM,
    }
}

const fn under_water(view: View) -> View {
    View {
        eye: UNDER_WATER_CM,
        ..view
    }
}

const PLACES: [View; 40] = [
    view("start", "cellar", [2_540.0, 260.0], 140.0, -8.0),
    view("hall", "cellar", [1_300.0, 1_120.0], 90.0, -4.0),
    view("way_out", "cellar", [300.0, 960.0], -90.0, 4.0),
    view("lantern", "cellar", [2_540.0, 560.0], -159.0, -6.0),
    view("lantern_near", "cellar", [2_040.0, 420.0], -138.0, -28.0),
    view("cellar_note", "cellar", [2_020.0, 440.0], -121.0, -28.0),
    view("ring", "cellar", [2_100.0, 1_060.0], 0.0, -10.0),
    view("ring_corner", "cellar", [2_500.0, 1_900.0], 180.0, -6.0),
    view("oil", "cellar", [2_330.0, 2_540.0], 128.0, -20.0),
    view("oil_way", "cellar", [2_100.0, 2_240.0], 90.0, -6.0),
    view("cellar_key", "cellar", [2_020.0, 2_600.0], 51.0, -44.0),
    view("oil_room", "cellar", [2_540.0, 2_860.0], -140.0, -4.0),
    view("middle_room", "cellar", [930.0, 1_500.0], 20.0, 2.0),
    view("pillars", "cellar", [1_330.0, 2_860.0], -150.0, -8.0),
    view("west", "cellar", [900.0, 340.0], 30.0, -6.0),
    view("door", "cellar", [1_120.0, 900.0], 180.0, -4.0),
    view("door_near", "cellar", [860.0, 900.0], 180.0, -8.0),
    view("hatch", "cellar", [520.0, 640.0], -120.0, 16.0),
    view("small_room", "small_room", [120.0, 180.0], 50.0, -4.0),
    view("key", "small_room", [490.0, 500.0], 43.0, -36.0),
    view("key_near", "small_room", [600.0, 604.0], 43.0, -66.0),
    view("note", "small_room", [150.0, 440.0], 163.0, -14.0),
    view("lamp", "small_room", [460.0, 330.0], 130.0, 14.0),
    view("workshop", "workshop", [110.0, 340.0], -50.0, -14.0),
    view("bottle", "breaking_room", [200.0, 120.0], 90.0, -48.0),
    view("boards", "breaking_room", [290.0, 160.0], 90.0, -16.0),
    view("hall_door", "stone_hall", [120.0, 400.0], 0.0, 0.0),
    view("hall_hands", "stone_hall", [240.0, 410.0], 65.0, -14.0),
    view("hall_whole", "stone_hall", [500.0, 60.0], 32.0, 2.0),
    view("hall_soot", "stone_hall", [700.0, 600.0], 90.0, 0.0),
    view("hiding_place", "hunting_room", [-380.0, 460.0], 90.0, -6.0),
    view(
        "hunt_from_hiding",
        "hunting_room",
        [-150.0, 700.0],
        0.0,
        0.0,
    ),
    view("hunt_left", "hunting_room", [100.0, 100.0], 40.0, 0.0),
    view("hunt_far", "hunting_room", [1_700.0, 1_300.0], -140.0, 0.0),
    view("flooded", "flooded_room", [330.0, 300.0], 0.0, -14.0),
    under_water(view(
        "flooded_under",
        "flooded_room",
        [980.0, 300.0],
        0.0,
        0.0,
    )),
    view("rails", "rail_room", [60.0, 560.0], -8.0, -6.0),
    view("rails_switch", "rail_room", [760.0, 420.0], -14.0, -22.0),
    view("rails_chain", "rail_room", [1_240.0, 820.0], -128.0, 2.0),
    view("rails_flat_cart", "rail_room", [360.0, 660.0], 20.0, -18.0),
];

fn played(level: &str, lamp_is_lit: bool) -> Result<Runner<Cellar>, String> {
    let mut runner = Runner::new(Cellar::at(1, Place::named(level))?, 1);
    if !lamp_is_lit {
        let mut log = InputLog::new();
        log.push(0, Command::Lamp);
        runner.step(&log);
    }
    Ok(runner)
}

fn scenes(lamp_is_lit: bool) -> Result<Vec<(&'static str, Scene3)>, String> {
    PLACES
        .into_iter()
        .map(|view| {
            let played = played(view.level, lamp_is_lit)?;
            let [x, y] = view.at;
            let eye = Eye {
                at: [x, y, view.eye],
                yaw: view.yaw,
                pitch: view.pitch,
                movement: 1.0,
            };
            Ok((view.name, look::scene(played.sim(), 0, eye)))
        })
        .collect()
}

fn draw(
    renderer: &Renderer,
    folder: PathBuf,
    lamp_is_lit: bool,
    (width, height): (u32, u32),
) -> Result<(), String> {
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    for (name, scene) in scenes(lamp_is_lit)? {
        let display = Display::default();
        let lit = ViewMode::Lit;
        let (image, _) = renderer.render3(&scene, &scene.camera, lit, &display, width, height)?;
        let file = folder.join(format!("{name}.png"));
        std::fs::write(&file, image.to_png()?).map_err(|error| error.to_string())?;
        println!("{}", file.display());
    }
    Ok(())
}

fn time(renderer: &Renderer, rounds: usize, (width, height): (u32, u32)) -> Result<(), String> {
    let mut target = renderer.offscreen(width, height)?;
    let scenes = scenes(true)?;
    let mut times = vec![Vec::new(); scenes.len()];
    for _ in 0..rounds {
        for ((_, scene), times) in scenes.iter().zip(&mut times) {
            for frame in 0..WARMING_FRAMES + HELD_FRAMES {
                let started = Instant::now();
                let display = Display::default();
                let lit = ViewMode::Lit;
                renderer.draw3(&mut target, scene, &scene.camera, lit, &display, &[])?;
                if frame >= WARMING_FRAMES {
                    times.push(started.elapsed().as_secs_f64() * 1_000.0);
                }
            }
        }
    }
    println!("{}, {width}x{height}", renderer.info().name);
    for ((name, scene), times) in scenes.iter().zip(&mut times) {
        times.sort_by(f64::total_cmp);
        let meshes = scene.instances.iter();
        let triangles: usize = meshes.map(|it| it.mesh.triangle_count()).sum();
        println!(
            "{name:<12} median_ms {:6.3}  p99_ms {:6.3}  triangles {triangles}",
            times[times.len() / 2],
            times[(times.len() - 1) * 99 / 100],
        );
    }
    Ok(())
}

fn time_of_ticks(rounds: u64) -> Result<(), String> {
    let mut times = Vec::new();
    for seed in 1..=rounds {
        let cellar = Cellar::at(seed, Place::named("cellar"))?;
        let mut runner = Runner::new(cellar, seed);
        let nothing_pressed = InputLog::new();
        for _ in 0..TICKS_OF_A_MINUTE {
            let started = Instant::now();
            runner.step(&nothing_pressed);
            times.push(started.elapsed().as_secs_f64() * 1_000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    println!(
        "a tick       median_ms {:6.4}  p99_ms {:6.4}  of {}",
        times[times.len() / 2],
        times[(times.len() - 1) * 99 / 100],
        times.len(),
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize| -> Result<Option<u32>, String> {
        let given = arguments.get(at).map(|given| given.parse());
        given.transpose().map_err(|_| USAGE.to_string())
    };
    if arguments.first().is_some_and(|first| first == "ticks") {
        return time_of_ticks(number(1)?.unwrap_or(8).max(1).into());
    }
    let size = match (number(2)?, number(3)?) {
        (Some(width), Some(height)) => (width, height),
        _ => USUAL,
    };
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    match arguments.first().map(String::as_str) {
        Some(how @ ("draw" | "dark")) => {
            let folder = arguments.get(1).ok_or(USAGE)?;
            draw(&renderer, PathBuf::from(folder), how == "draw", size)
        }
        Some("time") => {
            let rounds = number(1)?.unwrap_or(5).max(1);
            time(&renderer, rounds as usize, size)
        }
        _ => Err(USAGE.to_string()),
    }
}
