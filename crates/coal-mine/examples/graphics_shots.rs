use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use coal_mine::graphics::{Flattened, Preset};
use coal_mine::settings::{Field, Settings};
use tickora_mine::component::Generator;
use tickora_mine::{Eye, Mine, Start, Tile, look};
use tickora_render::{AdapterChoice, Display, Renderer, Scene3, ViewMode};

const USAGE: &str = "graphics_shots [--out DIR] [ROUNDS]\n\
Draws views of the coal mine headless at 1920x1080 for every graphics preset and every switch \
turned once from Epic, writes a picture of each and prints the median frame time of each, \
with its textures already loaded.";
const SIZE: (u32, u32) = (1920, 1080);
const SWITCHES: [Field; 15] = [
    Field::Shadows,
    Field::ShadowFilter,
    Field::ContactShadows,
    Field::NormalMaps,
    Field::Specular,
    Field::RealSurfaces,
    Field::SmoothEdges,
    Field::Filtering,
    Field::Fog,
    Field::Haze,
    Field::Bloom,
    Field::Grain,
    Field::Vignette,
    Field::ColourGrade,
    Field::BeamPattern,
];

fn views() -> Vec<Scene3> {
    let mine = Mine::starting(1, Start::Underground);
    let generator = Generator {
        running: true,
        fuel: 1_000,
    };
    [
        ((20, 3), 90.0),
        ((13, 7), 0.0),
        ((8, 6), 270.0),
        ((10, 11), 270.0),
        ((1, 8), 90.0),
    ]
    .into_iter()
    .map(|((row, column), yaw)| {
        let at = mine.grid().centre(Tile::new(row, column));
        let eye = Eye {
            location: [at.x.to_f64(), at.y.to_f64(), look::EYE_HEIGHT_CM],
            yaw,
            pitch: -8.0,
        };
        look::staged(&mine, 0, eye, generator, true)
    })
    .collect()
}

fn variants() -> Vec<(String, Settings)> {
    let presets = Preset::ALL.into_iter().map(|preset| {
        let settings = Settings {
            graphics: preset.graphics(),
            ..Settings::default()
        };
        (preset.words().english.to_lowercase(), settings)
    });
    let switches = SWITCHES.into_iter().map(|field| {
        let mut settings = Settings::default();
        settings.adjust(field, -1);
        let name = format!("{field:?}-{}", settings.value_text(field));
        (name.to_lowercase().replace(' ', "-"), settings)
    });
    presets.chain(switches).collect()
}

fn median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn main() -> Result<(), String> {
    let mut folder = PathBuf::from("work/graphics-shots");
    let mut rounds = 60;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        if argument == "--out" {
            folder = PathBuf::from(arguments.next().ok_or(USAGE)?);
        } else {
            rounds = argument.parse().map_err(|_| USAGE.to_string())?;
        }
    }
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(SIZE.0, SIZE.1)?;
    let variants = variants();
    let mut flattened = Flattened::default();
    let scenes: Vec<Vec<(Scene3, Display)>> = views()
        .iter()
        .map(|full| {
            variants
                .iter()
                .map(|(_, settings)| {
                    let mut scene = full.clone();
                    settings.graphics.apply(&mut scene, &mut flattened);
                    let display = Display {
                        shadow_quality: settings.graphics.shadow_filter,
                        ..Display::default()
                    };
                    (scene, display)
                })
                .collect()
        })
        .collect();
    let mut draw = |(scene, display): &(Scene3, Display)| {
        renderer.draw3(
            &mut target,
            scene,
            &scene.camera,
            ViewMode::Lit,
            display,
            &[],
        )
    };
    for (view, row) in scenes.iter().enumerate() {
        for ((name, _), (scene, display)) in variants.iter().zip(row) {
            let (image, _) =
                renderer.render3(scene, &scene.camera, ViewMode::Lit, display, SIZE.0, SIZE.1)?;
            let path = folder.join(format!("view{view}-{name}.png"));
            fs::write(path, image.to_png()?).map_err(|e| e.to_string())?;
        }
    }
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); variants.len()];
    for round in 0..rounds {
        for row in &scenes {
            for step in 0..row.len() {
                let variant = (round + step) % row.len();
                draw(&row[variant])?;
                let start = Instant::now();
                draw(&row[variant])?;
                times[variant].push(start.elapsed().as_secs_f64() * 1_000.0);
            }
        }
    }
    let info = renderer.info();
    println!("adapter: {} ({})", info.name, info.backend);
    for ((name, _), samples) in variants.iter().zip(&mut times) {
        if !samples.is_empty() {
            let value = median(samples);
            println!("{name:<22} median_ms {value:7.3}");
        }
    }
    Ok(())
}
