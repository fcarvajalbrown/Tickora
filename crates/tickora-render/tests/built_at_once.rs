use std::sync::Barrier;
use std::thread;

use tickora_render::{AdapterChoice, GraphicsDevice, Renderer};

const DEVICES: usize = 4;
const ROUNDS: usize = 40;

#[test]
fn renderers_built_at_the_same_moment_leave_the_memory_whole() {
    let choice = AdapterChoice::from_env().unwrap();
    let together = Barrier::new(DEVICES);
    thread::scope(|threads| {
        for _ in 0..DEVICES {
            threads.spawn(|| {
                let graphics = GraphicsDevice::new(choice).unwrap();
                drop(Renderer::on_device(&graphics));
                for _ in 0..ROUNDS {
                    together.wait();
                    let renderer = Renderer::on_device(&graphics);
                    together.wait();
                    drop(renderer);
                }
            });
        }
    });
}
