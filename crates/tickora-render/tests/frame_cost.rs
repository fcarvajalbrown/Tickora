use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Bloom, Display, Effect, EffectCost, FrameCost, Image, Mesh, MeshInstance,
    OffscreenSurface, PerspectiveCamera, PixelRect, Primitive, Renderer, Rotator, Scene3,
    SpotLight, Ssao, ViewMode,
};

const SIDE: u32 = 64;
const SETTLED: usize = 40;

fn wall(material: &str, quads: usize) -> Arc<Mesh> {
    let corners = [
        [200.0, -60.0, -60.0],
        [200.0, 60.0, -60.0],
        [200.0, 60.0, 60.0],
        [200.0, -60.0, 60.0],
    ];
    Arc::new(Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            positions: corners.to_vec(),
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            indices: [vec![0, 1, 2, 0, 2, 3], vec![0; 6 * (quads - 1)]].concat(),
            colors: Vec::new(),
            normal_map: None,
        }],
    })
}

fn scene(instances: Vec<MeshInstance>) -> Scene3 {
    let mut spot = SpotLight::new([0.0, 0.0, 0.0], Rotator::default());
    spot.cast_shadows = true;
    Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.2; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances,
        lights: Vec::new(),
        spots: vec![spot],
        textures: BTreeMap::new(),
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

fn renderer() -> Renderer {
    Renderer::new(AdapterChoice::from_env().unwrap()).unwrap()
}

fn draw(renderer: &Renderer, target: &mut OffscreenSurface, scene: &Scene3) -> FrameCost {
    renderer
        .draw3(
            target,
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            &[],
        )
        .unwrap();
    target.cost()
}

fn assert_like_a_fresh_renderer(renderer: &Renderer, target: &OffscreenSurface, scene: &Scene3) {
    let fresh = self::renderer();
    let mut fresh_target = fresh.offscreen(SIDE, SIDE).unwrap();
    draw(&fresh, &mut fresh_target, scene);
    assert!(
        renderer.read_offscreen(target).unwrap() == fresh.read_offscreen(&fresh_target).unwrap()
    );
}

#[test]
fn no_phase_is_negative_on_a_frame_that_uploads_a_texture() {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let mut scene = scene(vec![MeshInstance::new(wall("wall", 1), [0.0; 3])]);
    scene.textures.insert(
        "wall".to_string(),
        Arc::new(Image::new(2048, 2048, [200, 120, 40, 255].repeat(2048 * 2048)).unwrap()),
    );
    let cost = draw(&renderer, &mut target, &scene);
    assert_eq!(cost.textures_uploaded, 1);
    for phase in [
        cost.geometry_ms,
        cost.shadows_ms,
        cost.textures_ms,
        cost.pipelines_ms,
        cost.record_ms,
        cost.submit_ms,
        cost.gpu_wait_ms,
    ] {
        assert!(phase >= 0.0, "{cost:?}");
    }
}

#[test]
fn a_still_scene_uploads_no_shadow_casters_again() {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let scene = scene(vec![MeshInstance::new(wall("wall", 1_000), [0.0; 3])]);
    for _ in 0..SETTLED {
        draw(&renderer, &mut target, &scene);
    }
    let cost = draw(&renderer, &mut target, &scene);
    assert!(cost.uploaded_kb <= 4, "{cost:?}");
    assert_like_a_fresh_renderer(&renderer, &target, &scene);
}

#[test]
fn only_the_caster_that_moved_is_uploaded_again() {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let small = wall("crate", 1);
    let mut scene = scene(vec![
        MeshInstance::new(wall("back", 1_000), [100.0, 0.0, 0.0]),
        MeshInstance::new(small, [-50.0, 0.0, 0.0]),
    ]);
    for _ in 0..SETTLED {
        draw(&renderer, &mut target, &scene);
    }
    for step in 1..5 {
        scene.instances[1].location[1] = f64::from(step) * 20.0;
        let cost = draw(&renderer, &mut target, &scene);
        assert!(cost.uploaded_kb <= 8, "{cost:?}");
        assert_like_a_fresh_renderer(&renderer, &target, &scene);
    }
    scene.spots[0].rotation.yaw = 10.0;
    draw(&renderer, &mut target, &scene);
    assert_like_a_fresh_renderer(&renderer, &target, &scene);
    scene.instances.remove(0);
    draw(&renderer, &mut target, &scene);
    assert_like_a_fresh_renderer(&renderer, &target, &scene);
}

#[test]
fn the_graphics_card_times_each_effect_that_is_on() {
    let renderer = renderer();
    let mut target = renderer.offscreen(512, 512).unwrap();
    let mut scene = scene(vec![MeshInstance::new(wall("wall", 20_000), [0.0; 3])]);
    assert_eq!(draw(&renderer, &mut target, &scene).effects, None);
    if !renderer.time_effects(&mut target).unwrap() {
        assert_eq!(draw(&renderer, &mut target, &scene).effects, None);
        return;
    }
    let mut timed = |scene: &mut Scene3| -> EffectCost {
        draw(&renderer, &mut target, scene);
        for spot in &mut scene.spots {
            spot.rotation.yaw += 1.0;
        }
        draw(&renderer, &mut target, scene).effects.unwrap()
    };
    let plain = timed(&mut scene);
    for on in [Effect::Shadows, Effect::Surfaces, Effect::Grade] {
        assert!(plain.milliseconds(on) > 0.0, "{on:?}: {plain:?}");
    }
    for off in [Effect::ContactShadows, Effect::Fog, Effect::Bloom] {
        assert_eq!(plain.milliseconds(off), 0.0, "{off:?}: {plain:?}");
    }
    scene.spots.clear();
    scene.ssao = Ssao {
        strength: 1.0,
        radius: 150.0,
    };
    scene.post.bloom = Bloom {
        strength: 1.0,
        ..Bloom::default()
    };
    let changed = timed(&mut scene);
    assert!(changed.milliseconds(Effect::ContactShadows) > 0.0);
    assert!(changed.milliseconds(Effect::Bloom) > 0.0);
    assert!(changed.milliseconds(Effect::Shadows) < plain.milliseconds(Effect::Shadows));
}

#[test]
fn an_unchanged_overlay_is_uploaded_once() {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let scene = scene(Vec::new());
    let mut rects = vec![
        PixelRect {
            x0: 4,
            y0: 4,
            x1: 12,
            y1: 12,
            color: [255, 0, 0, 255],
        };
        1_000
    ];
    let mut show = |rects: &[PixelRect]| {
        renderer
            .draw3(
                &mut target,
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                rects,
            )
            .unwrap();
        let red = renderer.read_offscreen(&target).unwrap().pixels[4 * (6 * SIDE as usize + 6)];
        (target.cost().uploaded_kb, red)
    };
    let (first, red) = show(&rects);
    assert!(first > 50 && red == 255);
    let (again, red) = show(&rects);
    assert!(again <= 4 && red == 255);
    let (none, red) = show(&[]);
    assert!(none <= 4 && red < 255);
    let (back, red) = show(&rects);
    assert!(back <= 4 && red == 255);
    rects.iter_mut().for_each(|rect| rect.color[0] = 0);
    let (changed, red) = show(&rects);
    assert!(changed > 50 && red == 0);
}

#[test]
fn a_still_lamp_draws_its_shadow_once_and_repeats_are_counted() {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let crate_side = wall("crate", 1);
    let mut scene = scene(vec![
        MeshInstance::new(crate_side.clone(), [0.0; 3]),
        MeshInstance::new(crate_side, [100.0, 0.0, 0.0]),
    ]);
    let first = draw(&renderer, &mut target, &scene);
    assert_eq!((first.triangles, first.shadow_triangles), (4, 4));
    let second = draw(&renderer, &mut target, &scene);
    assert_eq!((second.triangles, second.shadow_triangles), (4, 0));
    scene.camera.rotation.yaw = 180.0;
    let away = draw(&renderer, &mut target, &scene);
    assert_eq!((away.triangles, away.shadow_triangles), (0, 0));
    scene.camera.rotation.yaw = 0.0;
    draw(&renderer, &mut target, &scene);
    assert_like_a_fresh_renderer(&renderer, &target, &scene);
}

#[test]
fn what_a_wall_hides_is_left_out_and_the_picture_stays_the_same() {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let mut scene = scene(vec![
        MeshInstance::new(wall("front", 1), [0.0; 3]),
        MeshInstance::new(wall("behind", 1), [150.0, 0.0, 0.0]),
        MeshInstance::new(wall("beside", 1), [150.0, 200.0, 0.0]),
    ]);
    let open = draw(&renderer, &mut target, &scene);
    let before = renderer.read_offscreen(&target).unwrap();
    scene.instances[0].hides = Some([[200.0, -60.0, -60.0], [210.0, 60.0, 60.0]]);
    let shut = draw(&renderer, &mut target, &scene);
    assert_eq!((open.triangles, shut.triangles), (6, 4));
    assert!(renderer.read_offscreen(&target).unwrap() == before);
    let camera = scene.camera;
    let mut lines = |scene: &Scene3| {
        renderer
            .draw3(
                &mut target,
                scene,
                &camera,
                ViewMode::Wireframe,
                &Display::default(),
                &[],
            )
            .unwrap();
        renderer.read_offscreen(&target).unwrap()
    };
    let through_the_wall = lines(&scene);
    scene.instances[0].hides = None;
    assert!(through_the_wall == lines(&scene));
}
