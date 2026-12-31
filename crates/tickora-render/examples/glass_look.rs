use std::path::PathBuf;
use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, Image, Material, Mesh, MeshInstance, PerspectiveCamera, PointLight,
    Primitive, Renderer, Rotator, Scene3, SpotLight, ViewMode,
};

const SIZE: (u32, u32) = (960, 540);
const AROUND: u32 = 48;
const DIRT_SIDE: u32 = 256;
const BOTTLE: [[f32; 2]; 13] = [
    [0.0, 0.0],
    [3.4, 0.0],
    [3.8, 0.5],
    [3.8, 18.0],
    [3.6, 19.5],
    [2.8, 21.5],
    [1.8, 23.2],
    [1.4, 25.0],
    [1.35, 28.6],
    [1.7, 28.7],
    [1.7, 29.8],
    [1.35, 30.0],
    [1.2, 29.6],
];
const CHIMNEY: [[f32; 2]; 7] = [
    [3.0, 0.0],
    [4.2, 2.0],
    [4.8, 5.0],
    [4.2, 8.5],
    [3.0, 12.0],
    [2.6, 16.0],
    [2.7, 20.0],
];

fn part(material: &str) -> Primitive {
    Primitive {
        material: material.to_string(),
        base_color: [1.0; 4],
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
        colors: Vec::new(),
        normal_map: None,
    }
}

fn placed(part: Primitive, at: [f64; 3]) -> MeshInstance {
    let mesh = Mesh {
        name: part.material.clone(),
        primitives: vec![part],
    };
    MeshInstance::new(Arc::new(mesh), at)
}

fn turned(material: &str, profile: &[[f32; 2]]) -> Primitive {
    let mut made = part(material);
    let last = profile.len() - 1;
    for (row, [radius, height]) in profile.iter().enumerate() {
        let (before, after) = (profile[row.saturating_sub(1)], profile[last.min(row + 1)]);
        let (out, up) = (after[1] - before[1], before[0] - after[0]);
        let long = (out * out + up * up).sqrt().max(1e-6);
        for column in 0..=AROUND {
            let turn = std::f32::consts::TAU * column as f32 / AROUND as f32;
            made.positions
                .push([radius * turn.cos(), radius * turn.sin(), *height]);
            made.normals
                .push([out / long * turn.cos(), out / long * turn.sin(), up / long]);
            made.uvs
                .push([column as f32 / AROUND as f32, height / 30.0]);
        }
    }
    for row in 0..last as u32 {
        for column in 0..AROUND {
            let first = row * (AROUND + 1) + column;
            let above = first + AROUND + 1;
            made.indices
                .extend([first, first + 1, above, first + 1, above + 1, above]);
        }
    }
    made
}

fn sheet(material: &str, half: [f32; 2], repeats: f32) -> Primitive {
    let mut made = part(material);
    for (y, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        made.positions.push([0.0, y * half[0], z * half[1]]);
        made.normals.push([-1.0, 0.0, 0.0]);
        made.uvs
            .push([(y * 0.5 + 0.5) * repeats, (0.5 - z * 0.5) * repeats]);
    }
    made.indices = vec![0, 1, 2, 0, 2, 3];
    made
}

fn floor(material: &str, height: f64) -> MeshInstance {
    let mut floor = placed(sheet(material, [300.0, 300.0], 12.0), [100.0, 0.0, height]);
    floor.rotation = Rotator::new(-90.0, 0.0, 0.0);
    floor
}

fn chance(x: u32, y: u32) -> f32 {
    let mut bits = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    bits = (bits ^ (bits >> 13)).wrapping_mul(1_274_126_177);
    ((bits ^ (bits >> 16)) & 0xffff) as f32 / 65_535.0
}

fn cloudy(x: f32, y: f32, cells: u32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let smooth = |part: f32| part * part * (3.0 - 2.0 * part);
    let (across, down) = (smooth(x - left), smooth(y - top));
    let at = |dx: u32, dy: u32| chance((left as u32 + dx) % cells, (top as u32 + dy) % cells);
    let high = at(0, 0) + (at(1, 0) - at(0, 0)) * across;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * across;
    high + (low - high) * down
}

fn dirt() -> Result<Image, String> {
    let mut pixels = Vec::new();
    for y in 0..DIRT_SIDE {
        for x in 0..DIRT_SIDE {
            let share = |v: u32| v as f32 / DIRT_SIDE as f32;
            let (across, down) = (share(x), share(y));
            let cloud = |cells: u32| {
                let wide = cells as f32;
                cloudy(across * wide, down * wide, cells)
            };
            let spots = 0.5 * cloud(4) + 0.3 * cloud(16) + 0.2 * cloud(64);
            let edge = across.min(1.0 - across).min(down).min(1.0 - down);
            let corner = (1.0 - edge * 6.0).max(0.0);
            let much = ((spots - 0.42) * 2.2 + corner * 0.7).clamp(0.04, 0.95);
            pixels.extend([118, 104, 82, (much * 255.0) as u8]);
        }
    }
    Image::new(DIRT_SIDE, DIRT_SIDE, pixels)
}

fn boards() -> Result<Image, String> {
    let mut pixels = Vec::new();
    for y in 0..DIRT_SIDE {
        for x in 0..DIRT_SIDE {
            let grain = cloudy(x as f32 / 4.0, y as f32 / 64.0, 1_024);
            let gap = if x % 64 < 2 { 0.25 } else { 1.0 };
            let shade = (0.55 + 0.45 * grain) * gap;
            pixels.extend([150.0, 112.0, 74.0].map(|part| (part * shade) as u8));
            pixels.push(255);
        }
    }
    Image::new(DIRT_SIDE, DIRT_SIDE, pixels)
}

fn lantern(at: [f64; 3], turn: Rotator, intensity: f32) -> SpotLight {
    let mut lamp = SpotLight::new(at, turn);
    lamp.fov = 75.0;
    lamp.intensity = intensity;
    lamp.attenuation_radius = 700.0;
    lamp.color = [1.0, 0.84, 0.62];
    lamp.cast_shadows = true;
    lamp
}

fn bulb(at: [f64; 3], color: [f32; 3], intensity: f32) -> PointLight {
    PointLight {
        location: at,
        color,
        intensity,
        attenuation_radius: 300.0,
        falloff_pow: 1.5,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
    }
}

fn green(clear: f32) -> Material {
    Material {
        color: [0.4, 0.66, 0.32],
        ..Material::glass(clear)
    }
}

fn room(eye: [f64; 3], turn: Rotator) -> Result<Scene3, String> {
    let mut scene = Scene3::new(PerspectiveCamera::new(eye, turn, 60.0)?);
    scene.ambient = [0.03, 0.035, 0.045];
    scene.exposure = 0.9;
    let boards = Arc::new(boards()?);
    let dirt = Arc::new(dirt()?);
    for (name, image) in [("boards", &boards), ("table", &boards), ("dirty", &dirt)] {
        scene.textures.insert(name.to_string(), image.clone());
    }
    let wood = Material::surface(0.0, 0.7);
    let clean = Material::glass(0.985);
    let window = Material {
        rough: 0.3,
        ..Material::glass(0.0)
    };
    for (name, material) in [
        ("boards", wood),
        ("table", wood),
        ("bottle", green(0.97).bending(0.15)),
        ("bent", clean.bending(0.5)),
        ("chimney", clean),
        ("dirty", window),
        ("flame", Material::MATTE.glowing([9.0, 5.0, 1.8])),
        ("rusty", Material::surface(0.7, 0.55)),
    ] {
        scene.materials.insert(name.to_string(), material);
    }
    scene.sampling = tickora_render::Sampling::Trilinear { anisotropy: 8 };
    scene.instances.push(placed(
        sheet("boards", [300.0, 300.0], 10.0),
        [160.0, 0.0, 0.0],
    ));
    scene.instances.push(floor("table", 0.0));
    Ok(scene)
}

fn bottles() -> Result<Scene3, String> {
    let ahead = Rotator::new(-8.0, 0.0, 0.0);
    let mut scene = room([20.0, 0.0, 26.0], ahead)?;
    for (name, at) in [
        ("bottle", [80.0, -16.0, 0.0]),
        ("bottle", [92.0, -9.0, 0.0]),
        ("bent", [84.0, 8.0, 0.0]),
    ] {
        scene.instances.push(placed(turned(name, &BOTTLE), at));
    }
    let mut lamp = placed(turned("chimney", &CHIMNEY), [86.0, 24.0, 4.0]);
    lamp.scale = 1.2;
    scene.instances.push(lamp);
    let foot = [[0.0, 4.0], [6.0, 4.0], [6.5, 1.0], [7.0, 0.0]];
    scene
        .instances
        .push(placed(turned("rusty", &foot), [86.0, 24.0, 0.0]));
    let flame = [[0.0, 0.0], [0.7, 1.0], [0.8, 2.2], [0.3, 4.0], [0.0, 5.2]];
    scene
        .instances
        .push(placed(turned("flame", &flame), [86.0, 24.0, 6.0]));
    scene.lights = vec![bulb([86.0, 24.0, 10.0], [1.0, 0.62, 0.3], 1.6)];
    scene.spots = vec![lantern([20.0, 14.0, 34.0], ahead, 1.8)];
    Ok(scene)
}

fn window(is_lit_from_behind: bool) -> Result<Scene3, String> {
    let ahead = Rotator::new(-2.0, 0.0, 0.0);
    let mut scene = room([0.0, 0.0, 45.0], ahead)?;
    for (at, turn) in [([70.0, -21.0, 41.0], 0.0), ([70.0, 21.0, 41.0], 0.0)] {
        let mut pane = placed(sheet("dirty", [20.0, 40.0], 1.0), at);
        pane.rotation = Rotator::new(0.0, turn, 0.0);
        scene.instances.push(pane);
    }
    let bar = placed(sheet("rusty", [1.2, 41.0], 1.0), [69.5, 0.0, 41.0]);
    scene.instances.push(bar);
    scene
        .instances
        .push(placed(turned("bottle", &BOTTLE), [110.0, 18.0, 0.0]));
    scene.spots = if is_lit_from_behind {
        vec![lantern(
            [150.0, -20.0, 80.0],
            Rotator::new(-20.0, 180.0, 0.0),
            2.4,
        )]
    } else {
        vec![lantern([0.0, 16.0, 50.0], ahead, 2.0)]
    };
    Ok(scene)
}

fn main() -> Result<(), String> {
    let folder = PathBuf::from(std::env::args().nth(1).ok_or("name a folder")?);
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, scene) in [
        ("bottles", bottles()?),
        ("window_in_the_light_of_the_lantern", window(false)?),
        ("window_lit_from_behind", window(true)?),
    ] {
        let (width, height) = SIZE;
        let display = Display::default();
        let (image, _) = renderer.render3(
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &display,
            width,
            height,
        )?;
        let file = folder.join(format!("{name}.png"));
        std::fs::write(&file, image.to_png()?).map_err(|error| error.to_string())?;
        println!("{}", file.display());
    }
    Ok(())
}
