use tickora_render::scene3::{MAX_LIGHTS, MAX_SPOTS};
use tickora_render::{
    AdapterChoice, MeshInstance, PerspectiveCamera, PointLight, Renderer, Rotator, Sampling,
    Scene3, SpotLight,
};

mod common;

use common::{block, lamp, textures, time_variants};

const USAGE: &str = "light_reach [ROUNDS [WIDTH HEIGHT]]\n\
Times one hall, 24 m long, with 0, 1, 5, 20 and the most lights allowed, \
headless, in an order that is shuffled every round. Half the lights are points and half are spots, \
and the first two spots cast shadows. The last lines give the hall as many point lights as fit, \
all of them where they reach nothing, and as many that are out.";

const LENGTH: i32 = 2_400;
const HALF: i32 = 300;
const HIGH: i32 = 280;
const TEXTURES: [&str; 3] = ["brick", "gravel", "timber"];
const WARM: [f32; 3] = [1.0, 0.72, 0.42];
const REACH_CM: f64 = 500.0;
const SHADOWED: usize = 2;

fn hall() -> Result<Scene3, String> {
    let camera = PerspectiveCamera::new([20.0, 0.0, 165.0], Rotator::new(-4.0, 3.0, 0.0), 85.0)?;
    let ends = [("brick", [-30, 0]), ("brick", [LENGTH, LENGTH + 30])];
    let mut instances: Vec<MeshInstance> = ends
        .into_iter()
        .map(|(material, [from, to])| block(material, [from, -HALF, 0], [to, HALF, HIGH]))
        .collect();
    instances.extend([
        block(
            "gravel",
            [-30, -HALF - 30, -30],
            [LENGTH + 30, HALF + 30, 0],
        ),
        block(
            "timber",
            [-30, -HALF - 30, HIGH],
            [LENGTH + 30, HALF + 30, HIGH + 30],
        ),
        block("brick", [-30, -HALF - 30, 0], [LENGTH + 30, -HALF, HIGH]),
        block("brick", [-30, HALF, 0], [LENGTH + 30, HALF + 30, HIGH]),
    ]);
    let mut scene = Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.012, 0.014, 0.018],
        instances,
        textures: textures(&TEXTURES)?,
        sampling: Sampling::Trilinear { anisotropy: 4 },
        ..Scene3::new(camera)
    };
    for name in TEXTURES {
        let material = tickora_render::Material::surface(0.0, 0.7);
        scene.materials.insert(name.to_string(), material);
    }
    Ok(scene)
}

fn bulb(at: [f64; 3]) -> PointLight {
    PointLight {
        location: at,
        color: WARM,
        intensity: 1.5,
        attenuation_radius: REACH_CM,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in: None,
    }
}

fn with_lights(hall: &Scene3, lights: usize) -> Scene3 {
    let mut scene = hall.clone();
    for index in 0..lights {
        let x = (index as f64 + 0.5) * f64::from(LENGTH) / lights as f64;
        if index % 2 == 0 {
            scene.lights.push(bulb([x, -150.0, 200.0]));
        } else {
            scene.spots.push(SpotLight {
                cast_shadows: scene.spots.len() < SHADOWED,
                ..lamp([x, 150.0, 255.0], WARM, 6.0, REACH_CM)
            });
        }
    }
    scene
}

fn with_points(hall: &Scene3, at: [f64; 3], intensity: f32) -> Scene3 {
    let mut scene = hall.clone();
    let light = PointLight {
        intensity,
        ..bulb(at)
    };
    scene.lights = vec![light; MAX_LIGHTS];
    scene
}

fn main() -> Result<(), String> {
    let numbers: Vec<u32> = std::env::args()
        .skip(1)
        .map(|text| text.parse().map_err(|_| USAGE.to_string()))
        .collect::<Result<_, _>>()?;
    let (rounds, width, height) = match numbers[..] {
        [] => (300, 1_920, 1_080),
        [rounds] => (rounds as usize, 1_920, 1_080),
        [rounds, width, height] => (rounds as usize, width, height),
        _ => return Err(USAGE.to_string()),
    };
    let hall = hall()?;
    let most = MAX_LIGHTS + MAX_SPOTS;
    let middle = [f64::from(LENGTH) / 2.0, 0.0, 200.0];
    let mut scenes: Vec<(String, Scene3)> = [0, 1, 5, 20, most]
        .map(|lights| (format!("{lights} lights"), with_lights(&hall, lights)))
        .into();
    let beyond = [0.0, 0.0, 5_000.0];
    scenes.push((
        format!("{MAX_LIGHTS} points out of reach"),
        with_points(&hall, beyond, 1.5),
    ));
    scenes.push((
        format!("{MAX_LIGHTS} points that are out"),
        with_points(&hall, middle, 0.0),
    ));
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(width, height)?;
    if !renderer.time_effects(&mut target)? {
        return Err("this card gives no times of its own".to_string());
    }
    println!("{}, {width}x{height}", renderer.info().name);
    let scenes: Vec<(&str, Scene3)> = scenes
        .iter()
        .map(|(name, scene)| (name.as_str(), scene.clone()))
        .collect();
    time_variants(&renderer, &mut target, rounds, &scenes)
}
