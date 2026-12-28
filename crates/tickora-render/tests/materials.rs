use std::sync::{Arc, OnceLock};

use tickora_render::math::Vec3;
use tickora_render::surface::{self, glow_picture_name, surface_picture_name};
use tickora_render::texture::Content;
use tickora_render::{
    AdapterChoice, Display, Image, Material, Mesh, MeshInstance, PerspectiveCamera, PointLight,
    Primitive, Renderer, Rotator, Sampling, Scene3, ViewMode, tone,
};

const WIDTH: u32 = 201;
const HEIGHT: u32 = 101;
const CENTRE: [u32; 2] = [100, 50];
const AMBIENT: f64 = 0.25;

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| {
        let choice = AdapterChoice::from_env().unwrap();
        Renderer::new(choice).unwrap_or_else(|e| panic!("no adapter for render tests: {e}"))
    })
}

fn plate(half: f32, z: f32, material: &str) -> Arc<Mesh> {
    Arc::new(Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            positions: vec![
                [-half, -half, z],
                [half, -half, z],
                [half, half, z],
                [-half, half, z],
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    })
}

fn lamp() -> PointLight {
    PointLight {
        location: [300.0, 0.0, 200.0],
        color: [1.0, 1.0, 1.0],
        intensity: 2.0,
        attenuation_radius: 2000.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
    }
}

fn floor_scene(material: Option<Material>) -> Scene3 {
    let camera =
        PerspectiveCamera::new([-300.0, 0.0, 200.0], Rotator::new(-30.0, 0.0, 0.0), 90.0).unwrap();
    let mut scene = Scene3::new(camera);
    scene.ambient = [AMBIENT as f32; 3];
    scene.instances = vec![MeshInstance::new(plate(2000.0, 0.0, "floor"), [0.0; 3])];
    scene.lights = vec![lamp()];
    scene
        .materials
        .extend(material.map(|m| ("floor".to_string(), m)));
    scene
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

fn byte(linear: f64) -> u8 {
    tone::encode_byte(
        tone::tone_map(linear, 1.0, tone::DEFAULT_WHITE_POINT),
        tone::DEFAULT_GAMMA,
    )
}

fn unit(v: Vec3) -> Vec3 {
    let length = v.iter().map(|part| part * part).sum::<f64>().sqrt();
    v.map(|part| part / length)
}

fn seen_at_the_centre(scene: &Scene3) -> (Vec3, Vec3, f64) {
    let eye = scene.camera.location;
    let forward = scene.camera.rotation.axes()[0];
    let reach = -eye[2] / forward[2];
    let point = [0, 1, 2].map(|i| eye[i] + forward[i] * reach);
    let lamp = scene.lights[0];
    let to_light = [0, 1, 2].map(|i| lamp.location[i] - point[i]);
    let distance = to_light.iter().map(|part| part * part).sum::<f64>().sqrt();
    let to_eye = unit([0, 1, 2].map(|i| eye[i] - point[i]));
    (unit(to_light), to_eye, lamp.falloff(distance))
}

fn predicted(scene: &Scene3, material: &Material, base: f64) -> f64 {
    let (to_light, to_eye, falloff) = seen_at_the_centre(scene);
    let up = [0.0, 0.0, 1.0];
    let (metal, rough, shine) = (
        f64::from(material.metal),
        f64::from(material.rough),
        f64::from(material.shine),
    );
    let lit = surface::lit(metal, rough, shine, base, up, to_light, to_eye);
    let f0 = surface::reflectance(shine) * (1.0 - metal) + base * metal;
    let mirrored = surface::mirrored(f0, rough.max(surface::LEAST_ROUGH), to_eye[2]);
    let kept = base * (1.0 - metal) * (1.0 - mirrored);
    let intensity = f64::from(scene.lights[0].intensity);
    kept * AMBIENT + mirrored * AMBIENT + intensity * falloff * (lit.matte + lit.highlight)
}

#[test]
fn metal_and_roughness_match_the_reference_in_the_middle_of_the_picture() {
    for metal in [0.0, 0.5, 1.0] {
        for rough in [0.2, 0.35, 0.5, 0.8, 1.0] {
            let material = Material::surface(metal, rough);
            let scene = floor_scene(Some(material));
            let image = render(&scene);
            let expected = byte(predicted(&scene, &material, 1.0));
            let actual = image.pixel(CENTRE[0], CENTRE[1]);
            for channel in 0..3 {
                assert!(
                    actual[channel].abs_diff(expected) <= 2,
                    "metal {metal} rough {rough}: {actual:?}, expected {expected}"
                );
            }
        }
    }
}

#[test]
fn a_matte_material_draws_the_bytes_of_no_material() {
    let none = render(&floor_scene(None));
    let matte = render(&floor_scene(Some(Material::MATTE)));
    assert!(none == matte);
    let real = render(&floor_scene(Some(Material::surface(0.0, 0.3))));
    assert!(none != real);
}

fn one_pixel(pixel: [u8; 4]) -> Arc<Image> {
    Arc::new(Image {
        width: 1,
        height: 1,
        pixels: pixel.to_vec(),
    })
}

#[test]
fn the_surface_picture_scales_roughness_metal_and_the_light_of_the_room() {
    let material = Material::surface(1.0, 1.0);
    let mut scene = floor_scene(Some(material));
    scene
        .textures
        .insert(surface_picture_name("floor"), one_pixel([255, 128, 0, 255]));
    let image = render(&scene);
    let as_numbers = Material::surface(0.0, 128.0 / 255.0);
    let expected = byte(predicted(&scene, &as_numbers, 1.0));
    let actual = image.pixel(CENTRE[0], CENTRE[1]);
    assert!(actual[0].abs_diff(expected) <= 2, "{actual:?} {expected}");
    let mut shaded = floor_scene(Some(Material::surface(0.0, 1.0)));
    shaded.lights.clear();
    let open = render(&shaded).pixel(CENTRE[0], CENTRE[1])[0];
    shaded.textures.insert(
        surface_picture_name("floor"),
        one_pixel([64, 255, 255, 255]),
    );
    let closed = render(&shaded).pixel(CENTRE[0], CENTRE[1])[0];
    assert!(closed < open, "{closed} {open}");
    let mut half = shaded.clone();
    let mut less = Material::surface(0.0, 1.0);
    less.corners = 0.0;
    half.materials.insert("floor".to_string(), less);
    assert_eq!(render(&half).pixel(CENTRE[0], CENTRE[1])[0], open);
}

#[test]
fn glow_shows_in_a_black_room_with_its_set_brightness() {
    let mut scene = floor_scene(Some(Material::MATTE.glowing([0.5, 0.25, 0.0])));
    scene.ambient = [0.0; 3];
    scene.lights.clear();
    let actual = render(&scene).pixel(CENTRE[0], CENTRE[1]);
    assert!(actual[0].abs_diff(byte(0.5)) <= 1, "{actual:?}");
    assert!(actual[1].abs_diff(byte(0.25)) <= 1, "{actual:?}");
    assert_eq!(actual[2], 0);
    scene
        .textures
        .insert(glow_picture_name("floor"), one_pixel([0, 0, 0, 255]));
    assert_eq!(render(&scene).pixel(CENTRE[0], CENTRE[1])[..3], [0, 0, 0]);
    scene.materials.clear();
    assert_eq!(render(&scene).pixel(CENTRE[0], CENTRE[1])[..3], [0, 0, 0]);
}

fn grate() -> Arc<Image> {
    let side = 8u32;
    let mut pixels = Vec::new();
    for y in 0..side {
        for x in 0..side {
            let hole = x < side / 2 && y < side / 2;
            pixels.extend([255, 255, 255, if hole { 0 } else { 255 }]);
        }
    }
    Arc::new(Image {
        width: side,
        height: side,
        pixels,
    })
}

fn through_the_grate(material: Material) -> (Image, Image) {
    let camera =
        PerspectiveCamera::new([0.0, 0.0, 400.0], Rotator::new(-90.0, 0.0, 0.0), 60.0).unwrap();
    let mut below = Scene3::new(camera);
    below.ambient = [AMBIENT as f32; 3];
    below.instances = vec![MeshInstance::new(plate(2000.0, 0.0, "floor"), [0.0; 3])];
    below.lights = vec![PointLight {
        location: [0.0, 0.0, 600.0],
        ..lamp()
    }];
    let mut covered = below.clone();
    let mut lid = MeshInstance::new(plate(2000.0, 100.0, "grate"), [0.0; 3]);
    lid.color = Some([1.0, 0.0, 0.0, 1.0]);
    covered.instances.push(lid);
    covered.textures.insert("grate".to_string(), grate());
    covered.materials.insert("grate".to_string(), material);
    (render(&below), render(&covered))
}

#[test]
fn a_cut_out_shows_what_is_behind_its_holes_and_nothing_else() {
    let (below, cut) = through_the_grate(Material::MATTE.cut_out(0.5));
    let mut holes = 0;
    let mut bars = 0;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (open, seen) = (below.pixel(x, y), cut.pixel(x, y));
            if seen == open {
                holes += 1;
            } else {
                assert!(
                    seen[0] > seen[1] && seen[2] == seen[1],
                    "{seen:?} at {x} {y}"
                );
                bars += 1;
            }
        }
    }
    let all = (WIDTH * HEIGHT) as usize;
    assert!(
        holes > all / 8 && bars > all / 2,
        "{holes} holes, {bars} bars"
    );
    let (_, solid) = through_the_grate(Material::MATTE);
    let red = |image: &Image| {
        (0..HEIGHT)
            .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
            .filter(|(x, y)| image.pixel(*x, *y)[0] > image.pixel(*x, *y)[1])
            .count()
    };
    assert_eq!(red(&solid), all);
}

#[test]
fn smooth_edges_change_only_the_pixels_along_an_edge() {
    let camera =
        PerspectiveCamera::new([0.0, 0.0, 400.0], Rotator::new(-90.0, 0.0, 17.0), 60.0).unwrap();
    let mut scene = Scene3::new(camera);
    scene.ambient = [1.0; 3];
    scene.instances = vec![MeshInstance::new(plate(120.0, 0.0, "tile"), [0.0; 3])];
    let plain = render(&scene);
    scene.post.smooth_edges = true;
    let smooth = render(&scene);
    let reds = || plain.pixels.chunks(4).map(|pixel| pixel[0]);
    let (low, high) = (reds().min().unwrap(), reds().max().unwrap());
    let mut changed = 0;
    let mut between = 0;
    for y in 1..HEIGHT - 1 {
        for x in 1..WIDTH - 1 {
            let (before, after) = (plain.pixel(x, y)[0], smooth.pixel(x, y)[0]);
            if before == after {
                continue;
            }
            changed += 1;
            between += usize::from(after > low && after < high);
            let near_an_edge = (-1i32..=1).any(|dy| {
                (-1i32..=1).any(|dx| {
                    let other = plain.pixel((x as i32 + dx) as u32, (y as i32 + dy) as u32);
                    other[0] != before
                })
            });
            assert!(near_an_edge, "pixel {x} {y} changed away from any edge");
        }
    }
    assert!(changed > 50, "{changed} pixels changed");
    assert!(between * 2 > changed, "{between} of {changed} are between");
}

#[test]
fn film_grain_is_drawn_over_smoothed_edges_and_not_smoothed_away() {
    let camera =
        PerspectiveCamera::new([0.0, 0.0, 400.0], Rotator::new(-90.0, 0.0, 0.0), 60.0).unwrap();
    let mut scene = Scene3::new(camera);
    scene.ambient = [AMBIENT as f32; 3];
    scene.instances = vec![MeshInstance::new(plate(2000.0, 0.0, "floor"), [0.0; 3])];
    let still = render(&scene);
    scene.post.grain = 0.5;
    let grained = render(&scene);
    assert!(grained != still);
    scene.post.smooth_edges = true;
    let both = render(&scene);
    for (one, other) in grained.pixels.iter().zip(&both.pixels) {
        assert!(one.abs_diff(*other) <= 2, "{one} {other}");
    }
}

fn two_plates(first: Material, second: Material, picture: &Arc<Image>) -> Scene3 {
    let camera =
        PerspectiveCamera::new([0.0, 0.0, 400.0], Rotator::new(-90.0, 0.0, 0.0), 60.0).unwrap();
    let mut scene = Scene3::new(camera);
    scene.ambient = [AMBIENT as f32; 3];
    for (name, material, at) in [("first", first, -60.0), ("second", second, 60.0)] {
        let plate = plate(50.0, 0.0, name);
        scene
            .instances
            .push(MeshInstance::new(plate, [at, at, 0.0]));
        scene.textures.insert(name.to_string(), picture.clone());
        scene.materials.insert(name.to_string(), material);
    }
    scene
}

fn on_the_card(scene: &Scene3) -> (usize, u64, u32, Image) {
    let mut target = renderer().offscreen(WIDTH, HEIGHT).unwrap();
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
    (
        target.cached_textures(),
        target.cached_texture_bytes(),
        target.cost().textures_uploaded,
        renderer().read_offscreen(&target).unwrap(),
    )
}

fn tinted(color: [f32; 3]) -> Material {
    Material {
        color,
        ..Material::MATTE
    }
}

const FILTERED: Sampling = Sampling::Trilinear { anisotropy: 8 };
const GRATE_BYTES: u64 = 8 * 8 * 4;
const GRATE_BYTES_WITH_LEVELS: u64 = (64 + 16 + 4 + 1) * 4;

#[test]
fn two_tints_of_one_picture_are_one_texture_and_two_colours() {
    let white = Arc::new(Image::new(8, 8, vec![255; GRATE_BYTES as usize]).unwrap());
    let (first, second) = (tinted([1.0, 0.5, 0.0]), tinted([0.0, 0.5, 1.0]));
    let mut scene = two_plates(first, second, &white);
    for (sampling, expected) in [
        (Sampling::Nearest, GRATE_BYTES),
        (FILTERED, GRATE_BYTES_WITH_LEVELS),
    ] {
        scene.sampling = sampling;
        let (count, bytes, uploaded, image) = on_the_card(&scene);
        assert_eq!((count, bytes, uploaded), (1, expected, 1));
        for color in [first.color, second.color] {
            let wanted = color.map(|part| byte(AMBIENT * f64::from(part)));
            let seen = image
                .pixels
                .chunks(4)
                .filter(|pixel| (0..3).all(|at| pixel[at].abs_diff(wanted[at]) <= 1))
                .count();
            assert!(seen > 100, "{color:?} is on {seen} pixels");
        }
    }
}

#[test]
fn a_picture_is_a_second_texture_only_for_another_way_to_shrink_or_read_it() {
    let picture = grate();
    let plain = Material::surface(0.0, 0.5).glowing([1.0; 3]);
    let mut scene = two_plates(plain, plain.cut_out(0.5), &picture);
    scene.sampling = FILTERED;
    let (count, bytes, ..) = on_the_card(&scene);
    assert_eq!((count, bytes), (2, 2 * GRATE_BYTES_WITH_LEVELS));
    for name in ["first", "second"] {
        let glow = glow_picture_name(name);
        scene.textures.insert(glow, picture.clone());
    }
    assert_eq!(on_the_card(&scene).0, 2);
    for name in ["first", "second"] {
        let surface = surface_picture_name(name);
        scene.textures.insert(surface, picture.clone());
    }
    let (count, bytes, ..) = on_the_card(&scene);
    assert_eq!((count, bytes), (3, 3 * GRATE_BYTES_WITH_LEVELS));
}

#[test]
fn a_changed_picture_reaches_every_material_and_the_old_one_leaves_the_card() {
    let mut target = renderer().offscreen(WIDTH, HEIGHT).unwrap();
    let (first, second) = (tinted([1.0, 0.0, 0.0]), tinted([0.0, 0.0, 1.0]));
    for level in [255, 90] {
        let picture = one_pixel([level, level, level, 255]);
        let scene = two_plates(first, second, &picture);
        renderer()
            .draw3(
                &mut target,
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )
            .unwrap();
        assert_eq!(target.cached_textures(), 1);
        assert_eq!(target.cached_texture_bytes(), 4);
        assert!(renderer().read_offscreen(&target).unwrap() == render(&scene));
    }
}

#[test]
fn a_picture_made_ready_before_is_drawn_the_same_and_the_frame_sends_nothing() {
    let picture = grate();
    let plain = Material::surface(0.0, 0.5);
    let mut scene = two_plates(plain, plain, &picture);
    for sampling in [Sampling::Nearest, FILTERED] {
        scene.sampling = sampling;
        let (_, _, sent, wanted) = on_the_card(&scene);
        assert_eq!(sent, 1);
        let graphics = renderer().graphics();
        graphics.make_ready(&[(picture.clone(), Content::Colour)]);
        let (_, bytes, sent, seen) = on_the_card(&scene);
        assert_eq!((bytes, sent), (GRATE_BYTES_WITH_LEVELS, 0));
        assert!(seen == wanted);
        graphics.make_ready(&[]);
    }
}
