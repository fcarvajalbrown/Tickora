use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use tickora_render::{
    AdapterChoice, Bloom, Display, Fog, Image, Mesh, MeshInstance, PerspectiveCamera, PointLight,
    Post, Renderer, Rotator, Scene3, SpotLight, ViewMode,
};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;
const EYE: [f64; 3] = [0.0, 0.0, 50.0];
const WALL_SCALE: f64 = 20.0;

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| {
        let choice = AdapterChoice::from_env().unwrap();
        Renderer::new(choice).unwrap_or_else(|e| panic!("no adapter for render tests: {e}"))
    })
}

fn cube() -> Arc<Mesh> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/gen/render_fixtures/meshes/cube.glb");
    Arc::new(Mesh::load(&path).unwrap())
}

fn camera(yaw: f64) -> PerspectiveCamera {
    PerspectiveCamera::new(EYE, Rotator::new(0.0, yaw, 0.0), 90.0).unwrap()
}

fn wall(face: f64, shade: f32) -> MeshInstance {
    let mut wall = MeshInstance::new(cube(), [face + 50.0 * WALL_SCALE, 0.0, -900.0]);
    wall.scale = WALL_SCALE;
    wall.color = Some([shade, shade, shade, 1.0]);
    wall
}

fn scene(instances: Vec<MeshInstance>) -> Scene3 {
    Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.2; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances,
        lights: Vec::new(),
        spots: Vec::new(),
        textures: BTreeMap::new(),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Default::default(),
        fog: Fog::default(),
        fog_areas: Vec::new(),
        indirect: Default::default(),
        ssao: Default::default(),
        post: Post::default(),
        effects: Default::default(),
        tick: 0,
        camera: camera(0.0),
        lamp_boxes_ahead: false,
        levels_ahead: Vec::new(),
    }
}

fn torch(haze: f32) -> SpotLight {
    let mut spot = SpotLight::new([0.0, 30.0, 50.0], Rotator::default());
    spot.intensity = 4.0;
    spot.attenuation_radius = 1_200.0;
    spot.fov = 50.0;
    spot.haze = haze;
    spot
}

fn render(scene: &Scene3) -> Image {
    renderer()
        .render3(
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            WIDTH,
            HEIGHT,
        )
        .unwrap()
        .0
}

fn centre(image: &Image) -> [u8; 4] {
    image.pixel(WIDTH / 2, HEIGHT / 2)
}

fn brightness(pixel: [u8; 4]) -> u32 {
    pixel[..3].iter().map(|&v| u32::from(v)).sum()
}

fn furnished() -> Scene3 {
    let mut scene = scene(vec![wall(400.0, 0.5)]);
    scene.background = [30, 40, 60, 255];
    scene.spots.push(torch(0.0));
    scene.lights.push(PointLight {
        location: [200.0, -100.0, 120.0],
        color: [1.0, 0.8, 0.6],
        intensity: 2.0,
        attenuation_radius: 600.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in: None,
    });
    scene
}

#[test]
fn settings_at_zero_strength_leave_the_frame_byte_identical() {
    let plain = render(&furnished());
    let mut scene = furnished();
    scene.fog = Fog {
        start: 10.0,
        end: 500.0,
        density: 0.0,
        falloff_exp: 2.0,
        height_base: 40.0,
        height_falloff: 3.0,
        color: [4.0; 3],
    };
    scene.post.bloom = Bloom {
        strength: 0.0,
        threshold: 0.0,
        width: 3.0,
        tint: [1.0, 0.0, 0.0],
    };
    scene.spots[0].haze = 0.0;
    scene.tick = 99;
    assert_eq!(render(&scene).pixel_hash(), plain.pixel_hash());
}

#[test]
fn the_grading_pass_agrees_with_the_plain_one_when_it_changes_nothing() {
    let plain = render(&furnished());
    let mut scene = furnished();
    scene.post.saturation = 1.000_001;
    let graded = render(&scene);
    for (a, b) in plain.pixels.iter().zip(&graded.pixels) {
        assert!(a.abs_diff(*b) <= 1, "{a} {b}");
    }
}

#[test]
fn fog_grows_with_distance_and_covers_the_background() {
    let fog = Fog {
        start: 100.0,
        end: 900.0,
        density: 0.8,
        falloff_exp: 1.5,
        color: [0.2; 3],
        ..Fog::default()
    };
    let mut seen = Vec::new();
    for face in [120.0, 300.0, 500.0, 700.0, 900.0] {
        let mut scene = scene(vec![wall(face, 0.0)]);
        scene.fog = fog;
        seen.push(brightness(centre(&render(&scene))));
    }
    assert!(seen.windows(2).all(|pair| pair[0] < pair[1]), "{seen:?}");
    let mut empty = scene(Vec::new());
    empty.fog = fog;
    assert!(brightness(centre(&render(&empty))) >= seen[4]);
}

#[test]
fn height_fog_is_thinner_above_its_base() {
    let mut scene = scene(vec![wall(700.0, 0.0)]);
    scene.fog = Fog {
        end: 700.0,
        density: 1.0,
        height_base: 0.0,
        height_falloff: 1.0,
        color: [0.3; 3],
        ..Fog::default()
    };
    let image = render(&scene);
    let above = image.pixel(WIDTH / 2, 8);
    let below = image.pixel(WIDTH / 2, HEIGHT / 2);
    assert!(brightness(above) < brightness(below), "{above:?} {below:?}");
}

#[test]
fn haze_grows_with_the_air_in_the_beam_and_stays_inside_the_cone() {
    let mut seen = Vec::new();
    for face in [150.0, 300.0, 500.0, 800.0, 1_100.0] {
        let mut scene = scene(vec![wall(face, 0.0)]);
        scene.spots.push(torch(0.05));
        let image = render(&scene);
        assert_eq!(
            brightness(image.pixel(1, HEIGHT / 2)),
            0,
            "outside the cone"
        );
        seen.push(brightness(centre(&image)));
    }
    assert!(seen[0] > 0, "{seen:?}");
    assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]), "{seen:?}");
    assert!(seen[4] > seen[0], "{seen:?}");
    let mut off = scene(vec![wall(500.0, 0.0)]);
    off.spots.push(torch(0.0));
    assert_eq!(brightness(centre(&render(&off))), 0);
}

#[test]
fn a_blocker_shades_the_haze_behind_it() {
    let built = |shadows: bool| {
        let mut blocker = MeshInstance::new(cube(), [200.0, 0.0, 160.0]);
        blocker.color = Some([0.0, 0.0, 0.0, 1.0]);
        let mut scene = scene(vec![blocker, wall(900.0, 0.0)]);
        let mut lamp = SpotLight::new([200.0, 0.0, 400.0], Rotator::new(-90.0, 0.0, 0.0));
        lamp.intensity = 6.0;
        lamp.attenuation_radius = 800.0;
        lamp.fov = 80.0;
        lamp.haze = 0.1;
        lamp.cast_shadows = shadows;
        scene.spots.push(lamp);
        brightness(centre(&render(&scene)))
    };
    let (open, shaded) = (built(false), built(true));
    assert!(shaded < open, "{shaded} {open}");
}

#[test]
fn turning_the_camera_does_not_change_the_light_at_a_fixed_point() {
    let point = [600.0, 40.0, 50.0];
    let seen = |yaw: f64| {
        let mut scene = furnished();
        scene.instances = vec![wall(600.0, 0.5)];
        scene.fog = Fog {
            end: 900.0,
            density: 0.6,
            color: [0.05; 3],
            ..Fog::default()
        };
        scene.spots[0].haze = 0.03;
        scene.camera = camera(yaw);
        let clip = scene
            .camera
            .view_projection(WIDTH, HEIGHT)
            .apply([point[0], point[1], point[2], 1.0]);
        let x = ((clip[0] / clip[3] + 1.0) / 2.0 * f64::from(WIDTH)) as u32;
        let y = ((1.0 - clip[1] / clip[3]) / 2.0 * f64::from(HEIGHT)) as u32;
        render(&scene).pixel(x, y)
    };
    let straight = seen(0.0);
    for yaw in [-25.0, -10.0, 15.0, 30.0] {
        let turned = seen(yaw);
        for (a, b) in straight.iter().zip(turned) {
            assert!(a.abs_diff(b) <= 2, "yaw {yaw}: {straight:?} {turned:?}");
        }
    }
}

#[test]
fn grain_depends_only_on_the_tick_and_leaves_black_black() {
    let mut scene = furnished();
    scene.post.grain = 0.2;
    scene.tick = 7;
    let first = render(&scene);
    assert_eq!(render(&scene).pixel_hash(), first.pixel_hash());
    scene.tick = 8;
    assert_ne!(render(&scene).pixel_hash(), first.pixel_hash());
    let mut dark = self::scene(Vec::new());
    dark.post.grain = 0.5;
    assert_eq!(brightness(centre(&render(&dark))), 0);
}

#[test]
fn vignette_darkens_the_corners_and_saturation_drains_the_colour() {
    let mut scene = furnished();
    let plain = render(&scene);
    scene.post.vignette = 0.6;
    let dimmed = render(&scene);
    assert_eq!(centre(&dimmed), centre(&plain));
    assert!(brightness(dimmed.pixel(0, 0)) < brightness(plain.pixel(0, 0)));
    scene.post.vignette = 0.0;
    scene.post.saturation = 0.0;
    let [r, g, b, _] = centre(&render(&scene));
    assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1, "{r} {g} {b}");
}

#[test]
fn bloom_spills_light_around_a_source_above_the_threshold() {
    let mut bulb = MeshInstance::new(cube(), [600.0, 0.0, 20.0]);
    bulb.scale = 0.6;
    bulb.color = Some([200.0, 150.0, 80.0, 1.0]);
    let mut scene = scene(vec![bulb]);
    scene.ambient = [1.0; 3];
    let beside = |scene: &Scene3| brightness(render(scene).pixel(WIDTH / 2 + 10, HEIGHT / 2));
    assert_eq!(beside(&scene), 0);
    scene.post.bloom.strength = 1.0;
    assert!(beside(&scene) > 0);
    scene.post.bloom.threshold = 1_000.0;
    assert_eq!(beside(&scene), 0);
}
