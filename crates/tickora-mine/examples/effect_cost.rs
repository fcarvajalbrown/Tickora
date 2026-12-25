use std::time::Instant;

use tickora_mine::component::Generator;
use tickora_mine::lantern::Light;
use tickora_mine::{Mine, Start, Tile, look};
use tickora_render::{AdapterChoice, Display, Fog, Post, Renderer, Scene3, ViewMode};

const USAGE: &str = "effect_cost [--surface | --events | --lantern] [ROUNDS [WIDTH HEIGHT]]\n\
Draws views of the coal mine headless with each air and film effect alone, round robin, \
and prints the median, 99th percentile and longest frame time of each. --surface draws the yard, the shed and the stair. \
--events holds each of the roof falls and the lift for 60 frames a round instead. \
--lantern compares the lantern out, its beam and its glow.";

const UNDERGROUND: [((f64, f64), f64); 4] = [
    ((20.0, 3.0), 90.0),
    ((13.0, 7.0), 0.0),
    ((8.0, 6.3), 270.0),
    ((3.2, 23.0), 0.0),
];
const SURFACE: [((f64, f64), f64); 4] = [
    ((31.6, 3.0), 0.0),
    ((29.0, 3.0), 0.0),
    ((26.6, 3.0), 180.0),
    ((20.0, 3.0), 180.0),
];

const HELD_FRAMES: usize = 60;
const WARMING_FRAMES: usize = 40;

#[derive(Clone, Copy)]
enum Effects {
    None,
    Fog,
    Haze,
    Bloom,
    Grain,
    Vignette,
    Saturation,
    ContactShadows,
    All,
}

const VARIANTS: [(&str, Effects); 9] = [
    ("none", Effects::None),
    ("fog", Effects::Fog),
    ("haze", Effects::Haze),
    ("bloom", Effects::Bloom),
    ("grain", Effects::Grain),
    ("vignette", Effects::Vignette),
    ("saturation", Effects::Saturation),
    ("contact shadows", Effects::ContactShadows),
    ("all", Effects::All),
];

const LANTERN: [(&str, Option<Light>); 3] = [
    ("out", None),
    ("beam", Some(Light::Beam)),
    ("glow", Some(Light::Glow)),
];

fn only(full: &Scene3, effects: Effects) -> Scene3 {
    let mut scene = full.clone();
    if matches!(effects, Effects::All) {
        return scene;
    }
    scene.fog = Fog::default();
    scene.post = Post::default();
    scene.ssao = Default::default();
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
        Effects::ContactShadows => scene.ssao = full.ssao,
        Effects::Saturation => scene.post.saturation = full.post.saturation,
        Effects::None | Effects::Haze | Effects::All => {}
    }
    scene
}

fn views(places: [((f64, f64), f64); 4]) -> Vec<Scene3> {
    let mine = Mine::starting(1, Start::Underground);
    let generator = Generator {
        running: true,
        fuel: 1_000,
    };
    places
        .into_iter()
        .map(|(at, yaw)| {
            let eye = look::eye_at(mine.grid(), at, yaw, -4.0);
            look::staged(&mine, 0, eye, generator, true)
        })
        .collect()
}

fn lanterns() -> Vec<Vec<Scene3>> {
    let mine = |shut| Mine::starting(1, Start::Underground).with_the_shutter(shut);
    let dark = Generator {
        running: false,
        fuel: 0,
    };
    UNDERGROUND
        .iter()
        .map(|&(at, yaw)| {
            LANTERN.map(|(_, light)| {
                let mine = mine(light != Some(Light::Glow));
                let eye = look::eye_at(mine.grid(), at, yaw, 0.0);
                look::staged(&mine, 0, eye, dark, light.is_some())
            })
        })
        .map(Vec::from)
        .collect()
}

fn events() -> Vec<(&'static str, Scene3)> {
    const WEAK: Tile = Tile { row: 6, column: 10 };
    const ARCH: Tile = Tile { row: 23, column: 3 };
    let gallery = ((7.7, 10.0), 0.0);
    let stair = ((20.6, 3.0), 180.0);
    let lift = ((3.2, 23.0), 0.0);
    let mine = || Mine::starting(1, Start::Underground);
    let generator = Generator {
        running: true,
        fuel: 1_000,
    };
    [
        ("roof standing", gallery, mine()),
        ("roof in dust", gallery, mine().with_fallen_roof(WEAK, 60)),
        ("roof settled", gallery, mine().with_fallen_roof(WEAK, 600)),
        ("way in open", stair, mine()),
        ("way in dust", stair, mine().with_fallen_roof(ARCH, 60)),
        ("way in closed", stair, mine().with_fallen_roof(ARCH, 600)),
        ("lift away", lift, mine()),
        ("lift landed", lift, mine().with_cage_after(720)),
    ]
    .into_iter()
    .map(|(name, (at, yaw), mine)| {
        let eye = look::eye_at(mine.grid(), at, yaw, 0.0);
        (name, look::staged(&mine, 0, eye, generator, true))
    })
    .collect()
}

fn time_events(renderer: &Renderer, rounds: usize, size: (u32, u32)) -> Result<(), String> {
    let mut target = renderer.offscreen(size.0, size.1)?;
    let scenes = events();
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); scenes.len()];
    for _ in 0..rounds {
        for ((_, scene), samples) in scenes.iter().zip(&mut times) {
            for frame in 0..WARMING_FRAMES + HELD_FRAMES {
                let start = Instant::now();
                renderer.draw3(
                    &mut target,
                    scene,
                    &scene.camera,
                    ViewMode::Lit,
                    &Display::default(),
                    &[],
                )?;
                if frame >= WARMING_FRAMES {
                    samples.push(start.elapsed().as_secs_f64() * 1_000.0);
                }
            }
        }
    }
    println!(
        "{}, {}x{}, {rounds} rounds",
        renderer.info().name,
        size.0,
        size.1
    );
    for ((name, scene), samples) in scenes.iter().zip(&mut times) {
        let triangles: usize = scene
            .instances
            .iter()
            .map(|instance| instance.mesh.triangle_count())
            .sum();
        println!(
            "{name:<14} median_ms {:7.3}  p99_ms {:7.3}  max_ms {:7.3}  triangles {triangles}",
            median(samples),
            samples[(samples.len() - 1) * 99 / 100],
            samples[samples.len() - 1]
        );
    }
    Ok(())
}

fn median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let surface = args.first().is_some_and(|arg| arg == "--surface");
    let lantern = args.first().is_some_and(|arg| arg == "--lantern");
    let events = args.first().is_some_and(|arg| arg == "--events");
    if surface || events || lantern {
        args.remove(0);
    }
    let numbers: Vec<u32> = args
        .iter()
        .map(|arg| arg.parse().map_err(|_| USAGE.to_string()))
        .collect::<Result<_, _>>()?;
    let rounds = numbers.first().copied().unwrap_or(100).max(1);
    let size = match numbers.get(1..3) {
        Some(&[width, height]) => (width, height),
        _ => (1920, 1080),
    };
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    if events {
        return time_events(&renderer, rounds as usize, size);
    }
    let mut target = renderer.offscreen(size.0, size.1)?;
    let names: Vec<&str> = if lantern {
        LANTERN.iter().map(|(name, _)| *name).collect()
    } else {
        VARIANTS.iter().map(|(name, _)| *name).collect()
    };
    let scenes: Vec<Vec<Scene3>> = if lantern {
        lanterns()
    } else {
        views(if surface { SURFACE } else { UNDERGROUND })
            .iter()
            .map(|full| {
                VARIANTS
                    .iter()
                    .map(|&(_, effects)| only(full, effects))
                    .collect()
            })
            .collect()
    };
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); names.len()];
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
            for step in 0..names.len() {
                let variant = (round + step) % names.len();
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
    for (name, samples) in names.iter().zip(&mut times) {
        let value = median(samples);
        println!(
            "{name:<11} median_ms {value:7.3}  added {:+.3}  p99_ms {:7.3}  max_ms {:7.3}",
            value - base,
            samples[(samples.len() - 1) * 99 / 100],
            samples[samples.len() - 1]
        );
    }
    Ok(())
}
