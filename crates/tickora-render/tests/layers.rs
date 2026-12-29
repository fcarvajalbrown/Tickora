use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use tickora_render::mesh::vertex_tangents;
use tickora_render::surface::{
    bumps_picture_name, layer_name, layer_weights, surface_picture_name,
};
use tickora_render::{
    AdapterChoice, Detailed, Display, Image, Material, Mesh, MeshInstance, NormalMap,
    PerspectiveCamera, PointLight, Primitive, Renderer, Rotator, Scene3, ViewMode, tone,
};

const WIDTH: u32 = 128;
const HEIGHT: u32 = 64;
const STEPS: usize = 16;

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn one_pixel(pixel: [u8; 4]) -> Arc<Image> {
    Arc::new(Image::new(1, 1, pixel.to_vec()).unwrap())
}

fn wall(colors: impl Fn(usize) -> [u8; 4], bumped: bool) -> Primitive {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut paint = Vec::new();
    for step in 0..=STEPS {
        let across = step as f32 / STEPS as f32;
        for high in [0.0, 1.0] {
            positions.push([200.0, -200.0 + 400.0 * across, -100.0 + 200.0 * high]);
            uvs.push([across, 1.0 - high]);
            paint.push(colors(step));
        }
    }
    let normals = vec![[-1.0, 0.0, 0.0]; positions.len()];
    let indices: Vec<u32> = (0..STEPS as u32 * 2)
        .step_by(2)
        .flat_map(|at| [at, at + 2, at + 3, at, at + 3, at + 1])
        .collect();
    let normal_map = bumped.then(|| NormalMap {
        image: one_pixel([128, 128, 255, 255]),
        scale: 1.0,
        tangents: vertex_tangents(&positions, &normals, &uvs, &indices),
    });
    Primitive {
        material: "wall".to_string(),
        base_color: [1.0; 4],
        positions,
        normals,
        uvs,
        colors: paint,
        indices,
        normal_map,
    }
}

fn scene(primitive: Primitive) -> Scene3 {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
    let mut scene = Scene3::new(camera);
    scene.ambient = [1.0; 3];
    scene.instances = vec![MeshInstance::new(
        Arc::new(Mesh {
            name: "wall".to_string(),
            primitives: vec![primitive],
        }),
        [0.0; 3],
    )];
    scene
}

fn lamp() -> PointLight {
    PointLight {
        location: [100.0, 40.0, 60.0],
        color: [1.0; 3],
        intensity: 1.0,
        attenuation_radius: 1000.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in: None,
    }
}

fn drawn(scene: &Scene3, view_mode: ViewMode) -> Image {
    renderer()
        .render3(
            scene,
            &scene.camera,
            view_mode,
            &Display::default(),
            WIDTH,
            HEIGHT,
        )
        .unwrap()
        .0
}

fn seen(linear: f64) -> u8 {
    tone::encode_byte(
        tone::tone_map(linear, 1.0, tone::DEFAULT_WHITE_POINT),
        tone::DEFAULT_GAMMA,
    )
}

fn along(column: u32) -> f64 {
    (f64::from(column) + 0.5) / f64::from(WIDTH)
}

fn near(actual: [u8; 4], wanted: [f64; 3], slack: u8, at: u32) {
    for channel in 0..3 {
        let wanted = seen(wanted[channel]);
        assert!(
            actual[channel].abs_diff(wanted) <= slack,
            "column {at} channel {channel}: {actual:?}, expected {wanted}"
        );
    }
}

fn ramp(step: usize) -> [u8; 4] {
    let part = (step * 255 / STEPS) as u8;
    [part, 255 - part, 51, 255]
}

fn painted_at(column: u32) -> [f64; 3] {
    let place = along(column) * STEPS as f64;
    let before = place.floor();
    let [one, next] = [before, before + 1.0].map(|step| ramp(step as usize));
    [0, 1, 2].map(|part| {
        let [one, next] = [one, next].map(|paint| f64::from(paint[part]) / 255.0);
        one + (next - one) * (place - before)
    })
}

#[test]
fn a_ramp_of_corner_colours_is_drawn_as_it_was_painted() {
    for bumped in [false, true] {
        let image = drawn(&scene(wall(ramp, bumped)), ViewMode::Lit);
        for column in (0..WIDTH).step_by(5) {
            let part = along(column);
            near(
                image.pixel(column, HEIGHT / 2),
                [part, 1.0 - part, 0.2],
                2,
                column,
            );
        }
    }
}

#[test]
fn white_corners_and_no_corners_at_all_give_the_same_picture() {
    for bumped in [false, true] {
        for view_mode in [ViewMode::Lit, ViewMode::Unlit, ViewMode::Wireframe] {
            let mut none = scene(wall(|_| [255; 4], bumped));
            none.lights = vec![lamp()];
            let material = Material::surface(0.2, 0.4);
            none.materials.insert("wall".to_string(), material);
            let mut white = none.clone();
            Arc::make_mut(&mut none.instances[0].mesh).primitives[0].colors = Vec::new();
            assert_eq!(drawn(&none, view_mode), drawn(&white, view_mode));
            white.materials.insert(
                "wall".to_string(),
                Material {
                    paint: 0.0,
                    ..material
                },
            );
            let mesh = Arc::make_mut(&mut white.instances[0].mesh);
            mesh.primitives[0].colors.fill([9, 80, 3, 7]);
            assert_eq!(drawn(&none, view_mode), drawn(&white, view_mode));
        }
    }
}

#[test]
fn the_fourth_part_takes_the_shine_and_leaves_the_colour() {
    let lit = |left: u8| {
        let mut scene = scene(wall(|_| [128, 128, 128, left], false));
        scene.ambient = [0.0; 3];
        scene.lights = vec![PointLight {
            location: [0.0; 3],
            intensity: 0.5,
            ..lamp()
        }];
        let wet = Material::surface(0.0, 0.3).shining(1.0);
        scene.materials.insert("wall".to_string(), wet);
        drawn(&scene, ViewMode::Lit)
    };
    let brightest = |image: &Image| image.pixels.chunks(4).map(|p| p[0]).max().unwrap();
    let (whole, half, none) = (lit(255), lit(128), lit(0));
    assert!(brightest(&whole) > brightest(&half));
    assert!(brightest(&half) > brightest(&none));
    let side = |image: &Image| image.pixel(4, HEIGHT / 2)[0];
    assert!(side(&none) > 0 && side(&whole).abs_diff(side(&none)) < 12);
}

const LAYER_COLORS: [[u8; 4]; 3] = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];

fn layered(primitive: Primitive, smoothness: f32) -> Scene3 {
    let mut scene = scene(primitive);
    let mixing = Material::default().layered(smoothness);
    scene.materials.insert("wall".to_string(), mixing);
    for (at, color) in LAYER_COLORS.into_iter().enumerate() {
        let name = layer_name("wall", at);
        let matte = Material::surface(0.0, 1.0).shining(0.0);
        scene.materials.insert(name.clone(), matte);
        scene.textures.insert(name, one_pixel(color));
    }
    scene
}

fn matte_share() -> f64 {
    let mut plain = scene(wall(|_| [255; 4], true));
    plain.materials =
        BTreeMap::from([("wall".to_string(), Material::surface(0.0, 1.0).shining(0.0))]);
    plain.ambient = [0.25; 3];
    let byte = drawn(&plain, ViewMode::Lit).pixel(WIDTH / 2, HEIGHT / 2)[0];
    (0..=1000)
        .map(|part| f64::from(part) / 1000.0)
        .min_by_key(|share| seen(0.25 * share).abs_diff(byte))
        .unwrap()
}

#[test]
fn corner_colours_choose_between_three_layers_as_the_formula_says() {
    for smoothness in [0.25, 1.0] {
        let image = drawn(&layered(wall(ramp, true), smoothness), ViewMode::Lit);
        for column in (0..WIDTH).step_by(5) {
            let weights = layer_weights(painted_at(column), smoothness);
            near(image.pixel(column, HEIGHT / 2), weights, 4, column);
        }
    }
    assert!(matte_share() > 0.95);
}

#[test]
fn roughness_bumps_and_tint_of_a_layer_come_from_that_layer() {
    let only = |layer: usize| {
        let mut color = [0; 4];
        (color[layer], color[3]) = (255, 255);
        let mut scene = layered(wall(move |_| color, true), 0.25);
        scene.lights = vec![lamp()];
        scene.ambient = [0.1; 3];
        for at in 0..3 {
            scene
                .textures
                .insert(layer_name("wall", at), one_pixel([128, 128, 128, 255]));
        }
        scene
    };
    let same = drawn(&only(0), ViewMode::Lit);
    assert_eq!(same, drawn(&only(1), ViewMode::Lit));
    let second = layer_name("wall", 1);
    let changes: [&dyn Fn(&mut Scene3); 4] = [
        &|scene| {
            let smooth = one_pixel([255, 60, 255, 255]);
            scene.textures.insert(surface_picture_name(&second), smooth);
        },
        &|scene| {
            let bent = one_pixel([200, 128, 200, 255]);
            scene.textures.insert(bumps_picture_name(&second), bent);
        },
        &|scene| {
            let tint = Material {
                color: [0.5, 1.0, 1.0],
                ..Material::surface(0.0, 1.0)
            };
            scene.materials.insert(second.clone(), tint);
        },
        &|scene| {
            let metal = Material::surface(1.0, 0.4);
            scene.materials.insert(second.clone(), metal);
        },
    ];
    for (at, change) in changes.iter().enumerate() {
        let (mut first, mut other) = (only(0), only(1));
        change(&mut first);
        change(&mut other);
        assert_eq!(drawn(&first, ViewMode::Lit), same, "change {at}");
        assert_ne!(drawn(&other, ViewMode::Lit), same, "change {at}");
    }
}

#[test]
fn layers_are_drawn_with_contact_shadows_probes_and_in_every_view() {
    let mut scene = layered(wall(ramp, true), 0.25);
    scene.lights = vec![lamp()];
    let plain = drawn(&scene, ViewMode::Lit);
    scene.ssao.strength = 1.0;
    let shaded = drawn(&scene, ViewMode::Lit);
    let close = |a: &Image, b: &Image| {
        a.pixels
            .iter()
            .zip(&b.pixels)
            .all(|(a, b)| a.abs_diff(*b) < 60)
    };
    assert!(close(&plain, &shaded));
    let unlit = drawn(&scene, ViewMode::Unlit);
    assert_eq!(unlit.pixel(WIDTH / 2, HEIGHT / 2), [255, 0, 0, 255]);
    drawn(&scene, ViewMode::Wireframe);
}

#[test]
fn a_mesh_that_cannot_carry_bumps_shows_the_first_layer() {
    let image = drawn(&layered(wall(ramp, false), 0.25), ViewMode::Lit);
    for column in [3, 64, 120] {
        near(image.pixel(column, HEIGHT / 2), [1.0, 0.0, 0.0], 4, column);
    }
}

#[test]
fn coarser_levels_of_a_mesh_keep_the_colour_of_their_corners() {
    const SIDE: usize = 32;
    let mut sheet = wall(|_| [0; 4], false);
    let place = |at: usize| (at % (SIDE + 1), at / (SIDE + 1));
    let corners = (SIDE + 1) * (SIDE + 1);
    let color = |[_, y, _]: [f32; 3]| [(y * 7.0) as u8, 9, if y < 16.0 { 0 } else { 255 }, 200];
    sheet.positions = (0..corners)
        .map(|at| [0.0, place(at).0 as f32, place(at).1 as f32])
        .collect();
    sheet.normals = vec![[-1.0, 0.0, 0.0]; corners];
    sheet.uvs = vec![[0.0; 2]; corners];
    sheet.colors = sheet.positions.iter().map(|at| color(*at)).collect();
    sheet.indices = (0..SIDE * SIDE)
        .map(|at| at / SIDE * (SIDE + 1) + at % SIDE)
        .flat_map(|at| {
            [
                at,
                at + 1,
                at + SIDE + 1,
                at + 1,
                at + SIDE + 2,
                at + SIDE + 1,
            ]
        })
        .map(|at| at as u32)
        .collect();
    let mesh = |primitive: Primitive| {
        Arc::new(Mesh {
            name: "sheet".to_string(),
            primitives: vec![primitive],
        })
    };
    let detailed = Detailed::of(mesh(sheet.clone())).unwrap();
    let mut levels = 0;
    for (level, _) in detailed.levels().skip(1) {
        let part = &level.primitives[0];
        assert_eq!(part.colors.len(), part.positions.len());
        for (position, seen) in part.positions.iter().zip(&part.colors) {
            assert_eq!(*seen, color(*position));
        }
        levels += 1;
    }
    assert!(levels > 0);
    let step = |level: &Mesh| {
        let part = &level.primitives[0];
        let near = |at: &&[f32; 3]| (at[1] - 15.5).abs() < 1.0;
        part.positions.iter().filter(near).count()
    };
    let kept = step(detailed.levels().nth(1).unwrap().0);
    sheet.colors.clear();
    let bare = Detailed::of(mesh(sheet)).unwrap();
    assert!(kept > step(bare.levels().nth(1).unwrap().0));
}
