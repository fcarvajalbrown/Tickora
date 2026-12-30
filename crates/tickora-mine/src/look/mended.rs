use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_render::mesh::Primitive;
use tickora_render::surface::{LAYERS, MOST_BUMPS, layer_name};
use tickora_render::{Material, Mesh};

const SOFT_FLOORS: [&str; 2] = ["look_floor_lime_", "look_floor_damp_"];
const WATER: usize = 2;
const EDGE_CM: f32 = 145.0;
const SOFTENED: usize = 2;
const RAISED: [(&str, f32); 2] = [("look_shale", 1.6), ("look_lime", 1.5)];
const SHALLOW_FLOOR: (&str, f32) = ("look_floor_lime", 0.8);

pub(super) fn mesh(name: &str, mesh: Arc<Mesh>) -> Arc<Mesh> {
    if SOFT_FLOORS.iter().any(|floor| name.starts_with(floor)) {
        let mut mesh = Mesh::clone(&mesh);
        for part in mesh.primitives.iter_mut().filter(|part| part.is_painted()) {
            soften(part);
        }
        return Arc::new(mesh);
    }
    mesh
}

pub(super) fn materials(materials: &mut BTreeMap<String, Material>) {
    for (wall, times) in RAISED {
        for layer in 0..LAYERS {
            if let Some(material) = materials.get_mut(&layer_name(wall, layer)) {
                material.bumps = (material.bumps * times).min(MOST_BUMPS as f32);
            }
        }
    }
    let (floor, share) = SHALLOW_FLOOR;
    if let Some(material) = materials.get_mut(floor) {
        material.pools *= share;
    }
}

fn joined(part: &Primitive) -> Vec<usize> {
    let mut first = BTreeMap::new();
    let places = part.positions.iter().enumerate();
    places
        .map(|(at, p)| {
            let place = p.map(|value| (value * 10.0).round() as i32);
            *first.entry(place).or_insert(at)
        })
        .collect()
}

fn soften(part: &mut Primitive) {
    let joined = joined(part);
    let mut water: Vec<f32> = part.colors.iter().map(|c| f32::from(c[WATER])).collect();
    let at_the_edge = |at: usize| part.positions[at][..2].iter().any(|v| v.abs() > EDGE_CM);
    for _ in 0..SOFTENED {
        let mut around = vec![(0.0, 0.0); water.len()];
        for corners in part.indices.chunks_exact(3) {
            let corners = [0, 1, 2].map(|corner| joined[corners[corner] as usize]);
            let sum: f32 = corners.iter().map(|at| water[*at]).sum();
            for at in corners {
                around[at].0 += sum;
                around[at].1 += 3.0;
            }
        }
        for (at, (sum, count)) in around.into_iter().enumerate() {
            if count > 0.0 && !at_the_edge(at) {
                water[at] = sum / count;
            }
        }
    }
    for (color, first) in part.colors.iter_mut().zip(joined) {
        color[WATER] = water[first].round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACROSS: usize = 31;
    const APART_CM: f32 = 10.0;

    fn floor_with_a_pool() -> Primitive {
        let place = |at: usize| at as f32 * APART_CM - 150.0;
        let cells = (0..ACROSS).flat_map(|row| (0..ACROSS).map(move |column| [row, column]));
        let wet = |[row, column]: [usize; 2]| {
            let from_middle = place(row).hypot(place(column));
            if from_middle < 60.0 { 200 } else { 0 }
        };
        let last = ACROSS as u32 - 1;
        let quads = (0..last).flat_map(|row| (0..last).map(move |column| row * 31 + column));
        Primitive {
            material: "floor".to_string(),
            base_color: [1.0; 4],
            positions: (cells.clone())
                .map(|[row, column]| [place(row), place(column), 0.0])
                .collect(),
            normals: vec![[0.0, 0.0, 1.0]; ACROSS * ACROSS],
            uvs: vec![[0.0; 2]; ACROSS * ACROSS],
            colors: cells.map(|cell| [9, 7, wet(cell), 255]).collect(),
            indices: quads
                .flat_map(|at| [at, at + 1, at + 32, at, at + 32, at + 31])
                .collect(),
            normal_map: None,
        }
    }

    fn steepest(part: &Primitive) -> i32 {
        let water: Vec<i32> = part.colors.iter().map(|c| i32::from(c[WATER])).collect();
        let steps = water
            .chunks_exact(ACROSS)
            .flat_map(|row| row.windows(2))
            .map(|pair| (pair[0] - pair[1]).abs());
        steps.max().unwrap()
    }

    #[test]
    fn a_pool_keeps_its_middle_and_its_rim_is_half_as_steep() {
        let hard = floor_with_a_pool();
        let mut soft = hard.clone();
        soften(&mut soft);
        assert_eq!(steepest(&hard), 200);
        assert!(steepest(&soft) <= 100, "{}", steepest(&soft));
        let middle = ACROSS * ACROSS / 2;
        assert_eq!(soft.colors[middle], hard.colors[middle]);
    }

    #[test]
    fn a_floor_meets_the_next_one_as_it_was_painted() {
        let mut floor = floor_with_a_pool();
        for color in &mut floor.colors {
            color[WATER] = 120;
        }
        floor.colors[0][WATER] = 10;
        let before = floor.clone();
        soften(&mut floor);
        for (at, place) in before.positions.iter().enumerate() {
            if place[..2].iter().any(|v| v.abs() > EDGE_CM) {
                assert_eq!(floor.colors[at], before.colors[at]);
            }
        }
    }
}
