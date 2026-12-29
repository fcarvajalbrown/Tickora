use std::collections::BTreeSet;
use std::time::Instant;

use tickora_core::rng::Rng;
use tickora_editor::fields::{Target, sections};
use tickora_editor::outliner::{Folded, rows};
use tickora_project::{Hundredths, Kinds, Level, Object};

const OBJECTS: u32 = 10_000;
const TIMES: usize = 50;

fn middle(mut work: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = (0..TIMES)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed().as_secs_f64() * 1_000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[TIMES / 2]
}

fn main() -> Result<(), String> {
    let kinds = Kinds::engine();
    let mut rng = Rng::from_seed(8);
    let mut level = Level::new("Large");
    let mut last = Target::World;
    for number in 0..OBJECTS {
        let id = level.fresh_id("point_light", &mut rng);
        last = Target::Object(id.clone());
        let mut object = Object::new(id, "point_light", [Hundredths::ZERO; 3]);
        object.name = format!("Lamp {}", rng.below(OBJECTS));
        object.folder = format!("Floor {}/Room {}", number % 5, number % 40);
        level
            .insert(&kinds, object)
            .map_err(|error| error.to_string())?;
    }
    let none = BTreeSet::new();
    let folded = Folded {
        closed: &none,
        spread: &none,
    };
    let list = middle(|| {
        std::hint::black_box(rows(&level, &kinds, "", folded));
    });
    let search = middle(|| {
        std::hint::black_box(rows(&level, &kinds, "lamp 77", folded));
    });
    let details = middle(|| {
        std::hint::black_box(sections(&level, &kinds, &last));
    });
    println!("{OBJECTS} objects, middle of {TIMES}, in milliseconds");
    println!("list {list:.2}, search {search:.2}, settings of one {details:.3}");
    Ok(())
}
