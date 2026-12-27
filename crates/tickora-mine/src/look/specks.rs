use std::sync::{Arc, OnceLock};

use tickora_render::{DrawnIn, Mesh, MeshInstance, Primitive};

pub(super) const REACH_CM: f64 = 1_000.0;
const SPECKS: u32 = 120;
const BOX_CM: [f32; 2] = [240.0, 240.0];
const SIZE_CM: [f32; 2] = [0.15, 0.42];
const COLOUR: [f32; 4] = [0.55, 0.5, 0.42, 1.0];
const FALL_CM_A_TICK: f64 = 0.035;
const SWAY_CM: f64 = 3.0;
const SWAY_TICKS: f64 = 420.0;
const CELLS: [usize; 2] = [4, 3];
const NEAREST_CM: f64 = 120.0;
const CORNERS: [[f32; 3]; 4] = [
    [1.0, 1.0, 1.0],
    [1.0, -1.0, -1.0],
    [-1.0, 1.0, -1.0],
    [-1.0, -1.0, 1.0],
];
const FACES: [[usize; 3]; 4] = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];

struct Lot(u64);

impl Lot {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
}

struct Cell {
    mesh: Arc<Mesh>,
    low: [f64; 3],
    high: [f64; 3],
}

fn cell_of(middle: [f32; 3]) -> usize {
    let part = |value: f32, cells: usize| ((value * cells as f32) as usize).min(cells - 1);
    let across = part(middle[0] / BOX_CM[0] + 0.5, CELLS[0]);
    let along = part(middle[1] / BOX_CM[0] + 0.5, CELLS[0]);
    let up = part(middle[2] / BOX_CM[1], CELLS[1]);
    (up * CELLS[0] + along) * CELLS[0] + across
}

fn empty() -> Primitive {
    Primitive {
        material: "dust_speck".to_string(),
        base_color: COLOUR,
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        colors: Vec::new(),
        indices: Vec::new(),
        normal_map: None,
    }
}

fn cloud() -> Vec<Cell> {
    let mut lot = Lot(0x5eed_d057);
    let mut primitives: Vec<Primitive> = (0..CELLS[0] * CELLS[0] * CELLS[1])
        .map(|_| empty())
        .collect();
    for _ in 0..SPECKS {
        let middle = [
            (lot.next() - 0.5) * BOX_CM[0],
            (lot.next() - 0.5) * BOX_CM[0],
            lot.next() * BOX_CM[1],
        ];
        let primitive = &mut primitives[cell_of(middle)];
        let size = SIZE_CM[0] + (SIZE_CM[1] - SIZE_CM[0]) * lot.next() * lot.next();
        for face in FACES {
            let corners = face.map(|at| CORNERS[at]);
            let normal = [0, 1, 2].map(|axis| {
                let sum: f32 = corners.iter().map(|corner| corner[axis]).sum();
                sum / 3.0_f32.sqrt()
            });
            for corner in corners {
                primitive.indices.push(primitive.positions.len() as u32);
                primitive
                    .positions
                    .push([0, 1, 2].map(|axis| middle[axis] + size * corner[axis]));
                primitive.normals.push(normal);
                primitive.uvs.push([0.0, 0.0]);
                primitive.colors.push([255; 4]);
            }
        }
    }
    primitives
        .into_iter()
        .enumerate()
        .filter(|(_, primitive)| !primitive.positions.is_empty())
        .map(|(index, primitive)| {
            let span = |axis: usize, pick: fn(f32, f32) -> f32, from: f32| {
                let found = primitive.positions.iter().map(|at| at[axis]);
                f64::from(found.fold(from, pick))
            };
            Cell {
                low: [0, 1, 2].map(|axis| span(axis, f32::min, f32::INFINITY)),
                high: [0, 1, 2].map(|axis| span(axis, f32::max, f32::NEG_INFINITY)),
                mesh: Arc::new(Mesh {
                    name: format!("dust_specks_{index}"),
                    primitives: vec![primitive],
                }),
            }
        })
        .collect()
}

fn away(cell: &Cell, origin: [f64; 3], eye: [f64; 3]) -> f64 {
    let beside = [0, 1, 2].map(|axis| {
        let at = eye[axis] - origin[axis];
        (cell.low[axis] - at).max(at - cell.high[axis]).max(0.0)
    });
    beside[0].hypot(beside[1]).hypot(beside[2])
}

pub(super) fn under(lamp: [f64; 3], tick: u64, eye: [f64; 3]) -> Vec<MeshInstance> {
    static CLOUD: OnceLock<Vec<Cell>> = OnceLock::new();
    let cells = CLOUD.get_or_init(cloud);
    let high = f64::from(BOX_CM[1]);
    let fallen = (tick as f64 * FALL_CM_A_TICK) % high;
    let sway = SWAY_CM * (tick as f64 / SWAY_TICKS * std::f64::consts::TAU).sin();
    let mut instances = Vec::new();
    for lift in [0.0, high] {
        let origin = [lamp[0] + sway, lamp[1], lift - fallen];
        for cell in cells {
            if away(cell, origin, eye) < NEAREST_CM {
                continue;
            }
            let mut instance = MeshInstance::new(cell.mesh.clone(), origin);
            instance.drawn_in = DrawnIn::Picture;
            instances.push(instance);
        }
    }
    instances
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_speck_is_drawn_nearer_the_eye_than_it_reads_as_a_dot() {
        let lamp = [450.0, 150.0, 0.0];
        let all = under(lamp, 0, [9_000.0, 9_000.0, 170.0]);
        let specks: usize = all
            .iter()
            .map(|instance| instance.mesh.primitives[0].positions.len() / 12)
            .sum();
        assert_eq!(specks, 2 * SPECKS as usize);
        for tick in [0, 977, 4_211] {
            for eye in [
                [450.0, 150.0, 170.0],
                [380.0, 95.0, 150.0],
                [520.0, 230.0, 60.0],
            ] {
                let drawn = under(lamp, tick, eye);
                assert!(drawn.len() < all.len());
                for instance in &drawn {
                    for at in &instance.mesh.primitives[0].positions {
                        let apart = (0..3)
                            .map(|axis| {
                                (instance.location[axis] + f64::from(at[axis]) - eye[axis]).powi(2)
                            })
                            .sum::<f64>()
                            .sqrt();
                        assert!(apart >= NEAREST_CM, "{apart} cm at tick {tick}");
                    }
                }
            }
        }
    }
}
