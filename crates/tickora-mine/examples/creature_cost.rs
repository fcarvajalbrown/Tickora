use std::time::Instant;

use tickora_mine::component::Generator;
use tickora_mine::{Dream, Mine, Start, Tile, creature, look};
use tickora_play::hunter::Act;
use tickora_render::{
    AdapterChoice, Display, Effect, OffscreenSurface, Renderer, Scene3, ViewMode,
};

const USAGE: &str = "creature_cost [hide|dream|chase] [FRAMES [WIDTH HEIGHT]]\n\
Draws one gallery headless, in turn without the hunter, with it held still and with it walking in a new pose every frame, \
at two distances, and prints the median and 99th percentile frame time of each and of posing alone. With hide it measures the hide instead: hanging held still, and flapping. With dream it draws one gallery of the mine and views of the dream in turn instead. \
With chase it draws each of the three monsters coming at the player from 2 m in a new pose every frame, beside the same view without it, and prints the time of the processor and of the card apart, with the sums for a GTX 1080.";
const EYE: (f64, f64) = (13.0, 7.0);
const AWAY_CM: [f64; 2] = [250.0, 800.0];
const HIDE_AWAY_CM: [f64; 2] = [66.0, 250.0];
const HIDE_FLAP_FRAMES: f64 = 15.0;
const CHASE_CM: f64 = 200.0;
const CHASE_CYCLE_FRAMES: f64 = 24.0;
const GTX_1080_CARD: f64 = 1.43;
const GTX_1080_PROCESSOR: f64 = 1.25;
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

type Shown = Box<dyn Fn(&mut Scene3, f64)>;

fn chases(gallery: &Scene3) -> Result<Vec<(&'static str, Scene3, Shown)>, String> {
    let ahead_of = |scene: &Scene3, away: f64| {
        let eye = scene.camera.location;
        let yaw = scene.camera.rotation.yaw;
        let (sine, cosine) = yaw.to_radians().sin_cos();
        ([eye[0] + cosine * away, eye[1] + sine * away], yaw + 180.0)
    };
    let mine = Mine::starting(1, Start::Underground);
    let mut stooper = creature::Body::of(&mine, 0, gallery.camera.location);
    (stooper.at, stooper.heading) = ahead_of(gallery, CHASE_CM);
    stooper.hunt = 1.0;
    let hanging = Mine::starting(1, Start::Underground).with_the_hide_at(Tile::new(9, 7));
    let mut hide =
        creature::hide::Body::of(&hanging, 0, gallery.camera.location).ok_or("the hide hangs")?;
    let ([x, y], heading) = ahead_of(gallery, CHASE_CM);
    (hide.at, hide.heading) = ([x, y, gallery.camera.location[2]], heading);
    let (his, hers) = (Tile::new(60, 12), Tile::new(57, 12));
    let awake = Mine::starting(1, Start::Dream)
        .dreaming(Dream::already_in_the_stable)
        .dreaming(|dream| dream.standing_at(his, 0, 0))
        .dreaming(|dream| dream.with_the_mare_at(hers, his, Act::Prowl));
    let mut stable = look::scene3(&awake, 40, look::eye(&awake));
    creature::mare::vanish(&mut stable);
    let dream = awake.dream().ok_or("it is the dream")?;
    let mut mare =
        creature::mare::Body::of(dream, 40, stable.camera.location).ok_or("the mare is there")?;
    let ([x, y], heading) = ahead_of(&stable, CHASE_CM);
    (mare.at, mare.heading) = ([x, y, mare.at[2]], heading);
    Ok(vec![
        (
            "stooper",
            gallery.clone(),
            Box::new(move |scene, along| {
                let mut body = stooper;
                body.stride(along * creature::CYCLE_CM);
                creature::appear(scene, &body);
            }),
        ),
        (
            "hide",
            gallery.clone(),
            Box::new(move |scene, along| {
                creature::hide::appear(scene, &hide.posed_as("fly", along))
            }),
        ),
        (
            "mare",
            stable,
            Box::new(move |scene, along| {
                creature::mare::appear(scene, &mare.posed_as("hunt", along))
            }),
        ),
    ])
}

fn compare_the_chases(
    renderer: &Renderer,
    target: &mut OffscreenSurface,
    gallery: &Scene3,
    frames: usize,
) -> Result<(), String> {
    if !renderer.time_effects(target)? {
        return Err("this card does not time its passes".to_string());
    }
    for (name, empty, show) in chases(gallery)? {
        let mut times = [const { [Vec::new(), Vec::new()] }; 2];
        let mut posing_alone = Vec::new();
        let mut triangles = 0;
        for frame in 0..WARMING_FRAMES + frames {
            for (with_it, times) in times.iter_mut().enumerate() {
                let mut scene = empty.clone();
                let start = Instant::now();
                if with_it == 1 {
                    show(&mut scene, frame as f64 / CHASE_CYCLE_FRAMES);
                }
                let posing = start.elapsed().as_secs_f64() * 1_000.0;
                let start = Instant::now();
                renderer.draw3(
                    target,
                    &scene,
                    &scene.camera,
                    ViewMode::Lit,
                    &Display::default(),
                    &[],
                )?;
                let whole = start.elapsed().as_secs_f64() * 1_000.0;
                let cost = target.cost();
                let Some(effects) = cost.effects.filter(|_| frame >= WARMING_FRAMES) else {
                    continue;
                };
                let card: f64 = Effect::ALL
                    .iter()
                    .map(|&one| effects.milliseconds(one))
                    .sum();
                times[0].push(posing + whole - cost.gpu_wait_ms);
                times[1].push(card);
                if with_it == 1 {
                    posing_alone.push(posing);
                    let shown = scene.instances.last().ok_or("nothing was shown")?;
                    triangles = shown.mesh.triangle_count();
                }
            }
        }
        let [
            [without_processor, without_card],
            [with_processor, with_card],
        ] = &mut times;
        let (without_processor, _) = sorted(without_processor);
        let (without_card, _) = sorted(without_card);
        let (processor, slow_processor) = sorted(with_processor);
        let (card, slow_card) = sorted(with_card);
        let own = [processor - without_processor, card - without_card];
        let old = own[0] * GTX_1080_PROCESSOR + own[1] * GTX_1080_CARD;
        println!("{name}, {triangles} triangles, {CHASE_CM} cm away, {frames} frames");
        println!("  without it   processor {without_processor:6.3}  card {without_card:6.3}");
        println!("  chasing      processor {processor:6.3}  card {card:6.3}");
        println!("  slowest 1%   processor {slow_processor:6.3}  card {slow_card:6.3}");
        println!(
            "  posing alone processor {:6.3}",
            sorted(&mut posing_alone).0
        );
        println!(
            "  the monster  processor {:6.3}  card {:6.3}",
            own[0], own[1]
        );
        println!("  on a GTX 1080, the monster, summed {old:6.3}");
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let what = std::env::args().nth(1);
    let of_the_hide = what.as_deref() == Some("hide");
    let of_the_dream = what.as_deref() == Some("dream");
    let of_the_chase = what.as_deref() == Some("chase");
    let numbers: Vec<u32> = std::env::args()
        .skip(if of_the_hide || of_the_dream || of_the_chase {
            2
        } else {
            1
        })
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
    if of_the_chase {
        return compare_the_chases(&renderer, &mut target, &empty, frames);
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
