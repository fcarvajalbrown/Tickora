use std::sync::{Arc, OnceLock};

use tickora_render::mesh::vertex_tangents;
use tickora_render::relief::share_left;
use tickora_render::surface::{bumps_picture_name, height_picture_name, layer_name};
use tickora_render::{
    AdapterChoice, DecalBox, Display, Hemisphere, Image, LampBox, Marks, Material, Mesh,
    MeshInstance, NormalMap, Paints, PerspectiveCamera, PointLight, Primitive, Relief, Renderer,
    Rotator, Sampling, Scene3, Ssao, Stain, ViewMode,
};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 64;
const HALF_CM: f32 = 400.0;
const PICTURE_CM: f64 = 100.0;
const TEXELS: u32 = 256;
const DEPTH_CM: f32 = 3.0;
const NEAR_CM: f64 = 80.0;
const LINE: std::ops::Range<u32> = 120..136;

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn picture(colour: impl Fn(u32, u32) -> [u8; 4]) -> Arc<Image> {
    let pixels = (0..TEXELS)
        .flat_map(|y| (0..TEXELS).map(move |x| (x, y)))
        .flat_map(|(x, y)| colour(x, y))
        .collect();
    Arc::new(Image::new(TEXELS, TEXELS, pixels).unwrap())
}

fn grey(value: u8) -> Arc<Image> {
    picture(|_, _| [value, value, value, 255])
}

fn level() -> Arc<Image> {
    picture(|_, _| [128, 128, 255, 255])
}

fn lined() -> Arc<Image> {
    picture(|x, _| match LINE.contains(&x) {
        true => [20, 20, 20, 255],
        false => [200, 200, 200, 255],
    })
}

fn wall(paint: Option<[u8; 4]>) -> Arc<Mesh> {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let positions: Vec<[f32; 3]> = corners
        .iter()
        .map(|&(y, z)| [0.0, y * HALF_CM, z * HALF_CM])
        .collect();
    let repeats = HALF_CM / PICTURE_CM as f32;
    let uvs: Vec<[f32; 2]> = corners
        .iter()
        .map(|&(y, z)| [y * repeats, -z * repeats])
        .collect();
    let normals = vec![[-1.0, 0.0, 0.0]; 4];
    let indices = vec![0, 1, 2, 0, 2, 3];
    let tangents = vertex_tangents(&positions, &normals, &uvs, &indices);
    Arc::new(Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [1.0; 4],
            positions,
            normals,
            uvs,
            colors: paint.map_or(Vec::new(), |paint| vec![paint; 4]),
            indices,
            normal_map: Some(NormalMap {
                image: level(),
                scale: 1.0,
                tangents,
            }),
        }],
    })
}

fn scene(away: f64, yaw: f64) -> Scene3 {
    let eye = PerspectiveCamera::new([0.0; 3], Rotator::new(0.0, yaw, 0.0), 60.0).unwrap();
    let mut scene = Scene3::new(eye);
    scene.ambient = [0.6; 3];
    scene.sampling = Sampling::Trilinear { anisotropy: 8 };
    scene.instances = vec![MeshInstance::new(wall(None), [away, 0.0, 0.0])];
    scene.textures.insert("wall".to_string(), lined());
    let matt = Material::surface(0.0, 1.0);
    scene.materials.insert("wall".to_string(), matt);
    scene
}

fn sunk(mut scene: Scene3, height: Arc<Image>, depth: f32) -> Scene3 {
    let picture = height_picture_name("wall");
    scene.textures.insert(picture, height);
    scene.materials.get_mut("wall").unwrap().depth = depth;
    scene
}

fn in_layers(mut scene: Scene3, paint: [u8; 4], heights: [u8; 3]) -> Scene3 {
    let place = scene.instances[0].location;
    scene.instances = vec![MeshInstance::new(wall(Some(paint)), place)];
    let mixing = Material::MATTE.layered(0.5);
    scene.materials.insert("wall".to_string(), mixing);
    for (at, height) in heights.into_iter().enumerate() {
        let name = layer_name("wall", at);
        let matt = Material {
            depth: DEPTH_CM,
            ..Material::surface(0.0, 1.0)
        };
        scene.materials.insert(name.clone(), matt);
        scene.textures.insert(name.clone(), lined());
        scene.textures.insert(bumps_picture_name(&name), level());
        scene
            .textures
            .insert(height_picture_name(&name), grey(height));
    }
    scene
}

fn drawn(scene: &Scene3, relief: Relief) -> Image {
    let display = Display {
        relief,
        ..Display::default()
    };
    renderer()
        .render3(scene, &scene.camera, ViewMode::Lit, &display, WIDTH, HEIGHT)
        .unwrap()
        .0
}

fn full(scene: &Scene3) -> Image {
    drawn(scene, Relief::Full)
}

fn dark_lines(image: &Image) -> Vec<f64> {
    let row = (HEIGHT / 2 * WIDTH) as usize;
    let shades: Vec<f64> = image.pixels[row * 4..(row + WIDTH as usize) * 4]
        .chunks_exact(4)
        .map(|pixel| f64::from(pixel[1]))
        .collect();
    let (dark, bright) = shades.iter().fold((255.0_f64, 0.0_f64), |(low, high), v| {
        (low.min(*v), high.max(*v))
    });
    let mut lines = Vec::new();
    let (mut sum, mut mass) = (0.0, 0.0);
    for (at, shade) in shades.iter().enumerate() {
        let part = (bright - shade) / (bright - dark).max(1.0);
        if part > 0.05 {
            sum += part * at as f64;
            mass += part;
        } else if mass > 0.0 {
            lines.push(sum / mass);
            (sum, mass) = (0.0, 0.0);
        }
    }
    lines
}

fn furthest_line(one: &Image, other: &Image) -> f64 {
    let (one, other) = (dark_lines(one), dark_lines(other));
    assert!(!one.is_empty());
    assert_eq!(one.len(), other.len(), "{one:?} {other:?}");
    let apart = one.iter().zip(&other).map(|(a, b)| (a - b).abs());
    apart.fold(0.0, f64::max)
}

fn most_apart(one: &Image, other: &Image) -> u8 {
    let pairs = one.pixels.iter().zip(&other.pixels);
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

#[test]
fn a_wall_with_nothing_to_sink_is_the_same_picture() {
    for yaw in [0.0, 50.0] {
        let plain = scene(NEAR_CM, yaw);
        let expected = full(&plain);
        let raised = sunk(plain.clone(), grey(0), DEPTH_CM);
        assert!(most_apart(&full(&raised), &expected) > 20);
        assert!(drawn(&raised, Relief::Off) == expected);
        assert!(full(&sunk(plain.clone(), grey(0), 0.0)) == expected);
        let mut holed = raised.clone();
        let mut flat = plain.clone();
        for scene in [&mut holed, &mut flat] {
            let wall = scene.materials.get_mut("wall").unwrap();
            *wall = wall.cut_out(0.5);
        }
        assert!(full(&holed) == full(&flat));
    }
}

#[test]
fn an_even_floor_of_the_grooves_is_seen_where_a_wall_that_far_back_would_be() {
    for yaw in [12.0, 30.0, 60.0] {
        for height in [0_u8, 128] {
            let deep = f64::from(DEPTH_CM) * (1.0 - f64::from(height) / 255.0);
            let back = full(&scene(NEAR_CM + deep, yaw));
            let flat = full(&scene(NEAR_CM, yaw));
            let raised = sunk(scene(NEAR_CM, yaw), grey(height), DEPTH_CM);
            for relief in [Relief::Simple, Relief::Full] {
                let off = furthest_line(&drawn(&raised, relief), &back);
                let moved = furthest_line(&flat, &back);
                println!("{yaw} {height} {relief:?}: {off:.2} px off, {moved:.2} px moved");
                assert!(off < 0.6 && moved > 1.5 * off, "{off} of {moved}");
            }
        }
    }
}

#[test]
fn three_layers_sink_as_much_as_they_are_painted() {
    for (paint, deep) in [
        ([255, 0, 0, 255], 1.0),
        ([0, 255, 0, 255], 0.0),
        ([255, 255, 0, 255], 0.5),
    ] {
        let raised = in_layers(scene(NEAR_CM, 40.0), paint, [0, 255, 255]);
        let deep = f64::from(DEPTH_CM) * deep;
        let back = in_layers(scene(NEAR_CM + deep, 40.0), paint, [0, 255, 255]);
        let off = furthest_line(&full(&raised), &drawn(&back, Relief::Off));
        println!("{paint:?}: {off:.2} px off");
        assert!(off < 0.6, "{paint:?} {off}");
    }
}

fn chalked(mut scene: Scene3, paints: Paints) -> Scene3 {
    let chalk = picture(|x, _| {
        let alpha = if LINE.contains(&x) { 255 } else { 0 };
        [255, 60, 255, alpha]
    });
    scene.textures.insert("chalk".to_string(), chalk);
    let matt = Material::surface(0.0, 1.0);
    scene.materials.insert("chalk".to_string(), matt);
    let place = scene.instances[0].location;
    let bounds = DecalBox {
        centre: [place[0], PICTURE_CM / 2.0, 0.0],
        rotation: Rotator::new(90.0, 0.0, 0.0),
        size: [PICTURE_CM, PICTURE_CM, 40.0],
    };
    let stain = Stain::new("chalk", paints, bounds);
    let instance = &mut scene.instances[0];
    let meshes = std::slice::from_ref(&instance.mesh);
    let (marks, _) = Marks::cut(meshes, &instance.model(), &[stain]);
    instance.marks = marks.map(Arc::new);
    assert!(instance.marks.is_some());
    scene
}

fn chalk_off_its_line(scene: &Scene3) -> f64 {
    let clean = {
        let mut clean = scene.clone();
        clean.instances[0].marks = None;
        full(&clean)
    };
    let marked = full(scene);
    let row = (HEIGHT / 2 * WIDTH) as usize;
    let (mut sum, mut mass) = (0.0, 0.0);
    for at in 0..WIDTH as usize {
        let pixel = (row + at) * 4;
        let differs = marked.pixels[pixel + 1].abs_diff(clean.pixels[pixel + 1]);
        let tinted = marked.pixels[pixel].abs_diff(marked.pixels[pixel + 1]);
        if differs.max(tinted) > 12 {
            sum += at as f64;
            mass += 1.0;
        }
    }
    assert!(mass > 0.0, "no chalk is seen");
    let chalk = sum / mass;
    let lines = dark_lines(&clean);
    let off = lines.iter().map(|line| (line - chalk).abs());
    off.fold(f64::INFINITY, f64::min)
}

#[test]
fn a_stain_stays_on_the_line_it_was_drawn_on() {
    for (location, yaw) in [([0.0, -70.0, 0.0], 48.0), ([0.0, 160.0, 0.0], -48.0)] {
        for layered in [false, true] {
            for paints in [Paints::Darkens, Paints::Covers] {
                let mut raised = match layered {
                    true => in_layers(scene(NEAR_CM, yaw), [255, 0, 0, 255], [0, 255, 255]),
                    false => sunk(scene(NEAR_CM, yaw), grey(0), DEPTH_CM),
                };
                raised.camera.location = location;
                let off = chalk_off_its_line(&chalked(raised, paints));
                println!("{yaw} layered {layered} {paints:?}: {off:.2} px");
                assert!(off <= 1.0, "{yaw} layered {layered} {paints:?}: {off} px");
            }
        }
    }
}

#[test]
fn far_away_it_is_the_flat_wall() {
    assert_eq!(share_left(950.0), 0.0);
    let far = scene(950.0, 20.0);
    let raised = sunk(far.clone(), grey(0), DEPTH_CM);
    assert!(furthest_line(&full(&raised), &full(&far)) < 0.1);
}

#[test]
fn it_draws_with_contact_shadows_and_bounced_light_too() {
    let raised = sunk(scene(NEAR_CM, 40.0), lined(), DEPTH_CM);
    let layered = in_layers(scene(NEAR_CM, 40.0), [255, 0, 0, 255], [0, 255, 255]);
    for scene in [raised, layered] {
        for (ssao, probed) in [(false, true), (true, false), (true, true)] {
            for paints in [Paints::Darkens, Paints::Covers] {
                let mut scene = chalked(scene.clone(), paints);
                if ssao {
                    scene.ssao = Ssao {
                        strength: 2.0,
                        radius: 100.0,
                    };
                }
                if probed {
                    scene.indirect.hemisphere = Hemisphere {
                        sky: [0.2; 3],
                        ground: [0.2; 3],
                    };
                }
                for relief in [Relief::Simple, Relief::Full] {
                    assert!(!dark_lines(&drawn(&scene, relief)).is_empty());
                }
            }
        }
    }
}

fn lamplit(scene: &Scene3, kept_in: Option<LampBox>) -> Scene3 {
    let mut scene = scene.clone();
    scene.ambient = [0.0; 3];
    scene.lights = vec![PointLight {
        location: [0.0; 3],
        color: [1.0; 3],
        intensity: 4.0,
        attenuation_radius: 1_000.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in,
    }];
    scene
}

#[test]
fn a_lamp_in_a_box_lights_a_wall_with_depth_only_inside_the_box() {
    let one = sunk(scene(NEAR_CM, 12.0), grey(0), DEPTH_CM);
    let layered = in_layers(scene(NEAR_CM, 12.0), [255, 0, 0, 255], [0, 255, 255]);
    for wall in [one, layered] {
        for paints in [Paints::Darkens, Paints::Covers] {
            let wall = chalked(wall.clone(), paints);
            let around = LampBox::new([0.0; 3], [2_000.0; 3]);
            let short = LampBox::new([0.0; 3], [NEAR_CM; 3]);
            let brightest = |image: &Image| {
                let greens = image.pixels.chunks_exact(4).map(|pixel| pixel[1]);
                greens.max().unwrap()
            };
            let free = full(&lamplit(&wall, None));
            assert!(brightest(&free) > 40, "{}", brightest(&free));
            assert!(most_apart(&full(&lamplit(&wall, Some(around))), &free) <= 1);
            assert_eq!(brightest(&full(&lamplit(&wall, Some(short)))), 0);
        }
    }
}

fn built_late(ahead: &Scene3, met: &Scene3, relief: Relief) -> u32 {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(WIDTH, HEIGHT).unwrap();
    let display = Display {
        relief,
        ..Display::default()
    };
    renderer
        .preload_offscreen(&mut target, ahead, &display)
        .unwrap();
    let view = ViewMode::Lit;
    renderer
        .draw3(&mut target, met, &met.camera, view, &display, &[])
        .unwrap();
    target.cost().pipelines_created
}

#[test]
fn a_box_met_later_finds_the_pipelines_of_walls_with_depth_built() {
    let one = sunk(scene(NEAR_CM, 12.0), grey(0), DEPTH_CM);
    let layered = in_layers(scene(NEAR_CM, 12.0), [255, 0, 0, 255], [0, 255, 255]);
    for wall in [one, layered] {
        let mut ahead = chalked(wall, Paints::Covers);
        ahead.lamp_boxes_ahead = true;
        let around = LampBox::new([0.0; 3], [2_000.0; 3]);
        let met = lamplit(&ahead, Some(around));
        assert_eq!(built_late(&ahead, &met, Relief::Full), 0);
    }
}

#[test]
fn a_level_ahead_without_a_box_finds_the_pipelines_of_its_depth_and_stains_built() {
    let one = sunk(scene(NEAR_CM, 12.0), grey(0), DEPTH_CM);
    let layered = in_layers(scene(NEAR_CM, 12.0), [255, 0, 0, 255], [0, 255, 255]);
    for (wall, relief) in [(one, Relief::Full), (layered, Relief::Simple)] {
        let there = chalked(wall, Paints::Covers);
        let mut here = scene(NEAR_CM, 12.0);
        here.levels_ahead = vec![there.needs()];
        assert_eq!(built_late(&here, &there, relief), 0);
    }
}
