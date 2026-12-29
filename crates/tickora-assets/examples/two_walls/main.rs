mod gallery;

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::Value;
use tickora_assets::AssetSet;
use tickora_render::{
    AdapterChoice, Display, Effect, MeshInstance, PerspectiveCamera, PointLight, Renderer, Rotator,
    Sampling, Scene3, ShadowResolution, SpotLight, Ssao, ViewMode,
};

use gallery::{gallery, kit, towards};

const USAGE: &str = "two_walls MADE CORNER.json GAME OUT [measure]\n\
Draws the crushed gallery twice, with the same light and from the same places: once with walls of\n\
2,000 triangles that mix three layers by the colour of their corners, once with walls of 8,000.\n\
MADE is the folder that tools/scan_import/corner_kit.py and scan_import.py fill, CORNER.json the\n\
list of what stands where, GAME the folder with the rail (assets/gen/mine), OUT takes the pictures.\n\
No window opens. measure also times 200 frames of each at 1920x1080.";
const SIZE: (u32, u32) = (960, 540);
const FIELD_OF_VIEW: f64 = 81.2;
const LAMP_AT: [f64; 3] = [300.0, 0.0, 205.0];
const FRAMES: usize = 200;
const WARM_FRAMES: usize = 30;
const VIEWS: [(&str, [f64; 3], [f64; 3]); 4] = [
    ("1_near", [245.0, -25.0, 135.0], [330.0, -150.0, 105.0]),
    ("2_middle", [110.0, 60.0, 155.0], [420.0, -150.0, 115.0]),
    ("3_far", [-60.0, 0.0, 160.0], [540.0, 0.0, 181.0]),
    ("4_as_in_blender", [0.0, 0.0, 160.0], [600.0, 0.0, 181.0]),
];

type Shine = fn(&mut Scene3);
const LIGHTS: [(&str, Shine); 2] = [("lantern", lit_by_lantern), ("bulb", lit_by_bulb)];

fn glow(location: [f64; 3], color: [f32; 3], intensity: f32, radius: f64) -> PointLight {
    PointLight {
        location,
        color,
        intensity,
        attenuation_radius: radius,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
        kept_in: None,
    }
}

fn lit_by_lantern(scene: &mut Scene3) {
    let eye = scene.camera.location;
    let [forward, right, up] = scene.camera.rotation.axes();
    let hand = [0, 1, 2].map(|at| eye[at] + forward[at] * 20.0 + right[at] * 28.0 - up[at] * 30.0);
    let color = [1.0, 0.74, 0.46];
    scene.spots = vec![SpotLight {
        color,
        intensity: 7.0,
        attenuation_radius: 900.0,
        fov: 124.0,
        cast_shadows: true,
        shadow_resolution: ShadowResolution::High,
        ..SpotLight::new(hand, scene.camera.rotation)
    }];
    scene.lights = vec![glow(eye, color, 0.4, 800.0)];
}

fn lit_by_bulb(scene: &mut Scene3) {
    scene.spots = vec![SpotLight {
        color: [1.0, 0.78, 0.45],
        intensity: 22.0,
        attenuation_radius: 520.0,
        fov: 165.0,
        spot_falloff_pow: 1.1,
        cast_shadows: true,
        shadow_resolution: ShadowResolution::High,
        ..SpotLight::new(LAMP_AT, Rotator::new(-90.0, 0.0, 0.0))
    }];
    let [x, y, z] = LAMP_AT;
    scene.lights = vec![glow([x, y, z - 4.0], [1.0, 0.75, 0.4], 1.2, 520.0)];
}

fn staged(set: &AssetSet, instances: Vec<MeshInstance>) -> Result<Scene3, String> {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), FIELD_OF_VIEW)?;
    let textures = set.textures.iter();
    Ok(Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.0015; 3],
        instances,
        textures: textures
            .map(|(name, texture)| (name.clone(), texture.image.clone()))
            .collect(),
        materials: set.materials.clone(),
        sampling: Sampling::Trilinear { anisotropy: 8 },
        ssao: Ssao {
            strength: 3.0,
            radius: 150.0,
        },
        ..Scene3::new(camera)
    })
}

fn measured(renderer: &Renderer, scene: &Scene3) -> Result<String, String> {
    let mut target = renderer.offscreen(1920, 1080)?;
    renderer.time_effects(&mut target)?;
    let (mut frames, mut card, mut surfaces) = (Vec::new(), Vec::new(), Vec::new());
    for frame in 0..FRAMES + WARM_FRAMES {
        let start = Instant::now();
        renderer.draw3(
            &mut target,
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            &[],
        )?;
        if frame < WARM_FRAMES {
            continue;
        }
        frames.push(start.elapsed().as_secs_f64() * 1000.0);
        if let Some(effects) = target.cost().effects {
            card.push(
                Effect::ALL
                    .map(|one| effects.milliseconds(one))
                    .iter()
                    .sum(),
            );
            surfaces.push(effects.milliseconds(Effect::Surfaces));
        }
    }
    let middle = |mut values: Vec<f64>| {
        values.sort_by(f64::total_cmp);
        values.get(values.len() / 2).copied().unwrap_or(f64::NAN)
    };
    Ok(format!(
        "frame {:.2} ms, card {:.2} ms, surfaces {:.2} ms, {} triangles drawn, {} in shadow maps, {} MB of pictures",
        middle(frames),
        middle(card),
        middle(surfaces),
        target.cost().triangles,
        target.cost().shadow_triangles,
        target.cached_texture_bytes() >> 20,
    ))
}

fn main() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [made, corner, game, out, rest @ ..] = &words[..] else {
        return Err(USAGE.to_string());
    };
    let out = PathBuf::from(out);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let corner = std::fs::read(corner).map_err(|e| format!("{corner}: {e}"))?;
    let corner: Value = serde_json::from_slice(&corner).map_err(|e| e.to_string())?;
    let set = AssetSet::load_what_works(&kit(Path::new(made), Path::new(game))?).with_normal_maps();
    for fault in &set.faults {
        println!("{fault}");
    }
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (way, in_layers) in [("a_layers", true), ("b_dense", false)] {
        let mut scene = staged(&set, gallery(&set, &corner, in_layers)?)?;
        let walls = scene
            .instances
            .iter()
            .filter(|one| one.mesh.name.contains("look_wall"));
        let (mut triangles, mut corners, mut parts, mut count) = (0, 0, 0, 0);
        for wall in walls {
            count += 1;
            parts += wall.mesh.primitives.len();
            triangles += wall.mesh.triangle_count();
            let each = wall.mesh.primitives.iter().map(|part| part.positions.len());
            corners += each.sum::<usize>();
        }
        let bytes = corners * 52 + triangles * 12;
        println!(
            "{way}: {count} walls, {triangles} triangles, {corners} corners, {parts} parts, {} KB",
            bytes >> 10
        );
        for (name, from, to) in VIEWS {
            scene.camera = PerspectiveCamera::new(from, towards(from, to), FIELD_OF_VIEW)?;
            for (light, shine) in LIGHTS {
                shine(&mut scene);
                let (width, height) = SIZE;
                let (image, _) = renderer.render3(
                    &scene,
                    &scene.camera,
                    ViewMode::Lit,
                    &Display::default(),
                    width,
                    height,
                )?;
                let file = out.join(format!("{name}_{light}_{way}.png"));
                std::fs::write(&file, image.to_png()?).map_err(|e| e.to_string())?;
                if rest.iter().any(|word| word == "measure") {
                    println!("{way} {name} {light}: {}", measured(&renderer, &scene)?);
                }
            }
        }
    }
    Ok(())
}
