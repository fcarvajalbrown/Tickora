use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use tickora_render::mesh::vertex_tangents;
use tickora_render::surface::{SMOOTHNESS, bumps_picture_name, layer_name, surface_picture_name};
use tickora_render::{
    AdapterChoice, Bloom, Display, Effect, Encode, Fog, FrameCost, Image, Indirect, Irradiance,
    Material, Mesh, MeshInstance, NormalMap, OffscreenSurface, PerspectiveCamera, PointLight, Post,
    Primitive, Probe, ProbeBox, Renderer, Rotator, Sampling, Scene3, ShadowResolution, SpotLight,
    Ssao, ViewMode, skipped,
};

const USAGE: &str = "gallery_cost [SWITCH=VALUE ...] [seconds=3] [out=target/gallery_cost.txt] [picture=FILE.png] [anew]\n\
Times 36 m of dense tunnel made in code. No window opens and no file is needed.\n\
Without a switch it measures the whole list; with switches it measures one setting, the base with those changes.\n\
near=8000: triangles of a wall near by; roof and floor follow\n\
fine=8: metres up to which the near meshes are used\n\
lamps=8: 0 to 8, each a spot light and a glow\n\
draws=500: meshes the tunnel is cut into, with the same triangles\n\
shadows=2: 0 none, 1 the lantern, 2 the lantern and the nearest lamp\n\
pictures=2048: side of every picture\n\
size=1920x1080: resolution\n\
creature=0: triangles of a mesh that takes a new shape in every frame\n\
layers=0: 1 gives walls, roof and floor one material that mixes three by the colour of their corners, 2 all three on every pixel\n\
queue=1: frames sent before the processor waits, 1 to 3\n\
puddle=0: 1 lays still water that mirrors under the second lamp, 2 the same water with mirrors switched off\n\
Settings already in the file are left out; anew empties the file first. The picture is of the last setting measured.";
const LIST: &str = "base,near=4000,near=2000,fine=36,lamps=2,draws=2000,shadows=0,size=1600x900,\
queue=2,creature=48000,creature=48000 queue=2,creature=48000 fine=36,base again,pictures=1024,\
layers=1,near=2000 layers=1,layers=2,near=2000 layers=2";
const COLUMNS: &str = "setting,frames,frame ms,slowest 1%,card ms,slowest 1%,processor,slowest 1%,\
shadows,contact,surfaces,air,finish,draws,all calls,1000 tri,in shadow,KB sent,MB pict.,MB all";
const WARM_FRAMES: usize = 8;
const WARM_SECONDS: f64 = 1.0;
const MOST_WARM_SECONDS: f64 = 5.0;
const TILES: usize = 12;
const TILE_CM: f64 = 300.0;
const ROOF_CM: f64 = 230.0;
const PIECES: usize = TILES * 21;
const PLANNED_WALL: usize = 8_000;
const MIDDLE_CM: f64 = 1_800.0;
const PICTURE_CM: f64 = 200.0;
const EYE: [f64; 3] = [150.0, 0.0, 170.0];
const LANTERN_REACH_CM: f64 = 1_300.0;
const LAMP_REACH_CM: f64 = 520.0;
const LAMP_EVERY_CM: f64 = 450.0;
const LAYERED: [&str; 2] = ["rock", "floor"];
const WATER: &str = "water";
const WATER_SHINE: f32 = 0.35;
const WATER_ROUGH: f32 = 0.05;
const WATER_BED: [f32; 3] = [0.05, 0.045, 0.04];
const PUDDLE_CM: [f64; 3] = [330.0, -75.0, 2.5];
const PUDDLE_SIDES_CM: [f64; 2] = [420.0, 150.0];
const MATERIALS: [(&str, Material, [f32; 3]); 5] = [
    ("rock", Material::surface(0.0, 0.62), [120.0, 112.0, 105.0]),
    ("floor", Material::surface(0.0, 0.85), [105.0, 96.0, 84.0]),
    ("timber", Material::surface(0.0, 0.72), [150.0, 116.0, 78.0]),
    ("iron", Material::surface(0.8, 0.6), [140.0, 122.0, 110.0]),
    ("skin", Material::surface(0.0, 0.55), [160.0, 132.0, 118.0]),
];

#[derive(Clone, Copy)]
struct Setting {
    near: usize,
    fine: f64,
    lamps: usize,
    draws: usize,
    shadows: usize,
    pictures: u32,
    size: (u32, u32),
    creature: usize,
    layers: usize,
    queue: usize,
    puddle: usize,
}

impl Setting {
    fn read(words: &str) -> Result<Setting, String> {
        let mut setting = Setting {
            near: PLANNED_WALL,
            fine: 8.0,
            lamps: 8,
            draws: 500,
            shadows: 2,
            pictures: 2048,
            size: (1920, 1080),
            creature: 0,
            layers: 0,
            queue: 1,
            puddle: 0,
        };
        for word in words.split_whitespace() {
            if ["base", "again"].contains(&word) {
                continue;
            }
            let wrong = || format!("{word:?} is not a switch\n{USAGE}");
            let (name, value) = word.split_once('=').ok_or_else(wrong)?;
            let number = |text: &str| text.parse::<usize>().map_err(|_| wrong());
            match name {
                "near" => setting.near = number(value)?.max(100),
                "fine" => setting.fine = number(value)? as f64,
                "lamps" => setting.lamps = number(value)?.min(8),
                "draws" => setting.draws = number(value)?,
                "shadows" => setting.shadows = number(value)?.min(2),
                "pictures" => setting.pictures = number(value)?.clamp(16, 2048) as u32,
                "layers" => setting.layers = number(value)?.min(2),
                "creature" => setting.creature = number(value)?,
                "queue" => setting.queue = number(value)?.clamp(1, 3),
                "puddle" => setting.puddle = number(value)?.min(2),
                "size" => {
                    let (width, height) = value.split_once('x').ok_or_else(wrong)?;
                    setting.size = (number(width)? as u32, number(height)? as u32);
                }
                _ => return Err(wrong()),
            }
        }
        Ok(setting)
    }
}

fn hashed(x: u32, y: u32, seed: u32) -> f32 {
    let mixed =
        x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA6B) ^ seed.wrapping_mul(0xC2B2_AE35);
    let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2C1B_3C6D);
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0x297A_2D39);
    (mixed ^ (mixed >> 16)) as f32 / u32::MAX as f32
}

fn noise(u: f32, v: f32, cells: u32, seed: u32) -> f32 {
    let (x, y) = (u * cells as f32, v * cells as f32);
    let (left, top) = (x as u32, y as u32);
    let eased = |t: f32| t * t * (3.0 - 2.0 * t);
    let (across, down) = (eased(x - left as f32), eased(y - top as f32));
    let row = |below: u32| {
        let at = |right: u32| hashed((left + right) % cells, (top + below) % cells, seed);
        at(0) + (at(1) - at(0)) * across
    };
    row(0) + (row(1) - row(0)) * down
}

struct Pictures {
    side: u32,
    named: BTreeMap<String, Arc<Image>>,
    bumps: BTreeMap<&'static str, Arc<Image>>,
}

impl Pictures {
    fn paint(side: u32) -> Result<Pictures, String> {
        let mut named = BTreeMap::new();
        let mut bumps = BTreeMap::new();
        for (seed, (name, _, tint)) in MATERIALS.into_iter().enumerate() {
            let texels = || (0..side * side).map(move |at| (at % side, at / side));
            let heights: Vec<f32> = texels()
                .map(|(x, y)| {
                    let (u, v) = (x as f32 / side as f32, y as f32 / side as f32);
                    let octave = |cells: u32| noise(u, v, cells, seed as u32);
                    0.5 * octave(8) + 0.25 * octave(32) + 0.15 * octave(128) + 0.1 * octave(512)
                })
                .collect();
            let height = |x: u32, y: u32| heights[((y % side) * side + x % side) as usize];
            let steep = side as f32 / 512.0;
            let colour: Vec<u8> = texels()
                .flat_map(|(x, y)| {
                    let [red, green, blue] = tint.map(|part| (part * (0.5 + height(x, y))) as u8);
                    [red, green, blue, 255]
                })
                .collect();
            let surface: Vec<u8> = texels()
                .flat_map(|(x, y)| {
                    let high = height(x, y);
                    let (corners, rough) = (180.0 + 75.0 * high, 150.0 + 105.0 * high);
                    [corners as u8, rough as u8, 255, 255]
                })
                .collect();
            let bent: Vec<u8> = texels()
                .flat_map(|(x, y)| {
                    let across = (height(x + side - 1, y) - height(x + 1, y)) * steep;
                    let down = (height(x, y + side - 1) - height(x, y + 1)) * steep;
                    let long = (across * across + down * down + 1.0).sqrt();
                    let [red, green, blue] =
                        [across, down, 1.0].map(|part| (127.5 + 127.5 * part / long) as u8);
                    [red, green, blue, 255]
                })
                .collect();
            let picture = |pixels: Vec<u8>| Image::new(side, side, pixels).map(Arc::new);
            named.insert(name.to_string(), picture(colour)?);
            named.insert(format!("{name}#surface"), picture(surface)?);
            bumps.insert(name, picture(bent)?);
        }
        Ok(Pictures { side, named, bumps })
    }
}

type Place = Box<dyn Fn(f64, f64) -> [f64; 3]>;

struct Piece {
    material: &'static str,
    triangles: usize,
    sides_cm: [f64; 2],
    place: Place,
}

fn bump([x, y, z]: [f64; 3]) -> f64 {
    4.0 * (x * 0.031 + y * 0.017).sin() * (z * 0.027 + y * 0.023).cos()
        + 1.5 * (x * 0.11 + z * 0.13).sin() * (y * 0.12 - z * 0.05).cos()
        + 0.5 * (x * 0.43 + y * 0.39 + z * 0.47).sin()
}

fn length(side: [f64; 3]) -> f64 {
    side.iter().map(|part| part * part).sum::<f64>().sqrt()
}

fn sheet(
    material: &'static str,
    triangles: usize,
    corner: [f64; 3],
    [across, along, inward]: [[f64; 3]; 3],
) -> Piece {
    Piece {
        material,
        triangles,
        sides_cm: [length(across), length(along)],
        place: Box::new(move |u: f64, v: f64| {
            let flat = [0, 1, 2].map(|i| corner[i] + across[i] * u + along[i] * v);
            let out = bump(flat);
            [0, 1, 2].map(|i| flat[i] + inward[i] * out)
        }),
    }
}

fn pole(triangles: usize, foot: [f64; 3], long: f64, lying: bool) -> Piece {
    Piece {
        material: "timber",
        triangles,
        sides_cm: [60.0, long],
        place: Box::new(move |u: f64, v: f64| {
            let (sin, cos) = (u * std::f64::consts::TAU).sin_cos();
            let wide = 9.0 + 0.3 * bump([sin * 40.0, cos * 40.0, foot[0] + v * long]);
            let turned = if lying {
                [cos * wide, v * long, -sin * wide]
            } else {
                [cos * wide, sin * wide, v * long]
            };
            [0, 1, 2].map(|i| foot[i] + turned[i])
        }),
    }
}

fn lump(material: &'static str, triangles: usize, centre: [f64; 3], half: [f64; 3]) -> Piece {
    Piece {
        material,
        triangles,
        sides_cm: [half[0] * 6.0, half[2] * 3.0],
        place: Box::new(move |u: f64, v: f64| {
            let (sin, cos) = (u * std::f64::consts::TAU).sin_cos();
            let (wide, low) = ((0.02 + 0.96 * v) * std::f64::consts::PI).sin_cos();
            let out = [cos * wide, sin * wide, -low];
            let swell = 1.0 + 0.02 * bump([0, 1, 2].map(|i| centre[i] + out[i] * 60.0));
            [0, 1, 2].map(|i| centre[i] + out[i] * half[i] * swell)
        }),
    }
}

fn pieces(setting: &Setting) -> Vec<Piece> {
    let mut pieces = Vec::with_capacity(PIECES);
    let half = TILE_CM / 2.0;
    let ahead = [TILE_CM, 0.0, 0.0];
    let right = [0.0, TILE_CM, 0.0];
    let up = [0.0, 0.0, ROOF_CM];
    for tile in 0..TILES {
        let x = tile as f64 * TILE_CM;
        let away = (x + half - EYE[0]).abs();
        let level = if away <= setting.fine * 100.0 {
            0
        } else if away <= MIDDLE_CM {
            1
        } else {
            2
        };
        let rock = |planned: [usize; 3]| planned[level] * setting.near / PLANNED_WALL;
        let wall = rock([8_000, 2_000, 400]);
        let floor = rock([8_000, 2_000, 300]);
        let roof = rock([6_000, 1_500, 300]);
        let (low_left, low_right) = ([x, -half, 0.0], [x, half, 0.0]);
        let high_left = [x, -half, ROOF_CM];
        pieces.push(sheet(
            "floor",
            floor,
            low_left,
            [ahead, right, [0.0, 0.0, 1.0]],
        ));
        pieces.push(sheet(
            "rock",
            roof,
            high_left,
            [right, ahead, [0.0, 0.0, -1.0]],
        ));
        pieces.push(sheet("rock", wall, low_left, [up, ahead, [0.0, 1.0, 0.0]]));
        pieces.push(sheet(
            "rock",
            wall,
            low_right,
            [ahead, up, [0.0, -1.0, 0.0]],
        ));
        for set in 0..3 {
            let at = x + 50.0 + 100.0 * set as f64;
            let triangles = [467, 167, 33][level];
            pieces.push(pole(triangles, [at, -122.0, 0.0], 205.0, false));
            pieces.push(pole(triangles, [at, 122.0, 0.0], 205.0, false));
            pieces.push(pole(triangles, [at, -135.0, 212.0], 270.0, true));
        }
        for thing in 0..8 {
            let side = if thing % 2 == 0 { -1.0 } else { 1.0 };
            let at = [x + 20.0 + 36.0 * thing as f64, side * 100.0, 10.0];
            let triangles = [1_250, 312, 24][level];
            pieces.push(lump("iron", triangles, at, [14.0, 12.0, 10.0]));
        }
    }
    pieces
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn built(piece: &Piece, bumps: &Arc<Image>) -> Primitive {
    const STEP: f64 = 0.002;
    let [wide, high] = piece.sides_cm;
    let squares = piece.triangles as f64 / 2.0;
    let columns = (squares * wide / high).sqrt().round().max(3.0) as u32;
    let rows = (squares / f64::from(columns)).round().max(1.0) as u32;
    let place = &piece.place;
    let between = |from: [f64; 3], to: [f64; 3]| [0, 1, 2].map(|i| to[i] - from[i]);
    let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for row in 0..=rows {
        for column in 0..=columns {
            let u = f64::from(column) / f64::from(columns);
            let v = f64::from(row) / f64::from(rows);
            let normal = cross(
                between(place(u - STEP, v), place(u + STEP, v)),
                between(place(u, v - STEP), place(u, v + STEP)),
            );
            let long = length(normal).max(1e-12);
            positions.push(place(u, v).map(|part| part as f32));
            normals.push(normal.map(|part| (part / long) as f32));
            uvs.push([u * wide / PICTURE_CM, v * high / PICTURE_CM].map(|part| part as f32));
        }
    }
    let next_row = columns + 1;
    let indices: Vec<u32> = (0..rows)
        .flat_map(|row| (0..columns).map(move |column| row * next_row + column))
        .flat_map(|at| {
            let above = at + next_row;
            [at, at + 1, above, above, at + 1, above + 1]
        })
        .collect();
    let tangents = vertex_tangents(&positions, &normals, &uvs, &indices);
    Primitive {
        material: piece.material.to_string(),
        base_color: [1.0; 4],
        positions,
        normals,
        uvs,
        indices,
        colors: Vec::new(),
        normal_map: Some(NormalMap {
            image: bumps.clone(),
            scale: 1.0,
            tangents,
        }),
    }
}

fn cut(whole: &Primitive, parts: usize) -> Vec<Primitive> {
    let triangles = whole.indices.len() / 3;
    whole
        .indices
        .chunks(triangles.div_ceil(parts).max(1) * 3)
        .map(|indices| {
            let low = indices.iter().copied().min().unwrap_or(0);
            let high = indices.iter().copied().max().unwrap_or(0);
            let used = (low as usize)..(high as usize + 1);
            Primitive {
                material: whole.material.clone(),
                base_color: whole.base_color,
                positions: whole.positions[used.clone()].to_vec(),
                normals: whole.normals[used.clone()].to_vec(),
                uvs: whole.uvs[used.clone()].to_vec(),
                indices: indices.iter().map(|index| index - low).collect(),
                colors: Vec::new(),
                normal_map: whole.normal_map.as_ref().map(|map| NormalMap {
                    image: map.image.clone(),
                    scale: map.scale,
                    tangents: map.tangents[used].to_vec(),
                }),
            }
        })
        .collect()
}

fn placed(primitive: Primitive) -> MeshInstance {
    let mesh = Mesh {
        name: primitive.material.clone(),
        primitives: vec![primitive],
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

fn glow(location: [f64; 3], intensity: f32, attenuation_radius: f64) -> PointLight {
    PointLight {
        location,
        color: [1.0, 0.78, 0.45],
        intensity,
        attenuation_radius,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
        kept_in: None,
    }
}

fn shining(setting: &Setting) -> (Vec<SpotLight>, Vec<PointLight>) {
    let lantern = SpotLight {
        color: [1.0, 0.84, 0.62],
        intensity: 2.6,
        attenuation_radius: LANTERN_REACH_CM,
        fov: 124.0,
        near_plane: 30.0,
        cast_shadows: setting.shadows >= 1,
        shadow_resolution: ShadowResolution::Medium,
        ..SpotLight::new([EYE[0] + 20.0, 25.0, 140.0], Rotator::default())
    };
    let mut spots = vec![lantern];
    let mut glows = vec![glow(EYE, 1.3, 800.0)];
    for lamp in 0..setting.lamps {
        let x = LAMP_EVERY_CM * (lamp as f64 + 0.5);
        spots.push(SpotLight {
            color: [1.0, 0.78, 0.45],
            intensity: 22.0,
            attenuation_radius: LAMP_REACH_CM,
            fov: 165.0,
            spot_falloff_pow: 1.1,
            cast_shadows: setting.shadows >= 2 && lamp == 0,
            shadow_resolution: ShadowResolution::Low,
            haze: 0.007,
            ..SpotLight::new([x, 0.0, ROOF_CM - 27.0], Rotator::new(-90.0, 0.0, 0.0))
        });
        glows.push(glow([x, 0.0, ROOF_CM - 31.0], 3.6, LAMP_REACH_CM));
    }
    (spots, glows)
}

fn patches([x, y, z]: [f32; 3]) -> [u8; 4] {
    let wave = |long: f32, turn: f32| ((x + 0.7 * y + 0.4 * z) / long + turn).sin() * 0.5 + 0.5;
    let foot = (1.0 - z / 80.0).clamp(0.0, 1.0);
    let parts = [
        0.6,
        wave(38.0, 1.0) * wave(21.0, 0.3),
        foot.max(wave(55.0, 2.0) * 0.7),
        1.0,
    ];
    parts.map(|part| (part * 255.0) as u8)
}

fn mix_layers(
    materials: &mut BTreeMap<String, Material>,
    textures: &mut BTreeMap<String, Arc<Image>>,
    bumps: &BTreeMap<&'static str, Arc<Image>>,
) {
    for mixed in LAYERED {
        for (at, name) in ["rock", "floor", "timber"].into_iter().enumerate() {
            let own = layer_name(mixed, at);
            for (theirs, ours) in [
                (name.to_string(), own.clone()),
                (surface_picture_name(name), surface_picture_name(&own)),
            ] {
                if let Some(picture) = textures.get(&theirs).cloned() {
                    textures.insert(ours, picture);
                }
            }
            textures.insert(bumps_picture_name(&own), bumps[name].clone());
            let numbers = MATERIALS.into_iter().find(|(known, ..)| *known == name);
            materials.extend(numbers.map(|(_, material, _)| (own, material)));
        }
        materials.insert(mixed.to_string(), Material::default().layered(SMOOTHNESS));
    }
}

fn bounced() -> Indirect {
    let probe = |tile: usize| Probe {
        bounds: ProbeBox::new(
            [((tile as f64 + 0.5) * TILE_CM) as f32, 0.0, 115.0],
            [225.0, 260.0, 220.0],
            75.0,
        ),
        light: Irradiance::flat([0.012, 0.010, 0.008]),
    };
    Indirect {
        probes: (0..TILES).map(probe).collect(),
        ..Indirect::default()
    }
}

fn tunnel(setting: &Setting, pictures: &Pictures) -> Result<Scene3, String> {
    let parts = ((setting.draws + PIECES / 2) / PIECES).max(1);
    let mut wanted = pieces(setting);
    let still = wanted.len();
    if setting.creature > 0 {
        let at = [EYE[0] + 350.0, 20.0, 100.0];
        wanted.push(lump("skin", setting.creature, at, [35.0, 35.0, 95.0]));
    }
    let mut instances = Vec::new();
    for (index, piece) in wanted.iter().enumerate() {
        let whole = built(piece, &pictures.bumps[piece.material]);
        let parts = if index < still { parts } else { 1 };
        instances.extend(cut(&whole, parts).into_iter().map(placed));
    }
    if setting.puddle > 0 {
        let [long, wide] = PUDDLE_SIDES_CM;
        let flat = Piece {
            material: "floor",
            triangles: 2,
            sides_cm: PUDDLE_SIDES_CM,
            place: Box::new(move |u: f64, v: f64| {
                [
                    PUDDLE_CM[0] + long * u,
                    PUDDLE_CM[1] + wide * v,
                    PUDDLE_CM[2],
                ]
            }),
        };
        let mut still_water = built(&flat, &pictures.bumps[flat.material]);
        still_water.material = WATER.to_string();
        still_water.normal_map = None;
        instances.push(placed(still_water));
    }
    let mut materials: BTreeMap<String, Material> = MATERIALS
        .into_iter()
        .map(|(name, material, _)| (name.to_string(), material))
        .collect();
    if setting.puddle > 0 {
        let water = Material::surface(0.0, WATER_ROUGH)
            .shining(WATER_SHINE)
            .mirroring(1.0);
        materials.insert(
            WATER.to_string(),
            Material {
                color: WATER_BED,
                ..water
            },
        );
    }
    let mut textures = pictures.named.clone();
    if setting.layers > 0 {
        mix_layers(&mut materials, &mut textures, &pictures.bumps);
        for instance in &mut instances {
            for part in &mut Arc::make_mut(&mut instance.mesh).primitives {
                if setting.layers == 1 && LAYERED.contains(&part.material.as_str()) {
                    part.colors = part.positions.iter().map(|at| patches(*at)).collect();
                }
            }
        }
    }
    let (spots, lights) = shining(setting);
    Ok(Scene3 {
        ambient: [0.003, 0.003, 0.004],
        instances,
        lights,
        spots,
        textures,
        materials,
        sampling: Sampling::Trilinear { anisotropy: 8 },
        fog: Fog {
            start: 250.0,
            end: 2_200.0,
            density: 0.85,
            falloff_exp: 1.0,
            height_base: 40.0,
            height_falloff: 0.25,
            color: [0.0021, 0.0020, 0.0024],
        },
        indirect: bounced(),
        ssao: Ssao {
            strength: 3.0,
            radius: 150.0,
        },
        effects: Default::default(),
        post: Post {
            bloom: Bloom {
                strength: 12.0,
                threshold: 11.2,
                width: 1.5,
                tint: [1.0, 0.95, 0.86],
            },
            grain: 0.08,
            vignette: 0.35,
            saturation: 0.75,
            haze: tickora_render::Haze::PLAIN,
            cool_shadows: 0.0,
            mirrors: if setting.puddle == 2 {
                tickora_render::Mirrors::OFF
            } else {
                tickora_render::Mirrors::SHOWN
            },
            smooth_edges: true,
            encode: Encode::Srgb,
        },
        ..Scene3::new(PerspectiveCamera::new(EYE, Rotator::default(), 80.0)?)
    })
}

fn moved(still: &Mesh, step: usize) -> Mesh {
    let mut mesh = still.clone();
    for primitive in &mut mesh.primitives {
        for position in &mut primitive.positions {
            position[0] += 4.0 * (position[2] * 0.05 + step as f32 * 0.2).sin();
        }
    }
    mesh
}

fn step_on(scene: &mut Scene3, step: usize, creature: Option<&Mesh>) {
    let turn = (step as f64 * 0.05).sin() * 3.0;
    scene.tick = step as u64;
    scene.camera.rotation.yaw = turn;
    scene.spots[0].rotation.yaw = turn;
    if let (Some(still), Some(last)) = (creature, scene.instances.last_mut()) {
        last.mesh = Arc::new(moved(still, step));
    }
}

fn drawn(scene: &Scene3, eye: &PerspectiveCamera, size: (u32, u32), reach: f64) -> usize {
    let [forward, ..] = eye.rotation.axes();
    let within = |instance: &MeshInstance| {
        instance.mesh.bounds().is_some_and(|(low, high)| {
            let nearest = |axis: usize| {
                let [one, other] = [low, high]
                    .map(|corner| forward[axis] * (f64::from(corner[axis]) - eye.location[axis]));
                one.min(other)
            };
            (0..3).map(nearest).sum::<f64>() <= reach
        })
    };
    skipped(scene, eye, size)
        .into_iter()
        .zip(&scene.instances)
        .filter(|(out, instance)| !*out && within(instance))
        .count()
}

fn shadow_calls(scene: &Scene3, setting: &Setting) -> Result<usize, String> {
    let casting = scene.spots.iter().filter(|spot| spot.cast_shadows);
    let redrawn = if setting.creature > 0 { 2 } else { 1 };
    let mut calls = 0;
    for spot in casting.take(redrawn) {
        let eye = PerspectiveCamera::new(spot.location, spot.rotation, spot.fov)?;
        let side = spot.shadow_resolution.side();
        calls += drawn(scene, &eye, (side, side), spot.attenuation_radius);
    }
    Ok(calls)
}

fn milliseconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

struct Taken {
    frame_ms: f64,
    waited_ms: f64,
    cost: FrameCost,
}

impl Taken {
    fn on_card(&self, effects: &[Effect]) -> f64 {
        let Some(all) = self.cost.effects else {
            return 0.0;
        };
        effects.iter().map(|one| all.milliseconds(*one)).sum()
    }
}

struct Bench {
    renderer: Renderer,
    target: OffscreenSurface,
    pictures: Option<Pictures>,
    sent: VecDeque<wgpu::SubmissionIndex>,
}

impl Bench {
    fn frame(&mut self, scene: &Scene3, queue: usize) -> Result<(f64, FrameCost), String> {
        let display = Display::default();
        let target = &mut self.target;
        let camera = &scene.camera;
        if queue < 2 {
            self.renderer
                .draw3(target, scene, camera, ViewMode::Lit, &display, &[])?;
            let cost = target.cost();
            return Ok((cost.gpu_wait_ms, cost));
        }
        let graphics = self.renderer.graphics();
        let start = Instant::now();
        while self.sent.len() >= queue {
            let oldest = wgpu::PollType::Wait {
                submission_index: self.sent.pop_front(),
                timeout: None,
            };
            graphics
                .device()
                .poll(oldest)
                .map_err(|e| format!("waiting for a frame failed: {e}"))?;
        }
        let waited = milliseconds(start);
        self.renderer
            .submit3(target, scene, camera, ViewMode::Lit, &display, None)?;
        self.sent.push_back(graphics.queue().submit([]));
        Ok((waited, target.cost()))
    }

    fn measure(&mut self, setting: &Setting, seconds: f64) -> Result<Vec<String>, String> {
        let (width, height) = setting.size;
        self.renderer
            .resize_offscreen(&mut self.target, width, height)?;
        let pictures = match self.pictures.take() {
            Some(known) if known.side == setting.pictures => known,
            _ => Pictures::paint(setting.pictures)?,
        };
        let mut scene = tunnel(setting, &pictures)?;
        self.pictures = Some(pictures);
        self.sent.clear();
        let last = scene.instances.last().map(|last| last.mesh.clone());
        let creature = last.filter(|_| setting.creature > 0);
        let draws = drawn(&scene, &scene.camera, setting.size, f64::INFINITY);
        let calls = 2 * draws + shadow_calls(&scene, setting)?;
        let mut step = 0;
        let mut warm: Option<Instant> = None;
        loop {
            step_on(&mut scene, step, creature.as_deref());
            step += 1;
            let (_, cost) = self.frame(&scene, setting.queue)?;
            let started = warm.get_or_insert_with(Instant::now);
            let warmed = started.elapsed().as_secs_f64();
            let new = cost.textures_uploaded + cost.pipelines_created;
            let settled = new == 0 && cost.chunks_baked <= 1;
            let long_enough = step >= WARM_FRAMES && warmed >= WARM_SECONDS;
            if long_enough && (settled || warmed >= MOST_WARM_SECONDS) {
                break;
            }
        }
        let begun = Instant::now();
        let mut taken = Vec::new();
        while taken.is_empty() || begun.elapsed().as_secs_f64() < seconds {
            let start = Instant::now();
            step_on(&mut scene, step, creature.as_deref());
            step += 1;
            let (waited_ms, cost) = self.frame(&scene, setting.queue)?;
            taken.push(Taken {
                frame_ms: milliseconds(start),
                waited_ms,
                cost,
            });
        }
        Ok(self.cells(&taken, draws, calls))
    }

    fn cells(&self, taken: &[Taken], draws: usize, calls: usize) -> Vec<String> {
        let spread = |pick: &dyn Fn(&Taken) -> f64| -> [f64; 2] {
            let mut values: Vec<f64> = taken.iter().map(pick).collect();
            values.sort_by(f64::total_cmp);
            let last = values.len() - 1;
            [values[last / 2], values[(last * 99).div_ceil(100)]]
        };
        let times = |pick: &dyn Fn(&Taken) -> f64| spread(pick).map(|ms| format!("{ms:.2}"));
        let count = |pick: &dyn Fn(&Taken) -> f64| format!("{:.0}", spread(pick)[0]);
        let timed = taken.iter().all(|one| one.cost.effects.is_some());
        let card = |effects: &[Effect]| match timed {
            true => times(&|one| one.on_card(effects)),
            false => ["-".to_string(), "-".to_string()],
        };
        let mut cells = vec![taken.len().to_string()];
        cells.extend(times(&|one| one.frame_ms));
        cells.extend(card(&Effect::ALL));
        cells.extend(times(&|one| one.frame_ms - one.waited_ms));
        for effects in [
            &[Effect::Shadows][..],
            &[Effect::ContactShadows],
            &[Effect::Surfaces],
            &[Effect::Fog],
            &[
                Effect::Bloom,
                Effect::Grade,
                Effect::SmoothEdges,
                Effect::Stretch,
                Effect::Text,
            ],
        ] {
            cells.extend(card(effects).into_iter().take(1));
        }
        let device = self.renderer.graphics().device();
        let report = device.generate_allocator_report();
        let given_out = report.map(|all| (all.total_allocated_bytes >> 20).to_string());
        cells.extend([
            draws.to_string(),
            calls.to_string(),
            count(&|one| f64::from(one.cost.triangles) / 1000.0),
            count(&|one| f64::from(one.cost.shadow_triangles) / 1000.0),
            count(&|one| f64::from(one.cost.uploaded_kb)),
            (self.target.cached_texture_bytes() >> 20).to_string(),
            given_out.unwrap_or_else(|| "-".to_string()),
        ]);
        cells
    }
}

fn line(cells: &[String]) -> String {
    let rest = cells[1..].iter().map(|cell| format!(" | {cell:>10}"));
    format!("{:<24}{}", cells[0], rest.collect::<String>())
}

fn listed(names: &str) -> Vec<String> {
    names.split(',').map(String::from).collect()
}

fn finished_rows(path: &Path, card: &str) -> Result<Vec<String>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lines = text.lines();
    if lines.next() != Some(card) {
        return Err(format!(
            "{} was not written on {card}; name another file with out=, or add anew to empty it",
            path.display()
        ));
    }
    Ok(lines
        .skip(1)
        .filter(|row| row.split('|').count() == COLUMNS.split(',').count())
        .map(str::to_string)
        .collect())
}

fn main() -> Result<(), String> {
    let mut out = PathBuf::from("target/gallery_cost.txt");
    let mut picture: Option<PathBuf> = None;
    let mut seconds = 3.0;
    let mut anew = false;
    let mut words: Vec<String> = Vec::new();
    for arg in std::env::args().skip(1) {
        match arg.split_once('=') {
            Some(("out", path)) => out = PathBuf::from(path),
            Some(("picture", path)) => picture = Some(PathBuf::from(path)),
            Some(("seconds", text)) => {
                seconds = text.parse::<f64>().map_err(|_| USAGE.to_string())?;
            }
            None if arg == "anew" => anew = true,
            _ => words.push(arg.clone()),
        }
    }
    let wanted: Vec<String> = if words.is_empty() {
        listed(LIST)
    } else {
        vec![words.join(" ")]
    };
    let mut settings = Vec::new();
    for words in &wanted {
        settings.push(Setting::read(words)?);
    }
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let mut target = renderer.offscreen(1920, 1080)?;
    let timed = renderer.time_effects(&mut target)?;
    let card = format!("{} {}", renderer.info().name, renderer.info().backend);
    let rows = if anew {
        Vec::new()
    } else {
        finished_rows(&out, &card)?
    };
    let written = |e: std::io::Error| format!("{}: {e}", out.display());
    if let Some(folder) = out.parent() {
        std::fs::create_dir_all(folder).map_err(written)?;
    }
    let mut file = std::fs::File::create(&out).map_err(written)?;
    let mut keep = |text: &str| -> Result<(), String> {
        println!("{text}");
        writeln!(file, "{text}").map_err(written)
    };
    keep(&card)?;
    keep(&line(&listed(COLUMNS)))?;
    for row in &rows {
        keep(row)?;
    }
    if !timed {
        println!(
            "This card gives no times of its own: a dash stands for them. With queue=1 the frame less the processor is the most the card can have taken; with a longer queue it says nothing."
        );
    }
    let mut bench = Bench {
        renderer,
        target,
        pictures: None,
        sent: VecDeque::new(),
    };
    for (name, setting) in wanted.iter().zip(&settings) {
        let known = |row: &String| row.split('|').next().map(str::trim) == Some(name.as_str());
        if rows.iter().any(known) {
            continue;
        }
        let mut cells = vec![name.clone()];
        cells.extend(bench.measure(setting, seconds)?);
        keep(&line(&cells))?;
        if let Some(path) = &picture {
            let png = bench.renderer.read_offscreen(&bench.target)?.to_png()?;
            std::fs::write(path, png).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    println!("The table is in {}", out.display());
    Ok(())
}
