use std::sync::Arc;
use std::time::Instant;

use tickora_render::{
    AdapterChoice, Display, Effect, Material, Mesh, MeshInstance, PerspectiveCamera, Primitive,
    Renderer, Rotator, Scene3, SpotLight, ViewMode,
};

const FRAMES: usize = 200;
const SETTLED: usize = 20;

fn sheet(material: &str, half: f32, at: [f64; 3]) -> MeshInstance {
    let corner = |y: f32, z: f32| [0.0, y * half, z * half];
    let mesh = Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            positions: vec![
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    MeshInstance::new(Arc::new(mesh), at)
}

fn lamps(count: usize) -> Vec<SpotLight> {
    let lamp = |number: usize| {
        let y = number as f64 * 60.0 - 200.0;
        let mut lamp = SpotLight::new([30.0, y, 200.0], Rotator::new(-60.0, 0.0, 0.0));
        lamp.attenuation_radius = 900.0;
        lamp.cast_shadows = number < 4;
        lamp
    };
    (0..count).map(lamp).collect()
}

fn windows(count: usize, half: f32) -> Vec<MeshInstance> {
    let place = |number: usize| {
        let ahead = 150.0 + number as f64 * 20.0;
        let aside = if half > 100.0 {
            0.0
        } else {
            (number % 8) as f64 * 34.0 - 119.0
        };
        let above = if half > 100.0 {
            0.0
        } else {
            (number / 8) as f64 * 34.0 - 51.0
        };
        sheet("pane", half, [ahead, aside, above])
    };
    (0..count).map(place).collect()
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
    println!("case | panes | frame ms | glass on the card ms | list and record ms");
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 78.0)?;
    let clear = Material::glass(0.8);
    let bent = clear.bending(0.2);
    let cases = [
        ("no glass, 4 lamps", 4, 0, 900.0, clear),
        ("1 pane over the view, 4 lamps", 4, 1, 900.0, clear),
        ("2 panes over the view, 4 lamps", 4, 2, 900.0, clear),
        ("2 panes that bend, 4 lamps", 4, 2, 900.0, bent),
        ("2 panes that bend, 16 lamps", 16, 2, 900.0, bent),
        ("32 small panes, 4 lamps", 4, 32, 15.0, clear),
        ("32 small panes that bend, 4 lamps", 4, 32, 15.0, bent),
    ];
    for (name, lamp_count, count, half, material) in cases {
        let mut scene = Scene3 {
            ambient: [0.05; 3],
            instances: windows(count, half),
            spots: lamps(lamp_count),
            ..Scene3::new(camera)
        };
        scene
            .instances
            .push(sheet("wall", 1_800.0, [900.0, 0.0, 0.0]));
        scene.materials.insert("pane".to_string(), material);
        let display = Display::default();
        let mut target = renderer.offscreen(width, height)?;
        let is_timed = renderer.time_effects(&mut target)?;
        let (mut whole, mut card, mut record) = (Vec::new(), Vec::new(), Vec::new());
        let mut panes = 0;
        for frame in 0..FRAMES + SETTLED {
            let start = Instant::now();
            renderer.draw3(
                &mut target,
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &display,
                &[],
            )?;
            if frame < SETTLED {
                continue;
            }
            whole.push(start.elapsed().as_secs_f64() * 1_000.0);
            let cost = target.cost();
            panes = cost.panes;
            record.push(cost.geometry_ms + cost.record_ms);
            card.extend(cost.effects.map(|it| it.milliseconds(Effect::Glass)));
        }
        let card = if is_timed {
            format!("{:.3}", middle(card))
        } else {
            "not timed".to_string()
        };
        println!(
            "{name} | {panes} | {:.3} | {card} | {:.3}",
            middle(whole),
            middle(record)
        );
    }
    Ok(())
}
