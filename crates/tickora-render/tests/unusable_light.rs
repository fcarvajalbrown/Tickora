use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, Fog, Mesh, MeshInstance, PerspectiveCamera, Primitive, Renderer,
    Rotator, Scene3, ViewMode,
};

const SIDE: u32 = 32;

fn scene() -> Scene3 {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 80.0).unwrap();
    let mesh = Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [1.0; 4],
            positions: vec![[0.0, -90.0, -90.0], [0.0, 90.0, -90.0], [0.0, 0.0, 90.0]],
            normals: vec![[-1.0, 0.0, 0.0]; 3],
            uvs: vec![[0.0; 2]; 3],
            colors: Vec::new(),
            indices: vec![0, 1, 2, 0, 2, 1],
            normal_map: None,
        }],
    };
    let mut scene = Scene3::new(camera);
    scene.ambient = [0.5; 3];
    scene
        .instances
        .push(MeshInstance::new(Arc::new(mesh), [200.0, 0.0, 0.0]));
    scene
}

#[test]
fn light_that_is_not_a_number_or_has_no_end_is_counted_with_and_without_fog() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let mut unusable = |scene: &Scene3| {
        let (lit, display) = (ViewMode::Lit, Display::default());
        renderer
            .draw3(&mut target, scene, &scene.camera, lit, &display, &[])
            .unwrap();
        renderer.unusable_light(&target, scene, lit).unwrap()
    };
    let foggy = Fog {
        density: 0.5,
        ..Fog::default()
    };
    for fog in [Fog::default(), foggy] {
        let mut scene = scene();
        scene.fog = fog;
        assert_eq!(unusable(&scene), 0);
        for wrong in [f32::NAN, f32::INFINITY, 1e9] {
            scene.instances[0].color = Some([wrong, 1.0, 1.0, 1.0]);
            assert!(unusable(&scene) > 20, "the colour {wrong} with {fog:?}");
            scene.instances[0].color = None;
            scene.ambient = [wrong; 3];
            assert!(unusable(&scene) > 20, "the light {wrong} with {fog:?}");
            scene.ambient = [0.5; 3];
        }
        scene.ambient = [1_000.0; 3];
        assert_eq!(unusable(&scene), 0);
    }
}
