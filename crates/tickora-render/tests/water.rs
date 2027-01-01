use std::sync::{Arc, OnceLock};

use tickora_render::{
    AdapterChoice, Display, FrameCost, Image, Material, Mesh, MeshInstance, PerspectiveCamera,
    PointLight, Primitive, Renderer, Rotator, Scene3, ViewMode, Water,
};

const SIDE: u32 = 200;

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn sheet(material: &str, corners: [[f32; 3]; 4], normal: [f32; 3]) -> MeshInstance {
    let mesh = Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            positions: corners.to_vec(),
            normals: vec![normal; 4],
            uvs: vec![[0.0; 2]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

fn floor(depth: f32) -> MeshInstance {
    let corners = [
        [-600.0, -600.0, -depth],
        [600.0, -600.0, -depth],
        [600.0, 600.0, -depth],
        [-600.0, 600.0, -depth],
    ];
    sheet("bright", corners, [0.0, 0.0, 1.0])
}

fn wall(material: &str, low: f32, high: f32) -> MeshInstance {
    let corners = [
        [400.0, -600.0, low],
        [400.0, 600.0, low],
        [400.0, 600.0, high],
        [400.0, -600.0, high],
    ];
    sheet(material, corners, [-1.0, 0.0, 0.0])
}

fn pool() -> Water {
    Water {
        middle: [0.0; 3],
        yaw: 0.0,
        half: [600.0; 2],
        deep: 1_000.0,
        color: [0.02, 0.05, 0.04],
        clear_to: 200.0,
        waves: 0.0,
        reflects: true,
    }
}

fn scene(height: f64, pitch: f64, instances: Vec<MeshInstance>, waters: Vec<Water>) -> Scene3 {
    let rotation = Rotator::new(pitch, 0.0, 0.0);
    let camera = PerspectiveCamera::new([0.0, 0.0, height], rotation, 70.0).unwrap();
    let glowing = |color: [f32; 3]| Material {
        color: [0.0; 3],
        ..Material::MATTE.glowing(color)
    };
    let mut scene = Scene3 {
        instances,
        waters,
        ..Scene3::new(camera)
    };
    scene
        .materials
        .insert("bright".to_string(), glowing([0.5; 3]));
    scene
        .materials
        .insert("red".to_string(), glowing([0.9, 0.0, 0.0]));
    scene
}

fn shown(scene: &Scene3, display: &Display) -> (Image, FrameCost) {
    let mut target = renderer().offscreen(SIDE, SIDE).unwrap();
    let (camera, mode) = (&scene.camera, ViewMode::Lit);
    renderer()
        .draw3(&mut target, scene, camera, mode, display, &[])
        .unwrap();
    let image = renderer().read_offscreen(&target).unwrap();
    (image, target.cost())
}

fn middle(scene: &Scene3) -> [i32; 3] {
    let (image, _) = shown(scene, &Display::default());
    let at = ((SIDE / 2 * SIDE + SIDE / 2) * 4) as usize;
    [0, 1, 2].map(|part| i32::from(image.pixels[at + part]))
}

#[test]
fn a_bed_grows_darker_with_depth_and_red_goes_first() {
    let bed =
        |depth: f32, waters: Vec<Water>| middle(&scene(150.0, -89.0, vec![floor(depth)], waters));
    let dry = bed(50.0, Vec::new());
    let shallow = bed(20.0, vec![pool()]);
    let deep = bed(90.0, vec![pool()]);
    let bottomless = bed(900.0, vec![pool()]);
    assert!(dry[1] > shallow[1] && shallow[1] > deep[1] && deep[1] > bottomless[1]);
    assert!(deep[0] < deep[1]);
    assert!(bottomless[1] < 20, "{bottomless:?}");
}

#[test]
fn water_shows_the_wall_behind_it_upside_down_when_mirrors_are_on() {
    let looked = |mirrors: bool| {
        let scene = scene(
            40.0,
            -12.0,
            vec![floor(900.0), wall("red", 0.0, 300.0)],
            vec![pool()],
        );
        let display = Display {
            mirrors,
            ..Display::default()
        };
        let (image, cost) = shown(&scene, &display);
        let at = ((SIDE / 2 * SIDE + SIDE / 2) * 4) as usize;
        (image.pixels[at], cost.mirrors)
    };
    let (red, mirrors) = looked(true);
    assert_eq!(mirrors, 1);
    let (dull, none) = looked(false);
    assert_eq!(none, 0);
    assert!(red > dull + 20, "{red} {dull}");
}

#[test]
fn under_water_what_is_far_is_lost_and_a_lamp_lights_the_murk() {
    let near_and_far = |clear_to: f64| {
        let water = Water { clear_to, ..pool() };
        middle(&scene(
            -100.0,
            0.0,
            vec![wall("bright", -300.0, 300.0)],
            vec![water],
        ))
    };
    let (clear, murky) = (near_and_far(4_000.0), near_and_far(150.0));
    assert!(clear[1] > murky[1] + 60, "{clear:?} {murky:?}");
    let clear = Water {
        clear_to: 700.0,
        ..pool()
    };
    let black = wall("red", -300.0, 300.0);
    let mut dark = scene(-100.0, 0.0, vec![black], vec![clear]);
    let unlit = middle(&dark);
    dark.lights.push(PointLight {
        location: [0.0, 60.0, -100.0],
        color: [1.0; 3],
        intensity: 8.0,
        attenuation_radius: 500.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
    });
    assert!(middle(&dark)[1] > unlit[1] + 15);
}

#[test]
fn a_diver_sees_a_wall_four_metres_off_and_lit_murk_darkens_with_distance() {
    let seen = |instances: Vec<MeshInstance>| {
        let water = Water {
            clear_to: 700.0,
            ..pool()
        };
        let mut scene = scene(-100.0, 0.0, instances, vec![water]);
        scene.ambient = [1.0; 3];
        middle(&scene)[1]
    };
    let bright = seen(vec![wall("bright", -300.0, 300.0)]);
    let black = seen(vec![wall("red", -300.0, 300.0)]);
    let nothing = seen(Vec::new());
    assert!(bright > black + 40, "{bright} {black}");
    assert!(nothing < black, "{nothing} {black}");
}

#[test]
fn waves_move_with_the_clock_and_still_water_does_not() {
    let moves = |waves: f64| {
        let at = |tick: u64| {
            let water = Water { waves, ..pool() };
            let mut scene = scene(
                60.0,
                -25.0,
                vec![floor(60.0), wall("red", 0.0, 300.0)],
                vec![water],
            );
            scene.tick = tick;
            shown(&scene, &Display::default()).0.pixels
        };
        at(10) != at(40)
    };
    assert!(moves(1.0));
    assert!(!moves(0.0));
}

#[test]
fn a_scene_without_water_and_one_with_its_water_out_of_sight_cost_nothing_more() {
    let behind = Water {
        middle: [-2_000.0, 0.0, 0.0],
        ..pool()
    };
    let with = scene(60.0, 0.0, vec![wall("red", 0.0, 300.0)], vec![behind]);
    let without = scene(60.0, 0.0, vec![wall("red", 0.0, 300.0)], Vec::new());
    let display = Display::default();
    let (one, cost) = shown(&with, &display);
    let (other, _) = shown(&without, &display);
    assert_eq!(one.pixels, other.pixels);
    assert_eq!(cost.mirrors, 0);
}

#[test]
fn a_lamp_shines_on_still_water_and_does_not_blind() {
    let dark = scene(100.0, -45.0, Vec::new(), vec![pool()]);
    let mut lit = dark.clone();
    lit.lights.push(PointLight {
        location: [200.0, 0.0, 100.0],
        color: [1.0; 3],
        intensity: 2.0,
        attenuation_radius: 800.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
    });
    let [dark, lit] = [&dark, &lit].map(|scene| middle(scene)[0]);
    assert!(lit > dark + 40, "the lamp is not seen in it: {dark}, {lit}");
    assert!(lit < 215, "the lamp blinds: {lit}");
}
