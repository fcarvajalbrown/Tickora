use std::path::PathBuf;
use std::sync::Arc;

use tickora_assets::{AssetSet, Folder};
use tickora_render::mesh::vertex_tangents;
use tickora_render::{
    AdapterChoice, Display, Effect, Image, Mesh, MeshInstance, NormalMap, OffscreenSurface,
    PerspectiveCamera, PointLight, Primitive, Relief, Renderer, Rotator, Sampling, Scene3,
    ShadowResolution, SpotLight, ViewMode,
};

const USAGE: &str = "relief_room FOLDER OUT | relief_room FOLDER --cost ROUNDS | relief_room FOLDER --calm\n\
Stands before one wall of a sample room and draws the depth of its height picture off and on: from \
the front, from 60 degrees and from a very flat angle, then eight pictures of a slow step to the \
side. The walls are brick, a stone floor and three layers. FOLDER holds the materials brick_red, \
floor_rock and look_brick with a height picture, as tools/height_pictures makes them.\n\
--cost times each wall where it fills 1920x1080, in shuffled turns, and a wall without depth. \
--calm moves the eye aside by a quarter of a centimetre at a time and says how much each pixel \
jumps back and forth, which is what shimmer is. No window opens.";
const SIZE: (u32, u32) = (640, 400);
const STRIP: (u32, u32) = (400, 400);
const FULL_SIZE: (u32, u32) = (1920, 1080);
const AWAY_CM: f64 = 90.0;
const STRIP_VIEW: View = ("45", 45.0, 40.0);
const STEP_CM: f64 = 4.0;
const STEPS: usize = 8;
const CALM_STEP_CM: f64 = 0.25;
const CALM_STEPS: usize = 12;
const CALM_VIEWS: [View; 4] = [VIEWS[0], VIEWS[1], VIEWS[2], ("far", 84.0, 8.0)];
const HALF_CM: f32 = 1_200.0;
const CELL_CM: f32 = 25.0;
type View = (&'static str, f64, f64);
const VIEWS: [View; 3] = [
    ("front", 0.0, 50.0),
    ("60", 60.0, 40.0),
    ("flat", 78.0, 20.0),
];
const WALLS: [(&str, &str, f32); 3] = [
    ("brick", "brick_red", 133.0),
    ("stone", "floor_rock", 200.0),
    ("layers", "look_brick", 200.0),
];
const LEVELS: [Relief; 3] = Relief::ALL;

fn painted(y: f32, z: f32) -> [u8; 4] {
    let wave = (y * 0.031).sin() + (z * 0.047 + y * 0.013).sin() + (y * 0.011 - z * 0.023).cos();
    let brick = (wave * 0.9 + 0.5).clamp(0.0, 1.0);
    let soot = ((-z - 40.0) / 60.0).clamp(0.0, 1.0) * 0.8;
    let share = |part: f32| (part * 255.0).round() as u8;
    [
        share((1.0 - brick) * (1.0 - soot)),
        share(brick * (1.0 - soot)),
        share(soot),
        255,
    ]
}

fn wall(set: &AssetSet, material: &str, picture_cm: f32) -> Result<Arc<Mesh>, String> {
    let across = (2.0 * HALF_CM / CELL_CM) as u32;
    let (mut positions, mut uvs, mut colors) = (Vec::new(), Vec::new(), Vec::new());
    let layered = set
        .materials
        .get(material)
        .ok_or("a material is missing")?
        .drawn
        == tickora_render::Drawn::Layers;
    for row in 0..=across {
        for column in 0..=across {
            let y = column as f32 * CELL_CM - HALF_CM;
            let z = row as f32 * CELL_CM - HALF_CM;
            positions.push([0.0, y, z]);
            uvs.push([y / picture_cm, -z / picture_cm]);
            colors.push(if layered { painted(y, z) } else { [255; 4] });
        }
    }
    let line = across + 1;
    let indices: Vec<u32> = (0..across)
        .flat_map(|row| (0..across).map(move |column| row * line + column))
        .flat_map(|at| [at, at + 1, at + line + 1, at, at + line + 1, at + line])
        .collect();
    let normals = vec![[-1.0, 0.0, 0.0]; positions.len()];
    let image = set
        .normal_maps
        .get(material)
        .ok_or_else(|| format!("{material} has no bumps"))?
        .clone();
    let scale = set.materials[material].bumps;
    let tangents = vertex_tangents(&positions, &normals, &uvs, &indices);
    Ok(Arc::new(Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            positions,
            normals,
            uvs,
            colors,
            indices,
            normal_map: Some(NormalMap {
                image,
                scale,
                tangents,
            }),
        }],
    }))
}

fn room(set: &AssetSet, material: &str, picture_cm: f32) -> Result<Scene3, String> {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), VIEWS[0].2)?;
    let textures = set.textures.iter();
    let mut scene = Scene3 {
        ambient: [0.08; 3],
        instances: vec![MeshInstance::new(
            wall(set, material, picture_cm)?,
            [0.0; 3],
        )],
        textures: textures
            .map(|(name, texture)| (name.clone(), texture.image.clone()))
            .collect(),
        materials: set.materials.clone(),
        sampling: Sampling::Trilinear { anisotropy: 8 },
        ..Scene3::new(camera)
    };
    scene.post.smooth_edges = true;
    Ok(scene)
}

fn stand(scene: &mut Scene3, (_, degrees, wide): View, aside: f64) -> Result<(), String> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let eye = [-AWAY_CM * cos, -AWAY_CM * sin + aside, 0.0];
    scene.camera = PerspectiveCamera::new(eye, Rotator::new(0.0, degrees, 0.0), wide)?;
    scene.lights = vec![PointLight {
        location: [-70.0, 90.0, 80.0],
        color: [1.0, 0.8, 0.55],
        intensity: 6.0,
        attenuation_radius: 500.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in: None,
    }];
    let hand = [eye[0], eye[1] + 20.0, -25.0];
    scene.spots = vec![SpotLight {
        color: [1.0, 0.8, 0.55],
        intensity: 6.0,
        attenuation_radius: 900.0,
        fov: 110.0,
        cast_shadows: true,
        shadow_resolution: ShadowResolution::Medium,
        ..SpotLight::new(hand, scene.camera.rotation)
    }];
    Ok(())
}

fn display(relief: Relief) -> Display {
    Display {
        relief,
        ..Display::default()
    }
}

fn drawn(
    renderer: &Renderer,
    scene: &Scene3,
    relief: Relief,
    (width, height): (u32, u32),
) -> Result<Image, String> {
    let view = ViewMode::Lit;
    let display = display(relief);
    let drawn = renderer.render3(scene, &scene.camera, view, &display, width, height)?;
    Ok(drawn.0)
}

fn pictures(renderer: &Renderer, set: &AssetSet, out: PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let save = |name: String, image: Image| -> Result<(), String> {
        std::fs::write(out.join(name), image.to_png()?).map_err(|e| e.to_string())
    };
    for (wall, material, picture_cm) in WALLS {
        let mut scene = room(set, material, picture_cm)?;
        for view in VIEWS {
            stand(&mut scene, view, 0.0)?;
            for relief in LEVELS {
                let image = drawn(renderer, &scene, relief, SIZE)?;
                save(format!("{wall}_{}_{}.png", view.0, relief.name()), image)?;
            }
        }
        for step in 0..STEPS {
            stand(&mut scene, STRIP_VIEW, step as f64 * STEP_CM)?;
            for relief in [Relief::Off, Relief::Full] {
                let image = drawn(renderer, &scene, relief, STRIP)?;
                save(format!("{wall}_step{step}_{}.png", relief.name()), image)?;
            }
        }
    }
    Ok(())
}

fn timed(
    renderer: &Renderer,
    target: &mut OffscreenSurface,
    scene: &Scene3,
    relief: Relief,
) -> Result<f64, String> {
    renderer.draw3(
        target,
        scene,
        &scene.camera,
        ViewMode::Lit,
        &display(relief),
        &[],
    )?;
    let effects = target.cost().effects.ok_or("this card gives no times")?;
    Ok(effects.milliseconds(Effect::Surfaces))
}

fn cost(renderer: &Renderer, set: &AssetSet, rounds: usize) -> Result<(), String> {
    println!("{}, {}x{}", renderer.info().name, FULL_SIZE.0, FULL_SIZE.1);
    for (wall, material, picture_cm) in WALLS {
        let mut target = renderer.offscreen(FULL_SIZE.0, FULL_SIZE.1)?;
        renderer.time_effects(&mut target)?;
        let mut scene = room(set, material, picture_cm)?;
        for view in VIEWS {
            stand(&mut scene, view, 0.0)?;
            let mut taken = LEVELS.map(|_| Vec::new());
            for round in 0..rounds {
                for turn in 0..LEVELS.len() {
                    let at = (turn + round) % LEVELS.len();
                    for _ in 0..4 {
                        timed(renderer, &mut target, &scene, LEVELS[at])?;
                    }
                    taken[at].push(timed(renderer, &mut target, &scene, LEVELS[at])?);
                }
            }
            let middle = taken.map(|mut values| {
                values.sort_by(f64::total_cmp);
                values[values.len() / 2]
            });
            let [off, simple, full] = middle;
            println!(
                "{wall:<7} {:<6} surfaces: off {off:.3} ms, simple {simple:.3}, full {full:.3}, full costs {:.3}",
                view.0,
                full - off
            );
        }
    }
    Ok(())
}

fn jumps(frames: &[Image]) -> f64 {
    let (mut sum, mut count) = (0.0, 0.0);
    for three in frames.windows(3) {
        for at in (1..three[0].pixels.len()).step_by(4) {
            let [before, now, after] = [0, 1, 2].map(|frame| f64::from(three[frame].pixels[at]));
            sum += (before - 2.0 * now + after).abs();
            count += 1.0;
        }
    }
    sum / count
}

fn calm(renderer: &Renderer, set: &AssetSet) -> Result<(), String> {
    for (wall, material, picture_cm) in WALLS {
        let mut scene = room(set, material, picture_cm)?;
        for view in CALM_VIEWS {
            let mut told = Vec::new();
            for relief in LEVELS {
                let mut frames = Vec::new();
                for step in 0..CALM_STEPS {
                    stand(&mut scene, view, step as f64 * CALM_STEP_CM)?;
                    frames.push(drawn(renderer, &scene, relief, SIZE)?);
                }
                told.push(format!("{} {:.2}", relief.name(), jumps(&frames)));
            }
            println!("{wall:<7} {:<6} jumps of 255: {}", view.0, told.join(", "));
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [folder, rest @ ..] = &words[..] else {
        return Err(USAGE.to_string());
    };
    let source = Folder::open(std::path::Path::new(folder)).map_err(|e| e.to_string())?;
    let set = AssetSet::load_what_works(&source).with_normal_maps();
    for warning in set.warnings() {
        println!("{warning}");
    }
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    match rest {
        [flag, rounds] if flag == "--cost" => {
            let rounds = rounds.parse().map_err(|_| USAGE.to_string())?;
            cost(&renderer, &set, rounds)
        }
        [flag] if flag == "--calm" => calm(&renderer, &set),
        [out] => pictures(&renderer, &set, PathBuf::from(out)),
        _ => Err(USAGE.to_string()),
    }
}
