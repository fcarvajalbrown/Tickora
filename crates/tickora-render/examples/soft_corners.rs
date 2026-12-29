use std::path::{Path, PathBuf};

use tickora_render::{
    AdapterChoice, Display, Hemisphere, Image, Indirect, MeshInstance, PerspectiveCamera,
    PointLight, Renderer, Rotator, Sampling, Scene3, Ssao, ViewMode,
};

mod common;

use common::{block, lamp, textures, time_variants};

const USAGE: &str = "soft_corners [--out DIR | --drift | --cost ROUNDS [WIDTH HEIGHT]]\n\
Draws a furnished room headless at several distances without SSAO (left), with it at HPL3's \
strength of 1 (middle) and at 3 (right), once in plain clay and once with textures and lamps. \
--drift moves the camera slowly over the clay and prints how far a pixel jumps off its smooth \
course. --cost prints the frame time without and with it, in an order shuffled every round.";

const TEXTURES: [&str; 3] = ["brick", "gravel", "timber"];
const STRENGTHS: [f32; 3] = [0.0, 1.0, 3.0];
const DRIFT_FRAMES: usize = 25;
const DRIFT_CM: f64 = 0.5;

fn furnished() -> Vec<MeshInstance> {
    let mut parts = vec![
        block("gravel", [-30, -330, -30], [930, 330, 0]),
        block("timber", [-30, -330, 280], [930, 330, 310]),
        block("brick", [0, -330, 0], [900, -300, 280]),
        block("brick", [0, 300, 0], [900, 330, 280]),
        block("brick", [-30, -330, 0], [0, 330, 280]),
        block("brick", [900, -330, 0], [930, 330, 280]),
        block("timber", [420, -20, 0], [520, 80, 100]),
        block("timber", [440, 0, 100], [505, 65, 165]),
        block("timber", [530, 60, 0], [600, 130, 70]),
        block("brick", [640, -300, 0], [720, -220, 280]),
        block("timber", [760, 240, 90], [900, 300, 96]),
        block("timber", [760, 240, 150], [900, 300, 156]),
        block("timber", [790, 262, 96], [820, 292, 126]),
        block("timber", [840, 258, 96], [875, 293, 120]),
        block("brick", [0, -300, 200], [900, -285, 215]),
    ];
    for step in 0..5 {
        parts.push(block(
            "gravel",
            [780 + step * 24, -210, 0],
            [900, -60, 18 * (step + 1)],
        ));
    }
    for leg in [(300, 180), (385, 180), (300, 245), (385, 245)] {
        parts.push(block(
            "timber",
            [leg.0, leg.1, 0],
            [leg.0 + 8, leg.1 + 8, 72],
        ));
    }
    parts.push(block("timber", [292, 172, 72], [401, 261, 78]));
    parts
}

fn view(at: [f64; 3], pitch: f64, yaw: f64) -> Result<PerspectiveCamera, String> {
    PerspectiveCamera::new(at, Rotator::new(pitch, yaw, 0.0), 85.0)
}

fn views() -> Result<[(&'static str, PerspectiveCamera); 6], String> {
    Ok([
        ("room_9m", view([25.0, -40.0, 165.0], -8.0, 3.0)?),
        ("crates_4m", view([140.0, -120.0, 165.0], -14.0, 24.0)?),
        ("crates_1m", view([340.0, -60.0, 130.0], -30.0, 35.0)?),
        ("table_2m", view([180.0, 60.0, 150.0], -22.0, 42.0)?),
        ("steps_3m", view([500.0, -120.0, 165.0], -16.0, -4.0)?),
        ("edge_30cm", view([392.0, -12.0, 90.0], -2.0, 12.0)?),
    ])
}

fn clay(camera: PerspectiveCamera) -> Scene3 {
    Scene3 {
        exposure: 3.0,
        indirect: Indirect {
            hemisphere: Hemisphere {
                sky: [0.62, 0.62, 0.6],
                ground: [0.4, 0.4, 0.42],
            },
            ..Default::default()
        },
        instances: furnished(),
        ..Scene3::new(camera)
    }
}

fn lamplit(camera: PerspectiveCamera) -> Result<Scene3, String> {
    Ok(Scene3 {
        exposure: 3.0,
        indirect: Indirect {
            hemisphere: Hemisphere {
                sky: [0.12, 0.12, 0.13],
                ground: [0.08, 0.075, 0.07],
            },
            ..Default::default()
        },
        lights: vec![PointLight {
            location: [250.0, -80.0, 200.0],
            color: [0.9, 0.95, 1.0],
            intensity: 0.5,
            attenuation_radius: 1_100.0,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: false,
            affected_by_ssao: true,
            kept_in: None,
        }],
        spots: vec![lamp([430.0, -110.0, 272.0], [1.0, 0.78, 0.5], 2.5, 900.0)],
        textures: textures(&TEXTURES)?,
        sampling: Sampling::Trilinear { anisotropy: 4 },
        instances: furnished(),
        ..Scene3::new(camera)
    })
}

fn side_by_side(images: &[Image]) -> Result<Image, String> {
    let (width, height) = (images[0].width, images[0].height);
    let row = width as usize * 4;
    let pixels = (0..height as usize)
        .flat_map(|y| {
            images
                .iter()
                .flat_map(move |image| &image.pixels[y * row..(y + 1) * row])
        })
        .copied()
        .collect();
    Image::new(width * images.len() as u32, height, pixels)
}

fn draw(renderer: &Renderer, scene: &Scene3, strength: f32) -> Result<Image, String> {
    let scene = Scene3 {
        ssao: Ssao {
            strength,
            ..scene.ssao
        },
        ..scene.clone()
    };
    renderer
        .render3(
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            960,
            540,
        )
        .map(|(image, _)| image)
}

fn save(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, camera) in views()? {
        for (kind, scene) in [("clay", clay(camera)), ("lamps", lamplit(camera)?)] {
            let images = STRENGTHS
                .into_iter()
                .map(|strength| draw(&renderer, &scene, strength))
                .collect::<Result<Vec<_>, _>>()?;
            let path = out.join(format!("{kind}_{name}.png"));
            let sheet = side_by_side(&images)?.to_png()?;
            std::fs::write(&path, sheet).map_err(|e| e.to_string())?;
            println!("{}", path.display());
        }
    }
    Ok(())
}

fn told_apart(scene: &Scene3) -> Scene3 {
    let mut scene = scene.clone();
    for (index, part) in scene.instances.iter_mut().enumerate() {
        let shade = 0.2 + 0.03 * index as f32;
        part.color = Some([shade, shade, shade, 1.0]);
    }
    scene
}

fn drift() -> Result<(), String> {
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, camera) in views()? {
        for strength in [1.0, 3.0] {
            let mut frames = Vec::with_capacity(DRIFT_FRAMES);
            for frame in 0..DRIFT_FRAMES {
                let moved = frame as f64 * DRIFT_CM;
                let mut scene = clay(camera);
                scene.camera.location[0] += moved * 0.8;
                scene.camera.location[1] += moved * 0.6;
                frames.push((
                    draw(&renderer, &told_apart(&scene), 0.0)?.pixels,
                    draw(&renderer, &scene, strength)?.pixels,
                ));
            }
            let mut jumps = Vec::new();
            for near in frames.windows(3) {
                for at in (0..near[0].0.len()).step_by(4) {
                    if near[0].0[at] == near[1].0[at] && near[1].0[at] == near[2].0[at] {
                        let [a, b, c] = [0, 1, 2].map(|index| i32::from(near[index].1[at]));
                        jumps.push((2 * b - a - c).abs());
                    }
                }
            }
            jumps.sort_unstable();
            let at =
                |share: f64| f64::from(jumps[((jumps.len() - 1) as f64 * share) as usize]) / 2.0;
            println!(
                "{name:<10} strength {strength} jump in 8-bit levels: median {} p99 {} p99.9 {} max {}",
                at(0.5),
                at(0.99),
                at(0.999),
                at(1.0)
            );
        }
    }
    Ok(())
}

fn cost(rounds: usize, (width, height): (u32, u32)) -> Result<(), String> {
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(width, height)?;
    let info = renderer.info();
    println!(
        "adapter: {} ({}), {width}x{height}, {rounds} rounds",
        info.name, info.backend
    );
    let all = views()?;
    for (name, camera) in [all[0], all[2], all[5]] {
        let off = lamplit(camera)?;
        let with = |radius: f64| Scene3 {
            ssao: Ssao {
                strength: 1.0,
                radius,
            },
            ..off.clone()
        };
        println!("{name}");
        let first = with(150.0);
        renderer.draw3(
            &mut target,
            &first,
            &first.camera,
            ViewMode::Lit,
            &Display::default(),
            &[],
        )?;
        let built = target.cost();
        if built.pipelines_created > 0 {
            println!(
                "first frame with ssao: {} pipelines in {:.0} ms",
                built.pipelines_created, built.pipelines_ms
            );
        }
        let variants = [
            ("no ssao", off.clone()),
            ("ssao, radius 150", with(150.0)),
            ("ssao, radius 40", with(40.0)),
            ("ssao, radius 1000", with(1_000.0)),
        ];
        time_variants(&renderer, &mut target, rounds, &variants)?;
    }
    Ok(())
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
        [] => save(Path::new("target/soft-corners")),
        [flag, dir] if flag == "--out" => save(&PathBuf::from(dir)),
        [flag] if flag == "--drift" => drift(),
        [flag, rounds] if flag == "--cost" => cost(number(rounds)? as usize, (1_920, 1_080)),
        [flag, rounds, width, height] if flag == "--cost" => {
            cost(number(rounds)? as usize, (number(width)?, number(height)?))
        }
        _ => Err(USAGE.to_string()),
    }
}
