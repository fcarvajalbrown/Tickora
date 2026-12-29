use tickora_core::rng::Rng;
use tickora_render::{Display, Effect, FrameCost, Renderer, Scene3, ViewMode};

const WARM_UP: usize = 30;
const ROUNDS: usize = 150;

fn middle(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn processor(cost: &FrameCost) -> f64 {
    cost.geometry_ms
        + cost.shadows_ms
        + cost.textures_ms
        + cost.pipelines_ms
        + cost.record_ms
        + cost.submit_ms
}

pub type Variant = (String, Scene3);

pub fn timed(renderer: &Renderer, title: &str, variants: &[Variant]) -> Result<(), String> {
    let display = Display::default();
    let mut rng = Rng::from_seed(7);
    let mut target = renderer.offscreen(1920, 1080)?;
    renderer.time_effects(&mut target)?;
    for (_, scene) in variants {
        renderer.preload_offscreen(&mut target, scene, &display)?;
    }
    let mut spent: Vec<Vec<[f64; 3]>> = vec![Vec::new(); variants.len()];
    let mut order: Vec<usize> = (0..variants.len()).collect();
    for round in 0..WARM_UP + ROUNDS {
        for last in (1..order.len()).rev() {
            order.swap(last, rng.below(last as u32 + 1) as usize);
        }
        for &at in &order {
            let scene = &variants[at].1;
            for repeat in 0..4 {
                let camera = &scene.camera;
                renderer.draw3(&mut target, scene, camera, ViewMode::Lit, &display, &[])?;
                if round < WARM_UP || repeat < 3 {
                    continue;
                }
                let cost = target.cost();
                let effects = cost.effects.unwrap_or_default();
                let card: f64 = Effect::ALL
                    .map(|one| effects.milliseconds(one))
                    .iter()
                    .sum();
                let surfaces = effects.milliseconds(Effect::Surfaces);
                spent[at].push([card, surfaces, processor(&cost)]);
            }
        }
    }
    println!("\n| {title} | Card ms | Surfaces ms | Processor ms |");
    for ((name, _), rows) in variants.iter().zip(&spent) {
        let column = |at: usize| middle(rows.iter().map(|row| row[at]).collect());
        let [card, surfaces, processor] = [column(0), column(1), column(2)];
        println!("| {name} | {card:.2} | {surfaces:.2} | {processor:.2} |");
    }
    Ok(())
}
