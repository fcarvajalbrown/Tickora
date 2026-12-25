use std::time::Instant;

use tickora_mine::component::Generator;
use tickora_mine::{Mine, Start, creature, look};
use tickora_render::{AdapterChoice, Display, Renderer, Scene3, ViewMode};

const USAGE: &str = "creature_cost [FRAMES [WIDTH HEIGHT]]\n\
Draws one gallery headless, in turn without the hunter, with it held still and with it walking in a new pose every frame, \
at two distances, and prints the median and 99th percentile frame time of each and of posing alone.";
const EYE: (f64, f64) = (13.0, 7.0);
const AWAY_CM: [f64; 2] = [250.0, 800.0];
const WARMING_FRAMES: usize = 60;
const STEP_CM: f64 = 5.0;

fn sorted(times: &mut [f64]) -> (f64, f64) {
    times.sort_by(f64::total_cmp);
    (times[times.len() / 2], times[(times.len() - 1) * 99 / 100])
}

fn main() -> Result<(), String> {
    let numbers: Vec<u32> = std::env::args()
        .skip(1)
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
    let ahead = eye.yaw.to_radians();
    for away in AWAY_CM {
        let mut body = creature::Body::of(&mine, 0, eye.location);
        body.at = [
            eye.location[0] + ahead.cos() * away,
            eye.location[1] + ahead.sin() * away,
        ];
        body.heading = eye.yaw + 180.0;
        let mut held = empty.clone();
        creature::appear(&mut held, &body);
        let mut times = [const { Vec::new() }; 4];
        for frame in 0..WARMING_FRAMES + frames {
            let mut walking = empty.clone();
            body.stride(frame as f64 * STEP_CM);
            let start = Instant::now();
            creature::appear(&mut walking, &body);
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
        for (name, times) in ["without it", "held still", "walking", "posing alone"]
            .iter()
            .zip(&mut times)
        {
            let (median, p99) = sorted(times);
            println!("{name:<13} median_ms {median:7.3}  p99_ms {p99:7.3}");
        }
    }
    Ok(())
}
