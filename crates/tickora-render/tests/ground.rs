use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, Ground, Image, Mesh, MeshInstance, PerspectiveCamera, Primitive,
    Renderer, Rotator, Scene3, ViewMode,
};

const SIDE: u32 = 200;
const GROUND: Ground = Ground {
    step_cm: 100.0,
    steps_between_strong_lines: 10,
    reach_cm: 5000.0,
    line: [255; 4],
    x_axis: [255, 0, 0, 255],
    y_axis: [0, 255, 0, 255],
};

fn scene(mode: ViewMode) -> Scene3 {
    let wall = Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [0.0, 0.0, 1.0, 1.0],
            positions: vec![
                [250.0, -60.0, 0.0],
                [250.0, 60.0, 0.0],
                [250.0, 60.0, 120.0],
                [250.0, -60.0, 120.0],
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    let turn = Rotator::new(-30.0, 0.0, 0.0);
    let camera = PerspectiveCamera::new([-60.0, 30.0, 200.0], turn, 90.0).unwrap();
    let mut scene = Scene3::new(camera);
    scene.background = [0, 0, 0, 255];
    scene.ambient = [f32::from(u8::from(mode == ViewMode::Lit)); 3];
    scene.instances = vec![MeshInstance::new(Arc::new(wall), [0.0; 3])];
    scene
}

fn picture(renderer: &Renderer, mode: ViewMode, ground: Option<&Ground>) -> Image {
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let scene = scene(mode);
    renderer
        .submit3(
            &mut target,
            &scene,
            &scene.camera,
            mode,
            &Display::default(),
            ground,
        )
        .unwrap();
    renderer.read_offscreen(&target).unwrap()
}

#[test]
fn the_ground_shows_its_axes_and_lines_and_what_stands_on_it_hides_them() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    for mode in [ViewMode::Lit, ViewMode::Unlit] {
        let without = picture(&renderer, mode, None);
        let with = picture(&renderer, mode, Some(&GROUND));
        let (mut red, mut green, mut grey, mut wall) = (0, 0, 0, 0);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let [r, g, b, _] = with.pixel(x, y);
                if without.pixel(x, y)[2] > 0 {
                    assert_eq!(with.pixel(x, y), without.pixel(x, y), "{x}, {y}");
                    wall += 1;
                } else if r > 150 && g < 60 {
                    red += 1;
                } else if g > 150 && r < 60 {
                    green += 1;
                } else if r > 60 && r == g && g == b {
                    grey += 1;
                } else if y < SIDE / 8 {
                    assert_eq!([r, g, b], [0; 3], "{x}, {y} is above the horizon");
                }
            }
        }
        assert!(wall > 500 && red > 30 && green > 30 && grey > 300);
    }
}
