#[path = "../tests/support/mod.rs"]
mod support;

use std::time::Instant;

use tickora_core::rng::Rng;
use tickora_project::Level;

const OBJECTS: usize = 10_000;
const RUNS: usize = 11;

fn middle(mut run: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[RUNS / 2]
}

fn main() {
    let kinds = support::kinds();
    let mut rng = Rng::from_seed(1);
    let mut level = Level::new("Large");
    while level.objects().len() < OBJECTS {
        let more = support::random_level(&kinds, &mut rng, 100);
        for object in more.objects() {
            if level.objects().len() < OBJECTS && level.object(object.id()).is_none() {
                level.insert(&kinds, object.clone()).unwrap();
            }
        }
    }
    let text = level.write();
    let write = middle(|| assert_eq!(level.write().len(), text.len()));
    let read = middle(|| drop(Level::read(&kinds, text.as_bytes()).unwrap()));
    println!(
        "{OBJECTS} objects, {} KB: write {write:.1} ms, read {read:.1} ms",
        text.len() / 1024
    );
}
