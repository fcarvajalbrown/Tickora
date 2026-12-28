use tickora_mine::component::Generator;
use tickora_mine::{Dream, Mine, Start, Tile, creature, look};
use tickora_play::hunter::Act;
use tickora_render::{AdapterChoice, Display, Image, Renderer, Scene3, ViewMode};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;
const HELD_FRAMES: usize = 32;

fn renderer() -> Renderer {
    Renderer::new(AdapterChoice::from_env().unwrap()).unwrap()
}

fn walk(mine: &Mine) -> Vec<Scene3> {
    let grid = mine.grid();
    let running = Generator {
        running: true,
        fuel: 1_000,
    };
    let stopped = Generator {
        running: false,
        fuel: 0,
    };
    let tiles: Vec<_> = grid
        .tiles()
        .filter(|tile| !grid.blocks_walking(*tile))
        .collect();
    tiles
        .iter()
        .step_by(tiles.len() / 6)
        .enumerate()
        .map(|(step, &tile)| {
            let at = (tile.row.into(), tile.column.into());
            let eye = look::eye_at(grid, at, step as f64 * 75.0, -4.0);
            let generator = if step % 3 == 2 { stopped } else { running };
            let mut scene = look::staged(mine, step as u64, eye, generator, step % 4 != 3);
            if step % 2 == 1 {
                let body = creature::Body::of(mine, step as u64, eye.location);
                creature::appear(&mut scene, &body);
            }
            scene
        })
        .collect()
}

fn drawn(renderer: &Renderer, scene: &Scene3) -> Image {
    renderer
        .render3(
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            WIDTH,
            HEIGHT,
        )
        .unwrap()
        .0
}

#[test]
fn a_preloaded_walk_uploads_nothing_new_and_draws_what_a_fresh_renderer_draws() {
    let mine = Mine::starting(7, Start::Underground);
    let scenes = walk(&mine);
    let kept = renderer();
    let mut target = kept.offscreen(WIDTH, HEIGHT).unwrap();
    let mut everything = scenes[0].clone();
    look::stock(&mut everything);
    kept.preload_offscreen(&mut target, &everything, &Display::default())
        .unwrap();
    let uncached = renderer();
    for (step, scene) in scenes.iter().chain(&scenes[..2]).enumerate() {
        for frame in 0..HELD_FRAMES {
            kept.draw3(
                &mut target,
                scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )
            .unwrap();
            let cost = target.cost();
            assert_eq!(cost.textures_uploaded, 0, "step {step} frame {frame}");
            if step > 2 {
                assert_eq!(cost.pipelines_created, 0, "step {step} frame {frame}");
                assert_eq!(cost.allocations, 0, "step {step} frame {frame}");
            }
            if frame == HELD_FRAMES - 1 {
                assert_eq!(cost.chunks_baked, 0, "step {step}");
            }
            if frame == 0 || frame == HELD_FRAMES - 1 {
                let seen = kept.read_offscreen(&target).unwrap();
                assert_eq!(seen, drawn(&uncached, scene), "step {step} frame {frame}");
            }
        }
    }
}

#[test]
fn the_first_picture_of_the_dream_can_be_drawn_and_is_black() {
    let mine = Mine::starting(7, Start::Dream);
    let eye = look::eye_at(mine.grid(), (2.0, 2.0), 0.0, 0.0);
    let picture = drawn(&renderer(), &look::scene3(&mine, 0, eye));
    let brightest = picture.pixels.chunks(4).flat_map(|pixel| &pixel[..3]).max();
    assert_eq!(brightest, Some(&0));
}

fn first_meetings() -> Vec<(&'static str, Scene3, Scene3)> {
    let running = Generator {
        running: true,
        fuel: 1_000,
    };
    let place = Tile::new(9, 7);
    let mine = Mine::starting(1, Start::Underground).with_the_hide_at(place);
    let eye = look::eye_at(mine.grid(), (13.0, 7.0), 0.0, -4.0);
    let mut gallery = look::staged(&mine, 0, eye, running, true);
    creature::vanish(&mut gallery);
    creature::hide::vanish(&mut gallery);
    let ahead = eye.yaw.to_radians();
    let near = [
        eye.location[0] + ahead.cos() * 200.0,
        eye.location[1] + ahead.sin() * 200.0,
    ];

    let mut with_the_stooper = gallery.clone();
    let mut stooper = creature::Body::of(&mine, 0, eye.location);
    (stooper.at, stooper.heading) = (near, eye.yaw + 180.0);
    creature::appear(&mut with_the_stooper, &stooper);

    let mut with_the_hide = gallery.clone();
    let mut hide = creature::hide::Body::of(&mine, 0, eye.location).unwrap();
    hide.at = [near[0], near[1], eye.location[2]];
    creature::hide::appear(&mut with_the_hide, &hide);

    let (his, hers) = (Tile::new(60, 12), Tile::new(57, 12));
    let asleep = Mine::starting(1, Start::Dream)
        .dreaming(Dream::already_in_the_stable)
        .dreaming(|dream| dream.standing_at(his, 0, 0))
        .dreaming(|dream| dream.with_the_mare_at(hers, his, Act::Prowl));
    let with_the_mare = look::scene3(&asleep, 40, look::eye(&asleep));
    let mut stable = with_the_mare.clone();
    assert!(creature::mare::vanish(&mut stable));
    vec![
        ("stooper", gallery.clone(), with_the_stooper),
        ("hide", gallery, with_the_hide),
        ("mare", stable, with_the_mare),
    ]
}

#[test]
fn a_monster_seen_for_the_first_time_finds_everything_it_needs_on_the_card() {
    let renderer = renderer();
    let mut target = renderer.offscreen(WIDTH, HEIGHT).unwrap();
    let meetings = first_meetings();
    let mut everything = meetings[0].1.clone();
    look::stock(&mut everything);
    renderer
        .preload_offscreen(&mut target, &everything, &Display::default())
        .unwrap();
    for (name, empty, with_it) in &meetings {
        let mut draw = |scene: &Scene3| {
            let (camera, plain) = (&scene.camera, Display::default());
            renderer
                .draw3(&mut target, scene, camera, ViewMode::Lit, &plain, &[])
                .unwrap();
            target.cost()
        };
        for _ in 0..HELD_FRAMES {
            draw(empty);
        }
        let first = draw(with_it);
        assert_eq!(first.textures_uploaded, 0, "{name}");
        assert_eq!(first.pipelines_created, 0, "{name}");
        assert_eq!(first.allocations, 0, "{name}");
    }
}

fn all_reposed(mut scene: Scene3, mine: &Mine, tick: u64) -> Scene3 {
    let at = scene.camera.location;
    let mut stooper = creature::Body::of(mine, tick, at);
    stooper.stride(40.0);
    creature::repose(&mut scene, &stooper);
    creature::hide::repose(
        &mut scene,
        creature::hide::Body::of(mine, tick, at).as_ref(),
    );
    let hers = mine
        .dream()
        .and_then(|dream| creature::mare::Body::of(dream, tick, at));
    creature::mare::repose(&mut scene, hers.as_ref());
    scene
}

#[test]
fn a_scene_left_to_be_reposed_is_the_posed_one_once_it_is_reposed() {
    let (hers, his) = (Tile::new(38, 16), Tile::new(38, 12));
    let met = Mine::starting(1, Start::Dream)
        .dreaming(Dream::already_in_the_stable)
        .dreaming(|dream| dream.standing_at(his, 9_000, 0))
        .dreaming(|dream| dream.with_the_mare_at(hers, his, Act::Prowl));
    let mine = || Mine::starting(1, Start::Underground);
    let from = |row, column, yaw| look::eye_at(mine().grid(), (row, column), yaw, -4.0);
    let her_eye = look::eye(&met);
    for (name, mine, eye) in [
        ("the hunter", mine(), from(8.0, 8.0, 90.0)),
        (
            "the hide",
            mine().with_the_hide_at(Tile::new(9, 7)),
            from(11.0, 7.0, 0.0),
        ),
        ("the mare", met, her_eye),
    ] {
        for power in [true, false] {
            let supply = look::Supply::of(power);
            let posed = look::scene3_supplied(&mine, 7, eye, supply);
            let left = look::scene3_to_repose(&mine, 7, eye, supply);
            assert_ne!(posed, left, "{name} is not in the picture");
            assert_eq!(posed.instances.len(), left.instances.len(), "{name}");
            assert!(
                all_reposed(posed, &mine, 7) == all_reposed(left, &mine, 7),
                "{name}, power {power}"
            );
        }
    }
}
