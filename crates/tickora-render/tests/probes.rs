use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use tickora_render::ambient::MAX_PROBES;
use tickora_render::{
    AdapterChoice, Display, Hemisphere, Image, Indirect, Irradiance, Mesh, MeshInstance, NormalMap,
    PerspectiveCamera, Primitive, Probe, ProbeBox, ProbeField, ProbeSet, Renderer, Rotator, Scene3,
    ViewMode, tone,
};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;
const EYE: [f64; 3] = [-300.0, 0.0, 200.0];
const AMBIENT: f32 = 0.05;
const WHITE_POINT: f64 = 11.2;
const UP: [f64; 3] = [0.0, 0.0, 1.0];

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| {
        let choice = AdapterChoice::from_env().unwrap();
        Renderer::new(choice).unwrap_or_else(|e| panic!("no adapter for render tests: {e}"))
    })
}

fn floor(normal: [f32; 3], normal_map: Option<NormalMap>) -> MeshInstance {
    let side = 5_000.0;
    let mesh = Mesh {
        name: "floor".to_string(),
        primitives: vec![Primitive {
            material: "floor".to_string(),
            base_color: [1.0; 4],
            positions: vec![
                [-side, -side, 0.0],
                [side, -side, 0.0],
                [side, side, 0.0],
                [-side, side, 0.0],
            ],
            normals: vec![normal; 4],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map,
        }],
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

fn scene(floor: MeshInstance, indirect: Indirect) -> Scene3 {
    Scene3 {
        background: [0, 0, 0, 255],
        ambient: [AMBIENT; 3],
        exposure: 1.0,
        white_point: WHITE_POINT as f32,
        instances: vec![floor],
        lights: Vec::new(),
        spots: Vec::new(),
        textures: BTreeMap::new(),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Default::default(),
        fog: Default::default(),
        fog_areas: Vec::new(),
        indirect,
        ssao: Default::default(),
        post: Default::default(),
        effects: Default::default(),
        tick: 0,
        camera: PerspectiveCamera::new(EYE, Rotator::new(-40.0, 0.0, 0.0), 90.0).unwrap(),
        lamp_boxes_ahead: false,
        levels_ahead: Vec::new(),
    }
}

fn draw(scene: &Scene3, view_mode: ViewMode) -> Result<Image, String> {
    let display = Display::default();
    renderer()
        .render3(scene, &scene.camera, view_mode, &display, WIDTH, HEIGHT)
        .map(|(image, _)| image)
}

fn render(scene: &Scene3) -> Image {
    draw(scene, ViewMode::Lit).unwrap()
}

fn on_the_floor(camera: &PerspectiveCamera, x: u32, y: u32) -> [f64; 3] {
    let [forward, right, up] = camera.rotation.axes();
    let across = (f64::from(x) + 0.5) / f64::from(WIDTH) * 2.0 - 1.0;
    let down = 1.0 - (f64::from(y) + 0.5) / f64::from(HEIGHT) * 2.0;
    let aspect = f64::from(WIDTH) / f64::from(HEIGHT);
    let ray = [0, 1, 2].map(|axis| forward[axis] + right[axis] * across + up[axis] * down / aspect);
    let distance = -camera.location[2] / ray[2];
    [0, 1, 2].map(|axis| camera.location[axis] + ray[axis] * distance)
}

fn encoded(light: f64) -> u8 {
    let toned = tone::tone_map(light, 1.0, WHITE_POINT);
    tone::encode_byte(toned, tone::DEFAULT_GAMMA)
}

fn assert_like_the_reference(scene: &Scene3, normal: [f64; 3]) -> Vec<[u8; 3]> {
    let image = render(scene);
    let mut seen = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let point = on_the_floor(&scene.camera, x, y);
            let light = scene.indirect.light_at(point, normal);
            let pixel = image.pixel(x, y);
            for channel in 0..3 {
                let wanted = encoded(f64::from(AMBIENT) + light[channel]);
                assert!(
                    pixel[channel].abs_diff(wanted) <= 1,
                    "{x} {y} {point:?} {pixel:?} {channel} {wanted}"
                );
            }
            seen.push([pixel[0], pixel[1], pixel[2]]);
        }
    }
    seen.sort_unstable();
    seen.dedup();
    seen
}

fn dusk() -> Hemisphere {
    Hemisphere {
        sky: [0.6, 0.0, 0.1],
        ground: [0.0, 0.1, 0.5],
    }
}

fn mixed(seed: f32) -> Irradiance {
    let mut light = Irradiance::flat([0.5, 0.3 + seed, 0.8 - seed]);
    for (at, value) in light.0.as_flattened_mut().iter_mut().enumerate().skip(3) {
        *value = ((at as f32 * 1.7 + seed * 9.0) % 1.0 - 0.5) * 0.3;
    }
    light
}

fn probe(centre: [f32; 3], light: Irradiance) -> Probe {
    Probe {
        bounds: ProbeBox::new(centre, [225.0, 225.0, 275.0], 150.0),
        light,
    }
}

fn two_probes() -> Indirect {
    Indirect {
        probes: vec![
            probe([-150.0, 0.0, 125.0], mixed(0.1)),
            probe([150.0, 40.0, 125.0], mixed(0.4)),
        ],
        hemisphere: dusk(),
        ..Indirect::default()
    }
}

#[test]
fn the_hemisphere_follows_the_normal() {
    let indirect = Indirect {
        hemisphere: dusk(),
        ..Indirect::default()
    };
    for normal in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]] {
        let scene = scene(floor(normal, None), indirect.clone());
        let seen = assert_like_the_reference(&scene, normal.map(f64::from));
        assert!(seen.len() <= 2, "{seen:?}");
    }
}

#[test]
fn every_floor_pixel_across_two_probes_agrees_with_the_reference() {
    for normal in [[0.0, 0.0, 1.0], [0.48, -0.64, 0.6]] {
        let scene = scene(floor(normal, None), two_probes());
        let normal = normal.map(f64::from);
        let seen = assert_like_the_reference(&scene, normal);
        assert!(seen.len() > 50, "{}", seen.len());
        let outside = scene.indirect.hemisphere.light(normal);
        assert_eq!(scene.indirect.light_at([900.0, 0.0, 0.0], normal), outside);
    }
}

#[test]
fn as_many_probes_as_fit_agree_with_the_reference() {
    let probes = (0..MAX_PROBES)
        .map(|index| {
            let (row, column) = (index / 12, index % 12);
            let centre = [
                column as f32 * 120.0 - 400.0,
                row as f32 * 120.0 - 420.0,
                60.0,
            ];
            Probe {
                bounds: ProbeBox::new(centre, [90.0; 3], 60.0),
                light: mixed(index as f32 / 120.0),
            }
        })
        .collect();
    let indirect = Indirect {
        probes,
        ..Indirect::default()
    };
    assert_like_the_reference(&scene(floor([0.0, 0.0, 1.0], None), indirect), UP);
}

#[test]
fn a_set_fades_in_with_its_level() {
    let bounds = ProbeBox::new([0.0, 0.0, 125.0], [900.0, 900.0, 275.0], 150.0);
    let field = ProbeField::new(
        0,
        vec![bounds],
        vec![
            ProbeSet {
                name: "lamps".to_string(),
                lights: vec![mixed(0.2)],
            },
            ProbeSet {
                name: "fires".to_string(),
                lights: vec![Irradiance::flat([0.4, 0.1, 0.0])],
            },
        ],
    )
    .unwrap();
    let field = ProbeField::read(&field.write()).unwrap();
    let mut before = 0;
    for level in [0.0, 0.5, 1.0] {
        let levels = [("lamps", level), ("fires", 1.0 - level)];
        let indirect = Indirect {
            probes: vec![field.probe(0, &levels).unwrap()],
            ..Indirect::default()
        };
        let scene = scene(floor([0.0, 0.0, 1.0], None), indirect);
        assert_like_the_reference(&scene, UP);
        let green = render(&scene).pixel(WIDTH / 2, HEIGHT / 2)[1];
        assert!(green > before, "{level} {green} {before}");
        before = green;
    }
}

#[test]
fn a_bumped_surface_is_lit_by_its_bent_normal() {
    let bent = [255, 128, 128, 255];
    let map = NormalMap {
        image: Arc::new(Image::new(1, 1, bent.to_vec()).unwrap()),
        scale: 1.0,
        tangents: vec![[1.0, 0.0, 0.0, 1.0]; 4],
    };
    let texel = bent.map(|byte| f64::from(byte) / 255.0 * 2.0 - 1.0);
    let length = texel[..3].iter().map(|v| v * v).sum::<f64>().sqrt();
    let normal = [texel[0], texel[1], texel[2]].map(|v| v / length);
    let scene = scene(floor([0.0, 0.0, 1.0], Some(map)), two_probes());
    assert_like_the_reference(&scene, normal);
}

#[test]
fn switched_off_the_frame_is_the_one_without_probes() {
    let ground = floor([0.0, 0.0, 1.0], None);
    let plain = render(&scene(ground.clone(), Indirect::default()));
    let mut lit = scene(ground, two_probes());
    let probed = render(&lit);
    assert!(probed != plain);
    lit.indirect.enabled = false;
    assert!(render(&lit) == plain);
    lit.indirect.enabled = true;
    assert!(render(&lit) == probed);
    for view_mode in [ViewMode::Unlit, ViewMode::Wireframe] {
        let on = draw(&lit, view_mode).unwrap();
        let off = Scene3 {
            indirect: Indirect::default(),
            ..lit.clone()
        };
        assert!(on == draw(&off, view_mode).unwrap());
    }
}

#[test]
fn too_many_probes_and_bad_values_are_errors() {
    let refused = |change: fn(&mut Indirect)| {
        let mut scene = scene(floor([0.0, 0.0, 1.0], None), two_probes());
        change(&mut scene.indirect);
        draw(&scene, ViewMode::Lit).unwrap_err()
    };
    let many = refused(|i| i.probes = vec![i.probes[0]; MAX_PROBES + 1]);
    assert!(many.contains("97 probes"), "{many}");
    assert!(refused(|i| i.probes[1].bounds.bevel = 0.0).contains("probe 1"));
    assert!(refused(|i| i.hemisphere.sky[0] = f32::NAN).contains("hemisphere"));
}
