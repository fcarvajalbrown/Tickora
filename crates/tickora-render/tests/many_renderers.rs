use std::collections::BTreeMap;
use std::sync::Arc;
use std::thread;

use tickora_render::{
    AdapterChoice, Display, Image, Mesh, MeshInstance, PerspectiveCamera, Primitive, Renderer,
    Rotator, Scene3, SpotLight, ViewMode,
};

const SIDE: u32 = 64;
const RENDERERS: usize = 6;
const FRAMES: usize = 40;

fn scene() -> Scene3 {
    let mesh = Mesh {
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
    let mut spot = SpotLight::new([0.0, 0.0, 0.0], Rotator::default());
    spot.cast_shadows = true;
    Scene3 {
        background: [0, 0, 0, 255],
        ambient: [0.2; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances: vec![MeshInstance::new(Arc::new(mesh), [0.0; 3])],
        lights: Vec::new(),
        spots: vec![spot],
        textures: BTreeMap::from([(
            "wall".to_string(),
            Arc::new(Image::new(2, 2, [200, 120, 40, 255].repeat(4)).unwrap()),
        )]),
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

#[test]
fn renderers_that_draw_at_the_same_time_neither_hang_nor_disagree() {
    let choice = AdapterChoice::from_env().unwrap();
    let pictures: Vec<Image> = thread::scope(|threads| {
        let running: Vec<_> = (0..RENDERERS)
            .map(|_| {
                threads.spawn(|| {
                    let renderer = Renderer::new(choice).unwrap();
                    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
                    let scene = scene();
                    for _ in 0..FRAMES {
                        renderer
                            .draw3(
                                &mut target,
                                &scene,
                                &scene.camera,
                                ViewMode::Lit,
                                &Display::default(),
                                &[],
                            )
                            .unwrap();
                    }
                    renderer.read_offscreen(&target).unwrap()
                })
            })
            .collect();
        running
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect()
    });
    for picture in &pictures {
        assert_eq!(*picture, pictures[0]);
    }
}
