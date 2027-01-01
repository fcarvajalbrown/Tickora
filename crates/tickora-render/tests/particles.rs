use std::sync::{Arc, OnceLock};

use tickora_render::{
    AdapterChoice, Display, Emitter, Fog, Image, Mesh, MeshInstance, ParticleCount,
    PerspectiveCamera, Primitive, Renderer, Rotator, Scene3, SpotLight, Timing, ViewMode,
};

const SIDE: u32 = 200;
const AWAY_CM: f64 = 300.0;
const LAMP_HEIGHT_CM: f64 = 200.0;
const CONE: f64 = 40.0;

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn plate(corners: [[f32; 3]; 4], normal: [f32; 3]) -> MeshInstance {
    let mesh = Mesh {
        name: "plate".to_string(),
        primitives: vec![Primitive {
            material: "plate".to_string(),
            base_color: [1.0; 4],
            positions: corners.to_vec(),
            normals: vec![normal; 4],
            uvs: vec![[0.0; 2]; 4],
            indices: vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

fn wall(x: f32) -> MeshInstance {
    let corner = |y: f32, z: f32| [x, y, z];
    plate(
        [
            corner(-900.0, -900.0),
            corner(900.0, -900.0),
            corner(900.0, 900.0),
            corner(-900.0, 900.0),
        ],
        [-1.0, 0.0, 0.0],
    )
}

fn shelf() -> MeshInstance {
    let corner = |x: f32, y: f32| [x, y, 100.0];
    plate(
        [
            corner(250.0, -80.0),
            corner(350.0, -80.0),
            corner(350.0, 0.0),
            corner(250.0, 0.0),
        ],
        [0.0, 0.0, 1.0],
    )
}

fn dark() -> Scene3 {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
    Scene3 {
        background: [0, 0, 0, 255],
        ..Scene3::new(camera)
    }
}

fn dust() -> Emitter {
    Emitter {
        at: [AWAY_CM, 0.0, 0.0],
        size: [20.0, 500.0, 380.0],
        amount: 512,
        width: [4.0; 2],
        ..Emitter::default()
    }
}

fn smoke(x: f64, color: [f32; 3]) -> Emitter {
    Emitter {
        at: [x, 0.0, 0.0],
        size: [5.0, 60.0, 60.0],
        amount: 200,
        width: [60.0; 2],
        color: [color; 2],
        glow: [1.0; 2],
        catches_light: false,
        hides: 1.0,
        ..Emitter::default()
    }
}

fn lit() -> Scene3 {
    let mut spot = SpotLight::new(
        [AWAY_CM, 0.0, LAMP_HEIGHT_CM],
        Rotator::new(-90.0, 0.0, 0.0),
    );
    spot.fov = CONE;
    spot.intensity = 6.0;
    spot.attenuation_radius = 900.0;
    spot.cast_shadows = true;
    Scene3 {
        spots: vec![spot],
        emitters: vec![dust()],
        ..dark()
    }
}

fn drawn(scene: &Scene3, particles: ParticleCount) -> Image {
    let display = Display {
        particles,
        ..Display::default()
    };
    renderer()
        .render3(scene, &scene.camera, ViewMode::Lit, &display, SIDE, SIDE)
        .unwrap()
        .0
}

fn draw(scene: &Scene3) -> Image {
    drawn(scene, ParticleCount::All)
}

fn without(scene: &Scene3) -> Image {
    draw(&Scene3 {
        emitters: Vec::new(),
        waters: Vec::new(),
        ..scene.clone()
    })
}

fn pixel(image: &Image, x: u32, y: u32) -> [i32; 3] {
    let at = ((y * image.width + x) * 4) as usize;
    [0, 1, 2].map(|part| i32::from(image.pixels[at + part]))
}

fn brightness(image: &Image, is_counted: impl Fn(f64, f64) -> bool) -> i64 {
    let mut sum = 0;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let beside = (f64::from(x) + 0.5) / f64::from(SIDE) * 2.0 - 1.0;
            let above = 1.0 - (f64::from(y) + 0.5) / f64::from(SIDE) * 2.0;
            if is_counted(beside * AWAY_CM, above * AWAY_CM) {
                sum += pixel(image, x, y)
                    .iter()
                    .map(|it| i64::from(*it))
                    .sum::<i64>();
            }
        }
    }
    sum
}

fn farthest_apart(one: &Image, other: &Image) -> i32 {
    let pairs = one.pixels.iter().zip(&other.pixels);
    pairs
        .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
        .max()
        .unwrap()
}

#[test]
fn dust_is_seen_in_the_beam_of_a_lamp_and_nowhere_else() {
    let image = draw(&lit());
    let half_width = |z: f64| (LAMP_HEIGHT_CM - z).max(0.0) * (CONE / 2.0).to_radians().tan();
    let beside = 12.0;
    let outside = brightness(&image, |y, z| y.abs() > half_width(z) * 1.05 + beside);
    let inside = brightness(&image, |y, z| y.abs() <= half_width(z));
    assert_eq!(outside, 0, "{inside} inside");
    assert!(inside > 20_000, "{inside}");
    let unlit = Scene3 {
        spots: Vec::new(),
        ..lit()
    };
    assert_eq!(brightness(&draw(&unlit), |_, _| true), 0);
}

#[test]
fn dust_behind_a_shelf_lies_in_its_shadow() {
    let mut scene = lit();
    scene.instances = vec![shelf()];
    let image = draw(&scene);
    let left = brightness(&image, |y, z| (-30.0..-5.0).contains(&y) && z < 60.0);
    let right = brightness(&image, |y, z| (5.0..30.0).contains(&y) && z < 60.0);
    assert!(right > 2_000 && left * 20 < right, "{left} and {right}");
}

#[test]
fn the_same_moment_and_seed_give_the_same_picture_and_another_seed_does_not() {
    let scene = lit();
    let first = draw(&scene);
    assert!(first == draw(&scene));
    let mut other = scene.clone();
    other.emitters[0].seed = 1;
    assert!(first != draw(&other));
    let mut later = scene;
    later.emitters[0].wind = [0.0, 0.0, 20.0];
    later.emitters[0].timing.now = 1.0;
    assert!(first != draw(&later));
}

#[test]
fn half_of_the_particles_give_about_half_of_the_light() {
    let scene = lit();
    let sum = |count| brightness(&drawn(&scene, count), |_, _| true) as f64;
    let share = sum(ParticleCount::Half) / sum(ParticleCount::All);
    assert!((0.35..0.7).contains(&share), "{share}");
}

#[test]
fn smoke_hides_a_wall_behind_it_and_a_wall_hides_smoke_behind_it() {
    let scene = |x: f64| Scene3 {
        ambient: [1.0; 3],
        instances: vec![wall(400.0)],
        emitters: vec![smoke(x, [0.0; 3])],
        ..dark()
    };
    let bare = without(&scene(300.0));
    let middle = |image: &Image| pixel(image, SIDE / 2, SIDE / 2)[0];
    let covered = middle(&draw(&scene(300.0)));
    assert!(covered * 3 < middle(&bare), "{covered}");
    assert!(draw(&scene(500.0)) == bare);
}

#[test]
fn the_nearer_smoke_lies_over_the_farther_one_in_either_order() {
    let near = smoke(200.0, [1.0, 0.0, 0.0]);
    let far = smoke(300.0, [0.0, 0.0, 1.0]);
    for emitters in [vec![near.clone(), far.clone()], vec![far, near]] {
        let image = draw(&Scene3 { emitters, ..dark() });
        let [red, _, blue] = pixel(&image, SIDE / 2, SIDE / 2);
        assert!(red > 100 && blue * 4 < red, "{red} {blue}");
    }
}

#[test]
fn fog_swallows_what_is_far_in_it() {
    let scene = Scene3 {
        emitters: vec![smoke(600.0, [1.0; 3])],
        fog: Fog {
            density: 1.0,
            start: 0.0,
            end: 400.0,
            color: [0.2; 3],
            ..Fog::default()
        },
        ..dark()
    };
    let apart = farthest_apart(&draw(&scene), &without(&scene));
    assert!(apart <= 2, "{apart}");
    let clear = Scene3 {
        fog: Fog::default(),
        ..scene
    };
    assert!(farthest_apart(&draw(&clear), &without(&clear)) > 60);
}

#[test]
fn a_soft_one_fades_before_a_wall_instead_of_being_cut() {
    let mut scene = Scene3 {
        instances: vec![wall(400.0)],
        emitters: vec![Emitter {
            amount: 6,
            ..smoke(395.0, [1.0; 3])
        }],
        ..dark()
    };
    let hard = brightness(&draw(&scene), |_, _| true);
    scene.emitters[0].soft = 500.0;
    let soft = brightness(&draw(&scene), |_, _| true);
    assert!(hard > 50_000 && soft * 3 < hard, "{soft} and {hard}");
}

#[test]
fn an_emitter_that_is_off_costs_nothing_and_changes_nothing() {
    let mut scene = lit();
    scene.emitters[0].timing = Timing {
        now: 5.0,
        runs: Vec::new(),
        bursts: Vec::new(),
    };
    assert!(draw(&scene) == without(&scene));
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let mut cost = |scene: &Scene3| {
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
        target.cost().particles
    };
    assert_eq!(cost(&scene), 0);
    assert_eq!(cost(&lit()), 512);
}
