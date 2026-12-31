use std::sync::Arc;
use std::time::Instant;

use tickora_render::{
    AdapterChoice, Display, Effect, Fog, Material, Mesh, MeshInstance, PerspectiveCamera,
    Primitive, Renderer, Rotator, Scene3, SpotLight, ViewMode,
};

const FRAMES: usize = 200;
const SETTLED: usize = 20;
const AROUND: u32 = 50;
const DOWN: u32 = 25;
const BALLS: usize = 10;

fn mesh(
    material: &str,
    (columns, rows): (u32, u32),
    corner: impl Fn(f32, f32) -> ([f32; 3], [f32; 3]),
) -> Arc<Mesh> {
    let mut part = Primitive {
        material: material.to_string(),
        base_color: [1.0; 4],
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
        colors: Vec::new(),
        normal_map: None,
    };
    for row in 0..=rows {
        for column in 0..=columns {
            let (across, down) = (column as f32 / columns as f32, row as f32 / rows as f32);
            let (position, normal) = corner(across, down);
            part.positions.push(position);
            part.normals.push(normal);
            part.uvs.push([across, down]);
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let first = row * (columns + 1) + column;
            let below = first + columns + 1;
            part.indices
                .extend([first, below, first + 1, first + 1, below, below + 1]);
        }
    }
    Arc::new(Mesh {
        name: material.to_string(),
        primitives: vec![part],
    })
}

fn sheet(material: &str, half: f32) -> Arc<Mesh> {
    mesh(material, (1, 1), |across, down| {
        let place = |share: f32| (share * 2.0 - 1.0) * half;
        ([0.0, place(across), -place(down)], [-1.0, 0.0, 0.0])
    })
}

fn ball() -> Arc<Mesh> {
    mesh("ball", (AROUND, DOWN), |across, down| {
        let (turn, tilt) = (across * std::f32::consts::TAU, down * std::f32::consts::PI);
        let out = [tilt.sin() * turn.cos(), tilt.sin() * turn.sin(), tilt.cos()];
        (out.map(|part| part * 30.0), out)
    })
}

fn room(count: usize, half: f32) -> Result<Scene3, String> {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 78.0)?;
    let mut scene = Scene3 {
        ambient: [0.05; 3],
        fog: Fog {
            density: 0.6,
            start: 200.0,
            end: 2_500.0,
            ..Fog::default()
        },
        ..Scene3::new(camera)
    };
    let wall = sheet("wall", 1_200.0);
    for (at, yaw) in [([500.0, 0.0, 0.0], 0.0), ([-500.0, 0.0, 0.0], 180.0)] {
        let mut placed = MeshInstance::new(wall.clone(), at);
        placed.rotation = Rotator::new(0.0, yaw, 0.0);
        scene.instances.push(placed);
    }
    let round = ball();
    scene.instances.extend((0..BALLS).map(|number| {
        let (row, column) = (number / 5, number % 5);
        let at = [
            -150.0 - 120.0 * row as f64,
            column as f64 * 110.0 - 220.0,
            row as f64 * 60.0 - 50.0,
        ];
        MeshInstance::new(round.clone(), at)
    }));
    for number in 0..count {
        let (ahead, aside) = match count {
            1 => (300.0, 0.0),
            _ => (300.0 + 5.0 * number as f64, number as f64 * 260.0 - 130.0),
        };
        let at = [ahead, aside, 0.0];
        scene
            .instances
            .push(MeshInstance::new(sheet("mirror", half), at));
    }
    let clean = Material::mirror(0.95);
    scene.materials.insert("mirror".to_string(), clean);
    for name in ["wall", "ball"] {
        let rough = Material::surface(0.0, 0.7);
        scene.materials.insert(name.to_string(), rough);
    }
    scene.spots = (0..4)
        .map(|number| {
            let y = number as f64 * 130.0 - 195.0;
            let mut lamp = SpotLight::new([-60.0, y, 200.0], Rotator::new(-35.0, 180.0, 0.0));
            lamp.attenuation_radius = 900.0;
            lamp.cast_shadows = true;
            lamp.haze = if number == 0 { 0.0004 } else { 0.0 };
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
    println!(
        "case | mirrors drawn | triangles in it | frame ms | mirror on the card ms | everything on the card ms | mirror on the processor ms"
    );
    let on = Display::default();
    let off = Display {
        mirrors: false,
        ..on
    };
    for (name, count, half, display) in [
        ("no mirror", 0, 100.0, &on),
        ("a mirror over the view", 1, 900.0, &on),
        ("the same, switched off", 1, 900.0, &off),
        ("a mirror of 1.2 m, 3 m away", 1, 60.0, &on),
        ("two mirrors, one of them drawn", 2, 100.0, &on),
    ] {
        let scene = room(count, half)?;
        let mut target = renderer.offscreen(width, height)?;
        let is_timed = renderer.time_effects(&mut target)?;
        let [mut whole, mut card, mut sum, mut own] = [const { Vec::new() }; 4];
        let mut told = target.cost();
        for frame in 0..FRAMES + SETTLED {
            let start = Instant::now();
            renderer.draw3(
                &mut target,
                &scene,
                &scene.camera,
                ViewMode::Lit,
                display,
                &[],
            )?;
            if frame < SETTLED {
                continue;
            }
            whole.push(start.elapsed().as_secs_f64() * 1_000.0);
            told = target.cost();
            own.push(told.mirror_ms);
            card.extend(told.effects.map(|it| it.milliseconds(Effect::Mirror)));
            sum.extend(told.effects.map(|it| {
                let each = Effect::ALL.into_iter();
                each.map(|effect| it.milliseconds(effect)).sum::<f64>()
            }));
        }
        let [card, sum] = [card, sum].map(|values| {
            if is_timed {
                format!("{:.3}", middle(values))
            } else {
                "not timed".to_string()
            }
        });
        println!(
            "{name} | {} | {} | {:.3} | {card} | {sum} | {:.3}",
            told.mirrors,
            told.mirror_triangles,
            middle(whole),
            middle(own)
        );
    }
    Ok(())
}
