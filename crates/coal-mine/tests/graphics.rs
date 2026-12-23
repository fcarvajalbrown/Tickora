use coal_mine::graphics::{Flattened, Graphics, Preset};
use coal_mine::settings::{Field, Settings};
use tickora_mine::component::Generator;
use tickora_mine::{Eye, Mine, Tile, look};
use tickora_render::{AdapterChoice, Display, Image, Renderer, Scene3, ViewMode};

const SIZE: (u32, u32) = (640, 360);
const SWITCHES: [Field; 12] = [
    Field::Shadows,
    Field::ShadowFilter,
    Field::NormalMaps,
    Field::Specular,
    Field::Filtering,
    Field::Fog,
    Field::Haze,
    Field::Bloom,
    Field::Grain,
    Field::Vignette,
    Field::ColourGrade,
    Field::BeamPattern,
];

fn views() -> Vec<Scene3> {
    let mine = Mine::new(1);
    let fuelled = Generator {
        running: true,
        fuel: 1_000,
    };
    [
        ((20, 3), 90.0),
        ((13, 7), 0.0),
        ((8, 6), 270.0),
        ((10, 11), 270.0),
    ]
    .into_iter()
    .map(|((row, column), yaw)| {
        let at = mine.grid().centre(Tile::new(row, column));
        let eye = Eye {
            location: [at.x.to_f64(), at.y.to_f64(), look::EYE_HEIGHT_CM],
            yaw,
            pitch: -8.0,
        };
        look::staged(&mine, 0, eye, fuelled, true)
    })
    .collect()
}

fn draw(renderer: &Renderer, scene: &Scene3, graphics: Graphics) -> Image {
    let mut shown = scene.clone();
    graphics.apply(&mut shown, &mut Flattened::default());
    let display = Display {
        shadow_quality: graphics.shadow_filter,
        ..Display::default()
    };
    renderer
        .render3(
            &shown,
            &shown.camera,
            ViewMode::Lit,
            &display,
            SIZE.0,
            SIZE.1,
        )
        .expect("the frame renders")
        .0
}

#[test]
fn epic_leaves_the_scene_as_built_and_every_switch_changes_the_picture() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let views = views();
    let mut flattened = Flattened::default();
    for scene in &views {
        let mut epic = scene.clone();
        Preset::Epic.graphics().apply(&mut epic, &mut flattened);
        assert!(epic == *scene);
    }
    assert!(flattened.is_empty());
    let before: Vec<Image> = views
        .iter()
        .map(|scene| draw(&renderer, scene, Graphics::default()))
        .collect();
    for field in SWITCHES {
        let mut settings = Settings::default();
        settings.adjust(field, -1);
        let changed: usize = views
            .iter()
            .zip(&before)
            .map(|(scene, epic)| {
                draw(&renderer, scene, settings.graphics)
                    .pixels
                    .chunks(4)
                    .zip(epic.pixels.chunks(4))
                    .filter(|(a, b)| a != b)
                    .count()
            })
            .sum();
        println!("{field:?}: {changed} pixels differ");
        assert!(changed > 200, "{field:?} changed {changed} pixels");
    }
}

#[test]
fn flattened_meshes_are_built_once_each() {
    let mut flattened = Flattened::default();
    let graphics = Preset::Low.graphics();
    for scene in views() {
        graphics.apply(&mut scene.clone(), &mut flattened);
    }
    let after_first = flattened.len();
    for scene in views() {
        let mut flat = scene.clone();
        graphics.apply(&mut flat, &mut flattened);
        assert!(
            flat.instances
                .iter()
                .flat_map(|instance| &instance.mesh.primitives)
                .all(|part| part.normal_map.is_none())
        );
    }
    assert!(after_first > 0);
    assert_eq!(flattened.len(), after_first);
}
