use std::path::PathBuf;
use std::time::Instant;

use starter_game::cellar::Cellar;
use starter_game::look::{self, Eye};
use tickora_app::Place;
use tickora_render::{AdapterChoice, Display, Renderer, Scene3, ViewMode};

const USAGE: &str = "places (draw DIR | time [ROUNDS]) [WIDTH HEIGHT]\n\
Five places of the starter with the lamp lit, drawn without a window. \
draw writes one picture of each; time prints the median and the 99th percentile of a frame of each.";
const USUAL: (u32, u32) = (1920, 1080);
const WARMING_FRAMES: usize = 40;
const HELD_FRAMES: usize = 60;
const EYES_CM: f64 = 165.0;

const PLACES: [(&str, &str, [f64; 2], f64, f64); 5] = [
    ("start", "cellar", [2_540.0, 260.0], 140.0, -8.0),
    ("hall", "cellar", [1_300.0, 1_120.0], 90.0, -4.0),
    ("way_out", "cellar", [300.0, 960.0], -90.0, 4.0),
    ("small_room", "small_room", [120.0, 180.0], 50.0, -4.0),
    ("workshop", "workshop", [110.0, 340.0], -50.0, -14.0),
];

fn scenes() -> Result<Vec<(&'static str, Scene3)>, String> {
    PLACES
        .into_iter()
        .map(|(name, level, [x, y], yaw, pitch)| {
            let cellar = Cellar::at(1, Place::named(level))?;
            let eye = Eye {
                at: [x, y, EYES_CM],
                yaw,
                pitch,
                creature: None,
            };
            Ok((name, look::scene(&cellar, 0, eye)))
        })
        .collect()
}

fn draw(renderer: &Renderer, folder: PathBuf, (width, height): (u32, u32)) -> Result<(), String> {
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    for (name, scene) in scenes()? {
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
    let scenes = scenes()?;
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
            "{name:<10} median_ms {:6.3}  p99_ms {:6.3}  triangles {triangles}",
            times[times.len() / 2],
            times[(times.len() - 1) * 99 / 100],
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize| -> Result<Option<u32>, String> {
        let given = arguments.get(at).map(|given| given.parse());
        given.transpose().map_err(|_| USAGE.to_string())
    };
    let size = match (number(2)?, number(3)?) {
        (Some(width), Some(height)) => (width, height),
        _ => USUAL,
    };
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    match arguments.first().map(String::as_str) {
        Some("draw") => {
            let folder = arguments.get(1).ok_or(USAGE)?;
            draw(&renderer, PathBuf::from(folder), size)
        }
        Some("time") => {
            let rounds = number(1)?.unwrap_or(5).max(1);
            time(&renderer, rounds as usize, size)
        }
        _ => Err(USAGE.to_string()),
    }
}
