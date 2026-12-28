use coal_mine::graphics::{Flattened, Graphics, Preset};
use coal_mine::settings::{Field, Settings};
use tickora_app::Picture;
use tickora_app::loading::Parts;
use tickora_mine::component::Generator;
use tickora_mine::{Eye, Mine, Start, Tile, creature, look};
use tickora_render::{AdapterChoice, Display, Image, OffscreenSurface, Renderer, Scene3, ViewMode};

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

struct Painter {
    renderer: Renderer,
    target: OffscreenSurface,
    views: Vec<Scene3>,
}

impl Painter {
    fn new() -> Painter {
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut target = renderer.offscreen(SIZE.0, SIZE.1).unwrap();
        let views = views();
        for scene in &views {
            renderer
                .preload_offscreen(&mut target, scene, &Display::default())
                .unwrap();
        }
        Painter {
            renderer,
            target,
            views,
        }
    }

    fn pictures(&mut self, graphics: Graphics) -> Vec<Image> {
        let display = Display {
            shadow_quality: graphics.shadow_filter,
            ..Display::default()
        };
        let Painter {
            renderer,
            target,
            views,
        } = self;
        let draw = |scene: &Scene3| {
            let mut shown = scene.clone();
            graphics.apply(&mut shown, &mut Flattened::default());
            renderer
                .draw3(target, &shown, &shown.camera, ViewMode::Lit, &display, &[])
                .expect("the frame renders");
            renderer
                .read_offscreen(target)
                .expect("the frame is read back")
        };
        views.iter().map(draw).collect()
    }
}

const SEEN: u8 = 8;
const SEEN_WHERE_SUBTLE: u8 = 2;

fn visibly_changed(from: &[Image], to: &[Image], level: u8) -> usize {
    from.iter()
        .zip(to)
        .map(|(from, to)| {
            to.pixels
                .chunks(4)
                .zip(from.pixels.chunks(4))
                .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > level))
                .count()
        })
        .sum()
}

#[test]
fn every_preset_looks_unlike_the_one_below_it() {
    let mut painter = Painter::new();
    let pictures = Preset::ALL.map(|preset| (preset, painter.pictures(preset.graphics())));
    for pair in pictures.windows(2) {
        let [(below, from), (above, to)] = pair else {
            unreachable!()
        };
        let changed = visibly_changed(from, to, SEEN);
        println!("{below:?} to {above:?}: {changed} pixels differ");
        assert!(changed > 1_000, "{above:?} changed {changed} pixels");
    }
}

#[test]
fn epic_adds_only_real_surfaces_and_smooth_edges_and_every_switch_changes_the_picture() {
    let mut painter = Painter::new();
    let mut flattened = Flattened::default();
    for scene in &painter.views {
        let mut epic = scene.clone();
        Preset::Epic.graphics().apply(&mut epic, &mut flattened);
        let mut built = scene.clone();
        tickora_mine::real_surfaces(&mut built.materials);
        built.post.smooth_edges = true;
        assert!(epic == built);
    }
    assert!(flattened.is_empty());
    let default = painter.pictures(Graphics::default());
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
        let changed = visibly_changed(&default, &painter.pictures(settings.graphics), level);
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

#[test]
fn a_mine_sent_in_parts_is_the_one_sent_whole_and_builds_nothing_later() {
    let display = Display::default();
    let scene = views().remove(1);
    let mut everything = scene.clone();
    look::stock(&mut everything);
    let pictures = [false, true].map(|in_parts| {
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut target = renderer.offscreen(SIZE.0, SIZE.1).unwrap();
        if in_parts {
            let mut parts = Parts::of(Picture::new(everything.clone(), Vec::new()));
            while let Some(part) = parts.with_more() {
                renderer
                    .preload_offscreen(&mut target, &part.scene, &display)
                    .unwrap();
                renderer.draw_flat(&mut target, &[]).unwrap();
            }
        } else {
            renderer
                .preload_offscreen(&mut target, &everything, &display)
                .unwrap();
        }
        let sent = target.cached_textures();
        let lit = ViewMode::Lit;
        renderer
            .draw3(&mut target, &scene, &scene.camera, lit, &display, &[])
            .unwrap();
        assert_eq!(target.cost().pipelines_created, 0, "in parts: {in_parts}");
        assert_eq!(target.cost().textures_uploaded, 0, "in parts: {in_parts}");
        (sent, renderer.read_offscreen(&target).unwrap())
    });
    assert_eq!(pictures[0].0, pictures[1].0);
    assert!(pictures[0].1 == pictures[1].1);
}
