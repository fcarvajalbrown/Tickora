use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use tickora_core::rng::Rng;
use tickora_mine::component::Generator;
use tickora_mine::look::Eye;
use tickora_mine::{Grid, Mine, Start, look};
use tickora_render::mesh::{NormalMap, vertex_tangents};
use tickora_render::{
    AdapterChoice, Display, Image, Material, Mesh, MeshInstance, PointLight, Renderer, Rotator,
    Scene3, ShadowResolution, SpotLight, ViewMode,
};

const LAYOUT: &str = include_str!("../../../specs/mine/layout.txt");
const USAGE: &str = "miner_shot [--out DIR] [--assets DIR] [--row R] [--column C] [--size WxH] [FILTER...] \
draws the miner of assets/gen/miner in the crushed gallery, under a yellow and a blue flame, \
from 2, 4 and 8 m, facing the eye and turned, close by, and ten men side by side; \
cost times a frame at 1920x1080 with no man, one and ten. \
FILTER keeps the pictures whose name contains any of the words.";

const POSES: [&str; 5] = ["wash", "slump", "table", "listen", "palm"];
const PARTS: [&str; 5] = ["skin", "shirt", "trousers", "extra", "cap"];
const DISTANCES_CM: [f64; 3] = [200.0, 400.0, 800.0];
const TURNS: [(&str, f64); 2] = [("front", 0.0), ("turned", 130.0)];
const FACING: f64 = 90.0;
const COST_FRAMES: usize = 120;
const MID_FROM_CM: f64 = 500.0;
const FAR_FROM_CM: f64 = 1_000.0;

const YELLOW: [f32; 3] = [1.0, 0.62, 0.3];
const BLUE: [f32; 3] = [0.3, 0.5, 1.0];
const LAMP_AT: [f64; 3] = [12.0, 26.0, -24.0];
const YELLOW_FLAME: Flame = Flame {
    name: "yellow",
    color: YELLOW,
    beam: 9.0,
    beam_cm: 1_250.0,
    spill: 0.8,
};
const BLUE_FLAME: Flame = Flame {
    name: "blue",
    color: BLUE,
    beam: 18.0,
    beam_cm: 2_300.0,
    spill: 1.3,
};
const SPILL_CM: f64 = 420.0;
const BEAM_WIDTH: f64 = 82.0;

struct Flame {
    name: &'static str,
    color: [f32; 3],
    beam: f32,
    beam_cm: f64,
    spill: f32,
}

struct Man {
    pose: &'static str,
    height: f64,
    cloth: [f32; 3],
    skin: [f32; 3],
    cap: Option<[f32; 3]>,
}

const ROW: [Man; 10] = [
    man("listen", 1.0, [1.0, 1.0, 1.0], [1.0, 1.0, 1.0], Some([1.0, 1.0, 1.0])),
    man("slump", 0.96, [0.62, 0.6, 0.56], [0.8, 0.8, 0.82], None),
    man("palm", 1.04, [1.1, 1.05, 0.9], [1.05, 1.0, 0.95], Some([0.5, 0.5, 0.5])),
    man("wash", 0.93, [0.8, 0.74, 0.62], [0.7, 0.7, 0.72], None),
    man("table", 1.0, [0.5, 0.52, 0.56], [0.9, 0.88, 0.86], Some([1.3, 1.1, 0.8])),
    man("listen", 0.9, [0.7, 0.62, 0.5], [0.6, 0.6, 0.62], None),
    man("slump", 1.03, [1.15, 1.12, 1.0], [1.0, 0.96, 0.9], Some([0.8, 0.8, 0.8])),
    man("palm", 0.95, [0.56, 0.56, 0.56], [0.75, 0.74, 0.74], None),
    man("wash", 1.02, [1.0, 0.95, 0.85], [0.95, 0.92, 0.9], Some([0.6, 0.55, 0.5])),
    man("listen", 0.98, [0.85, 0.85, 0.9], [0.55, 0.55, 0.58], Some([1.0, 0.9, 0.7])),
];

const fn man(
    pose: &'static str,
    height: f64,
    cloth: [f32; 3],
    skin: [f32; 3],
    cap: Option<[f32; 3]>,
) -> Man {
    Man {
        pose,
        height,
        cloth,
        skin,
        cap,
    }
}

struct Body {
    pose: &'static str,
    levels: Vec<Vec<(String, Arc<Mesh>)>>,
    skin: Arc<Image>,
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn body(assets: &Path, pose: &'static str) -> Result<Body, String> {
    let picture = |kind: &str| -> Result<Arc<Image>, String> {
        let path = assets.join(format!("miner_{pose}_{kind}.png"));
        Ok(Arc::new(Image::from_png(&read(&path)?)?))
    };
    let relief = picture("normal")?;
    let mut levels = Vec::new();
    for level in ["", "_mid", "_far"] {
        let path = assets.join(format!("miner_{pose}{level}.glb"));
        let whole = Mesh::from_glb(&format!("miner_{pose}{level}"), &read(&path)?)?;
        let mut parts = Vec::new();
        for primitive in &whole.primitives {
            let mut primitive = primitive.clone();
            let name = primitive.material.clone();
            primitive.material = format!("miner_{pose}_{name}");
            primitive.normal_map = Some(NormalMap {
                image: relief.clone(),
                scale: 1.0,
                tangents: vertex_tangents(
                    &primitive.positions,
                    &primitive.normals,
                    &primitive.uvs,
                    &primitive.indices,
                ),
            });
            let mut part = whole.clone();
            part.primitives = vec![primitive];
            parts.push((name, Arc::new(part)));
        }
        levels.push(parts);
    }
    Ok(Body {
        pose,
        levels,
        skin: picture("skin")?,
    })
}

fn stock(scene: &mut Scene3, bodies: &[Body]) {
    for body in bodies {
        for part in PARTS {
            let name = format!("miner_{}_{part}", body.pose);
            scene.textures.insert(name.clone(), body.skin.clone());
            scene.materials.insert(name, Material::surface(0.0, 0.88));
        }
    }
}

fn stand(scene: &mut Scene3, bodies: &[Body], who: &Man, at: [f64; 3], yaw: f64) {
    let eye = scene.camera.location;
    let apart = ((at[0] - eye[0]).powi(2) + (at[1] - eye[1]).powi(2)).sqrt();
    let level = usize::from(apart >= MID_FROM_CM) + usize::from(apart >= FAR_FROM_CM);
    let Some(body) = bodies.iter().find(|body| body.pose == who.pose) else {
        return;
    };
    for (part, mesh) in &body.levels[level] {
        let tint = match part.as_str() {
            "skin" => who.skin,
            "cap" => match who.cap {
                Some(tint) => tint,
                None => continue,
            },
            "shirt" => who.cloth,
            "trousers" => who.cloth.map(|part| 0.5 + part * 0.5),
            _ => [1.0; 3],
        };
        let mut instance = MeshInstance::new(mesh.clone(), at);
        instance.rotation = Rotator::new(0.0, yaw, 0.0);
        instance.scale = who.height;
        instance.color = Some([tint[0], tint[1], tint[2], 1.0]);
        scene.instances.push(instance);
    }
}

fn light(scene: &mut Scene3, flame: &Flame) {
    let eye = scene.camera.location;
    let facing = scene.camera.rotation;
    let [ahead, right, up] = facing.axes();
    let hand = [0, 1, 2].map(|axis| {
        eye[axis] + ahead[axis] * LAMP_AT[0] + right[axis] * LAMP_AT[1] + up[axis] * LAMP_AT[2]
    });
    scene.spots.push(SpotLight {
        color: flame.color,
        intensity: flame.beam,
        attenuation_radius: flame.beam_cm,
        falloff_pow: 2.0,
        fov: BEAM_WIDTH,
        cast_shadows: true,
        shadow_resolution: ShadowResolution::High,
        ..SpotLight::new(hand, Rotator::new(facing.pitch - 4.0, facing.yaw, 0.0))
    });
    scene.lights.push(PointLight {
        location: hand,
        color: flame.color,
        intensity: flame.spill,
        attenuation_radius: SPILL_CM,
        falloff_pow: 2.0,
        specular_color: None,
        cast_specular: false,
        affected_by_ssao: false,
    });
}

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = PathBuf::from("target/miner-shots");
    let mut assets = PathBuf::from("assets/gen/miner");
    let (mut row, mut column) = (9.0, 7.0);
    let (mut width, mut height) = (960, 540);
    while args.first().is_some_and(|arg| arg.starts_with("--")) {
        let value = args.get(1).ok_or(USAGE)?.clone();
        match args[0].as_str() {
            "--out" => out = PathBuf::from(value),
            "--assets" => assets = PathBuf::from(value),
            "--row" => row = value.parse().map_err(|_| USAGE)?,
            "--column" => column = value.parse().map_err(|_| USAGE)?,
            "--size" => {
                let (w, h) = value.split_once('x').ok_or(USAGE)?;
                width = w.parse().map_err(|_| USAGE)?;
                height = h.parse().map_err(|_| USAGE)?;
            }
            _ => return Err(USAGE.to_string()),
        }
        args.drain(..2);
    }
    let wanted = |name: &str| args.is_empty() || args.iter().any(|word| name.contains(word.as_str()));
    let grid = Grid::parse(LAYOUT)?;
    let mine = Mine::with_grid_from(grid, Rng::from_seed(1), Start::Underground);
    let bodies = POSES
        .iter()
        .filter(|pose| assets.join(format!("miner_{pose}.glb")).exists())
        .map(|pose| body(&assets, pose))
        .collect::<Result<Vec<_>, String>>()?;
    if bodies.is_empty() {
        return Err(format!("no miner_POSE.glb in {}", assets.display()));
    }
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let generator = Generator {
        running: false,
        fuel: 0,
    };
    let feet = |row: f64| {
        let Eye { location, .. } = look::eye_at(mine.grid(), (row, column), 0.0, 0.0);
        [location[0], location[1], location[2] - look::EYE_HEIGHT_CM]
    };
    let shoot = |name: String, eye: Eye, flame: &Flame, men: &[(&Man, [f64; 3], f64)]| {
        if !wanted(&name) {
            return Ok(());
        }
        let mut scene = look::staged(&mine, 0, eye, generator, false);
        stock(&mut scene, &bodies);
        for (who, at, yaw) in men {
            stand(&mut scene, &bodies, who, *at, *yaw);
        }
        light(&mut scene, flame);
        let (image, _) = renderer.render3(
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            width,
            height,
        )?;
        let path = out.join(format!("{name}.png"));
        std::fs::write(&path, image.to_png()?).map_err(|e| e.to_string())?;
        println!("{}", path.display());
        Ok::<(), String>(())
    };
    let alone = man("", 1.0, [1.0; 3], [1.0; 3], Some([1.0; 3]));
    for body in &bodies {
        let who = Man {
            pose: body.pose,
            ..man("", alone.height, alone.cloth, alone.skin, alone.cap)
        };
        for flame in [&YELLOW_FLAME, &BLUE_FLAME] {
            for apart in DISTANCES_CM {
                for (turn, yaw) in TURNS {
                    let name = format!(
                        "{}_{}_{}m_{turn}",
                        body.pose,
                        flame.name,
                        (apart / 100.0) as u32
                    );
                    let pitch = if apart < 300.0 { -14.0 } else { -5.0 };
                    let eye = look::eye_at(mine.grid(), (row + apart / 300.0, column), 0.0, pitch);
                    shoot(name, eye, flame, &[(&who, feet(row), FACING + yaw)])?;
                }
            }
        }
    }
    for body in &bodies {
        let who = Man {
            pose: body.pose,
            ..man("", alone.height, alone.cloth, alone.skin, alone.cap)
        };
        for flame in [&YELLOW_FLAME, &BLUE_FLAME] {
            let name = format!("{}_{}_close", body.pose, flame.name);
            let eye = look::eye_at(mine.grid(), (row + 0.4, column - 0.12), 12.0, -16.0);
            shoot(name, eye, flame, &[(&who, feet(row), FACING + 20.0)])?;
        }
    }
    for flame in [&YELLOW_FLAME, &BLUE_FLAME] {
        let eye = look::eye_at(mine.grid(), (row + 1.5, column), 0.0, -8.0);
        let men: Vec<(&Man, [f64; 3], f64)> = ROW
            .iter()
            .enumerate()
            .map(|(index, who)| {
                let side = (index % 5) as f64 - 2.0;
                let back = (index / 5) as f64;
                let [x, y, z] = feet(row - back * 0.45);
                (who, [x, y + side * 62.0, z], FACING + side * 9.0 + back * 14.0)
            })
            .collect();
        shoot(format!("ten_{}", flame.name), eye, flame, &men)?;
    }
    if wanted("cost") {
        let eye = look::eye_at(mine.grid(), (row + 1.5, column), 0.0, -8.0);
        for count in [0, 1, 10] {
            let mut scene = look::staged(&mine, 0, eye, generator, false);
            stock(&mut scene, &bodies);
            for (index, who) in ROW.iter().take(count).enumerate() {
                let side = (index % 5) as f64 - 2.0;
                let [x, y, z] = feet(row - (index / 5) as f64 * 0.45);
                stand(&mut scene, &bodies, who, [x, y + side * 62.0, z], FACING);
            }
            light(&mut scene, &YELLOW_FLAME);
            let mut times = Vec::new();
            for _ in 0..COST_FRAMES {
                let start = Instant::now();
                renderer.render3(
                    &scene,
                    &scene.camera,
                    ViewMode::Lit,
                    &Display::default(),
                    1920,
                    1080,
                )?;
                times.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(f64::total_cmp);
            println!("{count:2} men  median_ms {:7.3}", times[times.len() / 2]);
        }
    }
    Ok(())
}
