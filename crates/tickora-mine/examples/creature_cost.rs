use std::time::Instant;

use tickora_mine::component::Generator;
use tickora_mine::{Dream, Mine, Start, Tile, creature, look};
use tickora_play::hunter::Act;
use tickora_render::{AdapterChoice, Display, OffscreenSurface, Renderer, Scene3, ViewMode};

const USAGE: &str = "creature_cost [hide|dream] [FRAMES [WIDTH HEIGHT]]\n\
Draws one gallery headless, in turn without the hunter, with it held still and with it walking in a new pose every frame, \
at two distances, and prints the median and 99th percentile frame time of each and of posing alone. With hide it measures the hide instead: hanging held still, and flapping. With dream it draws one gallery of the mine and views of the dream in turn instead.";
const EYE: (f64, f64) = (13.0, 7.0);
const AWAY_CM: [f64; 2] = [250.0, 800.0];
const HIDE_AWAY_CM: [f64; 2] = [66.0, 250.0];
const HIDE_FLAP_FRAMES: f64 = 15.0;
const WARMING_FRAMES: usize = 60;
const STEP_CM: f64 = 5.0;

fn sorted(times: &mut [f64]) -> (f64, f64) {
    times.sort_by(f64::total_cmp);
    (times[times.len() / 2], times[(times.len() - 1) * 99 / 100])
}

fn compare_the_dream(
    renderer: &Renderer,
    target: &mut OffscreenSurface,
    gallery: &Scene3,
    frames: usize,
) -> Result<(), String> {
    let view = |tile: Tile, yaw: i32| {
        let asleep = Mine::starting(1, Start::Dream)
            .dreaming(Dream::already_in_the_stable)
            .dreaming(|dream| dream.standing_at(tile, yaw, 0));
        look::scene3(&asleep, 40, look::eye(&asleep))
    };
    let with_her = |tile: Tile, hers: Tile, yaw: i32| {
        let awake = Mine::starting(1, Start::Dream)
            .dreaming(Dream::already_in_the_stable)
            .dreaming(|dream| dream.standing_at(tile, yaw, 0))
            .dreaming(|dream| dream.with_the_mare_at(hers, tile, Act::Prowl));
        look::scene3(&awake, 40, look::eye(&awake))
    };
    let views = [
        ("mine gallery", gallery.clone()),
        ("dream cage", view(Tile::new(70, 12), 0)),
        ("dream stable", view(Tile::new(60, 12), 0)),
        ("dream ledge", view(Tile::new(38, 12), 0)),
        ("dream gate", view(Tile::new(5, 11), 2_000)),
        (
            "stable, mare",
            with_her(Tile::new(60, 12), Tile::new(57, 12), 0),
        ),
        (
            "ledge, mare",
            with_her(Tile::new(38, 12), Tile::new(36, 12), 0),
        ),
    ];
    let mut times = views.each_ref().map(|_| Vec::new());
    for frame in 0..WARMING_FRAMES + frames {
        for ((_, scene), times) in views.iter().zip(&mut times) {
            let start = Instant::now();
            renderer.draw3(
                target,
                scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )?;
            if frame >= WARMING_FRAMES {
                times.push(start.elapsed().as_secs_f64() * 1_000.0);
            }
        }
    }
    for ((name, scene), times) in views.iter().zip(&mut times) {
        let (median, p99) = sorted(times);
        let triangles: usize = scene
            .instances
            .iter()
            .map(|instance| instance.mesh.triangle_count())
            .sum();
        println!("{name:<13} {triangles:6} triangles  median_ms {median:7.3}  p99_ms {p99:7.3}");
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let what = std::env::args().nth(1);
    let of_the_hide = what.as_deref() == Some("hide");
    let of_the_dream = what.as_deref() == Some("dream");
    let numbers: Vec<u32> = std::env::args()
        .skip(if of_the_hide || of_the_dream { 2 } else { 1 })
        .map(|arg| arg.parse().map_err(|_| USAGE.to_string()))
        .collect::<Result<_, _>>()?;
    let frames = numbers.first().copied().unwrap_or(600).max(1) as usize;
    let size = match numbers.get(1..3) {
        Some(&[width, height]) => (width, height),
        _ => (1920, 1080),
    };
    let mine = Mine::starting(1, Start::Underground);
    let generator = Generator {
        running: true,
        fuel: 1_000,
    };
    let eye = look::eye_at(mine.grid(), EYE, 0.0, -4.0);
    let mut empty = look::staged(&mine, 0, eye, generator, true);
    creature::vanish(&mut empty);
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(size.0, size.1)?;
    let mut everything = empty.clone();
    look::stock(&mut everything);
    renderer.preload_offscreen(&mut target, &everything, &Display::default())?;
    let info = renderer.info();
    println!("{} ({}), {}x{}", info.name, info.backend, size.0, size.1);
    if of_the_dream {
        return compare_the_dream(&renderer, &mut target, &empty, frames);
    }
    let ahead = eye.yaw.to_radians();
    let hanging = Mine::starting(1, Start::Underground).with_the_hide_at(Tile::new(9, 7));
    let small = creature::hide::Body::of(&hanging, 0, eye.location).ok_or("the hide hangs")?;
    for away in if of_the_hide { HIDE_AWAY_CM } else { AWAY_CM } {
        let mut body = creature::Body::of(&mine, 0, eye.location);
        body.at = [
            eye.location[0] + ahead.cos() * away,
            eye.location[1] + ahead.sin() * away,
        ];
        body.heading = eye.yaw + 180.0;
        let mut held = empty.clone();
        let show = |scene: &mut Scene3, body: &creature::Body, frame: Option<usize>| {
            if of_the_hide {
                let mut small = match frame {
                    Some(frame) => small.posed_as("fly", frame as f64 / HIDE_FLAP_FRAMES),
                    None => small,
                };
                small.at = [body.at[0], body.at[1], eye.location[2]];
                creature::hide::appear(scene, &small);
            } else {
                creature::appear(scene, body);
            }
        };
        show(&mut held, &body, None);
        let mut times = [const { Vec::new() }; 4];
        for frame in 0..WARMING_FRAMES + frames {
            let mut walking = empty.clone();
            body.stride(frame as f64 * STEP_CM);
            let start = Instant::now();
            show(&mut walking, &body, Some(frame));
            let posing = start.elapsed();
            let mut draw = |scene: &Scene3| -> Result<f64, String> {
                let start = Instant::now();
                renderer.draw3(
                    &mut target,
                    scene,
                    &scene.camera,
                    ViewMode::Lit,
                    &Display::default(),
                    &[],
                )?;
                Ok(start.elapsed().as_secs_f64() * 1_000.0)
            };
            let drawn = [draw(&empty)?, draw(&held)?, draw(&walking)?];
            if frame >= WARMING_FRAMES {
                for (times, time) in times.iter_mut().zip(drawn) {
                    times.push(time);
                }
                times[3].push(posing.as_secs_f64() * 1_000.0);
            }
        }
        println!("{away} cm away, {frames} frames of each");
        for (name, times) in ["without it", "held still", "moving", "posing alone"]
            .iter()
            .zip(&mut times)
        {
            let (median, p99) = sorted(times);
            println!("{name:<13} median_ms {median:7.3}  p99_ms {p99:7.3}");
        }
    }
    Ok(())
}
