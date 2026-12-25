use std::sync::Barrier;
use std::thread;

use tickora_editor::layout::LayoutFile;
use tickora_editor::picture::Screenless;
use tickora_render::{AdapterChoice, GraphicsDevice};

const WINDOWS: usize = 4;
const ROUNDS: usize = 40;
const SIZE: (u32, u32) = (320, 200);

#[test]
fn editors_opened_at_the_same_moment_leave_the_memory_whole() {
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let together = Barrier::new(WINDOWS);
    thread::scope(|threads| {
        for _ in 0..WINDOWS {
            threads.spawn(|| {
                for _ in 0..ROUNDS {
                    together.wait();
                    let editor = Screenless::new(&graphics, LayoutFile::none(), None, SIZE);
                    together.wait();
                    drop(editor.unwrap());
                }
            });
        }
    });
}
