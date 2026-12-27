use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use tickora_render::{
    Display, Effect, Image, Mesh, MeshInstance, OffscreenSurface, Primitive, Renderer, Rotator,
    Scene3, SpotLight, ViewMode,
};

pub fn block(material: &str, low: [i32; 3], high: [i32; 3]) -> MeshInstance {
    let mut primitive = Primitive {
        material: material.to_string(),
        base_color: [1.0; 4],
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
        colors: Vec::new(),
        normal_map: None,
    };
    for axis in 0..3 {
        let (across, up) = ((axis + 1) % 3, (axis + 2) % 3);
        for (face, side) in [(low, -1.0), (high, 1.0)] {
            let first = primitive.positions.len() as u32;
            for (a, b) in [(low, low), (high, low), (high, high), (low, high)] {
                let mut corner = [0.0; 3];
                corner[axis] = face[axis] as f32;
                corner[across] = a[across] as f32;
                corner[up] = b[up] as f32;
                let mut normal = [0.0; 3];
                normal[axis] = side;
                let (u, v) = match axis {
                    0 => (corner[1], corner[2]),
                    1 => (corner[0], corner[2]),
                    _ => (corner[0], corner[1]),
                };
                primitive.positions.push(corner);
                primitive.normals.push(normal);
                primitive.uvs.push([u / 200.0, -v / 200.0]);
            }
            let order = if side > 0.0 {
                [0, 1, 2, 0, 2, 3]
            } else {
                [0, 2, 1, 0, 3, 2]
            };
            primitive
                .indices
                .extend(order.map(|index: u32| first + index));
        }
    }
    let mesh = Mesh {
        name: material.to_string(),
        primitives: vec![primitive],
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

pub fn textures(names: &[&str]) -> Result<BTreeMap<String, Arc<Image>>, String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/gen/mine/textures");
    names
        .iter()
        .map(|name| {
            let path = folder.join(format!("{name}.png"));
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok((name.to_string(), Arc::new(Image::from_png(&bytes)?)))
        })
        .collect()
}

pub fn lamp(at: [f64; 3], color: [f32; 3], intensity: f32, radius: f64) -> SpotLight {
    SpotLight {
        color,
        intensity,
        attenuation_radius: radius,
        fov: 140.0,
        cast_shadows: true,
        ..SpotLight::new(at, Rotator::new(-90.0, 0.0, 0.0))
    }
}

fn shuffle(order: &mut [usize], state: &mut u32) {
    for last in (1..order.len()).rev() {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let pick = (*state >> 16) as usize % (last + 1);
        order.swap(last, pick);
    }
}

pub fn time_variants(
    renderer: &Renderer,
    target: &mut OffscreenSurface,
    rounds: usize,
    variants: &[(&str, Scene3)],
) -> Result<(), String> {
    let mut times = vec![Vec::with_capacity(rounds); variants.len()];
    let mut surfaces = vec![Vec::with_capacity(rounds); variants.len()];
    let mut order: Vec<usize> = (0..variants.len()).collect();
    let mut state = 1;
    let warm_up = 40;
    for round in 0..rounds + warm_up {
        shuffle(&mut order, &mut state);
        for &variant in &order {
            let scene = &variants[variant].1;
            let start = Instant::now();
            renderer.draw3(
                target,
                scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )?;
            if round >= warm_up {
                times[variant].push(start.elapsed().as_secs_f64() * 1_000.0);
                if let Some(effects) = target.cost().effects {
                    surfaces[variant].push(effects.milliseconds(Effect::Surfaces));
                }
            }
        }
    }
    let mut first = None;
    for ((name, _), samples) in variants.iter().zip(&mut times) {
        samples.sort_by(f64::total_cmp);
        let at = |share: f64| samples[((samples.len() - 1) as f64 * share) as usize];
        let median = at(0.5);
        println!(
            "{name:<26} median_ms {median:7.3}  added {:+7.3}  p99_ms {:7.3}  max_ms {:7.3}",
            median - *first.get_or_insert(median),
            at(0.99),
            at(1.0)
        );
    }
    for ((name, _), samples) in variants.iter().zip(&mut surfaces) {
        samples.sort_by(f64::total_cmp);
        if let Some(median) = samples.get(samples.len() / 2) {
            println!("{name:<26} surfaces_ms {median:7.3}");
        }
    }
    Ok(())
}
