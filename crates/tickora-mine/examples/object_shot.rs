use std::path::PathBuf;

use tickora_mine::component::Generator;
use tickora_mine::{Eye, Grid, Mine, look};
use tickora_render::{AdapterChoice, Display, Renderer, ViewMode};

const LAYOUT: &str = include_str!("../../../specs/mine/layout.txt");
const USAGE: &str = "object_shot [--out DIR] [--fuel TICKS] [FILTER...] \
renders the generator, fuel can and lift from 1.5 m and 4 m, under the player's lamp and under powered lamps. \
FILTER keeps the views whose name contains any of the words.";

type View = (&'static str, f64, f64, f64, f64);

const VIEWS: [View; 8] = [
    ("generator_near", 10.0, 10.66, 270.0, -27.0),
    ("generator_far", 10.0, 11.4, 270.0, -12.0),
    ("can_near", 3.47, 2.04, 0.0, -48.0),
    ("can_far", 4.35, 2.0, 0.0, -20.0),
    ("lift_near", 1.95, 23.0, 0.0, 2.0),
    ("lift_far", 2.75, 23.0, 0.0, -4.0),
    ("lift_inside", 1.25, 23.0, 0.0, 4.0),
    ("lift_up", 1.35, 23.0, 0.0, 30.0),
];

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = PathBuf::from("target/object-shots");
    let mut fuel = 4_000;
    while args.first().is_some_and(|arg| arg.starts_with("--")) {
        let value = args.get(1).ok_or(USAGE)?.clone();
        match args[0].as_str() {
            "--out" => out = PathBuf::from(value),
            "--fuel" => fuel = value.parse().map_err(|_| USAGE)?,
            _ => return Err(USAGE.to_string()),
        }
        args.drain(..2);
    }
    let grid = Grid::parse(LAYOUT)?;
    let rows = f64::from(grid.rows());
    let mine = Mine::with_grid(grid, tickora_core::rng::Rng::from_seed(1));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, row, column, yaw, pitch) in VIEWS {
        for (light, running) in [("lamp", false), ("lit", true)] {
            let name = format!("{name}_{light}");
            if !args.is_empty() && !args.iter().any(|word| name.contains(word.as_str())) {
                continue;
            }
            let eye = Eye {
                location: [
                    (rows - 0.5 - row) * 300.0,
                    (column + 0.5) * 300.0,
                    look::EYE_HEIGHT_CM,
                ],
                yaw,
                pitch,
            };
            let generator = Generator { running, fuel };
            let scene = look::staged(&mine, 0, eye, generator, true);
            let (image, _) = renderer.render3(
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                960,
                540,
            )?;
            let path = out.join(format!("{name}.png"));
            std::fs::write(&path, image.to_png()?).map_err(|e| e.to_string())?;
            println!("{}", path.display());
        }
    }
    Ok(())
}
