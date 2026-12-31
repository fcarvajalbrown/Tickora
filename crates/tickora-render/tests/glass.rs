use std::sync::{Arc, OnceLock};

use tickora_render::surface::{mirrored, reflectance};
use tickora_render::{
    AdapterChoice, Display, Emitter, Fog, Image, Material, Mesh, MeshInstance, PerspectiveCamera,
    PointLight, Primitive, Renderer, Rotator, Scene3, Shading, SpotLight, ViewMode,
};

const SIDE: u32 = 200;
const MIDDLE: (u32, u32) = (SIDE / 2, SIDE / 2);
const WALL_CM: f64 = 400.0;

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn sheet(material: &str, half: f32, ahead: f64, yaw: f64) -> MeshInstance {
    let corner = |y: f32, z: f32| [0.0, y * half, z * half];
    let mesh = Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            positions: vec![
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    let mut placed = MeshInstance::new(Arc::new(mesh), [ahead, 0.0, 0.0]);
    placed.rotation = Rotator::new(0.0, yaw, 0.0);
    placed
}

fn ball(material: &str, radius: f32, ahead: f64) -> MeshInstance {
    let (around, down) = (48_u32, 24_u32);
    let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for row in 0..=down {
        for column in 0..=around {
            let turn = std::f32::consts::TAU * column as f32 / around as f32;
            let tilt = std::f32::consts::PI * row as f32 / down as f32;
            let out = [tilt.sin() * turn.cos(), tilt.sin() * turn.sin(), tilt.cos()];
            normals.push(out);
            positions.push(out.map(|part| part * radius));
        }
    }
    for row in 0..down {
        for column in 0..around {
            let first = row * (around + 1) + column;
            let below = first + around + 1;
            indices.extend([first, below, first + 1, first + 1, below, below + 1]);
        }
    }
    let mesh = Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            uvs: vec![[0.0; 2]; positions.len()],
            positions,
            normals,
            indices,
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    MeshInstance::new(Arc::new(mesh), [ahead, 0.0, 0.0])
}

fn room(instances: Vec<MeshInstance>, materials: &[(&str, Material)]) -> Scene3 {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
    let mut scene = Scene3::new(camera);
    scene.instances = instances;
    for (name, material) in materials {
        scene.materials.insert(name.to_string(), *material);
    }
    scene
}

fn shining(color: [f32; 3]) -> Material {
    Material {
        color: [0.0; 3],
        ..Material::MATTE.glowing(color)
    }
}

fn wall() -> MeshInstance {
    sheet("wall", 900.0, WALL_CM, 0.0)
}

fn tinted(clear: f32, color: [f32; 3]) -> Material {
    Material {
        color,
        ..Material::glass(clear)
    }
}

fn view(scene: &Scene3, mode: ViewMode) -> Image {
    let display = Display::default();
    renderer()
        .render3(scene, &scene.camera, mode, &display, SIDE, SIDE)
        .unwrap()
        .0
}

fn draw(scene: &Scene3) -> Image {
    view(scene, ViewMode::Lit)
}

fn pixel(image: &Image, (x, y): (u32, u32)) -> [i32; 3] {
    let at = ((y * image.width + x) * 4) as usize;
    [0, 1, 2].map(|part| i32::from(image.pixels[at + part]))
}

fn near(one: [i32; 3], other: [i32; 3], allowed: i32) -> bool {
    one.iter().zip(other).all(|(a, b)| (a - b).abs() <= allowed)
}

fn farthest_apart(one: &Image, other: &Image) -> i32 {
    let pairs = one.pixels.iter().zip(&other.pixels);
    pairs
        .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
        .max()
        .unwrap()
}

#[derive(Clone, Copy)]
struct Through {
    passes: [f64; 3],
    gives: [f64; 3],
}

fn through(glass: &Material, ambient: f64) -> Through {
    let f0 = reflectance(f64::from(glass.shine));
    let mirror = mirrored(f0, f64::from(glass.rough), 1.0);
    let hidden = 1.0 - f64::from(glass.clear);
    let color = glass.color.map(f64::from);
    Through {
        passes: color.map(|part| part * (1.0 - hidden) * (1.0 - mirror)),
        gives: color.map(|part| (part * hidden * (1.0 - mirror) + mirror) * ambient),
    }
}

fn seen(behind: [f64; 3], near_to_far: &[Through]) -> [f32; 3] {
    let last = near_to_far.iter().rev().fold(behind, |light, pane| {
        [0, 1, 2].map(|at| light[at] * pane.passes[at] + pane.gives[at])
    });
    last.map(|part| part as f32)
}

#[test]
fn glass_shows_the_wall_behind_it_in_its_own_colour() {
    let light = [0.6, 0.5, 0.4];
    let glass = tinted(1.0, [0.4, 0.9, 0.6]);
    let with = |pane: Material| {
        let instances = vec![wall(), sheet("pane", 40.0, 100.0, 0.0)];
        draw(&room(
            instances,
            &[("wall", shining(light)), ("pane", pane)],
        ))
    };
    let clear = pixel(&with(glass), MIDDLE);
    let wanted = seen(light.map(f64::from), &[through(&glass, 0.0)]);
    let bare = draw(&room(vec![wall()], &[("wall", shining(wanted))]));
    assert!(near(clear, pixel(&bare, MIDDLE), 1), "{clear:?}");
    let beside = pixel(&with(glass), (4, 4));
    let open = draw(&room(vec![wall()], &[("wall", shining(light))]));
    assert_eq!(beside, pixel(&open, (4, 4)));
    let shut = pixel(&with(tinted(0.0, [1.0; 3])), MIDDLE);
    assert_eq!(shut, [0; 3]);
}

#[test]
fn two_panes_give_the_predicted_colour_from_both_sides() {
    const AMBIENT: f32 = 0.5;
    let light = [0.8, 0.8, 0.8];
    let red = tinted(0.7, [0.9, 0.3, 0.2]);
    let blue = tinted(0.5, [0.2, 0.4, 0.9]);
    for yaw in [0.0, 180.0] {
        for (first, second) in [(red, blue), (blue, red)] {
            for swapped in [false, true] {
                let mut instances = vec![
                    wall(),
                    sheet("first", 40.0, 100.0, yaw),
                    sheet("second", 60.0, 130.0, yaw),
                ];
                if swapped {
                    instances.reverse();
                }
                let mut scene = room(
                    instances,
                    &[
                        ("wall", shining(light)),
                        ("first", first),
                        ("second", second),
                    ],
                );
                scene.ambient = [AMBIENT; 3];
                let found = pixel(&draw(&scene), MIDDLE);
                let panes = [first, second].map(|pane| through(&pane, f64::from(AMBIENT)));
                let wanted = shining(seen(light.map(f64::from), &panes));
                let bare = room(vec![wall()], &[("wall", wanted)]);
                let wanted = pixel(&draw(&bare), MIDDLE);
                assert!(near(found, wanted, 2), "{yaw} {found:?} {wanted:?}");
            }
        }
    }
}

#[test]
fn a_wall_before_glass_hides_it_and_glass_behind_a_wall_is_not_seen() {
    let materials = [("wall", shining([0.5; 3])), ("pane", tinted(0.5, [1.0; 3]))];
    let behind = vec![wall(), sheet("pane", 40.0, WALL_CM + 50.0, 0.0)];
    let bare = draw(&room(vec![wall()], &materials));
    assert!(draw(&room(behind, &materials)) == bare);
}

#[test]
fn turned_panes_one_behind_the_other_keep_their_order() {
    for yaw in [0.0, 45.0, -45.0] {
        let along = f64::to_radians(yaw);
        let mut far = sheet("far", 60.0, 100.0 + 12.0 * along.cos(), yaw);
        far.location[1] = 12.0 * along.sin();
        let pane = sheet("near", 60.0, 100.0, yaw);
        let materials = [
            ("near", tinted(0.0, [1.0, 0.0, 0.0])),
            ("far", tinted(0.0, [0.0, 0.0, 1.0])),
        ];
        for instances in [vec![pane.clone(), far.clone()], vec![far, pane]] {
            let mut scene = room(instances, &materials);
            scene.ambient = [1.0; 3];
            let [red, _, blue] = pixel(&draw(&scene), MIDDLE);
            assert!(red > 100 && blue * 2 < red, "{yaw}: {red} {blue}");
        }
    }
}

fn smoke(ahead: f64) -> Emitter {
    Emitter {
        at: [ahead, 0.0, 0.0],
        size: [5.0, 60.0, 60.0],
        amount: 200,
        width: [60.0; 2],
        color: [[0.0, 1.0, 0.0]; 2],
        glow: [1.0; 2],
        catches_light: false,
        hides: 1.0,
        ..Emitter::default()
    }
}

#[test]
fn smoke_behind_a_pane_is_seen_through_it_and_smoke_before_it_covers_it() {
    let red = tinted(1.0, [1.0, 0.05, 0.05]);
    let with = |ahead: f64| {
        let mut scene = room(vec![sheet("pane", 90.0, 200.0, 0.0)], &[("pane", red)]);
        scene.emitters = vec![smoke(ahead)];
        pixel(&draw(&scene), MIDDLE)[1]
    };
    let (before, behind) = (with(120.0), with(280.0));
    assert!(behind > 10 && behind * 2 < before, "{behind} {before}");
}

#[test]
fn fog_lies_before_and_behind_a_pane_alike() {
    let light = shining([0.8; 3]);
    let mut scene = room(
        vec![wall(), sheet("pane", 80.0, 200.0, 0.0)],
        &[("wall", light), ("pane", tinted(1.0, [0.2; 3]))],
    );
    scene.fog = Fog {
        density: 1.0,
        start: 0.0,
        end: 150.0,
        color: [0.3; 3],
        ..Fog::default()
    };
    let swallowed = draw(&scene);
    scene.instances.pop();
    assert!(farthest_apart(&swallowed, &draw(&scene)) <= 1);
}

#[test]
fn a_lamp_glints_on_glass_in_the_dark_and_the_rim_of_a_ball_shines() {
    let mut scene = room(
        vec![ball("ball", 30.0, 100.0)],
        &[("ball", Material::glass(1.0))],
    );
    assert_eq!(farthest_apart(&draw(&scene), &draw(&room(vec![], &[]))), 0);
    scene.lights = vec![PointLight {
        location: [0.0, -80.0, 80.0],
        color: [1.0; 3],
        intensity: 4.0,
        attenuation_radius: 600.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
    }];
    let image = draw(&scene);
    let bright = image.pixels.chunks_exact(4).filter(|it| it[0] > 200);
    let bright = bright.count();
    assert!((3..1_500).contains(&bright), "{bright}");
    scene.lights.clear();
    scene.ambient = [1.0; 3];
    let image = draw(&scene);
    let middle = pixel(&image, MIDDLE)[0];
    let row = (0..SIDE).map(|x| pixel(&image, (x, SIDE / 2))[0]);
    let rim = row.max().unwrap();
    assert!(rim > middle + 40, "{rim} {middle}");
}

#[test]
fn glass_throws_no_shadow_and_a_solid_pane_does() {
    let floor = {
        let mut floor = sheet("floor", 900.0, 300.0, 0.0);
        floor.rotation = Rotator::new(-90.0, 0.0, 0.0);
        floor.location[2] = -100.0;
        floor
    };
    let mut pane = sheet("pane", 40.0, 300.0, 0.0);
    pane.rotation = Rotator::new(-90.0, 0.0, 0.0);
    pane.location[2] = 500.0;
    let lit = |instances: Vec<MeshInstance>, material: Material| {
        let mut scene = room(instances, &[("pane", material)]);
        let mut spot = SpotLight::new([300.0, 0.0, 700.0], Rotator::new(-90.0, 0.0, 0.0));
        spot.fov = 40.0;
        spot.intensity = 6.0;
        spot.attenuation_radius = 1_600.0;
        spot.cast_shadows = true;
        scene.spots = vec![spot];
        draw(&scene)
    };
    let glass = Material::glass(0.2);
    let open = lit(vec![floor.clone()], glass);
    assert!(open.pixels.chunks_exact(4).any(|it| it[0] > 60));
    assert!(lit(vec![floor.clone(), pane.clone()], glass) == open);
    let shaded = lit(vec![floor, pane], Material::MATTE);
    assert!(farthest_apart(&shaded, &open) > 50);
}

fn halves() -> Vec<MeshInstance> {
    [("left", -450.0), ("right", 450.0)]
        .map(|(name, y)| {
            let mut half = sheet(name, 450.0, WALL_CM, 0.0);
            half.location[1] = y;
            half
        })
        .to_vec()
}

fn edge(image: &Image) -> u32 {
    let row = (40..SIDE - 40).find(|x| pixel(image, (*x, SIDE / 2))[0] > 100);
    row.unwrap_or(0)
}

#[test]
fn a_bent_pane_moves_what_is_behind_it_and_nothing_before_it() {
    const AHEAD: f64 = 100.0;
    const POST: [f32; 3] = [0.0, 0.7, 0.0];
    let yaw = 45.0_f64;
    let picture = |bend: f32, has_post: bool| {
        let mut instances = halves();
        instances.push(sheet("pane", 90.0, AHEAD, yaw));
        if has_post {
            let mut post = sheet("post", 6.0, 40.0, 0.0);
            post.location[1] = 3.0;
            instances.push(post);
        }
        let materials = [
            ("left", shining([0.0; 3])),
            ("right", shining([0.8, 0.0, 0.0])),
            ("post", shining(POST)),
            ("pane", Material::glass(1.0).bending(bend)),
        ];
        draw(&room(instances, &materials))
    };
    let straight = edge(&picture(0.0, false));
    assert!(straight.abs_diff(SIDE / 2) <= 1, "{straight}");
    let bent = edge(&picture(1.0, false));
    let wanted = yaw.to_radians().sin() * 0.5 * 20.0 / AHEAD * f64::from(SIDE);
    let moved = f64::from(bent.abs_diff(straight));
    assert!((moved - wanted).abs() <= 3.0, "{moved} and {wanted}");
    let green = |image: &Image| {
        let texels = image.pixels.chunks_exact(4);
        texels.filter(|it| it[1] > 60).count()
    };
    let (before, after) = (picture(0.0, true), picture(1.0, true));
    assert!(green(&before) > 100);
    assert_eq!(green(&after), green(&before));
}

#[test]
fn the_view_without_light_shows_what_is_behind_glass_too() {
    let mut behind = wall();
    behind.color = Some([0.9, 0.1, 0.1, 1.0]);
    let scene = room(
        vec![behind, sheet("pane", 40.0, 100.0, 0.0)],
        &[("pane", tinted(0.95, [1.0; 3]))],
    );
    let image = view(&scene, ViewMode::Unlit);
    let [red, green, _] = pixel(&image, MIDDLE);
    assert!(red > 100 && green * 2 < red, "{red} {green}");
    assert_ne!(green, pixel(&image, (4, 4))[1]);
    view(&scene, ViewMode::Wireframe);
}

#[test]
fn a_scene_counts_its_panes_and_one_without_glass_pays_nothing() {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let mut panes = |scene: &Scene3| {
        let display = Display::default();
        let (camera, mode) = (&scene.camera, ViewMode::Lit);
        let drawn = renderer.draw3(&mut target, scene, camera, mode, &display, &[]);
        drawn.unwrap();
        target.cost().panes
    };
    let glass = [
        ("pane", Material::glass(0.9)),
        ("ball", Material::glass(0.9)),
    ];
    let instances = vec![
        wall(),
        sheet("pane", 40.0, 100.0, 0.0),
        ball("ball", 20.0, 200.0),
        sheet("pane", 40.0, -100.0, 0.0),
    ];
    assert_eq!(panes(&room(instances, &glass)), 2);
    assert_eq!(panes(&room(vec![wall()], &glass)), 0);
    assert_eq!(Material::glass(0.9).shading, Shading::New);
}
