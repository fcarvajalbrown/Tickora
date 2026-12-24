use std::collections::BTreeMap;

use tickora_mine::component::Generator;
use tickora_mine::{Mine, Start, creature, hands, look};
use tickora_render::{MeshInstance, Scene3};

const USAGE: &str = "triangle_sweep [STEPS [HEADINGS [SHOWN]]]\n\
Counts the triangles of the scenes a player can see: STEPS by STEPS places on every walkable tile, HEADINGS headings and seven pitches at each. \
The player carries a fuel can as well as the lamp, and the monster is added to every view it can show in. \
It prints the heaviest view of the SHOWN heaviest tiles with their largest meshes. No picture is drawn.";
const REACH: f64 = 0.38;
const PITCHES: [f64; 7] = [-80.0, -40.0, -20.0, 0.0, 20.0, 40.0, 80.0];

struct Heavy {
    total: usize,
    scenery: usize,
    view: String,
    parts: Vec<(String, usize)>,
}

fn triangles(instances: &[MeshInstance]) -> usize {
    instances
        .iter()
        .map(|instance| instance.mesh.triangle_count())
        .sum()
}

fn parts(scene: &Scene3) -> Vec<(String, usize)> {
    let mut by_name: BTreeMap<&str, usize> = BTreeMap::new();
    for instance in &scene.instances {
        *by_name.entry(&instance.mesh.name).or_default() += instance.mesh.triangle_count();
    }
    let mut largest: Vec<(String, usize)> = by_name
        .into_iter()
        .map(|(name, count)| (name.to_string(), count))
        .collect();
    largest.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    largest.truncate(12);
    largest
}

fn main() -> Result<(), String> {
    let numbers = std::env::args()
        .skip(1)
        .map(|arg| arg.parse().map_err(|_| USAGE.to_string()))
        .collect::<Result<Vec<usize>, String>>()?;
    let [steps, headings, shown] = [0, 1, 2].map(|index| numbers.get(index).copied());
    let (steps, headings, shown) = (
        steps.unwrap_or(3),
        headings.unwrap_or(24),
        shown.unwrap_or(5),
    );
    if steps == 0 || headings == 0 {
        return Err(USAGE.to_string());
    }
    let mine = Mine::starting(7, Start::Underground);
    let running = Generator {
        running: true,
        fuel: 1_000,
    };
    let offset = |step: usize| {
        if steps == 1 {
            0.0
        } else {
            REACH * (2.0 * step as f64 / (steps - 1) as f64 - 1.0)
        }
    };
    let grid = mine.grid();
    let burden: usize = hands::carried_can()
        .map(|mesh| mesh.triangle_count())
        .iter()
        .sum();
    let mut tiles = Vec::new();
    let mut views = 0;
    for tile in grid.tiles().filter(|tile| !grid.blocks_walking(*tile)) {
        let mut heaviest: Option<Heavy> = None;
        for place in 0..steps * steps {
            let at = (
                f64::from(tile.row) + offset(place / steps),
                f64::from(tile.column) + offset(place % steps),
            );
            for heading in 0..headings {
                let yaw = 360.0 * heading as f64 / headings as f64;
                for pitch in PITCHES {
                    let eye = look::eye_at(grid, at, yaw, pitch);
                    let mut scene = look::staged(&mine, 0, eye, running, true);
                    scene
                        .instances
                        .retain(|instance| !instance.mesh.name.starts_with("monster"));
                    let scenery = triangles(&scene.instances) + burden;
                    let total = if look::can_show_the_monster(grid, eye, running) {
                        let body = creature::Body::of(&mine, 0, eye.location);
                        let mut crowded = scene.clone();
                        creature::appear(&mut crowded, &body);
                        triangles(&crowded.instances) + burden
                    } else {
                        scenery
                    };
                    views += 1;
                    if heaviest.as_ref().is_none_or(|heavy| total > heavy.total) {
                        heaviest = Some(Heavy {
                            total,
                            scenery,
                            view: format!("{:.2} {:.2} {yaw} {pitch}", at.0, at.1),
                            parts: parts(&scene),
                        });
                    }
                }
            }
        }
        tiles.extend(heaviest);
    }
    tiles.sort_by_key(|heavy| std::cmp::Reverse(heavy.total));
    println!("{views} views of {} tiles", tiles.len());
    for heavy in tiles.iter().take(shown) {
        println!(
            "{} triangles, {} without the monster, at {}",
            heavy.total, heavy.scenery, heavy.view
        );
        for (name, count) in &heavy.parts {
            println!("    {count:6} {name}");
        }
    }
    Ok(())
}
