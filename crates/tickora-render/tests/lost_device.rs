use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;

use tickora_render::{
    AdapterChoice, Display, GraphicsDevice, OffscreenSurface, PerspectiveCamera, Renderer, Rotator,
    Scene3, ViewMode,
};

fn empty() -> Scene3 {
    Scene3 {
        background: [10, 20, 30, 255],
        ambient: [1.0; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances: Vec::new(),
        lights: Vec::new(),
        spots: Vec::new(),
        textures: BTreeMap::new(),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Default::default(),
        fog: Default::default(),
        fog_areas: Vec::new(),
        emitters: Vec::new(),
        waters: Vec::new(),
        indirect: Default::default(),
        ssao: Default::default(),
        post: Default::default(),
        tick: 0,
        camera: PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap(),
    }
}

fn draw(renderer: &Renderer, surface: &mut OffscreenSurface) -> String {
    let scene = empty();
    let drawn = panic::catch_unwind(AssertUnwindSafe(|| {
        renderer.draw3(
            surface,
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            &[],
        )
    }));
    match drawn {
        Ok(result) => format!("{result:?}"),
        Err(_) => "panic".to_string(),
    }
}

#[test]
fn drawing_on_a_lost_device_says_nothing_and_does_not_panic() {
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let renderer = Renderer::on_device(&graphics);
    let mut used = renderer.offscreen(64, 64).unwrap();
    let mut fresh = renderer.offscreen(64, 64).unwrap();
    assert_eq!(draw(&renderer, &mut used), "Ok(())");
    let (lost, heard) = mpsc::channel();
    graphics
        .device()
        .set_device_lost_callback(move |reason, _| {
            let _ = lost.send(format!("{reason:?}"));
        });
    graphics.device().destroy();
    let same_size = draw(&renderer, &mut used);
    renderer.resize_offscreen(&mut fresh, 96, 80).unwrap();
    let new_size = draw(&renderer, &mut fresh);
    let told: Vec<String> = heard.try_iter().collect();
    assert_eq!([same_size, new_size], ["Ok(())", "Ok(())"]);
    assert_eq!(told, ["Destroyed"]);
}
