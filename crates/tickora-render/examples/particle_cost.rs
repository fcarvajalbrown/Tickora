use std::sync::Arc;
use std::time::Instant;

use tickora_render::{
    AdapterChoice, Display, Effect, Emitter, Mesh, MeshInstance, ParticleCount, ParticleLook,
    PerspectiveCamera, Primitive, Renderer, Rotator, Scene3, SpotLight, ViewMode,
};

const FRAMES: usize = 200;
const SETTLED: usize = 20;

fn wall() -> MeshInstance {
    let corners = [
        [600.0, -900.0, -900.0],
        [600.0, 900.0, -900.0],
        [600.0, 900.0, 900.0],
        [600.0, -900.0, 900.0],
    ];
    let mesh = Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [1.0; 4],
            positions: corners.to_vec(),
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

fn lamps(count: usize) -> Vec<SpotLight> {
    let lamp = |number: usize| {
        let y = number as f64 * 60.0 - 200.0;
        let mut lamp = SpotLight::new([300.0, y, 200.0], Rotator::new(-90.0, 0.0, 0.0));
        lamp.attenuation_radius = 900.0;
        lamp.cast_shadows = number < 4;
        lamp
    };
    (0..count).map(lamp).collect()
}

fn dust(number: usize) -> Emitter {
    Emitter {
        at: [300.0, 0.0, 0.0],
        size: [400.0, 500.0, 300.0],
        amount: 500,
        life: 12.0,
        speed: 3.0,
        spread: 180.0,
        sway: 8.0,
        width: [0.4; 2],
        seed: number as u64,
        ..Emitter::default()
    }
}

fn smoke(number: usize) -> Emitter {
    Emitter {
        at: [250.0, number as f64 * 60.0 - 210.0, -80.0],
        size: [40.0, 40.0, 10.0],
        amount: 60,
        life: 6.0,
        speed: 45.0,
        spread: 15.0,
        width: [30.0, 140.0],
        opacity: 0.35,
        hides: 1.0,
        soft: 40.0,
        fades_out: 0.6,
        look: ParticleLook::Puff,
        seed: number as u64,
        ..Emitter::default()
    }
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
    println!("case | drawn | frame ms | particles on the card ms | list and record ms");
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 78.0)?;
    let cases: [(&str, usize, Vec<Emitter>); 5] = [
        ("nothing, 4 lamps", 4, Vec::new()),
        ("500 of dust, 1 lamp", 1, vec![dust(0)]),
        ("500 of dust, 4 lamps", 4, vec![dust(0)]),
        ("4,000 of dust, 8 lamps", 8, (0..8).map(dust).collect()),
        (
            "480 puffs of smoke, 4 lamps",
            4,
            (0..8).map(smoke).collect(),
        ),
    ];
    for (name, lamp_count, emitters) in cases {
        let mut scene = Scene3 {
            ambient: [0.05; 3],
            instances: vec![wall()],
            spots: lamps(lamp_count),
            emitters,
            ..Scene3::new(camera)
        };
        let display = Display {
            particles: ParticleCount::All,
            ..Display::default()
        };
        let mut target = renderer.offscreen(width, height)?;
        let is_timed = renderer.time_effects(&mut target)?;
        let (mut whole, mut card, mut record) = (Vec::new(), Vec::new(), Vec::new());
        let mut drawn = 0;
        for frame in 0..FRAMES + SETTLED {
            for emitter in &mut scene.emitters {
                emitter.timing.now = frame as f64 / 60.0;
            }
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
            drawn = cost.particles;
            record.push(cost.geometry_ms + cost.record_ms);
            card.extend(cost.effects.map(|it| it.milliseconds(Effect::Particles)));
        }
        let card = if is_timed {
            format!("{:.3}", middle(card))
        } else {
            "not timed".to_string()
        };
        println!(
            "{name} | {drawn} | {:.3} | {card} | {:.3}",
            middle(whole),
            middle(record)
        );
    }
    Ok(())
}
