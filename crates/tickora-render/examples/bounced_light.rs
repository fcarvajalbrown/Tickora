use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tickora_render::ambient::MAX_PROBES;
use tickora_render::{
    AdapterChoice, Bake, Display, Fog, Hemisphere, Image, Indirect, MeshInstance, OffscreenSurface,
    PerspectiveCamera, Post, Probe, ProbeBox, ProbeField, ProbeSet, Renderer, Rotator, Sampling,
    Scene3, ViewMode, bake,
};

mod common;

use common::{block, lamp, textures};

const USAGE: &str = "bounced_light [--out DIR | --cost ROUNDS [WIDTH HEIGHT] | --bake-time ROUNDS]\n\
Bakes the bounced light of a lamp in one room next to a dark one, writes the probe file, and draws \
both rooms headless without probes (left) and with them (right). \
--cost prints the frame time without probes, with the hemisphere alone, with the baked probes, with \
as many as a frame can hold, and with one box a 3 m tile at three overlaps, in a shuffled order. \
The stacked worst case is timed on its own afterwards, for a tenth of the rounds. \
--bake-time times the bake of the two rooms and of 14 copies of them.";

const LIT_ROOM: ([i32; 3], [i32; 3]) = ([0, -250, 0], [600, 250, 280]);
const DARK_ROOM: ([i32; 3], [i32; 3]) = ([630, -250, 0], [1_230, 250, 280]);
const TEXTURES: [&str; 3] = ["brick", "gravel", "timber"];
const COPIES: u32 = 14;
const SET: &str = "lamp";
const OVERHANG: f32 = 28.0;
const TILE: f32 = 300.0;
const TILE_COLUMNS: usize = 12;
const RED: [f32; 4] = [1.0, 0.12, 0.08, 1.0];

fn painted(color: [f32; 4], mut part: MeshInstance) -> MeshInstance {
    part.color = Some(color);
    part
}

fn building() -> Vec<MeshInstance> {
    let mut parts = Vec::new();
    for (low, high) in [LIT_ROOM, DARK_ROOM] {
        let ([x0, y0, z0], [x1, y1, z1]) = (low, high);
        parts.extend([
            block("gravel", [x0 - 30, y0 - 30, -30], [x1 + 30, y1 + 30, z0]),
            block(
                "timber",
                [x0 - 30, y0 - 30, z1],
                [x1 + 30, y1 + 30, z1 + 30],
            ),
            block("brick", [x0, y0 - 30, z0], [x1, y0, z1]),
            block("brick", [x0, y1, z0], [x1, y1 + 30, z1]),
        ]);
    }
    parts.extend([
        block("brick", [-30, -280, 0], [0, 280, 280]),
        block("brick", [1_230, -280, 0], [1_260, 280, 280]),
        block("brick", [600, -280, 0], [630, -60, 280]),
        block("brick", [600, 60, 0], [630, 280, 280]),
        block("brick", [600, -60, 215], [630, 60, 280]),
        painted(RED, block("timber", [120, 235, 20], [480, 248, 230])),
        block("timber", [430, -225, 0], [530, -125, 110]),
        block("timber", [40, -40, 0], [130, 40, 80]),
        block("timber", [1_060, 90, 0], [1_170, 200, 130]),
        block("timber", [820, -240, 0], [920, -150, 90]),
    ]);
    parts
}

fn boxes() -> Vec<ProbeBox> {
    let mut boxes = Vec::new();
    for (low, high) in [LIT_ROOM, DARK_ROOM] {
        let size = [0, 1, 2].map(|axis| (high[axis] - low[axis]) as f32);
        let cells = [3, 2];
        let cell = [size[0] / 3.0, size[1] / 2.0, size[2]];
        for column in 0..cells[0] {
            for row in 0..cells[1] {
                let centre = [
                    low[0] as f32 + cell[0] * (column as f32 + 0.5),
                    low[1] as f32 + cell[1] * (row as f32 + 0.5),
                    low[2] as f32 + cell[2] * 0.5,
                ];
                boxes.push(ProbeBox {
                    probe_offset: [0.0, 0.0, 20.0],
                    ..ProbeBox::new(centre, cell.map(|v| v / 2.0 + OVERHANG), OVERHANG)
                });
            }
        }
    }
    boxes
}

fn scene() -> Result<Scene3, String> {
    Ok(Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.0005; 3],
        exposure: 2.0,
        white_point: 11.2,
        instances: building(),
        lights: Vec::new(),
        spots: vec![lamp([300.0, 60.0, 272.0], [1.0, 0.8, 0.55], 14.0, 1_000.0)],
        textures: textures(&TEXTURES)?,
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Sampling::Trilinear { anisotropy: 4 },
        fog: Fog::default(),
        fog_areas: Vec::new(),
        indirect: Indirect::default(),
        post: Post::default(),
        tick: 0,
        camera: view([60.0, -200.0, 160.0], 38.0)?,
    })
}

fn view(at: [f64; 3], yaw: f64) -> Result<PerspectiveCamera, String> {
    PerspectiveCamera::new(at, Rotator::new(-3.0, yaw, 0.0), 85.0)
}

fn views() -> Result<[(&'static str, PerspectiveCamera, f32); 3], String> {
    Ok([
        ("lit_room", view([60.0, -200.0, 160.0], 38.0)?, 2.0),
        ("dark_room", view([690.0, -190.0, 160.0], 35.0)?, 40.0),
        ("doorway", view([1_180.0, -150.0, 160.0], 166.0)?, 20.0),
    ])
}

fn baked(scene: &Scene3) -> Result<ProbeField, String> {
    let boxes = boxes();
    let settings = Bake::default();
    let lights = bake::bake(scene, &boxes, settings)?;
    let hash = bake::input_hash(scene, &boxes, settings)?;
    let set = ProbeSet {
        name: SET.to_string(),
        lights,
    };
    ProbeField::new(hash, boxes, vec![set])
}

fn bake_time(rounds: usize) -> Result<(), String> {
    let rooms = scene()?;
    let every_core = Bake::default().threads;
    for copies in [1, COPIES] {
        let mut scene = rooms.clone();
        let mut boxes = boxes();
        for copy in 1..copies {
            let aside = f64::from(copy) * 700.0;
            scene.instances.extend(rooms.instances.iter().map(|part| {
                let mut part = part.clone();
                part.location[1] += aside;
                part
            }));
            scene.spots.extend(rooms.spots.iter().map(|spot| {
                let mut spot = spot.clone();
                spot.location[1] += aside;
                spot
            }));
            boxes.extend(self::boxes().into_iter().map(|mut bounds| {
                bounds.centre[1] += aside as f32;
                bounds
            }));
        }
        let parts = scene.instances.iter();
        let triangles: usize = parts.map(|part| part.mesh.triangle_count()).sum();
        for threads in [1, every_core] {
            let settings = Bake {
                threads,
                ..Bake::default()
            };
            let mut times = Vec::with_capacity(rounds);
            for _ in 0..rounds {
                let start = Instant::now();
                bake::bake(&scene, &boxes, settings)?;
                times.push(start.elapsed().as_secs_f64() * 1_000.0);
            }
            times.sort_by(f64::total_cmp);
            println!(
                "{} probes, {triangles} triangles, {} lamps, {} rays, {} passes, {threads} threads: \
                 median {:.1} ms, max {:.1} ms over {rounds} rounds",
                boxes.len(),
                scene.spots.len(),
                settings.rays,
                settings.passes,
                times[rounds / 2],
                times[rounds - 1]
            );
        }
    }
    Ok(())
}

fn probes(field: &ProbeField) -> Result<Vec<Probe>, String> {
    (0..field.len())
        .map(|index| field.probe(index, &[(SET, 1.0)]))
        .collect()
}

fn side_by_side(left: &Image, right: &Image) -> Result<Image, String> {
    let row = left.width as usize * 4;
    let pixels = left
        .pixels
        .chunks(row)
        .zip(right.pixels.chunks(row))
        .flat_map(|(left, right)| [left, right].concat())
        .collect();
    Image::new(left.width * 2, left.height, pixels)
}

fn save(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let write = |name: String, bytes: &[u8]| -> Result<(), String> {
        let path = out.join(name);
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        println!("{}", path.display());
        Ok(())
    };
    let mut scene = scene()?;
    let field = baked(&scene)?;
    write("rooms.tkp".to_string(), &field.write())?;
    scene.indirect.probes = probes(&field)?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, camera, exposure) in views()? {
        scene.exposure = exposure;
        let mut draw = |enabled: bool| {
            scene.indirect.enabled = enabled;
            let display = Display::default();
            renderer
                .render3(&scene, &camera, ViewMode::Lit, &display, 800, 450)
                .map(|(image, _)| image)
        };
        let pair = side_by_side(&draw(false)?, &draw(true)?)?;
        write(format!("{name}.png"), &pair.to_png()?)?;
    }
    Ok(())
}

fn tiles(baked: &[Probe], overhang: f32, bevel: f32) -> Vec<Probe> {
    let side = TILE / 2.0 + overhang;
    (0..MAX_PROBES)
        .map(|index| {
            let column = (index % TILE_COLUMNS) as f32;
            let row = (index / TILE_COLUMNS) as f32;
            let centre = [TILE * (column + 0.5), TILE * (row - 1.5), 125.0];
            Probe {
                bounds: ProbeBox::new(centre, [side, side, 275.0], bevel),
                ..baked[index % baked.len()]
            }
        })
        .collect()
}

fn shuffle(order: &mut [usize], state: &mut u32) {
    for last in (1..order.len()).rev() {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let pick = (*state >> 16) as usize % (last + 1);
        order.swap(last, pick);
    }
}

fn time_variants(
    renderer: &Renderer,
    target: &mut OffscreenSurface,
    rounds: usize,
    variants: &[(&str, Scene3)],
) -> Result<(), String> {
    let mut times = vec![Vec::with_capacity(rounds); variants.len()];
    let mut order: Vec<usize> = (0..variants.len()).collect();
    let mut state = 1;
    let warm_up = 40;
    for round in 0..rounds + warm_up {
        shuffle(&mut order, &mut state);
        for &variant in &order {
            let scene = &variants[variant].1;
            let start = Instant::now();
            renderer.draw3(
                target,
                scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )?;
            if round >= warm_up {
                times[variant].push(start.elapsed().as_secs_f64() * 1_000.0);
            }
        }
    }
    for ((name, _), samples) in variants.iter().zip(&mut times) {
        samples.sort_by(f64::total_cmp);
        let at = |share: f64| samples[((samples.len() - 1) as f64 * share) as usize];
        println!(
            "{name:<26} median_ms {:7.3}  p99_ms {:7.3}  max_ms {:7.3}",
            at(0.5),
            at(0.99),
            at(1.0)
        );
    }
    Ok(())
}

fn cost(rounds: usize, (width, height): (u32, u32)) -> Result<(), String> {
    let mut scene = scene()?;
    scene.camera = views()?[0].1;
    let baked = probes(&baked(&scene)?)?;
    let hemisphere = Hemisphere {
        sky: [0.05; 3],
        ground: [0.02; 3],
    };
    let everywhere = Probe {
        bounds: ProbeBox::new([600.0, 0.0, 140.0], [900.0; 3], 100.0),
        ..baked[0]
    };
    let level = (0..MAX_PROBES)
        .map(|index| {
            let mut probe = baked[index % baked.len()];
            probe.bounds.centre[1] += (index / baked.len()) as f32 * 560.0;
            probe
        })
        .collect();
    let wide = tiles(&baked, 75.0, 150.0);
    let middle = tiles(&baked, 37.5, 75.0);
    let narrow = tiles(&baked, OVERHANG, OVERHANG);
    let with = |hemisphere: Hemisphere, probes: Vec<Probe>| Scene3 {
        indirect: Indirect {
            enabled: true,
            hemisphere,
            probes,
        },
        ..scene.clone()
    };
    let black = Hemisphere::default();
    let sane = [
        ("no probes", with(black, vec![])),
        ("hemisphere", with(hemisphere, vec![])),
        ("12 baked", with(black, baked)),
        ("96 over 16 rooms", with(black, level)),
        ("96 tiles, 150 cm overlap", with(black, wide)),
        ("96 tiles, 75 cm overlap", with(black, middle)),
        ("96 tiles, 56 cm overlap", with(black, narrow)),
    ];
    let stacked = [(
        "96 on every pixel",
        with(hemisphere, vec![everywhere; MAX_PROBES]),
    )];
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(width, height)?;
    let info = renderer.info();
    println!(
        "adapter: {} ({}), {width}x{height}, {rounds} rounds",
        info.name, info.backend
    );
    time_variants(&renderer, &mut target, rounds, &sane)?;
    time_variants(&renderer, &mut target, rounds.div_ceil(10), &stacked)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |text: &String| -> Result<u32, String> {
        match text.parse() {
            Ok(value) if value > 0 => Ok(value),
            _ => Err(USAGE.to_string()),
        }
    };
    match args.as_slice() {
        [] => save(Path::new("target/bounced-light")),
        [flag, dir] if flag == "--out" => save(&PathBuf::from(dir)),
        [flag, rounds] if flag == "--cost" => cost(number(rounds)? as usize, (1_920, 1_080)),
        [flag, rounds, width, height] if flag == "--cost" => {
            cost(number(rounds)? as usize, (number(width)?, number(height)?))
        }
        [flag, rounds] if flag == "--bake-time" => bake_time(number(rounds)? as usize),
        _ => Err(USAGE.to_string()),
    }
}
