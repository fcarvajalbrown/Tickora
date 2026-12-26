use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;
use tickora_assets::{AssetError, AssetPath, AssetSet, AssetSource, Folder, Found};
use tickora_render::mesh::vertex_tangents;
use tickora_render::{
    AdapterChoice, Display, Effect, Mesh, MeshInstance, NormalMap, PerspectiveCamera, PointLight,
    Primitive, Renderer, Rotator, Sampling, Scene3, ShadowResolution, SpotLight, Ssao, ViewMode,
};

const USAGE: &str = "two_walls MADE CORNER.json GAME OUT [measure]\n\
Draws the crushed gallery twice, with the same light and from the same places: once with walls of\n\
2,000 triangles that mix three layers by the colour of their corners, once with walls of 8,000.\n\
MADE is the folder that tools/scan_import/corner_kit.py and scan_import.py fill, CORNER.json the\n\
list of what stands where, GAME the folder with the rail (assets/gen/mine), OUT takes the pictures.\n\
No window opens. measure also times 200 frames of each at 1920x1080.";
const TILE_CM: f64 = 300.0;
const FIRST_ROW: f64 = 12.0;
const WALL_AT_CM: f64 = 150.0;
const LAYERED: &str = "rock_layers";
const PICTURE_CM: f32 = 260.0;
const SIZE: (u32, u32) = (960, 540);
const FIELD_OF_VIEW: f64 = 81.2;
const LAMP_AT: [f64; 3] = [300.0, 0.0, 205.0];
const FRAMES: usize = 200;
const WARM_FRAMES: usize = 30;
const LAYER_FILES: [(&str, &str); 4] = [
    ("solid_rock", include_str!("solid_rock.material.json")),
    ("broken_rock", include_str!("broken_rock.material.json")),
    ("coal_dust", include_str!("coal_dust.material.json")),
    (LAYERED, include_str!("rock_layers.material.json")),
];
const VIEWS: [(&str, [f64; 3], [f64; 3]); 4] = [
    ("1_near", [245.0, -25.0, 135.0], [330.0, -150.0, 105.0]),
    ("2_middle", [110.0, 60.0, 155.0], [420.0, -150.0, 115.0]),
    ("3_far", [-60.0, 0.0, 160.0], [540.0, 0.0, 181.0]),
    ("4_as_in_blender", [0.0, 0.0, 160.0], [600.0, 0.0, 181.0]),
];

struct Kit {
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

fn kit(made: &Path, game: &Path) -> Result<Kit, String> {
    let path = |text: &str| AssetPath::new(text);
    let mut added = BTreeMap::new();
    for (name, text) in LAYER_FILES {
        let file = path(&format!("materials/{name}.material.json"))?;
        added.insert(file, text.into());
    }
    for file in [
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

fn gallery(set: &AssetSet, corner: &Value, in_layers: bool) -> Result<Vec<MeshInstance>, String> {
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

fn towards(from: [f64; 3], to: [f64; 3]) -> Rotator {
    let [x, y, z] = [0, 1, 2].map(|axis| to[axis] - from[axis]);
    let pitch = z.atan2(x.hypot(y)).to_degrees();
    Rotator::new(pitch, y.atan2(x).to_degrees(), 0.0)
}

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
            let lights: [(&str, fn(&mut Scene3)); 2] =
                [("lantern", lit_by_lantern), ("bulb", lit_by_bulb)];
            for (light, shine) in lights {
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
