use coal_mine::graphics::{Flattened, Graphics, Preset};
use coal_mine::settings::{Field, Settings};
use tickora_mine::component::Generator;
use tickora_mine::{Eye, Mine, Start, Tile, creature, look};
use tickora_render::{AdapterChoice, Display, Image, Renderer, Scene3, ViewMode};

const SIZE: (u32, u32) = (640, 360);
const SWITCHES: [Field; 15] = [
    Field::Shadows,
    Field::ShadowFilter,
    Field::ContactShadows,
    Field::NormalMaps,
    Field::Specular,
    Field::RealSurfaces,
    Field::SmoothEdges,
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
    let mine = Mine::starting(1, Start::Underground);
    let fuelled = Generator {
        running: true,
        fuel: 1_000,
    };
    [
        ((20, 3), 90.0),
        ((13, 7), 0.0),
        ((8, 6), 270.0),
        ((10, 11), 270.0),
        ((8, 8), 0.0),
        ((1, 8), 90.0),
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

const SEEN: u8 = 8;
const SEEN_WHERE_SUBTLE: u8 = 2;

fn visibly_changed(
    renderer: &Renderer,
    scenes: &[Scene3],
    (from, to): (Graphics, Graphics),
    level: u8,
) -> usize {
    scenes
        .iter()
        .map(|scene| {
            draw(renderer, scene, to)
                .pixels
                .chunks(4)
                .zip(draw(renderer, scene, from).pixels.chunks(4))
                .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > level))
                .count()
        })
        .sum()
}

#[test]
fn every_preset_looks_unlike_the_one_below_it() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let views = views();
    for pair in Preset::ALL.windows(2) {
        let changed = visibly_changed(
            &renderer,
            &views,
            (pair[0].graphics(), pair[1].graphics()),
            SEEN,
        );
        println!("{:?} to {:?}: {changed} pixels differ", pair[0], pair[1]);
        assert!(changed > 1_000, "{pair:?} changed {changed} pixels");
    }
}

#[test]
fn epic_adds_only_real_surfaces_and_smooth_edges_and_every_switch_changes_the_picture() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let views = views();
    let mut flattened = Flattened::default();
    for scene in &views {
        let mut epic = scene.clone();
        Preset::Epic.graphics().apply(&mut epic, &mut flattened);
        let mut built = scene.clone();
        tickora_mine::real_surfaces(&mut built.materials);
        built.post.smooth_edges = true;
        assert!(epic == built);
    }
    assert!(flattened.is_empty());
    for field in SWITCHES {
        let mut settings = Settings::default();
        settings.adjust(field, -1);
        if field == Field::Filtering {
            settings.graphics.filtering = Preset::Low.graphics().filtering;
        }
        let level = if matches!(
            field,
            Field::Grain | Field::Vignette | Field::ContactShadows
        ) {
            SEEN_WHERE_SUBTLE
        } else {
            SEEN
        };
        let pair = (Graphics::default(), settings.graphics);
        let changed = visibly_changed(&renderer, &views, pair, level);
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

#[test]
fn a_creature_in_a_new_pose_every_frame_leaves_nothing_behind() {
    let mut flattened = Flattened::default();
    let mine = Mine::starting(1, Start::Underground);
    let mut body = creature::Body::of(&mine, 0, [0.0, 0.0, look::EYE_HEIGHT_CM]);
    let scene = views().remove(0);
    let mut kept = Vec::new();
    for frame in 0..20 {
        let mut walking = scene.clone();
        body.stride(f64::from(frame) * 5.0);
        creature::appear(&mut walking, &body);
        Preset::Low.graphics().apply(&mut walking, &mut flattened);
        kept.push(flattened.len());
    }
    assert_eq!(kept[1], kept[19], "{kept:?}");
}
