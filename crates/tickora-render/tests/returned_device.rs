use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, GraphicsDevice, Image, Mesh, MeshInstance, OffscreenSurface,
    PerspectiveCamera, PixelRect, Primitive, Renderer, Rotator, Scene3, SpotLight, ViewMode,
};

const SIDE: u32 = 96;
const KEPT_ON_THE_CARD: usize = 4;

fn plate(name: &str, depth: f32, half: f32) -> MeshInstance {
    let mesh = Mesh {
        name: name.to_string(),
        primitives: vec![Primitive {
            material: name.to_string(),
            base_color: [1.0; 4],
            positions: vec![
                [depth, -half, -half],
                [depth, half, -half],
                [depth, half, half],
                [depth, -half, half],
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    MeshInstance::new(Arc::new(mesh), [0.0; 3])
}

fn checks(one: [u8; 4], other: [u8; 4]) -> Arc<Image> {
    let pixels = (0..64).flat_map(|at| {
        if (at / 8 + at % 8) % 2 == 0 {
            one
        } else {
            other
        }
    });
    Arc::new(Image::new(8, 8, pixels.collect()).unwrap())
}

fn scene() -> Scene3 {
    let ahead = Rotator::default();
    let mut scene = Scene3::new(PerspectiveCamera::new([0.0; 3], ahead, 90.0).unwrap());
    scene.background = [10, 20, 30, 255];
    scene.ambient = [0.2; 3];
    scene.instances = vec![plate("wall", 300.0, 260.0), plate("board", 180.0, 50.0)];
    let mut lamp = SpotLight::new([0.0, 60.0, 80.0], Rotator::new(-15.0, -10.0, 0.0));
    lamp.intensity = 4.0;
    lamp.attenuation_radius = 1000.0;
    lamp.cast_shadows = true;
    scene.spots = vec![lamp];
    scene.textures = BTreeMap::from([
        (
            "wall".to_string(),
            checks([200, 180, 150, 255], [90, 60, 40, 255]),
        ),
        (
            "board".to_string(),
            checks([40, 200, 40, 255], [200, 40, 200, 255]),
        ),
    ]);
    scene
}

fn draw(renderer: &Renderer, target: &mut OffscreenSurface, scene: &Scene3) -> Result<(), String> {
    let writing = [PixelRect {
        x0: 4,
        y0: 4,
        x1: 40,
        y1: 9,
        color: [255, 255, 255, 128],
    }];
    renderer.graphics().unless_lost(|| {
        renderer.draw3(
            target,
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            &writing,
        )
    })
}

fn made_again() -> (Renderer, OffscreenSurface) {
    let choice = AdapterChoice::from_env().unwrap();
    let renderer = Renderer::on_device(&GraphicsDevice::new(choice).unwrap());
    let target = renderer.offscreen(SIDE, SIDE).unwrap();
    (renderer, target)
}

#[test]
fn a_scene_looks_the_same_on_the_graphics_made_after_a_loss() {
    let scene = scene();
    let display = Display::default();
    let (renderer, mut target) = made_again();
    for _ in 0..KEPT_ON_THE_CARD {
        draw(&renderer, &mut target, &scene).unwrap();
    }
    let before = renderer.read_offscreen(&target).unwrap();
    assert!(renderer.loss().is_none());
    assert!(renderer.graphics().find_loss().is_none());

    renderer.graphics().device().destroy();
    let reason = draw(&renderer, &mut target, &scene).unwrap_err();
    let loss = renderer.loss().unwrap();
    assert_eq!(loss.reason, reason);
    assert!(loss.may_return);
    drop((renderer, target));

    let (renderer, mut target) = made_again();
    renderer
        .preload_offscreen(&mut target, &scene, &display)
        .unwrap();
    for _ in 0..KEPT_ON_THE_CARD {
        draw(&renderer, &mut target, &scene).unwrap();
        assert_eq!(renderer.read_offscreen(&target).unwrap(), before);
    }
    assert_ne!(before.pixel(48, 48), before.pixel(2, 90));
}

#[test]
fn a_fault_of_our_own_is_not_taken_for_a_lost_card() {
    let (renderer, _) = made_again();
    let graphics = renderer.graphics();
    let refused = graphics.unless_lost(|| Err::<(), _>("ours".to_string()));
    assert_eq!(refused, Err("ours".to_string()));
    let broken = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        graphics.unless_lost(|| -> Result<(), String> { panic!("ours") })
    }));
    assert!(broken.is_err());
    assert!(graphics.loss().is_none());
}

#[test]
fn a_loss_nobody_heard_of_is_found_by_asking() {
    let (renderer, _) = made_again();
    renderer.graphics().device().destroy();
    assert!(renderer.graphics().find_loss().is_some());
}
