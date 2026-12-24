use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use tickora_core::area::{AreaBox, Exposure, ExposureArea, ExposureState};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_render::atmosphere::MAX_FOG_AREAS;
use tickora_render::{
    AdapterChoice, Display, Fog, FogArea, Image, Mesh, MeshInstance, PerspectiveCamera, PointLight,
    Post, Primitive, Renderer, Rotator, Sampling, Scene3, SpotLight, ViewMode,
};

const USAGE: &str = "air_areas [--out DIR | --cost ROUNDS [WIDTH HEIGHT]]\n\
Draws a lit hall and a dark boiler room headless, with the room's fog area and exposure area \
switched on and off, and the exposure fade after walking through the door. \
--cost prints the frame time without areas, with one and with as many as a scene can hold.";

const EYE_HEIGHT: i32 = 165;
const FADE_TICKS: u32 = 90;
const HALL: ([i32; 3], [i32; 3]) = ([0, -250, 0], [900, 250, 280]);
const ROOM: ([i32; 3], [i32; 3]) = ([930, -350, 0], [1_700, 350, 300]);
const TEXTURES: [&str; 4] = ["brick", "gravel", "timber", "rust"];

fn location([x, y, z]: [i32; 3]) -> Location {
    Location::new(Fx::from_int(x), Fx::from_int(y), Fx::from_int(z))
}

fn room_box() -> AreaBox {
    AreaBox::new(location(ROOM.0), location(ROOM.1))
}

fn level() -> Exposure {
    Exposure {
        exposure: Fx::ONE,
        white_point: Fx::from_ratio(112, 10),
        fade_ticks: FADE_TICKS,
    }
}

fn dark_room() -> ExposureArea {
    ExposureArea {
        volume: room_box(),
        priority: 0,
        settings: Exposure {
            exposure: Fx::from_int(3),
            ..level()
        },
    }
}

fn damp_air() -> FogArea {
    FogArea {
        end: 900.0,
        density: 0.8,
        color: [0.03, 0.038, 0.035],
        ..FogArea::filling(&room_box())
    }
}

fn block(material: &str, low: [i32; 3], high: [i32; 3]) -> MeshInstance {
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

fn building() -> Vec<MeshInstance> {
    let mut blocks = Vec::new();
    for (low, high) in [HALL, ROOM] {
        let [x0, y0, z0] = low;
        let [x1, y1, z1] = high;
        blocks.extend([
            block(
                "gravel",
                [x0 - 30, y0 - 30, z0 - 30],
                [x1 + 30, y1 + 30, z0],
            ),
            block(
                "timber",
                [x0 - 30, y0 - 30, z1],
                [x1 + 30, y1 + 30, z1 + 30],
            ),
            block("brick", [x0, y0 - 30, z0], [x1, y0, z1]),
            block("brick", [x0, y1, z0], [x1, y1 + 30, z1]),
        ]);
    }
    blocks.extend([
        block("brick", [-30, -250, 0], [0, 250, 280]),
        block("brick", [1_700, -350, 0], [1_730, 350, 300]),
        block("brick", [900, -380, 0], [930, -80, 330]),
        block("brick", [900, 80, 0], [930, 380, 330]),
        block("brick", [900, -80, 215], [930, 80, 330]),
        block("timber", [894, -92, 0], [936, -80, 227]),
        block("timber", [894, 80, 0], [936, 92, 227]),
        block("timber", [894, -80, 215], [936, 80, 227]),
        block("rust", [1_420, -120, 0], [1_600, 120, 190]),
        block("rust", [1_490, -30, 190], [1_550, 30, 300]),
        block("timber", [1_080, -330, 0], [1_180, -230, 100]),
        block("timber", [1_100, -320, 100], [1_170, -250, 170]),
        block("timber", [1_250, 210, 0], [1_350, 310, 100]),
        block("timber", [600, 150, 0], [690, 240, 90]),
    ]);
    blocks
}

fn textures() -> Result<BTreeMap<String, Arc<Image>>, String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/gen/mine/textures");
    TEXTURES
        .iter()
        .map(|name| {
            let path = folder.join(format!("{name}.png"));
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok((name.to_string(), Arc::new(Image::from_png(&bytes)?)))
        })
        .collect()
}

fn lamp(at: [f64; 3], color: [f32; 3], intensity: f32, radius: f64) -> SpotLight {
    SpotLight {
        color,
        intensity,
        attenuation_radius: radius,
        fov: 140.0,
        cast_shadows: true,
        ..SpotLight::new(at, Rotator::new(-90.0, 0.0, 0.0))
    }
}

fn glow(at: [f64; 3], color: [f32; 3], intensity: f32, attenuation_radius: f64) -> PointLight {
    PointLight {
        location: at,
        color,
        intensity,
        attenuation_radius,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
    }
}

struct Stand {
    at: [i32; 3],
    yaw: f64,
}

const IN_THE_HALL: Stand = Stand {
    at: [420, -60, EYE_HEIGHT],
    yaw: 6.0,
};
const IN_THE_ROOM: Stand = Stand {
    at: [960, 60, EYE_HEIGHT],
    yaw: -8.0,
};

impl Stand {
    fn camera(&self) -> Result<PerspectiveCamera, String> {
        PerspectiveCamera::new(
            self.at.map(f64::from),
            Rotator::new(-4.0, self.yaw, 0.0),
            85.0,
        )
    }
}

fn scene(stand: &Stand) -> Result<Scene3, String> {
    Ok(Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.004, 0.004, 0.005],
        exposure: level().exposure.to_f32(),
        white_point: level().white_point.to_f32(),
        instances: building(),
        lights: vec![
            glow([450.0, 0.0, 220.0], [1.0, 0.72, 0.42], 5.0, 900.0),
            glow([1_380.0, 0.0, 120.0], [1.0, 0.4, 0.15], 0.5, 500.0),
        ],
        spots: vec![
            lamp([450.0, 0.0, 270.0], [1.0, 0.72, 0.42], 24.0, 900.0),
            lamp([1_250.0, -40.0, 290.0], [0.7, 0.85, 1.0], 3.0, 900.0),
        ],
        textures: textures()?,
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Sampling::Trilinear { anisotropy: 4 },
        fog: Fog::default(),
        fog_areas: Vec::new(),
        indirect: Default::default(),
        post: Post::default(),
        tick: 0,
        camera: stand.camera()?,
    })
}

fn expose(scene: &mut Scene3, state: &ExposureState) {
    scene.exposure = state.exposure().to_f32();
    scene.white_point = state.white_point().to_f32();
}

fn shots() -> Result<Vec<(String, Scene3)>, String> {
    let areas = [dark_room()];
    let settled = |stand: &Stand| ExposureState::settled(&location(stand.at), &level(), &areas);
    let curtain = FogArea {
        max: [1_030.0, 350.0, 300.0],
        ..damp_air()
    };
    let mut shots = Vec::new();
    for (name, stand, fog_areas, exposed) in [
        ("hall_1_neither", &IN_THE_HALL, vec![], false),
        ("hall_2_fog", &IN_THE_HALL, vec![damp_air()], false),
        ("room_1_neither", &IN_THE_ROOM, vec![], false),
        ("room_2_fog", &IN_THE_ROOM, vec![damp_air()], false),
        ("room_3_exposure", &IN_THE_ROOM, vec![], true),
        ("room_4_both", &IN_THE_ROOM, vec![damp_air()], true),
    ] {
        let mut scene = scene(stand)?;
        scene.fog_areas = fog_areas;
        if exposed {
            expose(&mut scene, &settled(stand));
        }
        shots.push((name.to_string(), scene));
    }
    for (name, show_backside_outside) in [("backside_shown", true), ("backside_hidden", false)] {
        let mut scene = scene(&IN_THE_HALL)?;
        scene.fog_areas = vec![FogArea {
            show_backside_outside,
            ..curtain
        }];
        shots.push((name.to_string(), scene));
    }
    let mut state = settled(&IN_THE_HALL);
    for tick in 0..=FADE_TICKS {
        if tick % 30 == 0 {
            let mut scene = scene(&IN_THE_ROOM)?;
            scene.fog_areas = vec![damp_air()];
            expose(&mut scene, &state);
            shots.push((format!("fade_{tick:02}"), scene));
        }
        state.step(&location(IN_THE_ROOM.at), &level(), &areas);
    }
    Ok(shots)
}

fn save(out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, scene) in shots()? {
        let (image, _) = renderer.render3(
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            960,
            540,
        )?;
        let path = out.join(format!("{name}.png"));
        std::fs::write(&path, image.to_png()?).map_err(|e| e.to_string())?;
        println!("{} exposure {:.3}", path.display(), scene.exposure);
    }
    Ok(())
}

fn cost(rounds: usize, (width, height): (u32, u32)) -> Result<(), String> {
    let fog = Fog {
        density: 0.3,
        color: [0.01; 3],
        ..Fog::default()
    };
    let everywhere = FogArea {
        min: [-50.0, -400.0, -50.0],
        max: [1_750.0, 400.0, 350.0],
        falloff_exp: 1.5,
        density: 0.2,
        ..damp_air()
    };
    let full = vec![everywhere; MAX_FOG_AREAS];
    let in_a_row: Vec<FogArea> = (0..MAX_FOG_AREAS)
        .map(|index| {
            let from = 970.0 + 50.0 * index as f64;
            FogArea {
                min: [from, -400.0, -50.0],
                max: [from + 50.0, 400.0, 350.0],
                ..everywhere
            }
        })
        .collect();
    let variants = [
        ("no air pass", Fog::default(), vec![]),
        ("one area", Fog::default(), vec![everywhere]),
        ("8 areas", Fog::default(), full.clone()),
        ("fog", fog, vec![]),
        ("fog and one area", fog, vec![everywhere]),
        ("fog and 8 areas", fog, full),
        ("fog and 8 in a row", fog, in_a_row),
    ];
    let room = scene(&IN_THE_ROOM)?;
    let scenes: Vec<Scene3> = variants
        .iter()
        .map(|(_, fog, fog_areas)| Scene3 {
            fog: *fog,
            fog_areas: fog_areas.clone(),
            ..room.clone()
        })
        .collect();
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(width, height)?;
    let mut times = vec![Vec::with_capacity(rounds); scenes.len()];
    let warm_up = 40;
    for round in 0..rounds + warm_up {
        for step in 0..scenes.len() {
            let variant = (round + step) % scenes.len();
            let scene = &scenes[variant];
            let start = Instant::now();
            renderer.draw3(
                &mut target,
                scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )?;
            if round >= warm_up {
                times[variant].push(start.elapsed().as_secs_f64() * 1_000.0);
            }
        }
    }
    let info = renderer.info();
    println!(
        "adapter: {} ({}), {width}x{height}, {rounds} rounds",
        info.name, info.backend
    );
    for ((name, ..), samples) in variants.iter().zip(&mut times) {
        samples.sort_by(f64::total_cmp);
        let at = |share: f64| samples[((samples.len() - 1) as f64 * share) as usize];
        println!(
            "{name:<18} median_ms {:7.3}  p99_ms {:7.3}  max_ms {:7.3}",
            at(0.5),
            at(0.99),
            at(1.0)
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |text: &String| -> Result<u32, String> {
        match text.parse() {
            Ok(value) if value > 0 => Ok(value),
            _ => Err(USAGE.to_string()),
        }
    };
    match args.as_slice() {
        [] => save(Path::new("target/air-areas")),
        [flag, dir] if flag == "--out" => save(&PathBuf::from(dir)),
        [flag, rounds] if flag == "--cost" => cost(number(rounds)? as usize, (1_920, 1_080)),
        [flag, rounds, width, height] if flag == "--cost" => {
            cost(number(rounds)? as usize, (number(width)?, number(height)?))
        }
        _ => Err(USAGE.to_string()),
    }
}
