use tickora_mine::component::Generator;
use tickora_mine::{Eye, Mine, creature, look};
use tickora_render::{AdapterChoice, Display, Image, Renderer, Scene3, ViewMode};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const HELD_FRAMES: usize = 40;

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
        .step_by(tiles.len() / 12)
        .enumerate()
        .map(|(step, &tile)| {
            let at = grid.centre(tile);
            let eye = Eye {
                location: [at.x.to_f64(), at.y.to_f64(), look::EYE_HEIGHT_CM],
                yaw: step as f64 * 75.0,
                pitch: -4.0,
            };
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
    let mine = Mine::new(7);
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
