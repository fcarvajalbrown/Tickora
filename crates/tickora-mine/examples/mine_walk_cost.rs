use std::time::Instant;

use tickora_mine::component::Generator;
use tickora_mine::{Mine, Start, Tile, look};
use tickora_render::{AdapterChoice, Display, Effect, Renderer, Scene3, ViewMode};

const USAGE: &str = "mine_walk_cost [FRAMES [WIDTH HEIGHT [ROW COLUMN]]]\n\
Stands on every open tile under ground and looks north, east, south and west, headless, with the \
generator running and the lantern lit. Each look is staged and drawn FRAMES times after one frame \
that is not counted. Prints the time to load, then the middle, the slowest 1% and the slowest \
frame, with the card's own time and the processor's apart, the triangles, the memory of pictures \
on the card, the sum for a GTX 1080 (card x 1.43, processor x 1.25) and the five slowest looks. \
ROW and COLUMN measure one open tile alone. \
TICKORA_MINE_KIT names the folder of the kit to measure the mine with it.";
const CARD_OF_A_GTX_1080: f64 = 1.43;
const PROCESSOR_OF_ITS_COMPUTER: f64 = 1.25;
const WANTED_MS: f64 = 1000.0 / 30.0;
const YAWS: [f64; 4] = [0.0, 90.0, 180.0, 270.0];
const PITCH: f64 = -4.0;
const SLOWEST_LISTED: usize = 5;

#[derive(Clone, Copy)]
struct Taken {
    frame: f64,
    card: f64,
    processor: f64,
    triangles: u32,
    shadow_triangles: u32,
    tile: Tile,
    yaw: f64,
}

fn rank(values: &mut [f64], percent: usize) -> f64 {
    values.sort_by(f64::total_cmp);
    match values.len() {
        0 => f64::NAN,
        count => values[(count * percent).div_ceil(100).max(1) - 1],
    }
}

fn row(name: &str, taken: &[Taken], of: impl Fn(&Taken) -> f64) -> (f64, f64) {
    let mut values: Vec<f64> = taken.iter().map(of).collect();
    let (middle, slow) = (rank(&mut values, 50), rank(&mut values, 99));
    let slowest = values.last().copied().unwrap_or(f64::NAN);
    println!("{name:<22} middle {middle:8.3}  slowest 1% {slow:8.3}  slowest {slowest:8.3}");
    (middle, slow)
}

fn memory_of_this_program() -> Option<String> {
    let only = format!("PID eq {}", std::process::id());
    let asked = std::process::Command::new("tasklist")
        .args(["/FI", &only, "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    let line = String::from_utf8_lossy(&asked.stdout).trim().to_string();
    let last = line.rsplit("\",\"").next()?;
    Some(last.trim_matches('"').to_string())
}

fn drawn(
    renderer: &Renderer,
    target: &mut tickora_render::OffscreenSurface,
    scene: &Scene3,
) -> Result<(), String> {
    let display = Display::default();
    renderer.draw3(target, scene, &scene.camera, ViewMode::Lit, &display, &[])
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize, otherwise: u32| -> Result<u32, String> {
        args.get(at).map_or(Ok(otherwise), |text| {
            text.parse().map_err(|_| USAGE.to_string())
        })
    };
    let frames = number(0, 3)?.max(1);
    let size = (number(1, 1920)?, number(2, 1080)?);
    let only = match (args.get(3), args.get(4)) {
        (Some(_), Some(_)) => Some((number(3, 0)? as i32, number(4, 0)? as i32)),
        _ => None,
    };
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(size.0, size.1)?;
    let timed = renderer.time_effects(&mut target)?;
    let mine = Mine::starting(1, Start::Underground);
    let generator = Generator {
        running: true,
        fuel: 1_000,
    };
    let grid = mine.grid();
    let tiles: Vec<Tile> = grid
        .tiles()
        .filter(|tile| !grid.is_rock(*tile) && !grid.on_surface(*tile))
        .filter(|tile| only.is_none_or(|(row, column)| (tile.row, tile.column) == (row, column)))
        .collect();
    if tiles.is_empty() {
        return Err(USAGE.to_string());
    }
    let stage = |tile: Tile, yaw: f64, tick: u64| {
        let at = (f64::from(tile.row), f64::from(tile.column));
        let eye = look::eye_at(grid, at, yaw, PITCH);
        look::staged(&mine, tick, eye, generator, true)
    };
    let loading = Instant::now();
    let mut first = stage(tiles[0], YAWS[0], 0);
    look::stock(&mut first);
    drawn(&renderer, &mut target, &first)?;
    let loading_ms = loading.elapsed().as_secs_f64() * 1000.0;
    let mut uploaded_kb = u64::from(target.cost().uploaded_kb);
    drop(first);
    let mut taken = Vec::new();
    let mut tick = 0;
    for &tile in &tiles {
        for yaw in YAWS {
            for frame in 0..=frames {
                tick += 1;
                let start = Instant::now();
                let scene = stage(tile, yaw, tick);
                let staged_ms = start.elapsed().as_secs_f64() * 1000.0;
                drawn(&renderer, &mut target, &scene)?;
                let whole = start.elapsed().as_secs_f64() * 1000.0;
                let cost = target.cost();
                uploaded_kb += u64::from(cost.uploaded_kb);
                if frame == 0 {
                    continue;
                }
                let card = cost.effects.map_or(f64::NAN, |effects| {
                    Effect::ALL
                        .map(|one| effects.milliseconds(one))
                        .iter()
                        .sum()
                });
                let at_work = cost.geometry_ms
                    + cost.shadows_ms
                    + cost.textures_ms
                    + cost.pipelines_ms
                    + cost.record_ms
                    + cost.submit_ms;
                taken.push(Taken {
                    frame: whole,
                    card,
                    processor: staged_ms + at_work,
                    triangles: cost.triangles,
                    shadow_triangles: cost.shadow_triangles,
                    tile,
                    yaw,
                });
            }
        }
    }
    let kit = std::env::var(look::KIT_SWITCH).unwrap_or_default();
    println!(
        "{}, {}x{}, {} tiles, {} looks, {} frames each, kit {}",
        renderer.info().name,
        size.0,
        size.1,
        tiles.len(),
        tiles.len() * YAWS.len(),
        frames,
        if kit.is_empty() { "off" } else { &kit }
    );
    println!("loading {loading_ms:.0} ms, to the first picture with every mesh and picture sent");
    println!(
        "pictures on the card {} MB, sent to the card in all {} MB",
        target.cached_texture_bytes() >> 20,
        uploaded_kb >> 10
    );
    match memory_of_this_program() {
        Some(memory) => println!("memory of this program at the end of the walk: {memory}"),
        None => println!("memory of this program: not asked, tasklist is not here"),
    }
    row("frame ms", &taken, |one| one.frame);
    let (card, card_slow) = row("card ms", &taken, |one| one.card);
    let (processor, processor_slow) = row("processor ms", &taken, |one| one.processor);
    row("triangles", &taken, |one| f64::from(one.triangles));
    row("triangles in shadows", &taken, |one| {
        f64::from(one.shadow_triangles)
    });
    if timed {
        let sum = |card: f64, processor: f64| {
            card * CARD_OF_A_GTX_1080 + processor * PROCESSOR_OF_ITS_COMPUTER
        };
        let (middle, slow) = (sum(card, processor), sum(card_slow, processor_slow));
        println!(
            "sum for a GTX 1080, card and processor one after the other: middle {middle:.2} ms, slowest 1% {slow:.2} ms, of {WANTED_MS:.1} ms: {}",
            if slow <= WANTED_MS { "holds" } else { "over" }
        );
    } else {
        println!("this card gives no times of its own, so nothing is summed");
    }
    if only.is_some() {
        for yaw in YAWS {
            let middle_of = |value: fn(&Taken) -> f64| {
                let mut values: Vec<f64> = (taken.iter().filter(|one| one.yaw == yaw))
                    .map(value)
                    .collect();
                values.sort_by(f64::total_cmp);
                values[values.len() / 2]
            };
            let (card, processor) = (middle_of(|one| one.card), middle_of(|one| one.processor));
            println!(
                "yaw {yaw:3.0}: card {card:.3} ms, processor {processor:.3} ms, sum for a GTX 1080 {:.2} ms, {:.0} triangles",
                card * CARD_OF_A_GTX_1080 + processor * PROCESSOR_OF_ITS_COMPUTER,
                middle_of(|one| f64::from(one.triangles))
            );
        }
    }
    taken.sort_by(|a, b| b.frame.total_cmp(&a.frame));
    for one in taken.iter().take(SLOWEST_LISTED) {
        println!(
            "slow: row {} column {} yaw {:3.0}: frame {:.2} ms, card {:.2}, processor {:.2}, {} triangles",
            one.tile.row,
            one.tile.column,
            one.yaw,
            one.frame,
            one.card,
            one.processor,
            one.triangles
        );
    }
    Ok(())
}
