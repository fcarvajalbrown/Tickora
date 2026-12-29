use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use tickora_render::{
    AdapterChoice, DetailView, Detailed, Display, Effect, FrameCost, Mesh, MeshInstance,
    OffscreenSurface, PerspectiveCamera, Primitive, Renderer, Rotator, Scene3, SpotLight, Ssao,
    ViewMode,
};

const USAGE: &str = "detail_cost [THOUSAND_TRIANGLES] [DIFFERENT_MESHES] [FRAMES] [still|walk] [whole|simpler]\n\
Times a hall of rocks at 1920x1080 with contact shadows, a lamp in the hand and two still lamps, all three throwing shadows. No window opens.";
const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const RINGS: u32 = 50;
const SEGMENTS: u32 = 100;
const WARM_UP: usize = 60;
const COLUMNS: usize = 10;
const SPACING_CM: f64 = 90.0;

fn rock(number: usize) -> Arc<Mesh> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let bumps = 5.0 + number as f32 % 7.0;
    for ring in 0..=RINGS {
        let down = ring as f32 / RINGS as f32;
        let (across, up) = (down * std::f32::consts::PI).sin_cos();
        for segment in 0..=SEGMENTS {
            let round = segment as f32 / SEGMENTS as f32;
            let (y, x) = (round * std::f32::consts::TAU).sin_cos();
            let direction = [x * across, y * across, up];
            let swell = 30.0 + 2.0 * (bumps * down * 6.0).sin() * across;
            positions.push(direction.map(|v| v * swell));
            normals.push(direction);
            uvs.push([round, down]);
        }
    }
    let row = SEGMENTS + 1;
    let indices = (0..RINGS)
        .flat_map(|ring| (0..SEGMENTS).map(move |segment| ring * row + segment))
        .flat_map(|at| [at, at + row, at + 1, at + 1, at + row, at + row + 1])
        .collect();
    Arc::new(Mesh {
        name: format!("rock {number}"),
        primitives: vec![Primitive {
            material: "rock".to_string(),
            base_color: [0.6, 0.55, 0.5, 1.0],
            positions,
            normals,
            uvs,
            indices,
            colors: Vec::new(),
            normal_map: None,
        }],
    })
}

fn lamp(location: [f64; 3], pitch: f64, yaw: f64) -> SpotLight {
    let turned = Rotator {
        pitch,
        yaw,
        roll: 0.0,
    };
    let mut spot = SpotLight::new(location, turned);
    spot.cast_shadows = true;
    spot.intensity = 6.0;
    spot.attenuation_radius = 3000.0;
    spot
}

fn hall(count: usize, meshes: &[Arc<Mesh>]) -> Scene3 {
    let different = meshes.len();
    let instances = (0..count)
        .map(|index| {
            let (row, column) = (index / COLUMNS, index % COLUMNS);
            let side = column as f64 - (COLUMNS as f64 - 1.0) / 2.0;
            let mesh = meshes[index % different].clone();
            let mut placed = MeshInstance::new(
                mesh,
                [600.0 + row as f64 * SPACING_CM, side * SPACING_CM, 0.0],
            );
            placed.rotation.yaw = index as f64 * 37.0;
            placed
        })
        .collect();
    let eye = PerspectiveCamera::new([0.0, 0.0, 220.0], Rotator::default(), 90.0).unwrap();
    let mut scene = Scene3::new(eye);
    scene.ambient = [0.02; 3];
    scene.instances = instances;
    scene.materials = BTreeMap::new();
    scene.ssao = Ssao {
        strength: 1.0,
        radius: 60.0,
    };
    scene.spots = vec![
        lamp([0.0, 20.0, 200.0], -8.0, 0.0),
        lamp([300.0, -500.0, 400.0], -25.0, 30.0),
        lamp([300.0, 500.0, 400.0], -25.0, -30.0),
    ];
    scene
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn draw(renderer: &Renderer, target: &mut OffscreenSurface, scene: &Scene3) -> (f64, FrameCost) {
    let start = Instant::now();
    renderer
        .draw3(
            target,
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            &[],
        )
        .unwrap();
    (start.elapsed().as_secs_f64() * 1000.0, target.cost())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize, otherwise: usize| match args.get(at) {
        Some(text) => text.parse::<usize>().map_err(|_| USAGE.to_string()),
        None => Ok(otherwise),
    };
    let per_rock = (RINGS * SEGMENTS * 2) as usize;
    let count = (number(0, 1_000)? * 1_000).div_ceil(per_rock).max(1);
    let different = number(1, 10)?.clamp(1, count);
    let frames = number(2, 120)?.max(1);
    let walking = args.get(3).is_none_or(|word| word == "walk");
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(WIDTH, HEIGHT)?;
    let timed = renderer.time_effects(&mut target)?;
    let simpler = args.get(4).is_some_and(|word| word == "simpler");
    let meshes: Vec<_> = (0..different).map(rock).collect();
    let mut scene = hall(count, &meshes);
    if simpler {
        let start = Instant::now();
        let detailed = meshes
            .iter()
            .cloned()
            .map(Detailed::of)
            .collect::<Result<Vec<_>, _>>()?;
        println!(
            "simpler meshes made in {:.0} ms",
            start.elapsed().as_secs_f64() * 1000.0
        );
        let view = DetailView::of(&scene.camera, WIDTH);
        for (index, instance) in scene.instances.iter_mut().enumerate() {
            detailed[index % different].dress(instance, &view);
        }
    }
    let (first, _) = draw(&renderer, &mut target, &scene);
    let mut measured = Vec::with_capacity(frames);
    for frame in 0..WARM_UP + frames {
        if walking {
            let turn = (frame as f64 * 0.05).sin() * 3.0;
            scene.camera.rotation.yaw = turn;
            scene.spots[0].rotation.yaw = turn;
        }
        let cost = draw(&renderer, &mut target, &scene);
        if frame >= WARM_UP {
            measured.push(cost);
        }
    }
    let column =
        |pick: &dyn Fn(&(f64, FrameCost)) -> f64| median(measured.iter().map(pick).collect());
    println!(
        "{} {}: {} triangles in {count} rocks of {different} meshes, {WIDTH}x{HEIGHT}, {frames} frames",
        renderer.info().name,
        renderer.info().backend,
        count * per_rock
    );
    println!(
        "first frame {first:.2} ms, then median {:.2} ms: meshes {:.2}, shadows {:.2}, record {:.2}, wait {:.2}, {:.0} KB uploaded",
        column(&|(all, _)| *all),
        column(&|(_, cost)| cost.geometry_ms),
        column(&|(_, cost)| cost.shadows_ms),
        column(&|(_, cost)| cost.record_ms),
        column(&|(_, cost)| cost.gpu_wait_ms),
        column(&|(_, cost)| f64::from(cost.uploaded_kb)),
    );
    println!(
        "triangles drawn: {:.0} for the view, {:.0} for shadows",
        column(&|(_, cost)| f64::from(cost.triangles)),
        column(&|(_, cost)| f64::from(cost.shadow_triangles)),
    );
    if timed {
        print!("on the graphics card:");
        for effect in Effect::ALL {
            let spent =
                column(&|(_, cost)| cost.effects.map_or(0.0, |all| all.milliseconds(effect)));
            print!(" {} {spent:.2}", effect.name());
        }
        println!();
    }
    Ok(())
}
