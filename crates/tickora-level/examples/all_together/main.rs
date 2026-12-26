#[path = "../../../tickora-assets/examples/two_walls/gallery.rs"]
mod gallery;
#[path = "../stains/scatter.rs"]
mod scatter;
#[path = "../stains/timing.rs"]
mod timing;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;
use tickora_assets::{AssetSet, Folder};
use tickora_render::decal::bumps_picture_name;
use tickora_render::math::Vec3;
use tickora_render::{
    AdapterChoice, Bloom, DetailView, Detailed, Display, Encode, Fog, Marks, Mesh, MeshInstance,
    PerspectiveCamera, PointLight, Post, Renderer, Rotator, Sampling, Scene3, ShadowResolution,
    SpotLight, SpotShape, Ssao, Stain, ViewMode,
};

use gallery::{gallery, kit, towards};
use timing::{Variant, timed};

const USAGE: &str = "all_together look|cost MADE CORNER.json GAME SHEETS RULES OUT\n\
Draws the crushed gallery with everything at work: walls of layers or dense walls, stains, a bulb\n\
with an edge, the open lantern, their shadows, and every piece at the level of detail its distance\n\
allows. MADE, CORNER.json and GAME are as in the example two_walls, SHEETS and RULES as in the\n\
example stains. OUT takes the pictures. No window opens. cost times what each part adds.";
const LIGHT: &str = include_str!("../../../../specs/mine/look/light.json");
const FIELD_OF_VIEW: f64 = 80.0;
const SIZE: (u32, u32) = (1920, 1080);
const ROOF_LAMP: Vec3 = [300.0, 0.0, 232.0];
const LAMP_DROP_CM: f64 = 27.0;
const GLOW_DROP_CM: f64 = 31.0;
const GLASS: [f32; 4] = [120.0, 96.0, 60.0, 1.0];
const VIEWS: [(&str, Vec3, Vec3); 3] = [
    ("1_near", [245.0, -25.0, 135.0], [330.0, -150.0, 105.0]),
    ("2_middle", [110.0, 60.0, 155.0], [420.0, -150.0, 115.0]),
    ("3_far", [-60.0, 0.0, 160.0], [540.0, 0.0, 181.0]),
];

struct Piece {
    instance: MeshInstance,
    levels: Detailed,
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or_default()
}

fn color(value: &Value) -> [f32; 3] {
    [0, 1, 2].map(|part| number(&value[part]) as f32)
}

fn spot(told: &Value, at: Vec3, turn: Rotator) -> SpotLight {
    SpotLight {
        color: color(&told["color"]),
        intensity: number(&told["intensity"]) as f32,
        attenuation_radius: number(&told["radius"]),
        falloff_pow: number(&told["falloff_pow"]) as f32,
        fov: number(&told["fov"]),
        cast_shadows: true,
        affected_by_ssao: true,
        ..SpotLight::new(at, turn)
    }
}

fn point(told: &Value, color: [f32; 3], falloff: &Value, at: Vec3) -> PointLight {
    PointLight {
        location: at,
        color,
        intensity: number(&told["intensity"]) as f32,
        attenuation_radius: number(&told["radius"]),
        falloff_pow: number(falloff) as f32,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
    }
}

fn below_the_roof(drop: f64) -> Vec3 {
    let [x, y, z] = ROOF_LAMP;
    [x, y, z - drop]
}

fn hand(scene: &Scene3) -> Vec3 {
    let at = scene.camera.location;
    let [forward, right, up] = scene.camera.rotation.axes();
    [0, 1, 2].map(|i| at[i] + forward[i] * 20.0 + right[i] * 28.0 - up[i] * 30.0)
}

fn light_a_bulb(scene: &mut Scene3, told: &Value) {
    let bulb = &told["bulb"];
    let down = Rotator::new(-90.0, 0.0, 0.0);
    let mut lamp = spot(&bulb["spot"], below_the_roof(LAMP_DROP_CM), down);
    lamp.shape = SpotShape::Square;
    lamp.spot_falloff_pow = number(&bulb["spot"]["spot_falloff_pow"]) as f32;
    lamp.shadow_resolution = ShadowResolution::Low;
    let fill = &bulb["fill"];
    let at = below_the_roof(GLOW_DROP_CM);
    let glow = point(fill, color(&fill["color"]), &fill["falloff_pow"], at);
    scene.spots.push(lamp);
    scene.lights.push(glow);
}

fn open_the_lantern(scene: &mut Scene3, told: &Value) {
    let lantern = &told["lantern"];
    let (open, round) = (&lantern["open"], &lantern["round"]);
    let mut beam = spot(open, hand(scene), scene.camera.rotation);
    beam.shadow_resolution = ShadowResolution::Medium;
    let eye = scene.camera.location;
    let glow = point(&round["open"], beam.color, &round["falloff_pow"], eye);
    let seen = &told["eye"];
    let least = point(seen, color(&seen["color"]), &Value::from(1.0), eye);
    scene.spots.push(beam);
    scene.lights.extend([glow, least]);
}

fn light_as_told(scene: &mut Scene3, told: &Value, lamps: &str) {
    let tone = &told["tone"];
    scene.exposure = number(&tone["exposure"]) as f32;
    scene.white_point = number(&tone["white_point"]) as f32;
    scene.ambient = color(&told["ambient_until_baked"]);
    scene.fog = Fog {
        start: 250.0,
        end: 2_200.0,
        density: 0.85,
        falloff_exp: 1.0,
        height_base: 40.0,
        height_falloff: 0.25,
        color: color(&told["fog"]["color"]),
    };
    scene.post = Post {
        bloom: Bloom {
            strength: number(&tone["bloom_strength"]) as f32,
            threshold: number(&tone["bloom_threshold"]) as f32,
            width: 1.5,
            tint: [1.0, 0.95, 0.86],
        },
        vignette: number(&tone["vignette"]) as f32,
        saturation: number(&tone["saturation"]) as f32,
        smooth_edges: true,
        encode: Encode::Srgb,
        ..Post::default()
    };
    scene.spots.clear();
    scene.lights.clear();
    if lamps.contains("bulb") {
        light_a_bulb(scene, told);
    }
    if lamps.contains("lantern") {
        open_the_lantern(scene, told);
    }
}

fn light_as_published(scene: &mut Scene3) {
    let warm = [1.0, 0.74, 0.46];
    let glow = |at: Vec3, color: [f32; 3], intensity: f32, radius: f64| PointLight {
        location: at,
        color,
        intensity,
        attenuation_radius: radius,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
    };
    scene.spots = vec![
        SpotLight {
            color: [1.0, 0.78, 0.45],
            intensity: 22.0,
            attenuation_radius: 520.0,
            fov: 165.0,
            spot_falloff_pow: 1.1,
            ..SpotLight::new(below_the_roof(LAMP_DROP_CM), Rotator::new(-90.0, 0.0, 0.0))
        },
        SpotLight {
            color: warm,
            intensity: 7.0,
            attenuation_radius: 900.0,
            fov: 124.0,
            cast_shadows: true,
            shadow_resolution: ShadowResolution::High,
            ..SpotLight::new(hand(scene), scene.camera.rotation)
        },
    ];
    scene.lights = vec![
        glow(below_the_roof(GLOW_DROP_CM), [1.0, 0.75, 0.4], 1.2, 520.0),
        glow(scene.camera.location, warm, 0.4, 800.0),
    ];
    scene.ambient = [0.003, 0.003, 0.004];
    scene.post = Post {
        smooth_edges: true,
        saturation: 0.75,
        ..Post::default()
    };
}

struct Stage {
    pieces: AssetSet,
    sheets: AssetSet,
    corner: Value,
    rules: PathBuf,
}

impl Stage {
    fn open(paths: &[PathBuf]) -> Result<Stage, String> {
        let kit = kit(&paths[0], &paths[2])?;
        let sheets = Folder::open(&paths[3]).map_err(|e| e.to_string())?;
        let corner = std::fs::read(&paths[1]).map_err(|e| e.to_string())?;
        Ok(Stage {
            pieces: AssetSet::load_what_works(&kit).with_normal_maps(),
            sheets: AssetSet::load_what_works(&sheets).with_normal_maps(),
            corner: serde_json::from_slice(&corner).map_err(|e| e.to_string())?,
            rules: paths[4].clone(),
        })
    }

    fn built(&self, in_layers: bool, stained: bool) -> Result<Vec<Piece>, String> {
        let mut instances = gallery(&self.pieces, &self.corner, in_layers)?;
        for (name, color) in [("gallery_lamp", None), ("gallery_lamp_bulb", Some(GLASS))] {
            let mesh = self.pieces.mesh(name).map_err(|e| e.to_string())?;
            let mut lamp = MeshInstance::new(mesh.clone(), ROOF_LAMP);
            lamp.color = color;
            instances.push(lamp);
        }
        let stains = match stained {
            true => scatter::stains(&instances, &self.rules, &self.sheets)?,
            false => Vec::new(),
        };
        let start = Instant::now();
        let mut triangles = Vec::new();
        let mut pieces = Vec::with_capacity(instances.len());
        for instance in instances {
            pieces.push(piece(instance, &stains, &mut triangles)?);
        }
        println!(
            "{} pieces, {} stains, {triangles:?} triangles of stains by level, cut in {:.0} ms",
            pieces.len(),
            stains.len(),
            start.elapsed().as_secs_f64() * 1e3,
        );
        Ok(pieces)
    }

    fn scene(&self, pieces: &[Piece], from: Vec3, to: Vec3) -> Result<Scene3, String> {
        let camera = PerspectiveCamera::new(from, towards(from, to), FIELD_OF_VIEW)?;
        let view = DetailView::of(&camera, SIZE.0);
        let mut scene = Scene3::new(camera);
        for set in [&self.pieces, &self.sheets] {
            scene.materials.extend(set.materials.clone());
            let pictures = set.textures.iter();
            let pictures = pictures.map(|(name, texture)| (name.clone(), texture.image.clone()));
            scene.textures.extend(pictures);
        }
        for name in self.sheets.decals.keys() {
            if let Some(image) = self.sheets.normal_maps.get(name) {
                let name = bumps_picture_name(name);
                scene.textures.insert(name, image.clone());
            }
        }
        for piece in pieces {
            let mut instance = piece.instance.clone();
            piece.levels.dress(&mut instance, &view);
            scene.instances.push(instance);
        }
        scene.background = [0, 0, 0, 255];
        scene.sampling = Sampling::Trilinear { anisotropy: 8 };
        scene.ssao = Ssao {
            strength: 3.0,
            radius: 150.0,
        };
        Ok(scene)
    }
}

fn piece(
    mut instance: MeshInstance,
    stains: &[Stain],
    triangles: &mut Vec<usize>,
) -> Result<Piece, String> {
    let levels = Detailed::of(instance.mesh.clone())?;
    let meshes: Vec<Arc<Mesh>> = levels.levels().map(|(mesh, _)| mesh.clone()).collect();
    let (marks, _) = Marks::cut(&meshes, &instance.model(), stains);
    for (level, cuts) in marks.iter().flat_map(Marks::levels).enumerate() {
        triangles.resize(triangles.len().max(level + 1), 0);
        triangles[level] += cuts.iter().map(|cut| cut.indices.len() / 3).sum::<usize>();
    }
    instance.marks = marks.map(Arc::new);
    Ok(Piece { instance, levels })
}

fn look(stage: &Stage, told: &Value, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(SIZE.0, SIZE.1)?;
    let mut save = |scene: &Scene3, name: String| {
        let display = Display::default();
        renderer.draw3(
            &mut target,
            scene,
            &scene.camera,
            ViewMode::Lit,
            &display,
            &[],
        )?;
        println!("{name}: {} triangles", target.cost().triangles);
        let image = renderer.read_offscreen(&target)?;
        std::fs::write(out.join(format!("{name}.png")), image.to_png()?).map_err(|e| e.to_string())
    };
    for (way, in_layers) in [("layers", true), ("dense", false)] {
        for (dress, stained) in [("stained", true), ("bare", false)] {
            let pieces = stage.built(in_layers, stained)?;
            for (name, from, to) in VIEWS {
                let mut scene = stage.scene(&pieces, from, to)?;
                for lamps in ["lantern bulb", "lantern", "bulb"] {
                    light_as_told(&mut scene, told, lamps);
                    let lamps = lamps.replace(' ', "_");
                    save(&scene, format!("{name}_{way}_{dress}_{lamps}"))?;
                }
                if !in_layers && !stained {
                    let mut before = stage.scene(&pieces, from, to)?;
                    light_as_published(&mut before);
                    save(&before, format!("{name}_published"))?;
                }
            }
        }
    }
    Ok(())
}

fn cost(stage: &Stage, told: &Value) -> Result<(), String> {
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let dense = stage.built(false, false)?;
    let dense_stained = stage.built(false, true)?;
    let layers = stage.built(true, false)?;
    let whole = stage.built(true, true)?;
    println!("{}", renderer.info().name);
    for (name, from, to) in VIEWS {
        let mut before = stage.scene(&dense, from, to)?;
        light_as_published(&mut before);
        let mut variants: Vec<Variant> = vec![("as published".to_string(), before)];
        for (title, pieces) in [
            ("the new light, dense walls", &dense),
            ("and stains", &dense_stained),
            ("the new light, walls of layers", &layers),
            ("and stains, all together", &whole),
        ] {
            let mut scene = stage.scene(pieces, from, to)?;
            light_as_told(&mut scene, told, "lantern bulb");
            variants.push((title.to_string(), scene));
        }
        timed(&renderer, name, &variants)?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let paths: Vec<PathBuf> = args.iter().skip(1).map(PathBuf::from).collect();
    if paths.len() != 6 {
        return Err(USAGE.to_string());
    }
    let stage = Stage::open(&paths)?;
    for fault in stage.pieces.faults.iter().chain(&stage.sheets.faults) {
        println!("{fault}");
    }
    let told: Value = serde_json::from_str(LIGHT).map_err(|e| e.to_string())?;
    match args[0].as_str() {
        "look" => look(&stage, &told, &paths[5]),
        "cost" => cost(&stage, &told),
        _ => Err(USAGE.to_string()),
    }
}
