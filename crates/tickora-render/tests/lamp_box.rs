use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use tickora_render::{
    AdapterChoice, Display, Hemisphere, Image, Indirect, LampBox, Mesh, MeshInstance,
    PerspectiveCamera, PointLight, Renderer, Rotator, Scene3, SpotLight, Ssao, ViewMode,
};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;
const EYE: [f64; 3] = [0.0, 0.0, 50.0];
const WALL_SCALE: f64 = 20.0;
const WALL_FACE: f64 = 400.0;
const LAMP: [f64; 3] = [200.0, 0.0, 50.0];

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| {
        let choice = AdapterChoice::from_env().unwrap();
        Renderer::new(choice).unwrap_or_else(|e| panic!("no adapter for render tests: {e}"))
    })
}

fn cube(at: [f64; 3], scale: f64) -> MeshInstance {
    static CUBE: OnceLock<Arc<Mesh>> = OnceLock::new();
    let cube = CUBE.get_or_init(|| {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/gen/render_fixtures/meshes/cube.glb");
        Arc::new(Mesh::load(&path).unwrap())
    });
    let mut placed = MeshInstance::new(cube.clone(), at);
    placed.scale = scale;
    placed.color = Some([0.6, 0.6, 0.6, 1.0]);
    placed
}

fn wall() -> MeshInstance {
    cube([WALL_FACE + 50.0 * WALL_SCALE, 0.0, -900.0], WALL_SCALE)
}

fn scene() -> Scene3 {
    Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.02; 3],
        instances: vec![wall()],
        ..Scene3::new(PerspectiveCamera::new(EYE, Rotator::default(), 90.0).unwrap())
    }
}

fn bulb(kept_in: Option<LampBox>) -> PointLight {
    PointLight {
        location: LAMP,
        color: [1.0; 3],
        intensity: 6.0,
        attenuation_radius: 900.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
        kept_in,
    }
}

fn beam(kept_in: Option<LampBox>) -> SpotLight {
    SpotLight {
        intensity: 6.0,
        attenuation_radius: 900.0,
        fov: 120.0,
        cast_shadows: true,
        haze: 0.5,
        kept_in,
        ..SpotLight::new([100.0, 0.0, 50.0], Rotator::default())
    }
}

fn left_half(fade: f64) -> LampBox {
    LampBox {
        fade,
        ..LampBox::between([-100.0, -800.0, -800.0], [700.0, 0.0, 900.0])
    }
}

fn everything() -> LampBox {
    LampBox::new([0.0; 3], [9_000.0; 3])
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

fn farthest(one: &Image, other: &Image) -> u8 {
    let pairs = one.pixels.iter().zip(&other.pixels);
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

fn lit(lights: Vec<PointLight>, spots: Vec<SpotLight>) -> Scene3 {
    Scene3 {
        lights,
        spots,
        ..scene()
    }
}

#[test]
fn a_box_round_everything_changes_no_pixel() {
    let plain = render(&lit(vec![bulb(None)], vec![beam(None)]));
    let boxed = render(&lit(
        vec![bulb(Some(everything()))],
        vec![beam(Some(everything()))],
    ));
    assert!(farthest(&plain, &boxed) <= 1);
}

#[test]
fn light_and_its_glow_in_the_air_end_at_the_side_of_the_box() {
    let dark = render(&lit(Vec::new(), Vec::new()));
    for (lights, spots) in [
        (vec![bulb(Some(left_half(0.0)))], Vec::new()),
        (Vec::new(), vec![beam(Some(left_half(0.0)))]),
    ] {
        let half = render(&lit(lights, spots));
        for y in 0..HEIGHT {
            for x in WIDTH / 2 + 1..WIDTH {
                assert_eq!(half.pixel(x, y), dark.pixel(x, y), "{x} {y}");
            }
        }
        let middle = half.pixel(WIDTH / 2 - 4, HEIGHT / 2)[0];
        assert!(middle > dark.pixel(WIDTH / 2 - 4, HEIGHT / 2)[0] + 40);
    }
}

#[test]
fn a_soft_side_grows_dark_step_by_step() {
    let soft = render(&lit(vec![bulb(Some(left_half(200.0)))], Vec::new()));
    let plain = render(&lit(vec![bulb(None)], Vec::new()));
    let along: Vec<u8> = (WIDTH / 4..WIDTH / 2)
        .map(|x| soft.pixel(x, HEIGHT / 2)[0])
        .collect();
    let biggest = along.windows(2).map(|two| two[0].abs_diff(two[1])).max();
    assert!(biggest < Some(20), "{along:?}");
    let before_the_fade = WIDTH / 2 - 42;
    let [one, other] = [&soft, &plain].map(|it| it.pixel(before_the_fade, HEIGHT / 2)[0]);
    assert!(one.abs_diff(other) <= 1, "{one} {other}");
}

#[test]
fn a_box_out_of_view_leaves_its_lamp_out() {
    let behind = LampBox::new([-500.0, 0.0, 50.0], [200.0; 3]);
    let nothing = render(&lit(Vec::new(), Vec::new()));
    let unseen = render(&lit(vec![bulb(Some(behind))], vec![beam(Some(behind))]));
    assert_eq!(unseen.pixels, nothing.pixels);
}

#[test]
fn a_boxed_lamp_changes_nothing_of_the_lamp_beside_it() {
    let behind = LampBox::new([-500.0, 0.0, 50.0], [200.0; 3]);
    let alone = render(&lit(vec![bulb(None)], vec![beam(None)]));
    let both = render(&lit(
        vec![bulb(Some(behind)), bulb(None)],
        vec![beam(Some(behind)), beam(None)],
    ));
    assert!(farthest(&both, &alone) <= 1);
}

#[test]
fn only_what_touches_the_box_or_the_way_to_it_is_drawn_into_the_shadow_map() {
    let mut scene = lit(Vec::new(), vec![beam(Some(left_half(20.0)))]);
    scene.instances.extend([
        cube([300.0, -100.0, 0.0], 0.4),
        cube([300.0, 150.0, 0.0], 0.4),
    ]);
    let casters = |scene: &Scene3| {
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut target = renderer.offscreen(WIDTH, HEIGHT).unwrap();
        let display = Display::default();
        renderer
            .draw3(
                &mut target,
                scene,
                &scene.camera,
                ViewMode::Lit,
                &display,
                &[],
            )
            .unwrap();
        target.cost().shadow_triangles
    };
    let boxed = casters(&scene);
    scene.spots = vec![beam(None)];
    assert_eq!(casters(&scene), boxed + 12);
    scene.spots = vec![beam(Some(LampBox::new([-500.0, 0.0, 50.0], [200.0; 3])))];
    assert_eq!(casters(&scene), 0);
}

#[test]
fn the_box_holds_with_contact_shadows_and_bounced_light() {
    let with = |lights| {
        let mut scene = lit(lights, Vec::new());
        scene.ssao = Ssao {
            strength: 1.0,
            ..Ssao::default()
        };
        scene.indirect = Indirect {
            enabled: true,
            hemisphere: Hemisphere {
                sky: [0.05; 3],
                ground: [0.05; 3],
            },
            ..Indirect::default()
        };
        render(&scene)
    };
    let dark = with(Vec::new());
    let half = with(vec![bulb(Some(left_half(0.0)))]);
    for x in WIDTH / 2 + 1..WIDTH {
        assert_eq!(half.pixel(x, HEIGHT / 2), dark.pixel(x, HEIGHT / 2), "{x}");
    }
}

#[test]
fn a_box_with_bad_numbers_is_refused() {
    let flat = LampBox::new(LAMP, [100.0, 0.0, 100.0]);
    let scene = lit(vec![bulb(Some(flat))], Vec::new());
    let said = scene.check(&Display::default()).unwrap_err();
    assert_eq!(said, "lamp box size must be finite and above 0");
}

fn pipelines_after(ahead: &Scene3, pictures: &[Scene3]) -> Vec<u32> {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(WIDTH, HEIGHT).unwrap();
    let display = Display::default();
    renderer
        .preload_offscreen(&mut target, ahead, &display)
        .unwrap();
    let mut built = |scene: &Scene3| {
        let camera = &scene.camera;
        renderer
            .draw3(&mut target, scene, camera, ViewMode::Lit, &display, &[])
            .unwrap();
        target.cost().pipelines_created
    };
    pictures.iter().map(&mut built).collect()
}

#[test]
fn a_box_met_after_the_first_picture_finds_its_pipelines_built() {
    let foggy = |mut scene: Scene3| {
        scene.fog.density = 1.0;
        scene.fog.start = 0.0;
        scene.fog.end = 1_000.0;
        scene
    };
    let behind = LampBox::new([-500.0, 0.0, 50.0], [200.0; 3]);
    let dark = lit(Vec::new(), Vec::new());
    let boxed = lit(
        vec![bulb(Some(everything()))],
        vec![beam(Some(everything()))],
    );
    let out_of_view = lit(vec![bulb(Some(behind))], vec![beam(Some(behind))]);
    let mut with_corners = foggy(boxed.clone());
    with_corners.ssao = Ssao {
        strength: 1.0,
        ..Ssao::default()
    };
    let shadowed = lit(Vec::new(), vec![beam(None)]);
    let mut announced = shadowed.clone();
    announced.lamp_boxes_ahead = true;
    let mut before_a_level = shadowed.clone();
    before_a_level.levels_ahead = vec![with_corners.needs()];
    let met = [dark.clone(), boxed.clone(), foggy(boxed.clone())];
    assert_eq!(pipelines_after(&out_of_view, &met), [0; 3]);
    assert_eq!(pipelines_after(&announced, &met), [0; 3]);
    let there = [dark.clone(), with_corners];
    assert_eq!(pipelines_after(&before_a_level, &there), [0; 2]);
    assert!(pipelines_after(&shadowed, &[boxed])[0] > 0);
}

#[test]
fn a_level_ahead_with_another_shadow_bias_finds_its_pipeline_built() {
    let mut steep = beam(None);
    steep.shadow_slope_bias_mul = 3.0;
    let there = lit(Vec::new(), vec![steep]);
    let mut here = lit(Vec::new(), vec![beam(None)]);
    assert!(pipelines_after(&here, std::slice::from_ref(&there))[0] > 0);
    here.levels_ahead = vec![there.needs()];
    assert_eq!(pipelines_after(&here, &[there]), [0]);
}

#[test]
fn too_many_lamps_are_refused_wherever_their_boxes_are() {
    let behind = LampBox::new([-500.0, 0.0, 50.0], [200.0; 3]);
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(WIDTH, HEIGHT).unwrap();
    let mut refused = |lamps: usize| {
        let scene = lit(vec![bulb(Some(behind)); lamps], Vec::new());
        let (camera, display) = (&scene.camera, Display::default());
        let drawn = renderer.draw3(&mut target, &scene, camera, ViewMode::Lit, &display, &[]);
        drawn.err()
    };
    assert_eq!(refused(16), None);
    let said = refused(17).unwrap();
    assert_eq!(said, "17 point lights; at most 16 per frame");
}
