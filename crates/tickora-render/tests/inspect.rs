use std::path::PathBuf;
use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, GraphicsDevice, Image, Inspector, Lines, Mesh, MeshInstance,
    OffscreenSurface, PerspectiveCamera, Renderer, Rotator, Scene3, ViewMode, layer_color, skipped,
};

const SIDE: u32 = 128;
const WHITE: [u8; 4] = [255; 4];

struct Table {
    renderer: Renderer,
    surface: OffscreenSurface,
    inspector: Inspector,
    scene: Scene3,
}

fn cube(x: f64, y: f64) -> MeshInstance {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/gen/render_fixtures/meshes/cube.glb");
    let mut cube = MeshInstance::new(Arc::new(Mesh::load(&path).unwrap()), [x, y, 0.0]);
    cube.color = Some([0.1, 0.1, 0.1, 1.0]);
    cube
}

impl Table {
    fn new(instances: Vec<MeshInstance>) -> Table {
        let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
        let renderer = Renderer::on_device(&graphics);
        let surface = renderer.offscreen(SIDE, SIDE).unwrap();
        let camera = PerspectiveCamera::new([0.0, 0.0, 50.0], Rotator::default(), 90.0).unwrap();
        let mut scene = Scene3::new(camera);
        scene.instances = instances;
        let mut table = Table {
            renderer,
            surface,
            inspector: Inspector::new(&graphics),
            scene,
        };
        table.draw();
        table
    }

    fn draw(&mut self) {
        let camera = self.scene.camera;
        self.renderer
            .submit3(
                &mut self.surface,
                &self.scene,
                &camera,
                ViewMode::Unlit,
                &Display::default(),
                None,
            )
            .unwrap();
    }

    fn picture(&self) -> Image {
        self.renderer.read_offscreen(&self.surface).unwrap()
    }
}

fn bright(image: &Image) -> usize {
    image
        .pixels
        .chunks_exact(4)
        .filter(|pixel| pixel[0] > 200)
        .count()
}

#[test]
fn edges_lie_on_the_picture_and_those_behind_a_surface_are_not_drawn() {
    let mut near = Table::new(vec![cube(250.0, 0.0)]);
    let camera = near.scene.camera;
    assert_eq!(bright(&near.picture()), 0);
    near.inspector
        .edges(&near.surface, &near.scene, &camera, WHITE);
    let alone = near.picture();
    assert!(bright(&alone) > 50);
    let mut both = Table::new(vec![cube(250.0, 0.0), cube(600.0, 0.0)]);
    both.inspector
        .edges(&both.surface, &both.scene, &camera, WHITE);
    let hidden = both.picture();
    let difference = bright(&hidden).abs_diff(bright(&alone));
    assert!(difference <= 8, "{difference} pixels of a hidden cube");
}

#[test]
fn each_surface_drawn_on_a_pixel_adds_one_layer() {
    let far_to_near = vec![cube(900.0, 0.0), cube(300.0, 0.0)];
    let mut table = Table::new(far_to_near);
    let camera = table.scene.camera;
    table
        .inspector
        .layers(&table.surface, &table.scene, &camera);
    let picture = table.picture();
    let middle = picture.pixel(SIDE / 2, SIDE / 2);
    let known: Vec<[u8; 3]> = (2..=4).map(layer_color).collect();
    assert!(
        known.contains(&[middle[0], middle[1], middle[2]]),
        "{middle:?}"
    );
    assert_eq!(picture.pixel(1, 1), [0, 0, 0, 255]);
}

#[test]
fn a_line_behind_a_surface_is_fainter_than_one_before_it() {
    let brightness_at = |x: f32| {
        let mut table = Table::new(vec![cube(300.0, 0.0)]);
        let camera = table.scene.camera;
        let line = Lines {
            ends: vec![[x, -10.0, 50.0], [x, 10.0, 50.0]],
            color: WHITE,
        };
        let plain = table.picture();
        table
            .inspector
            .lines(&table.surface, &table.scene, &camera, &[line]);
        let drawn = table.picture();
        let pairs = drawn.pixels.iter().zip(&plain.pixels);
        pairs
            .map(|(one, other)| one.abs_diff(*other))
            .max()
            .unwrap()
    };
    let (before, behind) = (brightness_at(100.0), brightness_at(700.0));
    assert!(behind > 10 && before > behind * 2, "{before} and {behind}");
}

#[test]
fn a_moved_mesh_is_seen_in_its_new_place() {
    let mut table = Table::new(vec![cube(300.0, 0.0)]);
    let camera = table.scene.camera;
    table
        .inspector
        .layers(&table.surface, &table.scene, &camera);
    let first = table.picture();
    table.scene.instances[0].location[1] += 80.0;
    table
        .inspector
        .layers(&table.surface, &table.scene, &camera);
    assert_ne!(table.picture(), first);
}

#[test]
fn what_is_said_to_be_skipped_is_what_the_renderer_does_not_draw() {
    let mut table = Table::new(vec![
        cube(300.0, 0.0),
        cube(600.0, 0.0),
        cube(600.0, 400.0),
        cube(-300.0, 0.0),
        cube(300.0, 900.0),
    ]);
    let camera = table.scene.camera;
    let mut check = |wanted: [bool; 5]| {
        table.draw();
        let skipped = skipped(&table.scene, &camera, (SIDE, SIDE));
        assert_eq!(skipped, wanted);
        let drawn = table.scene.instances.iter().zip(&skipped);
        let drawn = drawn.filter(|(_, skipped)| !**skipped);
        let triangles: usize = drawn.map(|(cube, _)| cube.mesh.triangle_count()).sum();
        assert_eq!(table.surface.cost().triangles as usize, triangles);
        table.scene.instances[0].hides = Some([[-49.0, -49.0, 1.0], [49.0, 49.0, 99.0]]);
    };
    check([false, false, false, true, true]);
    check([false, true, false, true, true]);
}

#[test]
fn lines_over_things_that_move_and_stop_are_hidden_as_by_a_new_inspector() {
    let line = [Lines {
        ends: vec![[300.0, -400.0, 50.0], [300.0, 400.0, 50.0]],
        color: WHITE,
    }];
    let mut table = Table::new(vec![cube(200.0, -90.0), cube(200.0, 90.0)]);
    for (index, y) in [(0, -90.0), (0, -60.0), (0, -30.0), (1, 60.0), (0, -30.0)] {
        table.scene.instances[index].location[1] = y;
        let camera = table.scene.camera;
        table.draw();
        table
            .inspector
            .lines(&table.surface, &table.scene, &camera, &line);
        let kept = table.picture();
        table.draw();
        Inspector::new(table.renderer.graphics()).lines(
            &table.surface,
            &table.scene,
            &camera,
            &line,
        );
        assert!(kept.pixels == table.picture().pixels, "{index} {y}");
        assert!(bright(&kept) > 0);
    }
}
