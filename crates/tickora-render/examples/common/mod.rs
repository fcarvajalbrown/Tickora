use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use tickora_render::{Image, Mesh, MeshInstance, Primitive, Rotator, SpotLight};

pub fn block(material: &str, low: [i32; 3], high: [i32; 3]) -> MeshInstance {
    let mut primitive = Primitive {
        material: material.to_string(),
        base_color: [1.0; 4],
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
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
