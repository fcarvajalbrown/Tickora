use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use tickora_render::tone::{encode_as, tone_map};
use tickora_render::{
    AdapterChoice, Display, Encode, Fog, Grade, GradeTable, Image, Mesh, MeshInstance,
    PerspectiveCamera, PointLight, Renderer, Rotator, Scene3, ViewMode, mixed,
};

const SIZE: (u32, u32) = (160, 90);
const EXPOSURE: f32 = 0.75;
const WHITE_POINT: f32 = 1.137;
const TABLE_KB: u32 = 256;
const WALL_SCALE: f64 = 20.0;
const FLAME: Grade = Grade {
    shadows: [0.004, -0.01, 0.006],
    middle: [0.95, 1.05, 1.1],
    lights: [0.95, 0.9, 0.8],
    contrast: 1.12,
    around: 0.15,
    saturation: 0.9,
};

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| {
        let choice = AdapterChoice::from_env().unwrap();
        Renderer::new(choice).unwrap_or_else(|e| panic!("no adapter for render tests: {e}"))
    })
}

fn wall(colour: [f32; 3]) -> MeshInstance {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/gen/render_fixtures/meshes/cube.glb");
    let cube = Arc::new(Mesh::load(&path).unwrap());
    let mut wall = MeshInstance::new(cube, [400.0 + 50.0 * WALL_SCALE, 0.0, -900.0]);
    wall.scale = WALL_SCALE;
    wall.color = Some([colour[0], colour[1], colour[2], 1.0]);
    wall
}

fn evenly_lit(colour: [f32; 3]) -> Scene3 {
    let camera = PerspectiveCamera::new([0.0, 0.0, 50.0], Rotator::default(), 90.0).unwrap();
    let mut scene = Scene3::new(camera);
    scene.ambient = [1.0; 3];
    scene.exposure = EXPOSURE;
    scene.white_point = WHITE_POINT;
    scene.instances.push(wall(colour));
    scene
}

fn lamp_lit(encode: Encode) -> Scene3 {
    let mut scene = evenly_lit([0.5, 0.45, 0.4]);
    scene.ambient = [0.004, 0.003, 0.005];
    scene.post.encode = encode;
    scene.fog = Fog {
        density: 0.2,
        end: 900.0,
        color: [0.01, 0.02, 0.03],
        ..Fog::default()
    };
    scene.lights.push(PointLight {
        location: [300.0, -60.0, 60.0],
        color: [1.0, 0.7, 0.4],
        intensity: 6.0,
        attenuation_radius: 500.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in: None,
    });
    scene
}

fn with(mut scene: Scene3, table: GradeTable) -> Scene3 {
    scene.effects.grade = Some(Arc::new(table));
    scene
}

fn render_at(scene: &Scene3, view_mode: ViewMode, gamma: f32) -> Image {
    let display = Display {
        gamma,
        ..Display::default()
    };
    renderer()
        .render3(scene, &scene.camera, view_mode, &display, SIZE.0, SIZE.1)
        .unwrap()
        .0
}

fn render(scene: &Scene3) -> Image {
    render_at(scene, ViewMode::Lit, Display::default().gamma)
}

fn furthest(one: &Image, other: &Image) -> u8 {
    let pairs = one.pixels.iter().zip(&other.pixels);
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

#[test]
fn a_neutral_grade_changes_no_pixel_by_more_than_one() {
    for encode in [Encode::Srgb, Encode::Power] {
        for gamma in [1.8, 2.2, 2.6] {
            let plain = lamp_lit(encode);
            let mut dressed = plain.clone();
            dressed.post.saturation = 0.95;
            dressed.post.vignette = 0.5;
            dressed.post.cool_shadows = 1.0;
            dressed.post.grain = 0.08;
            dressed.post.bloom.strength = 2.0;
            for scene in [plain, dressed] {
                let before = render_at(&scene, ViewMode::Lit, gamma);
                let after = render_at(&with(scene, GradeTable::neutral()), ViewMode::Lit, gamma);
                assert!(furthest(&before, &after) <= 1, "{encode:?} {gamma}");
            }
        }
    }
}

#[test]
fn every_graded_colour_is_the_one_of_the_formula() {
    let levels = [0.0, 0.002, 0.01, 0.04, 0.12, 0.3, 0.7, 1.1];
    for encode in [Encode::Srgb, Encode::Power] {
        let table = Arc::new(FLAME.table().unwrap());
        for index in 0..levels.len() * 6 {
            let level = |step: usize| levels[(index * step + index / 8) % levels.len()];
            let colour = [level(1), level(3), level(5)];
            let mut scene = evenly_lit(colour);
            scene.post.encode = encode;
            scene.effects.grade = Some(table.clone());
            let image = render(&scene);
            let shown = colour.map(|light| {
                let toned = tone_map(
                    f64::from(light),
                    f64::from(EXPOSURE),
                    f64::from(WHITE_POINT),
                );
                encode_as(toned, encode, 2.2)
            });
            let wanted = FLAME.graded(shown);
            let beside_a_clamp = wanted.iter().any(|value| !(0.03..=0.97).contains(value));
            let most = if beside_a_clamp { 3.0 } else { 1.0 };
            let seen = image.pixel(SIZE.0 / 2, SIZE.1 / 2);
            for (seen, wanted) in seen.into_iter().zip(wanted) {
                let apart = (f64::from(seen) - wanted * 255.0).abs();
                assert!(
                    apart <= most,
                    "{encode:?} {colour:?}: {seen} {}",
                    wanted * 255.0
                );
            }
        }
    }
}

#[test]
fn black_stays_black_and_the_tick_changes_nothing() {
    let table = FLAME.table().unwrap();
    let dark = with(evenly_lit([0.0; 3]), table.clone());
    assert!(
        render(&dark)
            .pixels
            .chunks(4)
            .all(|pixel| pixel[..3] == [0; 3])
    );
    let mut scene = with(lamp_lit(Encode::Srgb), table);
    let first = render(&scene);
    scene.tick = 77;
    assert_eq!(render(&scene).pixel_hash(), first.pixel_hash());
}

#[test]
fn another_table_takes_the_place_of_the_one_before_and_no_grade_is_as_ever() {
    let plain = lamp_lit(Encode::Srgb);
    let flame = FLAME.table().unwrap();
    let before = render(&plain);
    let graded = render(&with(plain.clone(), flame.clone()));
    assert!(furthest(&before, &graded) > 5);
    let half = mixed(&[(&GradeTable::neutral(), 0.5), (&flame, 0.5)]);
    let between = render(&with(plain.clone(), half));
    for ((from, to), seen) in before
        .pixels
        .iter()
        .zip(&graded.pixels)
        .zip(&between.pixels)
    {
        let middle = (f32::from(*from) + f32::from(*to)) / 2.0;
        assert!(
            (f32::from(*seen) - middle).abs() <= 1.5,
            "{from} {seen} {to}"
        );
    }
    assert_eq!(
        render(&with(plain.clone(), flame)).pixel_hash(),
        graded.pixel_hash()
    );
    assert_eq!(render(&plain).pixel_hash(), before.pixel_hash());
}

#[test]
fn only_the_lit_view_is_graded() {
    let plain = lamp_lit(Encode::Srgb);
    let graded = with(plain.clone(), FLAME.table().unwrap());
    let gamma = Display::default().gamma;
    for view_mode in [ViewMode::Unlit, ViewMode::Wireframe] {
        assert_eq!(
            render_at(&graded, view_mode, gamma).pixel_hash(),
            render_at(&plain, view_mode, gamma).pixel_hash()
        );
    }
}

#[test]
fn a_table_is_sent_once_and_the_way_to_draw_it_is_built_once() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(SIZE.0, SIZE.1).unwrap();
    let mut cost_of = |scene: &Scene3| {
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
        target.cost()
    };
    let mut plain = lamp_lit(Encode::Srgb);
    plain.post.saturation = 0.9;
    cost_of(&plain);
    let settled = cost_of(&plain);
    let graded = with(plain, FLAME.table().unwrap());
    let first = cost_of(&graded);
    assert_eq!(first.pipelines_created, 1);
    assert!(first.uploaded_kb >= TABLE_KB);
    let second = cost_of(&graded);
    assert_eq!(second.pipelines_created, 0);
    assert_eq!(second.allocations, settled.allocations);
    assert!(second.uploaded_kb < TABLE_KB && settled.uploaded_kb < TABLE_KB);
}
