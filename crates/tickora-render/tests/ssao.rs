use std::sync::{Arc, OnceLock};

use tickora_render::occlusion::{Lens, Surface, shading};
use tickora_render::{
    AdapterChoice, Display, Fog, Hemisphere, Image, Material, Mesh, MeshInstance, NormalMap,
    OffscreenSurface, PerspectiveCamera, PointLight, Primitive, Renderer, Rotator, Scene3,
    SpotLight, Ssao, ViewMode, tone,
};

const WIDTH: u32 = 200;
const HEIGHT: u32 = 120;
const AMBIENT: f32 = 0.6;
const WHITE_POINT: f64 = 11.2;
const FULL: Ssao = Ssao {
    strength: 1.0,
    radius: 150.0,
};

#[derive(Clone, Copy)]
struct Face {
    axis: usize,
    side: f64,
    at: f64,
    low: [f64; 3],
    high: [f64; 3],
}

impl Face {
    fn normal(&self) -> [f64; 3] {
        let mut normal = [0.0; 3];
        normal[self.axis] = self.side;
        normal
    }

    fn hit(&self, eye: [f64; 3], ray: [f64; 3]) -> Option<f64> {
        let depth = (self.at - eye[self.axis]) / ray[self.axis];
        let inside = (0..3).filter(|axis| *axis != self.axis).all(|axis| {
            let place = eye[axis] + ray[axis] * depth;
            (self.low[axis]..=self.high[axis]).contains(&place)
        });
        (depth > 0.0 && depth.is_finite() && inside).then_some(depth)
    }

    fn instance(&self, normal_map: Option<NormalMap>) -> MeshInstance {
        let (across, up) = ((self.axis + 1) % 3, (self.axis + 2) % 3);
        let corner = |a: &[f64; 3], b: &[f64; 3]| {
            let mut corner = [0.0; 3];
            corner[self.axis] = self.at as f32;
            corner[across] = a[across] as f32;
            corner[up] = b[up] as f32;
            corner
        };
        let (low, high) = (&self.low, &self.high);
        let mesh = Mesh {
            name: "face".to_string(),
            primitives: vec![Primitive {
                material: "face".to_string(),
                base_color: [1.0; 4],
                positions: vec![
                    corner(low, low),
                    corner(high, low),
                    corner(high, high),
                    corner(low, high),
                ],
                normals: vec![self.normal().map(|v| v as f32); 4],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                indices: vec![0, 1, 2, 0, 2, 3],
                colors: Vec::new(),
                normal_map,
            }],
        };
        MeshInstance::new(Arc::new(mesh), [0.0; 3])
    }
}

fn plane(axis: usize, side: f64, at: f64) -> Face {
    Face {
        axis,
        side,
        at,
        low: [-4_000.0; 3],
        high: [4_000.0; 3],
    }
}

fn block(low: [f64; 3], high: [f64; 3]) -> Vec<Face> {
    (0..3)
        .flat_map(|axis| {
            [(-1.0, low[axis]), (1.0, high[axis])].map(|(side, at)| Face {
                axis,
                side,
                at,
                low,
                high,
            })
        })
        .collect()
}

fn corner() -> Vec<Face> {
    vec![plane(2, 1.0, 0.0), plane(0, -1.0, 400.0)]
}

fn camera(eye: [f64; 3], pitch: f64, yaw: f64) -> PerspectiveCamera {
    PerspectiveCamera::new(eye, Rotator::new(pitch, yaw, 0.0), 90.0).unwrap()
}

fn scene(faces: &[Face], camera: PerspectiveCamera) -> Scene3 {
    Scene3 {
        ambient: [AMBIENT; 3],
        instances: faces.iter().map(|face| face.instance(None)).collect(),
        ssao: FULL,
        ..Scene3::new(camera)
    }
}

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| {
        let choice = AdapterChoice::from_env().unwrap();
        Renderer::new(choice).unwrap_or_else(|e| panic!("no adapter for render tests: {e}"))
    })
}

fn draw(scene: &Scene3, view_mode: ViewMode, (width, height): (u32, u32)) -> Result<Image, String> {
    let display = Display::default();
    renderer()
        .render3(scene, &scene.camera, view_mode, &display, width, height)
        .map(|(image, _)| image)
}

fn render(scene: &Scene3) -> Image {
    draw(scene, ViewMode::Lit, (WIDTH, HEIGHT)).unwrap()
}

fn without(scene: &Scene3) -> Scene3 {
    Scene3 {
        ssao: Ssao::default(),
        ..scene.clone()
    }
}

fn encoded(light: f64) -> u8 {
    let toned = tone::tone_map(light, 1.0, WHITE_POINT);
    tone::encode_byte(toned, tone::DEFAULT_GAMMA)
}

fn seen<'a>(
    faces: &'a [Face],
    camera: &PerspectiveCamera,
    (width, height): (u32, u32),
) -> impl Fn(u32, u32) -> Option<Surface> + use<'a> {
    let lens = Lens::new(camera, width, height);
    let eye = camera.location;
    move |x, y| {
        let ray = lens.ray(x, y);
        faces
            .iter()
            .filter_map(|face| {
                let normal = face.normal();
                face.hit(eye, ray).map(|depth| Surface { depth, normal })
            })
            .min_by(|a, b| a.depth.total_cmp(&b.depth))
    }
}

fn assert_like_the_reference(
    scene: &Scene3,
    faces: &[Face],
    size: (u32, u32),
    light: impl Fn([f64; 3], [f64; 3], f64) -> f64,
) -> Vec<f64> {
    let image = draw(scene, ViewMode::Lit, size).unwrap();
    let seen = seen(faces, &scene.camera, size);
    let open = shading(&scene.camera, scene.ssao, size, &seen);
    let lens = Lens::new(&scene.camera, size.0, size.1);
    for y in 0..size.1 {
        for x in 0..size.0 {
            let wanted = seen(x, y).map_or(0, |surface| {
                let ray = lens.ray(x, y);
                let point =
                    [0, 1, 2].map(|axis| scene.camera.location[axis] + ray[axis] * surface.depth);
                let share = open[(y * size.0 + x) as usize];
                encoded(light(point, surface.normal, share))
            });
            let got = image.pixel(x, y)[0];
            assert!(
                got.abs_diff(wanted) <= 2,
                "{x} {y} got {got} wanted {wanted}"
            );
        }
    }
    open
}

fn ambient_only(_: [f64; 3], _: [f64; 3], open: f64) -> f64 {
    f64::from(AMBIENT) * open
}

fn bulb(affected_by_ssao: bool) -> PointLight {
    PointLight {
        location: [250.0, 40.0, 140.0],
        color: [1.0; 3],
        intensity: 2.0,
        attenuation_radius: 900.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao,
        kept_in: None,
    }
}

#[test]
fn a_corner_agrees_with_the_reference() {
    let scene = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    let open = assert_like_the_reference(&scene, &corner(), (WIDTH, HEIGHT), ambient_only);
    let darkest = open.iter().copied().fold(1.0, f64::min);
    assert!(darkest < 0.9, "{darkest}");
}

#[test]
fn a_softer_strength_and_another_radius_agree_with_the_reference() {
    let mut scene = scene(&corner(), camera([150.0, 0.0, 170.0], -30.0, -20.0));
    scene.ssao = Ssao {
        strength: 0.5,
        radius: 60.0,
    };
    assert_like_the_reference(&scene, &corner(), (WIDTH, HEIGHT), ambient_only);
}

#[test]
fn a_flat_wall_does_not_shade_itself() {
    for turn in [0.0, 45.0, 80.0] {
        let flat = scene(&[plane(0, -1.0, 300.0)], camera([0.0; 3], 0.0, turn));
        let (with, without) = (render(&flat), render(&without(&flat)));
        for (a, b) in with.pixels.iter().zip(&without.pixels) {
            assert!(a.abs_diff(*b) <= 1, "{turn} {a} {b}");
        }
    }
}

#[test]
fn a_box_before_a_far_wall_leaves_no_rim_on_it() {
    let mut faces = block([200.0, -60.0, -40.0], [260.0, 60.0, 60.0]);
    faces.push(plane(0, -1.0, 700.0));
    let scene = scene(&faces, camera([0.0; 3], 0.0, 0.0));
    let open = assert_like_the_reference(&scene, &faces, (WIDTH, HEIGHT), ambient_only);
    assert!(open.iter().all(|open| *open > 0.999), "{open:?}");
}

#[test]
fn a_crate_on_a_floor_agrees_with_the_reference() {
    let mut faces = corner();
    faces.extend(block([250.0, -80.0, 0.0], [330.0, 10.0, 80.0]));
    let mut scene = scene(&faces, camera([0.0, 0.0, 170.0], -25.0, 0.0));
    for (strength, darkest) in [(1.0, 0.9), (4.0, 0.6)] {
        scene.ssao.strength = strength;
        let open = assert_like_the_reference(&scene, &faces, (WIDTH, HEIGHT), ambient_only);
        assert!(open.iter().any(|open| *open < darkest), "{strength}");
    }
}

#[test]
fn a_light_is_dimmed_only_when_it_says_so() {
    let eye = camera([0.0, 0.0, 170.0], -25.0, 12.0);
    let mut spot = SpotLight::new([200.0, 0.0, 250.0], Rotator::new(-50.0, 10.0, 0.0));
    spot.intensity = 3.0;
    let mut dark = scene(&corner(), eye);
    dark.ambient = [0.0; 3];
    dark.materials.insert(
        "face".to_string(),
        Material {
            specular: [0.4; 3],
            specular_power: 0.5,
            ..Material::MATTE
        },
    );
    dark.lights = vec![bulb(false)];
    dark.spots = vec![spot.clone()];
    assert!(render(&dark) == render(&without(&dark)));
    dark.spots[0].affected_by_ssao = true;
    assert!(render(&dark) != render(&without(&dark)));
    dark.spots.clear();
    dark.materials.clear();
    dark.lights = vec![bulb(true)];
    let lamp = bulb(true);
    let shine = |point: [f64; 3], normal: [f64; 3], open: f64| {
        let to_light = [0, 1, 2].map(|axis| lamp.location[axis] - point[axis]);
        let distance = to_light.iter().map(|v| v * v).sum::<f64>().sqrt();
        let facing: f64 = (0..3).map(|axis| to_light[axis] * normal[axis]).sum();
        let lambert = (facing / distance).max(0.0);
        f64::from(lamp.intensity) * lambert * lamp.falloff(distance) * open
    };
    assert_like_the_reference(&dark, &corner(), (WIDTH, HEIGHT), shine);
}

#[test]
fn light_from_a_hemisphere_is_dimmed_on_plain_and_bumped_surfaces() {
    let mut open_sky = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    open_sky.ambient = [0.1; 3];
    open_sky.indirect.hemisphere = Hemisphere {
        sky: [0.8; 3],
        ground: [0.2; 3],
    };
    let light = |_: [f64; 3], normal: [f64; 3], open: f64| {
        (0.1 + 0.2 + 0.6 * (0.5 + 0.5 * normal[2])) * open
    };
    assert_like_the_reference(&open_sky, &corner(), (WIDTH, HEIGHT), light);
    let flat = NormalMap {
        image: Arc::new(Image::new(1, 1, vec![128, 128, 255, 255]).unwrap()),
        scale: 1.0,
        tangents: vec![[0.0; 4]; 4],
    };
    open_sky.instances = corner()
        .iter()
        .map(|face| face.instance(Some(flat.clone())))
        .collect();
    assert_like_the_reference(&open_sky, &corner(), (WIDTH, HEIGHT), light);
    open_sky.indirect.enabled = false;
    let ambient = |_: [f64; 3], _: [f64; 3], open: f64| 0.1 * open;
    assert_like_the_reference(&open_sky, &corner(), (WIDTH, HEIGHT), ambient);
}

#[test]
fn a_frame_depends_on_its_scene_alone() {
    let first = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    let mut second = scene(&corner(), camera([200.0, 90.0, 60.0], 5.0, -30.0));
    second.ssao.radius = 400.0;
    let before = render(&first);
    assert!(render(&second) != before);
    assert!(render(&first) == before);
    let mut later = first.clone();
    later.tick = 999;
    assert!(render(&later) == before);
}

#[test]
fn a_window_frame_is_the_screenshot() {
    let mut foggy = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    foggy.fog = Fog {
        density: 0.5,
        ..Fog::default()
    };
    let mut target = renderer().offscreen(WIDTH, HEIGHT).unwrap();
    for scene in [&foggy, &without(&foggy), &foggy] {
        renderer()
            .draw3(
                &mut target,
                scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )
            .unwrap();
        assert!(renderer().read_offscreen(&target).unwrap() == render(scene));
    }
}

#[test]
fn one_preload_builds_every_shader_for_scenes_with_and_without_indirect_light() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(64, 64).unwrap();
    let plain = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    let mut probed = plain.clone();
    probed.indirect.hemisphere.sky = [0.5; 3];
    let display = Display::default();
    let built = |target: &mut OffscreenSurface, scene: &Scene3| {
        renderer
            .draw3(target, scene, &scene.camera, ViewMode::Lit, &display, &[])
            .unwrap();
        target.cost().pipelines_created
    };
    assert_eq!(built(&mut target, &without(&plain)), 0);
    assert_eq!(built(&mut target, &without(&probed)), 0);
    renderer
        .preload_offscreen(&mut target, &plain, &display)
        .unwrap();
    assert_eq!(built(&mut target, &plain), 0);
    assert_eq!(built(&mut target, &probed), 0);
}

#[test]
fn the_shaders_are_built_once_when_first_needed() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(64, 64).unwrap();
    let scene = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    let mut built = |scene: &Scene3| {
        renderer
            .draw3(
                &mut target,
                scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )
            .unwrap();
        target.cost().pipelines_created
    };
    assert_eq!(built(&without(&scene)), 0);
    assert_eq!(built(&scene), 10);
    assert_eq!(built(&scene), 0);
}

#[test]
fn strength_zero_and_the_debug_views_ignore_it() {
    let scene = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    let off = without(&scene);
    let mut wide = off.clone();
    wide.ssao.radius = 900.0;
    assert!(render(&wide) == render(&off));
    assert!(render(&scene) != render(&off));
    for view_mode in [ViewMode::Unlit, ViewMode::Wireframe] {
        let on = draw(&scene, view_mode, (WIDTH, HEIGHT)).unwrap();
        assert!(on == draw(&off, view_mode, (WIDTH, HEIGHT)).unwrap());
    }
}

#[test]
fn odd_and_small_frames_agree_with_the_reference() {
    let scene = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    for size in [(16, 16), (17, 16), (16, 17), (101, 63)] {
        assert_like_the_reference(&scene, &corner(), size, ambient_only);
    }
}

#[test]
fn a_surface_without_a_normal_stays_open() {
    let mut broken = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    let mut mesh = (*broken.instances[0].mesh).clone();
    mesh.primitives[0].normals = vec![[0.0; 3]; 4];
    broken.instances[0].mesh = Arc::new(mesh);
    let image = render(&broken);
    let near_the_wall = image.pixel(WIDTH / 2, HEIGHT / 4);
    assert!(near_the_wall[0] > 0, "{near_the_wall:?}");
}

#[test]
fn bad_values_are_errors() {
    let mut scene = scene(&corner(), camera([0.0, 0.0, 170.0], -25.0, 12.0));
    scene.ssao.strength = 4.5;
    let error = draw(&scene, ViewMode::Lit, (WIDTH, HEIGHT)).unwrap_err();
    assert!(error.contains("strength"), "{error}");
    scene.ssao = Ssao {
        strength: 0.0,
        radius: 0.0,
    };
    let error = draw(&scene, ViewMode::Lit, (WIDTH, HEIGHT)).unwrap_err();
    assert!(error.contains("radius"), "{error}");
}
