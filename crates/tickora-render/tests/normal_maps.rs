use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use tickora_render::{
    AdapterChoice, Display, Image, Mesh, MeshInstance, PerspectiveCamera, PointLight, Renderer,
    Rotator, Sampling, Scene3, ViewMode,
};

const SIDE: u32 = 64;
const WALL: f32 = 2.0;
const LEFT: (u32, u32) = (22, 32);
const RIGHT: (u32, u32) = (42, 32);
const TOP: (u32, u32) = (32, 22);
const BOTTOM: (u32, u32) = (32, 42);

#[derive(Clone, Copy)]
enum Slope {
    AcrossU,
    AcrossV,
}

fn ridge(slope: Slope) -> Image {
    let pixels = (0..16u32)
        .flat_map(|y| (0..16u32).map(move |x| (x, y)))
        .flat_map(|(x, y)| match slope {
            Slope::AcrossU => [if x < 8 { 51 } else { 204 }, 128, 230, 255],
            Slope::AcrossV => [128, if y < 8 { 204 } else { 51 }, 230, 255],
        })
        .collect();
    Image::new(16, 16, pixels).unwrap()
}

fn glb(uvs: [[f32; 2]; 4], png: &[u8]) -> Vec<u8> {
    let positions: [[f32; 3]; 4] = [
        [0.0, -WALL, -WALL],
        [0.0, -WALL, WALL],
        [0.0, WALL, WALL],
        [0.0, WALL, -WALL],
    ];
    let mut binary = Vec::new();
    let mut views = Vec::new();
    let mut push = |bytes: &[u8]| {
        let offset = binary.len();
        binary.extend_from_slice(bytes);
        binary.resize(binary.len().next_multiple_of(4), 0);
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{}}}"#,
            bytes.len()
        ));
    };
    let floats =
        |values: &[f32]| -> Vec<u8> { values.iter().flat_map(|v| v.to_le_bytes()).collect() };
    push(&floats(positions.as_flattened()));
    push(&floats([[-1.0, 0.0, 0.0]; 4].as_flattened()));
    push(&floats(uvs.as_flattened()));
    let indices: Vec<u8> = [0u32, 1, 2, 0, 2, 3]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    push(&indices);
    push(png);
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}},"indices":3,"material":0}}]}}],
"materials":[{{"name":"wall","normalTexture":{{"index":0}}}}],"textures":[{{"source":0}}],
"images":[{{"bufferView":4,"mimeType":"image/png"}}],"buffers":[{{"byteLength":{}}}],
"bufferViews":[{}],"accessors":[
{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[0,-2,-2],"max":[0,2,2]}},
{{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},
{{"bufferView":2,"componentType":5126,"count":4,"type":"VEC2"}},
{{"bufferView":3,"componentType":5125,"count":6,"type":"SCALAR"}}]}}"#,
        binary.len(),
        views.join(",")
    )
    .into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let total = 12 + 8 + json.len() + 8 + binary.len();
    let mut out = Vec::new();
    for word in [0x4654_6C67, 2, total as u32, json.len() as u32, 0x4E4F_534A] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&json);
    for word in [binary.len() as u32, 0x004E_4942] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(&binary);
    out
}

const PLAIN: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
const MIRRORED_U: [[f32; 2]; 4] = [[1.0, 1.0], [0.0, 1.0], [0.0, 0.0], [1.0, 0.0]];
const MIRRORED_V: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
const QUARTER: [[f32; 2]; 4] = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];

fn wall(uvs: [[f32; 2]; 4], slope: Slope) -> Arc<Mesh> {
    let png = ridge(slope).to_png().unwrap();
    Arc::new(Mesh::from_glb("wall", &glb(uvs, &png)).unwrap())
}

fn scene(mesh: Arc<Mesh>, light: [f64; 3], yaw: f64, roll: f64) -> Scene3 {
    let turn = Rotator::new(0.0, yaw, 0.0);
    let [forward, right, up] = turn.axes();
    let place =
        |x: f64, y: f64, z: f64| [0, 1, 2].map(|i| forward[i] * x + right[i] * y + up[i] * z);
    let mut instance = MeshInstance::new(mesh, place(200.0, 0.0, 0.0));
    instance.rotation = Rotator::new(0.0, yaw, roll);
    Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.0; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances: vec![instance],
        lights: vec![PointLight {
            location: place(light[0], light[1], light[2]),
            color: [1.0; 3],
            intensity: 3.0,
            attenuation_radius: 5_000.0,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: false,
            kept_in: None,
        }],
        spots: Vec::new(),
        textures: BTreeMap::new(),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Sampling::default(),
        fog: Default::default(),
        fog_areas: Vec::new(),
        indirect: Default::default(),
        ssao: Default::default(),
        post: Default::default(),
        effects: Default::default(),
        tick: 0,
        camera: PerspectiveCamera::new([0.0; 3], turn, 90.0).unwrap(),
        lamp_boxes_ahead: false,
        levels_ahead: Vec::new(),
    }
}

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn render(renderer: &Renderer, scene: &Scene3) -> Image {
    renderer
        .render3(
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            SIDE,
            SIDE,
        )
        .unwrap()
        .0
}

fn brighter(image: &Image, lit: (u32, u32), shaded: (u32, u32), case: &str) {
    let (bright, dark) = (
        image.pixel(lit.0, lit.1)[0],
        image.pixel(shaded.0, shaded.1)[0],
    );
    assert!(
        u16::from(bright) > u16::from(dark) + 60,
        "{case}: {bright} against {dark}"
    );
}

const FROM_RIGHT: [f64; 3] = [50.0, 300.0, 0.0];
const FROM_LEFT: [f64; 3] = [50.0, -300.0, 0.0];
const FROM_ABOVE: [f64; 3] = [50.0, 0.0, 300.0];
const FROM_BELOW: [f64; 3] = [50.0, 0.0, -300.0];

#[test]
fn a_ridge_lit_from_plus_x_and_plus_y_brightens_that_side() {
    let renderer = renderer();
    for (name, uvs) in [
        ("plain", PLAIN),
        ("mirrored u", MIRRORED_U),
        ("mirrored v", MIRRORED_V),
    ] {
        for (light, lit, shaded) in [(FROM_RIGHT, RIGHT, LEFT), (FROM_LEFT, LEFT, RIGHT)] {
            let image = render(renderer, &scene(wall(uvs, Slope::AcrossU), light, 0.0, 0.0));
            brighter(&image, lit, shaded, name);
        }
        for (light, lit, shaded) in [(FROM_ABOVE, TOP, BOTTOM), (FROM_BELOW, BOTTOM, TOP)] {
            let image = render(renderer, &scene(wall(uvs, Slope::AcrossV), light, 0.0, 0.0));
            brighter(&image, lit, shaded, name);
        }
    }
}

#[test]
fn a_quarter_turned_mapping_swaps_the_axes_and_keeps_the_bump_raised() {
    let renderer = renderer();
    let image = render(
        renderer,
        &scene(wall(QUARTER, Slope::AcrossU), FROM_ABOVE, 0.0, 0.0),
    );
    brighter(&image, TOP, BOTTOM, "quarter turn, above");
    let image = render(
        renderer,
        &scene(wall(QUARTER, Slope::AcrossV), FROM_RIGHT, 0.0, 0.0),
    );
    brighter(&image, RIGHT, LEFT, "quarter turn, right");
}

#[test]
fn rotated_instances_carry_their_tangents() {
    let renderer = renderer();
    for (yaw, roll) in [(90.0, 0.0), (217.0, 0.0), (0.0, 180.0), (135.0, 180.0)] {
        let case = format!("yaw {yaw} roll {roll}");
        let across = scene(wall(PLAIN, Slope::AcrossU), FROM_RIGHT, yaw, roll);
        brighter(&render(renderer, &across), RIGHT, LEFT, &case);
        let along = scene(wall(PLAIN, Slope::AcrossV), FROM_ABOVE, yaw, roll);
        brighter(&render(renderer, &along), TOP, BOTTOM, &case);
    }
    let rolled = scene(wall(PLAIN, Slope::AcrossU), FROM_ABOVE, 0.0, 90.0);
    let image = render(renderer, &rolled);
    brighter(&image, TOP, BOTTOM, "rolled a quarter");
}

#[test]
fn unlit_frames_ignore_the_normal_map() {
    let renderer = renderer();
    let scene = scene(wall(PLAIN, Slope::AcrossU), FROM_RIGHT, 0.0, 0.0);
    let (image, _) = renderer
        .render3(
            &scene,
            &scene.camera,
            ViewMode::Unlit,
            &Display::default(),
            SIDE,
            SIDE,
        )
        .unwrap();
    assert_eq!(image.pixel(LEFT.0, LEFT.1), image.pixel(RIGHT.0, RIGHT.1));
}

#[test]
fn the_window_cache_holds_the_normal_map_with_the_sampling_it_was_built_for() {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let mesh = wall(PLAIN, Slope::AcrossU);
    let filtered = Sampling::Trilinear { anisotropy: 8 };
    for sampling in [Sampling::Nearest, filtered, Sampling::Nearest] {
        let mut scene = scene(mesh.clone(), FROM_RIGHT, 0.0, 0.0);
        scene.sampling = sampling;
        renderer
            .draw3(
                &mut target,
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )
            .unwrap();
        assert_eq!(
            renderer.read_offscreen(&target).unwrap(),
            render(renderer, &scene)
        );
        assert_eq!(target.cached_textures(), 1);
    }
}

#[test]
fn a_normal_map_that_is_no_picture_is_refused_and_a_wrong_label_does_not_matter() {
    let png = ridge(Slope::AcrossU).to_png().unwrap();
    let good = glb(PLAIN, &png);
    let mut wrong = good.clone();
    let at = wrong.windows(9).position(|w| w == b"image/png").unwrap();
    wrong[at..at + 9].copy_from_slice(b"image/jpg");
    assert_eq!(
        Mesh::from_glb("wall", &wrong),
        Mesh::from_glb("wall", &good)
    );
    assert!(Mesh::from_glb("wall", &glb(PLAIN, b"not a png")).is_err());
}
