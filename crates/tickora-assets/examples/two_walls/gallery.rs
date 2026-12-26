use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;
use tickora_assets::{AssetError, AssetPath, AssetSet, AssetSource, Folder, Found};
use tickora_render::mesh::vertex_tangents;
use tickora_render::{Mesh, MeshInstance, NormalMap, Primitive, Rotator};

const TILE_CM: f64 = 300.0;
const FIRST_ROW: f64 = 12.0;
const WALL_AT_CM: f64 = 150.0;
pub const LAYERED: &str = "rock_layers";
const PICTURE_CM: f32 = 260.0;
const LAYER_FILES: [(&str, &str); 4] = [
    ("solid_rock", include_str!("solid_rock.material.json")),
    ("broken_rock", include_str!("broken_rock.material.json")),
    ("coal_dust", include_str!("coal_dust.material.json")),
    (LAYERED, include_str!("rock_layers.material.json")),
];

pub struct Kit {
    made: Folder,
    added: BTreeMap<AssetPath, Vec<u8>>,
}

impl AssetSource for Kit {
    fn label(&self) -> String {
        self.made.label()
    }

    fn read(&self, file: &AssetPath) -> Result<Cow<'_, [u8]>, AssetError> {
        match self.added.get(file) {
            Some(bytes) => Ok(Cow::Borrowed(bytes)),
            None => self.made.read(file),
        }
    }

    fn list(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        self.made.list(folder)
    }

    fn find(&self, folder: &str) -> Found {
        let mut found = self.made.find(folder);
        let below = |file: &&AssetPath| file.as_str().starts_with(&format!("{folder}/"));
        found.files.extend(self.added.keys().filter(below).cloned());
        found.files.sort();
        found.files.dedup();
        found
    }
}

pub fn kit(made: &Path, game: &Path) -> Result<Kit, String> {
    let path = |text: &str| AssetPath::new(text);
    let mut added = BTreeMap::new();
    for (name, text) in LAYER_FILES {
        let file = path(&format!("materials/{name}.material.json"))?;
        added.insert(file, text.into());
    }
    for file in [
        "meshes/gallery_lamp.glb",
        "meshes/gallery_lamp_bulb.glb",
        "meshes/gallery_rail.glb",
        "textures/rust.png",
        "textures/slate.png",
    ] {
        let bytes = std::fs::read(game.join(file)).map_err(|e| format!("{file}: {e}"))?;
        added.insert(path(file)?, bytes);
    }
    Ok(Kit {
        made: Folder::open(made).map_err(|e| e.to_string())?,
        added,
    })
}

fn eased(value: f32, low: f32, high: f32) -> f32 {
    let part = ((value - low) / (high - low)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

fn blotches(at: [f32; 3], seed: f32) -> f32 {
    [
        (210.0, 0.3),
        (140.0, 1.7),
        (90.0, 2.9),
        (57.0, 4.1),
        (33.0, 5.3),
    ]
    .into_iter()
    .map(|(size, turn)| {
        let angle: f32 = turn + seed * 2.4;
        let along = at[0] * angle.cos() + at[2] * angle.sin() + at[1] * 0.4;
        (along / size * std::f32::consts::TAU + seed * 7.1 * turn).sin()
    })
    .sum::<f32>()
        / 2.2
}

fn painted_by_rule(at: [f32; 3], up: f32, depth: f32) -> [u8; 4] {
    let [first, second, third] = [1.0, 2.0, 3.0].map(|seed| blotches(at, seed));
    let height = at[2];
    let foot = 1.0 - eased(height + 14.0 * first, 22.0, 66.0);
    let ledge = eased(up, 0.12, 0.45);
    let dust = foot.max(0.9 * ledge) + 0.35 * eased(third, 0.5, 1.3);
    let seam = eased(height + 12.0 * second, 8.0, 30.0)
        * (1.0 - eased(height + 12.0 * second, 74.0, 98.0));
    let hollow = 1.0 - eased(depth, -7.0, -2.0);
    let broken = (0.95 * seam)
        .max(0.9 * eased(second, 0.6, 1.1))
        .max(0.8 * hollow);
    let smoke = eased(height + 14.0 * third, 125.0, 215.0);
    let shade = 0.78 * (1.0 - 0.6 * smoke) * (1.0 + 0.3 * first);
    [0.62, broken, dust, shade].map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn layered(wall: &Mesh, place: &MeshInstance) -> Mesh {
    let model = place.model();
    let mut joined = Primitive {
        material: LAYERED.to_string(),
        base_color: [1.0; 4],
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        colors: Vec::new(),
        indices: Vec::new(),
        normal_map: None,
    };
    let mut bumps = None;
    for part in &wall.primitives {
        let first = joined.positions.len() as u32;
        joined
            .indices
            .extend(part.indices.iter().map(|at| at + first));
        joined.positions.extend(&part.positions);
        joined.normals.extend(&part.normals);
        for (position, normal) in part.positions.iter().zip(&part.normals) {
            let [x, y, z] = position.map(f64::from);
            let world = model.apply([x, y, z, 1.0]);
            let at = [world[0], world[1], world[2]].map(|part| part as f32);
            joined.uvs.push([at[0] / PICTURE_CM, -at[2] / PICTURE_CM]);
            joined
                .colors
                .push(painted_by_rule(at, normal[2], position[0]));
        }
        bumps = bumps.or(part.normal_map.as_ref().map(|map| map.image.clone()));
    }
    joined.normal_map = bumps.map(|image| NormalMap {
        image,
        scale: 1.0,
        tangents: vertex_tangents(
            &joined.positions,
            &joined.normals,
            &joined.uvs,
            &joined.indices,
        ),
    });
    Mesh {
        name: format!("{} in layers", wall.name),
        primitives: vec![joined],
    }
}

fn turned(mesh: &Arc<Mesh>, location: [f64; 3], yaw: f64) -> MeshInstance {
    MeshInstance {
        rotation: Rotator::new(0.0, yaw, 0.0),
        ..MeshInstance::new(mesh.clone(), location)
    }
}

pub fn gallery(
    set: &AssetSet,
    corner: &Value,
    in_layers: bool,
) -> Result<Vec<MeshInstance>, String> {
    let mesh = |name: &str| set.mesh(name).map_err(|e| e.to_string());
    let tiles = corner["placed"]["tiles"]
        .as_object()
        .ok_or("the list places nothing")?;
    let row = |tile: &str| -> Option<f64> { tile.split(',').next()?.parse().ok() };
    let mut tiles: Vec<(f64, &Value)> = tiles
        .iter()
        .filter_map(|(tile, names)| Some(((FIRST_ROW - row(tile)?) * TILE_CM, names)))
        .collect();
    tiles.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut placed = Vec::new();
    let mut walls = b'a'..;
    for (along, names) in tiles {
        for side in [1.0, -1.0] {
            let letter = char::from(walls.next().unwrap_or(b'a'));
            let level = if in_layers { "_mid" } else { "" };
            let wall = mesh(&format!("look_wall_shale_low_{letter}{level}"))?;
            let mut wall = turned(wall, [along, -WALL_AT_CM * side, 0.0], 90.0 * side);
            if in_layers {
                wall.mesh = Arc::new(layered(&wall.mesh, &wall));
            }
            placed.push(wall);
        }
        placed.push(turned(mesh("gallery_rail")?, [along, 0.0, 0.0], 0.0));
        let names: Vec<&str> = names
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let is_set = |name: &&&str| name.starts_with("look_set") || name.starts_with("look_broken");
        let sets = names.iter().filter(is_set).count();
        let step = if sets == 3 { 100.0 } else { 200.0 };
        let (mut set_at, mut plate) = (0, 0);
        for one in names {
            let (name, yaw) = match one.strip_suffix(" turned") {
                Some(name) => (name, 180.0),
                None => (one, 0.0),
            };
            if corner["asked"].get(name).is_some() {
                continue;
            }
            let mesh = mesh(name)?;
            placed.push(if is_set(&&one) {
                let middle = (sets as f64 - 1.0) / 2.0;
                set_at += 1;
                let x = along + (f64::from(set_at - 1) - middle) * step;
                turned(mesh, [x, 0.0, 0.0], yaw)
            } else if name.starts_with("look_shale") {
                let side = [-1.0, 1.0, -1.0][plate % 3];
                let x = along + [50.0, -50.0, 50.0][plate % 3];
                plate += 1;
                turned(mesh, [x, -WALL_AT_CM * side, 0.0], 90.0 * side)
            } else if name.starts_with("look_screw") {
                turned(mesh, [along + 75.0, -105.0, 3.0], 0.0)
            } else {
                turned(mesh, [along, 0.0, 0.0], yaw)
            });
        }
    }
    Ok(placed)
}

pub fn towards(from: [f64; 3], to: [f64; 3]) -> Rotator {
    let [x, y, z] = [0, 1, 2].map(|axis| to[axis] - from[axis]);
    let pitch = z.atan2(x.hypot(y)).to_degrees();
    Rotator::new(pitch, y.atan2(x).to_degrees(), 0.0)
}
