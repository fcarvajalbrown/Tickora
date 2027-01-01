use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, Effect, Material, Mesh, MeshInstance, PerspectiveCamera, Primitive,
    Renderer, Rotator, Scene3, SpotLight, ViewMode, Water,
};

const FRAMES: usize = 200;
const SETTLED: usize = 30;

fn sheet(corners: [[f32; 3]; 4], normal: [f32; 3]) -> MeshInstance {
    let part = Primitive {
        material: "stone".to_string(),
        base_color: [0.5, 0.5, 0.5, 1.0],
        positions: corners.to_vec(),
        normals: vec![normal; 4],
        uvs: vec![[0.0; 2]; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        colors: Vec::new(),
        normal_map: None,
    };
    let mesh = Mesh {
        name: "stone".to_string(),
        primitives: vec![part],
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

fn hall(height: f64, pitch: f64, waters: Vec<Water>) -> Result<Scene3, String> {
    let rotation = Rotator::new(pitch, 0.0, 0.0);
    let camera = PerspectiveCamera::new([-500.0, 0.0, height], rotation, 78.0)?;
    let (side, low, high) = (700.0, -250.0, 300.0);
    let mut scene = Scene3 {
        ambient: [0.03; 3],
        waters,
        instances: vec![
            sheet(
                [
                    [-side, -side, low],
                    [side, -side, low],
                    [side, side, low],
                    [-side, side, low],
                ],
                [0.0, 0.0, 1.0],
            ),
            sheet(
                [
                    [side, -side, low],
                    [side, side, low],
                    [side, side, high],
                    [side, -side, high],
                ],
                [-1.0, 0.0, 0.0],
            ),
        ],
        ..Scene3::new(camera)
    };
    let stone = Material::surface(0.0, 0.7);
    scene.materials.insert("stone".to_string(), stone);
    scene.spots = (0..6)
        .map(|number| {
            let at = [number as f64 * 200.0 - 500.0, 0.0, 280.0];
            let mut lamp = SpotLight::new(at, Rotator::new(-60.0, 40.0 * number as f64, 0.0));
            lamp.attenuation_radius = 900.0;
            lamp.fov = 100.0;
            lamp.cast_shadows = true;
            lamp
        })
        .collect();
    Ok(scene)
}

fn middle(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

fn main() -> Result<(), String> {
    let mut sizes = std::env::args().skip(1).filter_map(|it| it.parse().ok());
    let (width, height) = (sizes.next().unwrap_or(1_920), sizes.next().unwrap_or(1_080));
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let info = renderer.info();
    println!("{} ({}), {width}x{height}", info.name, info.backend);
    println!("case | water on the card ms | mirror on the card ms | everything on the card ms");
    let pool = Water {
        middle: [0.0; 3],
        yaw: 0.0,
        half: [700.0; 2],
        deep: 250.0,
        color: [0.05, 0.085, 0.075],
        clear_to: 180.0,
        waves: 1.0,
        reflects: true,
    };
    let on = Display::default();
    let off = Display {
        mirrors: false,
        ..on
    };
    for (name, eye, pitch, waters, display) in [
        ("no water", 150.0, -20.0, Vec::new(), &on),
        ("water to the far wall", 150.0, -20.0, vec![pool], &on),
        ("the same, mirrors off", 150.0, -20.0, vec![pool], &off),
        ("water over the whole view", 150.0, -60.0, vec![pool], &on),
        ("under water", -100.0, 5.0, vec![pool], &on),
    ] {
        let scene = hall(eye, pitch, waters)?;
        let mut target = renderer.offscreen(width, height)?;
        if !renderer.time_effects(&mut target)? {
            return Err("this card does not time its work".to_string());
        }
        let [mut water, mut mirror, mut whole] = [const { Vec::new() }; 3];
        for frame in 0..FRAMES + SETTLED {
            let (camera, mode) = (&scene.camera, ViewMode::Lit);
            renderer.draw3(&mut target, &scene, camera, mode, display, &[])?;
            if let Some(effects) = target.cost().effects.filter(|_| frame >= SETTLED) {
                water.push(effects.milliseconds(Effect::Water));
                mirror.push(effects.milliseconds(Effect::Mirror));
                let all = Effect::ALL.iter().map(|it| effects.milliseconds(*it));
                whole.push(all.sum());
            }
        }
        println!(
            "{name} | {:.3} | {:.3} | {:.3}",
            middle(water),
            middle(mirror),
            middle(whole)
        );
    }
    Ok(())
}
