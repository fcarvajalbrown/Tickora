use std::path::{Path, PathBuf};

use tickora_render::{
    AdapterChoice, Display, LampBox, MeshInstance, PerspectiveCamera, PointLight, Renderer,
    Rotator, Sampling, Scene3, SpotLight, ViewMode,
};

mod common;

use common::{block, lamp, textures, time_variants};

const USAGE: &str = "lamp_box [--out DIR | --cost ROUNDS [WIDTH HEIGHT]]\n\
Draws two rooms with a wall and a doorway between them and a lamp in the far one, headless: \
without a lamp box, with one whose edge is hard and with one whose edge is soft. \
--cost prints the frame time with one lamp and with twenty, without boxes, each in a box and with \
the boxes out of view, in an order that is shuffled every round.";

const HIGH: i32 = 280;
const WALL_FROM: i32 = 600;
const WALL_TO: i32 = 630;
const END: i32 = 1_230;
const HALF: i32 = 300;
const TEXTURES: [&str; 4] = ["brick", "gravel", "timber", "rust"];
const WARM: [f32; 3] = [1.0, 0.72, 0.42];
const LAMPS_A_KIND: usize = 10;

fn building() -> Vec<MeshInstance> {
    vec![
        block("gravel", [-30, -HALF - 30, -30], [END + 30, HALF + 30, 0]),
        block(
            "timber",
            [-30, -HALF - 30, HIGH],
            [END + 30, HALF + 30, HIGH + 30],
        ),
        block("brick", [-30, -HALF - 30, 0], [END + 30, -HALF, HIGH]),
        block("brick", [-30, HALF, 0], [END + 30, HALF + 30, HIGH]),
        block("brick", [-30, -HALF, 0], [0, HALF, HIGH]),
        block("brick", [END, -HALF, 0], [END + 30, HALF, HIGH]),
        block("brick", [WALL_FROM, -HALF, 0], [WALL_TO, 60, HIGH]),
        block("brick", [WALL_FROM, 180, 0], [WALL_TO, HALF, HIGH]),
        block("brick", [WALL_FROM, 60, 215], [WALL_TO, 180, HIGH]),
        block("timber", [380, -280, 0], [470, -190, 90]),
        block("rust", [900, -200, 0], [1_020, -60, 120]),
    ]
}

fn far_room(fade: f64) -> LampBox {
    LampBox {
        fade,
        ..LampBox::between(
            [f64::from(WALL_FROM), -330.0, -30.0],
            [f64::from(END) + 30.0, 330.0, f64::from(HIGH) + 30.0],
        )
    }
}

fn ceiling_lamp(at: [f64; 3], kept_in: Option<LampBox>) -> SpotLight {
    SpotLight {
        fov: 170.0,
        spot_falloff_pow: 0.4,
        cast_shadows: false,
        haze: 0.008,
        kept_in,
        ..lamp(at, WARM, 9.0, 1_100.0)
    }
}

fn bulb(at: [f64; 3], kept_in: Option<LampBox>) -> PointLight {
    PointLight {
        location: at,
        color: WARM,
        intensity: 1.5,
        attenuation_radius: 700.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in,
    }
}

fn scene(at: [f64; 3], yaw: f64) -> Result<Scene3, String> {
    let camera = PerspectiveCamera::new(at, Rotator::new(-9.0, yaw, 0.0), 85.0)?;
    Ok(Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.012, 0.014, 0.018],
        instances: building(),
        textures: textures(&TEXTURES)?,
        sampling: Sampling::Trilinear { anisotropy: 4 },
        ..Scene3::new(camera)
    })
}

fn shots() -> Result<Vec<(String, Scene3)>, String> {
    let mut shots = Vec::new();
    for (place, at, yaw) in [
        ("next_room", [40.0, -60.0, 165.0], 6.0),
        ("doorway", [330.0, 60.0, 165.0], 12.0),
        ("lamp_room", [1_190.0, -240.0, 165.0], 150.0),
    ] {
        for (name, kept_in) in [
            ("1_no_box", None),
            ("2_hard_edge", Some(far_room(0.0))),
            ("3_soft_edge", Some(far_room(30.0))),
        ] {
            let mut scene = scene(at, yaw)?;
            scene.spots = vec![ceiling_lamp([915.0, 0.0, 255.0], kept_in)];
            scene.lights = vec![bulb([915.0, 0.0, 200.0], kept_in)];
            shots.push((format!("{place}_{name}"), scene));
        }
    }
    Ok(shots)
}

fn save(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, scene) in shots()? {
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
    Ok(())
}

#[derive(Clone, Copy)]
enum Boxes {
    None,
    Whole,
    Cells,
    OutOfView,
}

fn many(room: &Scene3, lamps: usize, boxes: Boxes) -> Scene3 {
    let mut scene = room.clone();
    for index in 0..lamps {
        let row = index / 2;
        let x = 60.0 + 120.0 * row as f64;
        let y = if index % 2 == 0 { -150.0 } else { 150.0 };
        let kept_in = match boxes {
            Boxes::None => None,
            Boxes::Whole => Some(LampBox::new([600.0, 0.0, 140.0], [1_400.0, 700.0, 400.0])),
            Boxes::Cells => Some(LampBox::new([x, y, 140.0], [240.0, 300.0, 400.0])),
            Boxes::OutOfView => Some(LampBox::new([-400.0, y, 140.0], [240.0, 300.0, 400.0])),
        };
        if index < LAMPS_A_KIND {
            scene.spots.push(ceiling_lamp([x, y, 255.0], kept_in));
        } else {
            let x = x - 60.0 * LAMPS_A_KIND as f64;
            let kept_in = kept_in.map(|mut it| {
                if matches!(boxes, Boxes::Cells) {
                    it.middle[0] = x;
                }
                it
            });
            scene.lights.push(bulb([x, y, 200.0], kept_in));
        }
    }
    scene
}

fn cost(rounds: usize, (width, height): (u32, u32)) -> Result<(), String> {
    let room = scene([10.0, 0.0, 165.0], 4.0)?;
    let twenty = 2 * LAMPS_A_KIND;
    let scenes = [
        ("one lamp", 1, Boxes::None),
        ("one lamp in a box", 1, Boxes::Whole),
        ("twenty lamps", twenty, Boxes::None),
        ("twenty, boxes round all", twenty, Boxes::Whole),
        ("twenty, a box each", twenty, Boxes::Cells),
        ("twenty, boxes not in view", twenty, Boxes::OutOfView),
        ("no lamp", 0, Boxes::None),
    ]
    .map(|(name, lamps, boxes)| (name, many(&room, lamps, boxes)));
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(width, height)?;
    let info = renderer.info();
    println!(
        "adapter: {} ({}), {width}x{height}, {rounds} rounds",
        info.name, info.backend
    );
    time_variants(&renderer, &mut target, rounds, &scenes)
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
        [] => save(Path::new("target/lamp-box")),
        [flag, dir] if flag == "--out" => save(&PathBuf::from(dir)),
        [flag, rounds] if flag == "--cost" => cost(number(rounds)? as usize, (1_920, 1_080)),
        [flag, rounds, width, height] if flag == "--cost" => {
            cost(number(rounds)? as usize, (number(width)?, number(height)?))
        }
        _ => Err(USAGE.to_string()),
    }
}
