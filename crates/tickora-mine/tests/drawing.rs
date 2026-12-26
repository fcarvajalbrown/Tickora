use tickora_mine::component::Generator;
use tickora_mine::{Mine, Start, creature, look};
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
