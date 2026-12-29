use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, Image, MeshInstance, PerspectiveCamera, PixelRect, Primitive, Renderer,
    Rotator, Scene3, ViewMode,
};

const SIDE: u32 = 64;

fn scene(texture: Arc<Image>) -> Scene3 {
    let mesh = tickora_render::Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [1.0; 4],
            positions: vec![
                [200.0, -60.0, -60.0],
                [200.0, 60.0, -60.0],
                [200.0, 60.0, 60.0],
                [200.0, -60.0, 60.0],
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    Scene3 {
        background: [10, 20, 30, 255],
        ambient: [1.0; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances: vec![MeshInstance::new(Arc::new(mesh), [0.0; 3])],
        lights: Vec::new(),
        spots: Vec::new(),
        textures: BTreeMap::from([("wall".to_string(), texture)]),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Default::default(),
        fog: Default::default(),
        fog_areas: Vec::new(),
        indirect: Default::default(),
        ssao: Default::default(),
        post: Default::default(),
        effects: Default::default(),
        tick: 0,
        camera: PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap(),
        lamp_boxes_ahead: false,
        levels_ahead: Vec::new(),
    }
}

fn solid(color: [u8; 4]) -> Arc<Image> {
    Arc::new(Image::new(2, 2, color.repeat(4)).unwrap())
}

#[test]
fn the_window_recording_matches_render3_caches_textures_and_blends_the_overlay() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let display = Display::default();
    let first = solid([200, 40, 40, 255]);
    let second = solid([40, 200, 40, 255]);
    for texture in [&first, &first, &second] {
        let scene = scene(texture.clone());
        let (expected, _) = renderer
            .render3(&scene, &scene.camera, ViewMode::Lit, &display, SIDE, SIDE)
            .unwrap();
        renderer
            .draw3(
                &mut target,
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &display,
                &[],
            )
            .unwrap();
        assert_eq!(renderer.read_offscreen(&target).unwrap(), expected);
        assert_eq!(target.cached_textures(), 1);
    }
    assert_eq!(Arc::strong_count(&first), 1);
    let scene = scene(second);
    let overlay = [PixelRect {
        x0: 0,
        y0: 0,
        x1: 8,
        y1: 8,
        color: [255, 255, 255, 128],
    }];
    renderer
        .draw3(
            &mut target,
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &display,
            &[],
        )
        .unwrap();
    let plain = renderer.read_offscreen(&target).unwrap();
    renderer
        .draw3(
            &mut target,
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &display,
            &overlay,
        )
        .unwrap();
    let covered = renderer.read_offscreen(&target).unwrap();
    for channel in 0..3 {
        let under = f64::from(plain.pixel(3, 3)[channel]);
        let blended = under + (255.0 - under) * 128.0 / 255.0;
        assert!((f64::from(covered.pixel(3, 3)[channel]) - blended).abs() <= 1.0);
    }
    assert_eq!(covered.pixel(20, 20), plain.pixel(20, 20));
}

#[test]
fn a_resized_picture_matches_a_new_one_and_uploads_nothing_again() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let display = Display::default();
    let scene = scene(solid([200, 40, 40, 255]));
    let overlay = [PixelRect {
        x0: 4,
        y0: 4,
        x1: 12,
        y1: 9,
        color: [255, 255, 255, 255],
    }];
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    for (width, height) in [(SIDE, SIDE), (96, 40), (33, 70), (33, 70)] {
        renderer
            .resize_offscreen(&mut target, width, height)
            .unwrap();
        assert_eq!(target.size(), (width, height));
        let mut fresh = renderer.offscreen(width, height).unwrap();
        for surface in [&mut target, &mut fresh] {
            renderer
                .draw3(
                    surface,
                    &scene,
                    &scene.camera,
                    ViewMode::Lit,
                    &display,
                    &overlay,
                )
                .unwrap();
        }
        let resized = renderer.read_offscreen(&target).unwrap();
        assert_eq!(resized, renderer.read_offscreen(&fresh).unwrap());
        let first = (width, height) == (SIDE, SIDE);
        assert_eq!(target.cost().textures_uploaded, u32::from(first));
        assert_eq!(fresh.cost().textures_uploaded, 1);
    }
    assert!(renderer.resize_offscreen(&mut target, 0, 40).is_err());
    assert_eq!(target.size(), (33, 70));
}
