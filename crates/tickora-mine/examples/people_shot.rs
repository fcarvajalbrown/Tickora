use std::path::{Path, PathBuf};
use std::sync::Arc;

use tickora_core::rng::Rng;
use tickora_mine::component::Generator;
use tickora_mine::look::Eye;
use tickora_mine::{Grid, Mine, Start, look};
use tickora_render::mesh::{NormalMap, vertex_tangents};
use tickora_render::skin::{Layer, SkinnedMesh};
use tickora_render::surface::surface_picture_name;
use tickora_render::{
    AdapterChoice, Display, Image, Material, Mesh, MeshInstance, PointLight, Renderer, Rotator,
    Scene3, ShadowResolution, SpotLight, ViewMode,
};

const LAYOUT: &str = include_str!("../../../specs/mine/layout.txt");
const USAGE: &str = "people_shot [--out DIR] [--made DIR] [--creatures DIR] [--row R] [--column C] [--size WxH] [--level mid|far] [--no-cards] [FILTER...] \
draws every person of tools/people in the crushed gallery under a yellow and a blue flame, \
at 1, 2 and 4 m, half turned, lit from below, and turning in five steps; \
beside them the Stooper. --no-cards leaves out the hair and lashes that need holes. \
FILTER keeps the pictures whose name contains any of the words.";

const FACING: f64 = 90.0;
const STOOPER_FACES: f64 = 90.0;
const LOOKS: [&str; 2] = ["calm", "afraid"];
const CARDS: [&str; 2] = ["hair", "lash"];
const TURNS: [f64; 5] = [-80.0, -40.0, 0.0, 40.0, 80.0];
const YELLOW: Flame = Flame {
    name: "yellow",
    color: [1.0, 0.62, 0.3],
    beam: 9.0,
    beam_cm: 1_250.0,
    spill: 0.8,
};
const BLUE: Flame = Flame {
    name: "blue",
    color: [0.3, 0.5, 1.0],
    beam: 18.0,
    beam_cm: 2_300.0,
    spill: 1.3,
};
const HELD: [f64; 3] = [12.0, 26.0, -24.0];
const LOW: [f64; 3] = [48.0, 8.0, -62.0];
const SPILL_CM: f64 = 420.0;
const BEAM_WIDTH: f64 = 82.0;

struct Flame {
    name: &'static str,
    color: [f32; 3],
    beam: f32,
    beam_cm: f64,
    spill: f32,
}

struct Part {
    name: String,
    mesh: Arc<Mesh>,
}

struct Figure {
    name: String,
    parts: Vec<Part>,
    pictures: Vec<(String, Arc<Image>)>,
    materials: Vec<(String, Material)>,
    face: [f64; 3],
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn picture(path: &Path) -> Result<Option<Arc<Image>>, String> {
    if !path.exists() {
        return Ok(None);
    }
    Ok(Some(Arc::new(Image::from_png(&read(path)?)?)))
}

fn surface_of(part: &str) -> Material {
    match part {
        "skin" => Material::surface(0.0, 1.0).shining(0.42),
        "eye_l" | "eye_r" => Material::surface(0.0, 1.0).shining(0.36),
        "hair" => Material::surface(0.0, 0.6).shining(0.28).cut_out(0.5),
        "lash" => Material::surface(0.0, 0.8).shining(0.2).cut_out(0.5),
        "moustache" | "tuft" => Material::surface(0.0, 0.6).shining(0.35),
        _ => Material::surface(0.0, 0.92).shining(0.3),
    }
}

impl Figure {
    fn add(&mut self, whole: &Mesh, stem: &Path, shared: Option<&str>) -> Result<(), String> {
        for primitive in &whole.primitives {
            let mut primitive = primitive.clone();
            let part = shared.unwrap_or(&primitive.material).to_string();
            let file = |kind: &str| match part.as_str() {
                "" => PathBuf::from(format!("{}{kind}.png", stem.display())),
                _ => PathBuf::from(format!("{}_{part}{kind}.png", stem.display())),
            };
            let name = format!("people_{}_{part}", self.name);
            if let Some(image) = picture(&file(""))? {
                self.pictures.push((name.clone(), image));
            }
            if let Some(image) = picture(&file("_surface"))? {
                self.pictures.push((surface_picture_name(&name), image));
            }
            if let Some(image) = picture(&file("_normal"))? {
                primitive.normal_map = Some(NormalMap {
                    image,
                    scale: 1.0,
                    tangents: vertex_tangents(
                        &primitive.positions,
                        &primitive.normals,
                        &primitive.uvs,
                        &primitive.indices,
                    ),
                });
            }
            self.materials.push((name.clone(), surface_of(&part)));
            primitive.material = name;
            let mut single = whole.clone();
            single.primitives = vec![primitive];
            self.parts.push(Part {
                name: part,
                mesh: Arc::new(single),
            });
        }
        Ok(())
    }
}

fn numbers(text: &str, member: &str) -> Option<Vec<f64>> {
    let from = text.find(&format!("\"{member}\""))?;
    let open = from + text[from..].find('[')?;
    let close = open + text[open..].find(']')?;
    text[open + 1..close]
        .split(',')
        .map(|word| word.trim().parse().ok())
        .collect()
}

fn person(made: &Path, name: &str, look: &str, level: &str) -> Result<Figure, String> {
    let facts = std::fs::read_to_string(made.join(format!("{name}_{look}_head.json")))
        .map_err(|e| format!("{name}: {e}"))?;
    let face = numbers(&facts, "face").ok_or(format!("{name}: no face in its facts"))?;
    let mut figure = Figure {
        name: format!("{name}_{look}"),
        parts: Vec::new(),
        pictures: Vec::new(),
        materials: Vec::new(),
        face: [face[0], face[1], face[2]].map(|metres| metres * 100.0),
    };
    let stem = made.join(format!("{name}_{look}"));
    let head = Mesh::load(&made.join(format!("{name}_{look}_head{level}.glb")))?;
    let body = Mesh::load(&made.join(format!("{name}_body{level}.glb")))?;
    figure.add(&head, &stem, None)?;
    figure.add(&body, &made.join(name), None)?;
    Ok(figure)
}

fn other(name: &str, mesh: &Mesh, stem: &Path, face_cm: [f64; 3]) -> Result<Figure, String> {
    let mut figure = Figure {
        name: name.to_string(),
        parts: Vec::new(),
        pictures: Vec::new(),
        materials: Vec::new(),
        face: face_cm,
    };
    figure.add(mesh, stem, Some("skin"))?;
    Ok(figure)
}

fn light(scene: &mut Scene3, flame: &Flame, at: [f64; 3], aim: [f64; 3]) {
    let eye = scene.camera.location;
    let [ahead, right, up] = Rotator::new(0.0, scene.camera.rotation.yaw, 0.0).axes();
    let hand = [0, 1, 2]
        .map(|axis| eye[axis] + ahead[axis] * at[0] + right[axis] * at[1] + up[axis] * at[2]);
    let away = [0, 1, 2].map(|axis| aim[axis] - hand[axis]);
    let yaw = away[1].atan2(away[0]).to_degrees();
    let pitch = away[2].atan2(away[0].hypot(away[1])).to_degrees();
    scene.spots.push(SpotLight {
        color: flame.color,
        intensity: flame.beam,
        attenuation_radius: flame.beam_cm,
        falloff_pow: 2.0,
        fov: BEAM_WIDTH,
        cast_shadows: true,
        shadow_resolution: ShadowResolution::High,
        ..SpotLight::new(hand, Rotator::new(pitch, yaw, 0.0))
    });
    scene.lights.push(PointLight {
        location: hand,
        color: flame.color,
        intensity: flame.spill,
        attenuation_radius: SPILL_CM,
        falloff_pow: 2.0,
        specular_color: None,
        cast_specular: false,
        affected_by_ssao: false,
    });
}

struct View<'a> {
    name: String,
    apart_cm: f64,
    turned: f64,
    flame: &'a Flame,
    held: [f64; 3],
}

fn views(name: &str) -> Vec<View<'static>> {
    let mut found = Vec::new();
    for flame in [&YELLOW, &BLUE] {
        let mut add = |label: &str, apart_cm: f64, turned: f64, held: [f64; 3]| {
            found.push(View {
                name: format!("{name}_{}_{label}", flame.name),
                apart_cm,
                turned,
                flame,
                held,
            });
        };
        add("1m_front", 100.0, 0.0, HELD);
        add("2m_front", 200.0, 0.0, HELD);
        add("4m_front", 400.0, 0.0, HELD);
        add("1m_half", 100.0, 45.0, HELD);
        add("2m_half", 200.0, -45.0, HELD);
        add("1m_below", 100.0, 10.0, LOW);
        for (step, turned) in TURNS.into_iter().enumerate() {
            add(&format!("turn{step}"), 130.0, turned, HELD);
        }
    }
    found
}

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = PathBuf::from("work/people/shots");
    let mut made = PathBuf::from("work/people/made");
    let mut creatures = PathBuf::from("assets/gen/creatures");
    let (mut row, mut column) = (9.0, 7.0);
    let (mut width, mut height) = (1920, 1080);
    let mut cards = true;
    let mut level = String::new();
    while args.first().is_some_and(|arg| arg.starts_with("--")) {
        if args[0] == "--no-cards" {
            cards = false;
            args.remove(0);
            continue;
        }
        let value = args.get(1).ok_or(USAGE)?.clone();
        match args[0].as_str() {
            "--out" => out = PathBuf::from(value),
            "--level" => level = format!("_{value}"),
            "--made" => made = PathBuf::from(value),
            "--creatures" => creatures = PathBuf::from(value),
            "--row" => row = value.parse().map_err(|_| USAGE)?,
            "--column" => column = value.parse().map_err(|_| USAGE)?,
            "--size" => {
                let (w, h) = value.split_once('x').ok_or(USAGE)?;
                width = w.parse().map_err(|_| USAGE)?;
                height = h.parse().map_err(|_| USAGE)?;
            }
            _ => return Err(USAGE.to_string()),
        }
        args.drain(..2);
    }
    let mut names: Vec<String> = std::fs::read_dir(&made)
        .map_err(|e| format!("{}: {e}", made.display()))?
        .filter_map(|entry| {
            let file = entry.ok()?.file_name().into_string().ok()?;
            file.strip_suffix("_body.glb").map(str::to_string)
        })
        .collect();
    names.sort();
    let grid = Grid::parse(LAYOUT)?;
    let mine = Mine::with_grid_from(grid, Rng::from_seed(1), Start::Underground);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let feet = {
        let Eye { location, .. } = look::eye_at(mine.grid(), (row, column), 0.0, 0.0);
        [location[0], location[1], location[2] - look::EYE_HEIGHT_CM]
    };
    let generator = Generator {
        running: false,
        fuel: 0,
    };
    let shoot = |figure: &Figure, view: &View| -> Result<(), String> {
        let yaw = FACING + view.turned;
        let face = turned(figure.face, yaw);
        let aim = [feet[0], feet[1], feet[2] + face[2]];
        let probe = look::eye_at(mine.grid(), (row + 1.0, column), 0.0, 0.0).location;
        let toward = (probe[0] - feet[0]).signum();
        let at = [feet[0] - face[0], feet[1] - face[1], feet[2]];
        let height_cm = look::EYE_HEIGHT_CM.min(face[2] + 12.0);
        let from = [
            feet[0] + toward * view.apart_cm,
            feet[1],
            feet[2] + height_cm,
        ];
        let pitch = (aim[2] - from[2]).atan2(view.apart_cm).to_degrees();
        let eye = Eye {
            location: from,
            yaw: if toward < 0.0 { 0.0 } else { 180.0 },
            pitch,
        };
        let mut scene = look::staged(&mine, 0, eye, generator, false);
        scene.textures.extend(figure.pictures.iter().cloned());
        scene.materials.extend(figure.materials.iter().cloned());
        for part in &figure.parts {
            if !cards && CARDS.contains(&part.name.as_str()) {
                continue;
            }
            let mut instance = MeshInstance::new(part.mesh.clone(), at);
            instance.rotation = Rotator::new(0.0, yaw, 0.0);
            scene.instances.push(instance);
        }
        light(&mut scene, view.flame, view.held, aim);
        let (image, _) = renderer.render3(
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            width,
            height,
        )?;
        let path = out.join(format!("{}.png", view.name));
        std::fs::write(&path, image.to_png()?).map_err(|e| e.to_string())?;
        println!("{}", path.display());
        Ok(())
    };
    let wanted =
        |name: &str| args.is_empty() || args.iter().any(|word| name.contains(word.as_str()));
    for name in &names {
        for look in LOOKS {
            if !made.join(format!("{name}_{look}_head.glb")).exists() {
                continue;
            }
            let chosen: Vec<View> = views(&format!("{name}_{look}"))
                .into_iter()
                .filter(|view| wanted(&view.name))
                .collect();
            if chosen.is_empty() {
                continue;
            }
            let figure = person(&made, name, look, &level)?;
            for view in &chosen {
                shoot(&figure, view)?;
            }
        }
    }
    let beside = [(
        "stooper",
        creatures.join("stooper.glb"),
        creatures.join("stooper"),
    )];
    for (name, mesh, stem) in beside {
        let chosen: Vec<View> = views(name)
            .into_iter()
            .filter(|view| wanted(&view.name))
            .map(|view| View {
                turned: view.turned + STOOPER_FACES,
                ..view
            })
            .collect();
        if chosen.is_empty() {
            continue;
        }
        let bytes = read(&mesh)?;
        let skinned = SkinnedMesh::from_glb(name, &bytes)?;
        let clip = skinned.clip("stand").ok_or("no clip named stand")?;
        let bone = skinned.bone("head").ok_or("no bone named head")?;
        let layers = [Layer {
            clip,
            seconds: 0.0,
            weight: 1.0,
        }];
        let whole = skinned.posed(&layers);
        let [side, ahead, up] = skinned.bone_at(&layers, bone).map(f64::from);
        println!("{name}: head at {side:.0} {ahead:.0} {up:.0} cm");
        let figure = other(name, &whole, &stem, [side, -ahead, up])?;
        for view in &chosen {
            shoot(&figure, view)?;
        }
    }
    Ok(())
}

fn turned(point: [f64; 3], yaw: f64) -> [f64; 3] {
    let along = Rotator::new(0.0, yaw, 0.0).axes();
    let engine = [point[0], -point[1], point[2]];
    [0, 1, 2].map(|axis| {
        along[0][axis] * engine[0] + along[1][axis] * engine[1] + along[2][axis] * engine[2]
    })
}
