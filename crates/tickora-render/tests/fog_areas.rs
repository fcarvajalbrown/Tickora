use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use tickora_render::atmosphere::{MAX_FOG_AREAS, farthest_first};
use tickora_render::{
    AdapterChoice, Display, Fog, FogArea, Image, Mesh, MeshInstance, PerspectiveCamera, Post,
    Renderer, Rotator, Scene3, SpotLight, ViewMode, tone,
};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;
const EYE: [f64; 3] = [0.0, 0.0, 50.0];
const WALL_SCALE: f64 = 20.0;
const WALL_FACE: f64 = 400.0;
const WHITE_POINT: f64 = 11.2;

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| {
        let choice = AdapterChoice::from_env().unwrap();
        Renderer::new(choice).unwrap_or_else(|e| panic!("no adapter for render tests: {e}"))
    })
}

fn wall(face: f64, shade: f32) -> MeshInstance {
    static CUBE: OnceLock<Arc<Mesh>> = OnceLock::new();
    let cube = CUBE.get_or_init(|| {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/gen/render_fixtures/meshes/cube.glb");
        Arc::new(Mesh::load(&path).unwrap())
    });
    let mut wall = MeshInstance::new(cube.clone(), [face + 50.0 * WALL_SCALE, 0.0, -900.0]);
    wall.scale = WALL_SCALE;
    wall.color = Some([shade, shade, shade, 1.0]);
    wall
}

fn scene(shade: f32, fog_areas: Vec<FogArea>) -> Scene3 {
    Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.2; 3],
        exposure: 1.0,
        white_point: WHITE_POINT as f32,
        instances: vec![wall(WALL_FACE, shade)],
        lights: Vec::new(),
        spots: Vec::new(),
        textures: BTreeMap::new(),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Default::default(),
        fog: Fog::default(),
        fog_areas,
        indirect: Default::default(),
        ssao: Default::default(),
        post: Post::default(),
        effects: Default::default(),
        tick: 0,
        camera: PerspectiveCamera::new(EYE, Rotator::default(), 90.0).unwrap(),
        lamp_boxes_ahead: false,
        levels_ahead: Vec::new(),
    }
}

fn slab(from: f64, to: f64) -> FogArea {
    FogArea {
        end: 400.0,
        density: 0.8,
        color: [0.5; 3],
        ..FogArea::new([from, -900.0, -800.0], [to, 900.0, 900.0])
    }
}

fn draw(scene: &Scene3, view_mode: ViewMode) -> Result<Image, String> {
    renderer()
        .render3(
            scene,
            &scene.camera,
            view_mode,
            &Display::default(),
            WIDTH,
            HEIGHT,
        )
        .map(|(image, _)| image)
}

fn render(scene: &Scene3) -> Image {
    draw(scene, ViewMode::Lit).unwrap()
}

fn centre(image: &Image) -> [u8; 4] {
    image.pixel(WIDTH / 2, HEIGHT / 2)
}

fn encoded(linear: f64, exposure: f64) -> u8 {
    let toned = tone::tone_map(linear, exposure, WHITE_POINT);
    tone::encode_byte(toned, tone::DEFAULT_GAMMA)
}

fn direction_of(camera: &PerspectiveCamera, x: u32, y: u32) -> [f64; 3] {
    let [forward, right, up] = camera.rotation.axes();
    let half = (camera.fov.to_radians() / 2.0).tan();
    let across = ((f64::from(x) + 0.5) / f64::from(WIDTH) * 2.0 - 1.0) * half;
    let down = (1.0 - (f64::from(y) + 0.5) / f64::from(HEIGHT) * 2.0) * half
        / (f64::from(WIDTH) / f64::from(HEIGHT));
    let ray = [0, 1, 2].map(|axis| forward[axis] + right[axis] * across + up[axis] * down);
    let length = ray.iter().map(|v| v * v).sum::<f64>().sqrt();
    ray.map(|v| v / length)
}

fn near(seen: u8, wanted: u8) -> bool {
    seen.abs_diff(wanted) <= 1
}

#[test]
fn the_centre_of_a_black_wall_has_the_designed_byte() {
    let areas = vec![slab(100.0, 300.0)];
    assert!((areas[0].amount(EYE, [1.0, 0.0, 0.0], WALL_FACE) - 0.4).abs() < 1e-6);
    let mut scene = scene(0.0, areas);
    for (exposure, byte) in [(1.0, 78), (0.7, 67), (2.0, 105)] {
        assert_eq!(encoded(0.2, exposure), byte);
        scene.exposure = exposure as f32;
        for channel in &centre(&render(&scene))[..3] {
            assert!(near(*channel, byte), "{exposure}: {channel} {byte}");
        }
    }
}

#[test]
fn every_pixel_agrees_with_the_reference_on_the_processor() {
    let around_the_eye = FogArea {
        color: [0.02, 0.05, 0.3],
        falloff_exp: 2.0,
        density: 0.9,
        end: 300.0,
        ..FogArea::new([-80.0, -120.0, 0.0], [90.0, 60.0, 130.0])
    };
    let hidden_backside = FogArea {
        color: [0.4, 0.05, 0.02],
        start: 40.0,
        show_backside_outside: false,
        ..FogArea::new([200.0, 41.0, 20.0], [260.0, 160.0, 92.0])
    };
    let corner = FogArea {
        color: [0.1, 0.6, 0.1],
        falloff_exp: 0.5,
        end: 150.0,
        ..FogArea::new([120.0, -200.0, -60.0], [350.0, -40.0, 60.0])
    };
    for hides in [false, true] {
        let mut areas = [around_the_eye, hidden_backside, corner].map(|area| FogArea {
            density: 0.8,
            ..area
        });
        areas[0].show_backside_inside = !hides;
        let mut scene = scene(0.0, areas.to_vec());
        for (yaw, pitch) in [(0.0, 0.0), (20.0, -8.0)] {
            scene.camera =
                PerspectiveCamera::new(EYE, Rotator::new(pitch, yaw, 0.0), 90.0).unwrap();
            let image = render(&scene);
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let direction = direction_of(&scene.camera, x, y);
                    let reach = WALL_FACE / direction[0];
                    let mut light = [0.0; 3];
                    for area in farthest_first(&areas, EYE) {
                        let amount = area.amount(EYE, direction, reach);
                        for (value, colour) in light.iter_mut().zip(area.color) {
                            *value += (f64::from(colour) - *value) * amount;
                        }
                    }
                    let seen = image.pixel(x, y);
                    for (channel, value) in seen.iter().zip(light) {
                        let wanted = encoded(value, 1.0);
                        assert!(
                            near(*channel, wanted),
                            "{x},{y} yaw {yaw} hides {hides}: {seen:?} {wanted}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn list_order_does_not_change_separate_boxes() {
    let first = slab(100.0, 180.0);
    let second = FogArea {
        color: [0.1, 0.4, 0.05],
        ..slab(220.0, 350.0)
    };
    let one = render(&scene(0.3, vec![first, second]));
    let other = render(&scene(0.3, vec![second, first]));
    assert_eq!(one.pixels, other.pixels);
    assert_ne!(one.pixels, render(&scene(0.3, vec![first])).pixels);
}

#[test]
fn the_box_in_front_covers_a_long_box_that_passes_closer_to_the_eye() {
    let pale_beside_the_eye = FogArea {
        min: [-500.0, 60.0, -800.0],
        max: [380.0, 900.0, 900.0],
        ..slab(0.0, 1.0)
    };
    let dark_ahead = FogArea {
        color: [0.02; 3],
        min: [100.0, -900.0, -800.0],
        max: [200.0, 50.0, 900.0],
        ..slab(0.0, 1.0)
    };
    let row = HEIGHT / 2;
    let mut covered = 0;
    let camera = scene(0.0, Vec::new()).camera;
    let one = render(&scene(0.0, vec![pale_beside_the_eye, dark_ahead]));
    let other = render(&scene(0.0, vec![dark_ahead, pale_beside_the_eye]));
    assert_eq!(one.pixels, other.pixels);
    for x in 0..WIDTH {
        let direction = direction_of(&camera, x, row);
        let reach = WALL_FACE / direction[0];
        let behind = pale_beside_the_eye.amount(EYE, direction, reach);
        let ahead = dark_ahead.amount(EYE, direction, reach);
        if behind < 0.1 || ahead < 0.1 {
            continue;
        }
        covered += 1;
        let light = 0.5 * behind * (1.0 - ahead) + 0.02 * ahead;
        let wrong = (0.02 * ahead) * (1.0 - behind) + 0.5 * behind;
        let seen = one.pixel(x, row)[0];
        assert!(near(seen, encoded(light, 1.0)), "{x}: {seen} {light}");
        assert!(!near(seen, encoded(wrong, 1.0)), "{x}: {seen} {wrong}");
    }
    assert!(covered >= 8, "{covered}");
}

#[test]
fn areas_that_do_nothing_leave_the_frame_byte_identical() {
    let plain = render(&scene(0.5, Vec::new()));
    let behind_the_wall = slab(500.0, 700.0);
    let behind_the_eye = slab(-700.0, -100.0);
    let off = FogArea {
        density: 0.0,
        ..slab(100.0, 300.0)
    };
    for area in [behind_the_wall, behind_the_eye, off] {
        assert_eq!(render(&scene(0.5, vec![area])).pixels, plain.pixels);
    }
    let foggy = scene(0.5, vec![slab(100.0, 300.0)]);
    assert_ne!(render(&foggy).pixels, plain.pixels);
}

#[test]
fn clearing_the_list_switches_the_effect_off() {
    let mut scene = scene(0.5, vec![slab(100.0, 300.0), slab(310.0, 390.0)]);
    scene.fog = Fog {
        density: 0.3,
        color: [0.05; 3],
        ..Fog::default()
    };
    scene.spots.push(SpotLight {
        haze: 0.03,
        ..SpotLight::new([0.0, 30.0, 50.0], Rotator::default())
    });
    let foggy = render(&scene);
    scene.fog_areas.clear();
    let clear = render(&scene);
    assert_ne!(foggy.pixels, clear.pixels);
    scene.fog_areas = vec![slab(500.0, 700.0)];
    for (a, b) in render(&scene).pixels.iter().zip(&clear.pixels) {
        assert!(near(*a, *b), "{a} {b}");
    }
}

#[test]
fn a_frame_does_not_depend_on_the_one_before() {
    let one = scene(0.4, vec![slab(100.0, 300.0)]);
    let many = scene(0.1, vec![slab(20.0, 60.0); MAX_FOG_AREAS]);
    let first = render(&one);
    render(&many);
    assert_eq!(render(&one).pixels, first.pixels);
}

#[test]
fn the_background_is_seen_through_the_box_and_not_the_far_reach() {
    let mut empty = scene(0.0, vec![slab(100.0, 300.0)]);
    empty.instances.clear();
    assert!(near(centre(&render(&empty))[0], 78));
    empty.fog_areas[0].show_backside_outside = false;
    assert!(near(centre(&render(&empty))[0], encoded(0.4, 1.0)));
}

#[test]
fn only_the_lit_view_shows_fog_areas() {
    let foggy = scene(0.5, vec![slab(100.0, 300.0)]);
    let clear = scene(0.5, Vec::new());
    for mode in [ViewMode::Unlit, ViewMode::Wireframe] {
        assert_eq!(
            draw(&foggy, mode).unwrap().pixels,
            draw(&clear, mode).unwrap().pixels
        );
    }
}

#[test]
fn too_many_or_broken_areas_are_errors() {
    let full = vec![slab(100.0, 300.0); MAX_FOG_AREAS];
    assert!(draw(&scene(0.0, full.clone()), ViewMode::Lit).is_ok());
    let over = [full, vec![slab(100.0, 300.0)]].concat();
    assert!(draw(&scene(0.0, over), ViewMode::Lit).is_err());
    assert!(draw(&scene(0.0, vec![slab(300.0, 100.0)]), ViewMode::Lit).is_err());
}
