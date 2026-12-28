use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, Fog, GraphicsDevice, Image, Mesh, MeshInstance, OffscreenSurface,
    PerspectiveCamera, PixelRect, Primitive, Renderer, Rotator, Scene3, SpotLight, ViewMode,
    surface_size,
};

const LEAST_A_CARD_MAY_ALLOW: u32 = 2048;

fn choice() -> AdapterChoice {
    AdapterChoice::from_env().unwrap()
}

fn slab(name: &str, corners: [[f32; 3]; 4], normal: [f32; 3], color: [f32; 4]) -> MeshInstance {
    let mesh = Mesh {
        name: name.to_string(),
        primitives: vec![Primitive {
            material: name.to_string(),
            base_color: color,
            positions: corners.to_vec(),
            normals: vec![normal; 4],
            uvs: vec![[0.0; 2]; 4],
            colors: Vec::new(),
            indices: vec![0, 1, 2, 0, 2, 3, 2, 1, 0, 3, 2, 0],
            normal_map: None,
        }],
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

fn plain(fov: f64) -> Scene3 {
    let mut scene = Scene3::new(PerspectiveCamera::new([0.0; 3], Rotator::default(), fov).unwrap());
    scene.ambient = [0.2; 3];
    let far = 400.0;
    scene.instances = vec![
        slab(
            "wall",
            [
                [far, -900.0, -900.0],
                [far, 900.0, -900.0],
                [far, 900.0, 900.0],
                [far, -900.0, 900.0],
            ],
            [-1.0, 0.0, 0.0],
            [0.6, 0.5, 0.4, 1.0],
        ),
        slab(
            "floor",
            [
                [0.0, -900.0, -80.0],
                [far, -900.0, -80.0],
                [far, 900.0, -80.0],
                [0.0, 900.0, -80.0],
            ],
            [0.0, 0.0, 1.0],
            [0.3, 0.35, 0.4, 1.0],
        ),
        slab(
            "post",
            [
                [300.0, -20.0, -80.0],
                [300.0, 10.0, -80.0],
                [300.0, 10.0, 60.0],
                [300.0, -20.0, 60.0],
            ],
            [-1.0, 0.0, 0.0],
            [0.9, 0.9, 0.8, 1.0],
        ),
    ];
    scene
}

fn with_every_effect(fov: f64) -> Scene3 {
    let mut scene = plain(fov);
    let mut lamp = SpotLight::new([20.0, 30.0, 40.0], Rotator::default());
    lamp.intensity = 6.0;
    lamp.attenuation_radius = 900.0;
    lamp.cast_shadows = true;
    lamp.haze = 0.05;
    scene.spots.push(lamp);
    scene.fog = Fog {
        density: 0.3,
        ..Fog::default()
    };
    scene.ssao.strength = 1.0;
    scene.post.bloom.strength = 0.8;
    scene.post.bloom.threshold = 0.3;
    scene.post.bloom.width = 1.5;
    scene.post.vignette = 0.3;
    scene.post.smooth_edges = true;
    scene
}

fn at(resolution_scale: u32) -> Display {
    Display {
        resolution_scale,
        ..Display::default()
    }
}

fn draw(
    renderer: &Renderer,
    target: &mut OffscreenSurface,
    scene: &Scene3,
    display: &Display,
    overlay: &[PixelRect],
) -> Image {
    let lit = ViewMode::Lit;
    renderer
        .draw3(target, scene, &scene.camera, lit, display, overlay)
        .unwrap();
    assert_eq!(renderer.unusable_light(target, scene, lit), Ok(0));
    renderer.read_offscreen(target).unwrap()
}

fn drawn(renderer: &Renderer, size: (u32, u32), scene: &Scene3, scale: u32) -> Image {
    let mut target = renderer.offscreen(size.0, size.1).unwrap();
    draw(renderer, &mut target, scene, &at(scale), &[])
}

fn is_a_picture(image: &Image) -> bool {
    let bright = |pixel: &[u8]| pixel[..3].iter().map(|part| u32::from(*part)).sum::<u32>();
    let all = image.pixels.chunks_exact(4).map(bright);
    all.clone().max() > all.min().map(|least| least + 30)
}

fn halved(image: &Image) -> Image {
    let (width, height) = (image.width / 2, image.height / 2);
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(right, down)| image.pixel(2 * x + right, 2 * y + down));
            pixels.extend((0..4).map(|part| {
                let sum: u32 = four.iter().map(|pixel| u32::from(pixel[part])).sum();
                ((sum + 2) / 4) as u8
            }));
        }
    }
    Image::new(width, height, pixels).unwrap()
}

fn apart(one: &Image, other: &Image) -> f64 {
    assert_eq!((one.width, one.height), (other.width, other.height));
    let sum: u64 = one
        .pixels
        .iter()
        .zip(&other.pixels)
        .map(|(one, other)| u64::from(one.abs_diff(*other)))
        .sum();
    sum as f64 / one.pixels.len() as f64
}

#[test]
fn odd_tiny_wide_and_tall_pictures_are_drawn_whole_and_lowered() {
    let renderer = Renderer::new(choice()).unwrap();
    let scene = with_every_effect(80.0);
    let mut target = renderer.offscreen(16, 16).unwrap();
    for size in [
        (16, 16),
        (17, 33),
        (333, 187),
        (2561, 91),
        (3841, 64),
        (64, 3841),
    ] {
        renderer
            .resize_offscreen(&mut target, size.0, size.1)
            .unwrap();
        for scale in [100, 95, 50, 25] {
            let image = draw(&renderer, &mut target, &scene, &at(scale), &[]);
            assert_eq!((image.width, image.height), size);
            assert!(is_a_picture(&image), "{size:?} at {scale}");
        }
        let again = drawn(&renderer, size, &scene, 100);
        let kept = draw(&renderer, &mut target, &scene, &at(100), &[]);
        assert!(again == kept, "{size:?} after other sizes");
    }
}

#[test]
fn a_picture_with_twice_the_height_shows_the_same_light() {
    let renderer = Renderer::new(choice()).unwrap();
    let scene = with_every_effect(12.0);
    let usual = drawn(&renderer, (96, 1080), &scene, 100);
    let large = drawn(&renderer, (192, 2160), &scene, 100);
    let difference = apart(&usual, &halved(&large));
    assert!(difference < 1.0, "{difference}");
}

#[test]
fn a_grain_covers_as_much_of_a_tall_picture_as_of_a_usual_one() {
    let renderer = Renderer::new(choice()).unwrap();
    for smooth_edges in [false, true] {
        let mut scene = plain(6.0);
        scene.instances.truncate(1);
        scene.post.grain = 0.4;
        scene.post.smooth_edges = smooth_edges;
        let usual = drawn(&renderer, (64, 1080), &scene, 100);
        let large = drawn(&renderer, (128, 2160), &scene, 100);
        assert!(apart(&usual, &halved(&large)) < 0.1, "{smooth_edges}");
        assert!(is_a_picture(&usual));
    }
}

#[test]
fn a_lowered_picture_is_softer_and_its_text_is_not() {
    let renderer = Renderer::new(choice()).unwrap();
    let scene = with_every_effect(80.0);
    let mut target = renderer.offscreen(321, 181).unwrap();
    let text: Vec<PixelRect> = (0..40)
        .map(|at| PixelRect {
            x0: 20 + 3 * at,
            y0: 30,
            x1: 21 + 3 * at,
            y1: 51,
            color: [255; 4],
        })
        .collect();
    let whole = draw(&renderer, &mut target, &scene, &at(100), &text);
    let plain = draw(&renderer, &mut target, &scene, &Display::default(), &text);
    assert!(whole == plain);
    let mut before = 0.0;
    for scale in [75, 50, 25] {
        let lowered = draw(&renderer, &mut target, &scene, &at(scale), &text);
        for rect in &text {
            for y in rect.y0..rect.y1 {
                assert_eq!(lowered.pixel(rect.x0, y), [255; 4]);
                assert_ne!(lowered.pixel(rect.x1, y), [255; 4]);
            }
        }
        let difference = apart(&whole, &lowered);
        assert!(
            difference > before && difference < 8.0,
            "{scale}: {difference}"
        );
        before = difference;
    }
}

#[test]
fn a_scale_outside_its_range_is_refused() {
    let renderer = Renderer::new(choice()).unwrap();
    let scene = plain(80.0);
    let mut target = renderer.offscreen(32, 32).unwrap();
    for scale in [0, 24, 101] {
        let refused = renderer.draw3(
            &mut target,
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &at(scale),
            &[],
        );
        assert!(refused.unwrap_err().contains("resolution scale"));
    }
}

#[test]
fn a_card_with_a_low_limit_draws_as_large_as_it_can() {
    let graphics = GraphicsDevice::with_sides_up_to(choice(), LEAST_A_CARD_MAY_ALLOW).unwrap();
    assert_eq!(graphics.largest_side(), LEAST_A_CARD_MAY_ALLOW);
    let renderer = Renderer::on_device(&graphics);
    assert!(renderer.offscreen(LEAST_A_CARD_MAY_ALLOW + 1, 64).is_err());
    let scene = with_every_effect(80.0);
    for (window, wanted) in [((3840, 216), (2048, 115)), ((90, 5000), (36, 2048))] {
        let size = surface_size(window.0, window.1, graphics.largest_side()).unwrap();
        assert_eq!(size, wanted);
        for scale in [100, 50] {
            assert!(is_a_picture(&drawn(&renderer, size, &scene, scale)));
        }
    }
}

#[test]
fn a_picture_of_too_many_pixels_is_refused_and_not_tried() {
    let renderer = Renderer::new(choice()).unwrap();
    let side = renderer.graphics().largest_side();
    if side >= 8192 {
        assert!(renderer.offscreen(side, side).is_err());
    }
    let (width, height) = surface_size(side, side, side).unwrap();
    assert!(width == height && width <= side);
}
