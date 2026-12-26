use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use tickora_render::{
    AdapterChoice, Display, Image, Material, Mesh, MeshInstance, Mirrors, PerspectiveCamera,
    Primitive, Renderer, Rotator, Sampling, Scene3, ViewMode,
};

const SIDE: u32 = 64;
const WATER: Material = Material {
    color: [0.02; 3],
    ..Material::surface(0.0, 0.05).shining(0.35).mirroring(1.0)
};

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn sheet(material: &str, positions: Vec<[f32; 3]>, normal: [f32; 3]) -> Primitive {
    Primitive {
        material: material.to_string(),
        base_color: [1.0; 4],
        positions,
        normals: vec![normal; 4],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        indices: vec![0, 1, 2, 0, 2, 3],
        colors: Vec::new(),
        normal_map: None,
    }
}

fn pool_before_a_wall(wall: f32, mirrors: Mirrors) -> Scene3 {
    let mesh = Mesh {
        name: "room".to_string(),
        primitives: vec![
            sheet(
                "wall",
                vec![
                    [400.0, -400.0, -100.0],
                    [400.0, 400.0, -100.0],
                    [400.0, 400.0, 300.0],
                    [400.0, -400.0, 300.0],
                ],
                [-1.0, 0.0, 0.0],
            ),
            sheet(
                "water",
                vec![
                    [0.0, 400.0, -100.0],
                    [400.0, 400.0, -100.0],
                    [400.0, -400.0, -100.0],
                    [0.0, -400.0, -100.0],
                ],
                [0.0, 0.0, 1.0],
            ),
        ],
    };
    let mut scene =
        Scene3::new(PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap());
    scene.background = [0, 0, 0, 255];
    scene.ambient = [1.0; 3];
    scene.exposure = 1.0;
    scene.instances = vec![MeshInstance::new(Arc::new(mesh), [0.0; 3])];
    scene.sampling = Sampling::Nearest;
    scene.materials = BTreeMap::from([
        ("water".to_string(), WATER),
        (
            "wall".to_string(),
            Material {
                color: [wall; 3],
                ..Material::surface(0.0, 0.9)
            },
        ),
    ]);
    scene.post.mirrors = mirrors;
    scene
}

fn water_light(wall: f32, mirrors: Mirrors) -> f64 {
    let scene = pool_before_a_wall(wall, mirrors);
    let image: Image = renderer()
        .render3(
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            SIDE,
            SIDE,
        )
        .unwrap()
        .0;
    let rows = (SIDE * 5 / 8)..(SIDE * 7 / 8);
    let columns = (SIDE * 3 / 8)..(SIDE * 5 / 8);
    let mut sum = 0.0;
    for row in rows.clone() {
        for column in columns.clone() {
            sum += f64::from(image.pixel(column, row)[0]);
        }
    }
    sum / f64::from(rows.len() as u32 * columns.len() as u32)
}

#[test]
fn still_water_gives_back_the_lit_wall_behind_it() {
    let shown = water_light(1.0, Mirrors::SHOWN);
    let off = water_light(1.0, Mirrors::OFF);
    assert!(shown > off + 5.0, "shown {shown}, off {off}");
}

#[test]
fn a_wall_gone_dark_does_not_stay_in_the_water() {
    let lit = water_light(1.0, Mirrors::SHOWN);
    let dark = water_light(0.0, Mirrors::SHOWN);
    let off = water_light(0.0, Mirrors::OFF);
    assert!(dark + 5.0 < lit, "dark {dark}, lit {lit}");
    assert!((dark - off).abs() < 3.0, "dark {dark}, off {off}");
}

#[test]
fn more_steps_than_the_most_are_refused() {
    let mirrors = Mirrors {
        steps: Mirrors::MOST_STEPS + 1,
        ..Mirrors::SHOWN
    };
    assert!(mirrors.check().is_err());
}
