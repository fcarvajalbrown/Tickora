use std::time::Instant;

use tickora_mine::component::Generator;
use tickora_mine::{Eye, Mine, look};
use tickora_render::{AdapterChoice, Display, Fog, Post, Renderer, Scene3, ViewMode};

const USAGE: &str = "effect_cost [ROUNDS [WIDTH HEIGHT]]\n\
Draws views of the coal mine headless with each air and film effect alone, round robin, \
and prints the median frame time of each.";
const TILE_CM: f64 = 300.0;

#[derive(Clone, Copy)]
enum Effects {
    None,
    Fog,
    Haze,
    Bloom,
    Grain,
    Vignette,
    Saturation,
    All,
}

const VARIANTS: [(&str, Effects); 8] = [
    ("none", Effects::None),
    ("fog", Effects::Fog),
    ("haze", Effects::Haze),
    ("bloom", Effects::Bloom),
    ("grain", Effects::Grain),
    ("vignette", Effects::Vignette),
    ("saturation", Effects::Saturation),
    ("all", Effects::All),
];

fn only(full: &Scene3, effects: Effects) -> Scene3 {
    let mut scene = full.clone();
    if matches!(effects, Effects::All) {
        return scene;
    }
    scene.fog = Fog::default();
    scene.post = Post::default();
    if !matches!(effects, Effects::Haze) {
        for spot in &mut scene.spots {
            spot.haze = 0.0;
        }
    }
    match effects {
        Effects::Fog => scene.fog = full.fog,
        Effects::Bloom => scene.post.bloom = full.post.bloom,
        Effects::Grain => scene.post.grain = full.post.grain,
        Effects::Vignette => scene.post.vignette = full.post.vignette,
        Effects::Saturation => scene.post.saturation = full.post.saturation,
        Effects::None | Effects::Haze | Effects::All => {}
    }
    scene
}

fn views() -> Vec<Scene3> {
    let mine = Mine::new(1);
    let rows = f64::from(mine.grid().rows());
    let generator = Generator {
        running: true,
        fuel: 1_000,
    };
    [
        ((20.0, 3.0), 90.0),
        ((13.0, 7.0), 0.0),
        ((8.0, 6.3), 270.0),
        ((3.2, 23.0), 0.0),
    ]
    .into_iter()
    .map(|((row, column), yaw)| {
        let eye = Eye {
            location: [
                (rows - 0.5 - row) * TILE_CM,
                (column + 0.5) * TILE_CM,
                look::EYE_HEIGHT_CM,
            ],
            yaw,
            pitch: -4.0,
        };
        look::staged(&mine, 0, eye, generator, true)
    })
    .collect()
}

fn median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn main() -> Result<(), String> {
    let numbers: Vec<u32> = std::env::args()
        .skip(1)
        .map(|arg| arg.parse().map_err(|_| USAGE.to_string()))
        .collect::<Result<_, _>>()?;
    let rounds = numbers.first().copied().unwrap_or(100).max(1);
    let size = match numbers.get(1..3) {
        Some(&[width, height]) => (width, height),
        _ => (1920, 1080),
    };
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(size.0, size.1)?;
    let scenes: Vec<Vec<Scene3>> = views()
        .iter()
        .map(|full| {
            VARIANTS
                .iter()
                .map(|&(_, effects)| only(full, effects))
                .collect()
        })
        .collect();
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); VARIANTS.len()];
    for round in 0..rounds as usize {
        for view in &scenes {
            let mut draw = |scene: &Scene3| {
                renderer.draw3(
                    &mut target,
                    scene,
                    &scene.camera,
                    ViewMode::Lit,
                    &Display::default(),
                    &[],
                )
            };
            draw(&view[0])?;
            for step in 0..VARIANTS.len() {
                let variant = (round + step) % VARIANTS.len();
                let start = Instant::now();
                draw(&view[variant])?;
                times[variant].push(start.elapsed().as_secs_f64() * 1_000.0);
            }
        }
    }
    let info = renderer.info();
    println!(
        "adapter: {} ({}), {}x{}, {} views, {rounds} rounds",
        info.name,
        info.backend,
        size.0,
        size.1,
        scenes.len()
    );
    let base = median(&mut times[0]);
    for ((name, _), samples) in VARIANTS.iter().zip(&mut times) {
        let value = median(samples);
        println!(
            "{name:<11} median_ms {value:7.3}  added {:+.3}",
            value - base
        );
    }
    Ok(())
}
