use std::collections::BTreeSet;
use std::sync::Arc;

use tickora_render::Mesh;
use tickora_render::decal::{DecalBox, DecalLook, Stain, cell_of};
use tickora_render::marks::off_surface;

use super::dressing::{dressed_tiles, has_a_hung_sign, heading, whole_path};
use super::gallery::{FRAME_SPACING_CM, offset};
use super::{centre, hash, laid, straight, tunnel_yaw};
use crate::grid::{CEILING_LAMP, Grid, LANDED_CAGE, LIFT, Tile, WEAK_ROOF};

pub(super) const MATERIAL: &str = "marks/number";
const TIMBER: [&str; 2] = ["look_timber", "look_timber_limed"];
const STEP_CM: f64 = 10.5;
const ARROW_CM: f64 = 15.0;
const ROW_GALLERIES_FROM: i32 = 20;
const CAP_CM: std::ops::Range<f64> = 188.0..220.0;
const CAP_UNDER_CM: f64 = 207.0;
const FACE_CM: f64 = 4.0;
const CELL_CM: f64 = 18.0;
const DEEP_CM: f64 = 20.0;
const BEHIND_THE_FACE_CM: f64 = 4.0;
const OVER_OTHER_STAINS: i16 = 7;
const AHEAD_CELL: u32 = 10;
const LEFT_CELL: u32 = 11;
const RIGHT_CELL: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Sign {
    Digit(u32),
    Ahead,
    Left,
    Right,
}

impl Sign {
    pub(super) fn mesh(self) -> String {
        match self {
            Sign::Digit(digit) => format!("chalk_{digit}"),
            Sign::Ahead => "chalk_ahead".to_string(),
            Sign::Left => "chalk_left".to_string(),
            Sign::Right => "chalk_right".to_string(),
        }
    }

    fn cell(self, written_before: bool) -> u32 {
        match self {
            Sign::Digit(digit @ 1..=3) if written_before => RIGHT_CELL + digit,
            Sign::Digit(digit) => digit,
            Sign::Ahead => AHEAD_CELL,
            Sign::Left => LEFT_CELL,
            Sign::Right => RIGHT_CELL,
        }
    }
}

pub(super) struct RoadNumber {
    pub(super) tile: Tile,
    pub(super) walking: f64,
    pub(super) step: i32,
    pub(super) signs: Vec<(Sign, f64)>,
}

pub(super) fn road_numbers(grid: &Grid) -> Vec<RoadNumber> {
    let Some(&lift) = grid.marked(LIFT).first() else {
        return Vec::new();
    };
    let safe = ways_to_the_lift(grid, |tile| grid.has_mark(tile, WEAK_ROOF));
    let mut chalked = BTreeSet::new();
    let mut numbers = Vec::new();
    for tile in dressed_tiles(grid) {
        let chance = hash(tile, 72);
        if has_a_hung_sign(tile) || !straight(grid, tile) {
            continue;
        }
        let Some(way) = whole_path(&safe, tile, lift) else {
            continue;
        };
        let walking = heading(tile, way[1]);
        let onward = if walking < 135.0 { 1 } else { -1 };
        let behind = tile.neighbours()[(walking / 90.0) as usize ^ 2];
        let after_a_gap = if grid.has_mark(tile, CEILING_LAMP) {
            Some(onward)
        } else {
            (!straight(grid, behind)).then_some(-onward)
        };
        if chance % 4 >= if after_a_gap.is_some() { 3 } else { 1 } {
            continue;
        }
        if tile.neighbours().iter().any(|next| chalked.contains(next)) {
            continue;
        }
        chalked.insert(tile);
        let number = if walking.rem_euclid(180.0) == 0.0 {
            tile.column
        } else {
            ROW_GALLERIES_FROM + tile.row
        };
        let slip = f64::from(((chance >> 9) % 71) as u32) - 35.0;
        numbers.push(RoadNumber {
            tile,
            walking,
            step: after_a_gap.unwrap_or(0),
            signs: written(number, turn_ahead(grid, &way), slip),
        });
    }
    numbers
}

fn written(number: i32, arrow: Sign, slip: f64) -> Vec<(Sign, f64)> {
    let digits: Vec<u32> = (number.to_string().chars())
        .filter_map(|digit| digit.to_digit(10))
        .collect();
    let wide = STEP_CM * digits.len() as f64 + ARROW_CM;
    let mut across = slip + wide / 2.0;
    let mut signs = Vec::new();
    for digit in digits {
        signs.push((Sign::Digit(digit), across));
        across -= STEP_CM;
    }
    signs.push((arrow, across - ARROW_CM / 3.0));
    signs
}

fn ways_to_the_lift(grid: &Grid, shut: impl Fn(Tile) -> bool) -> tickora_play::Grid {
    let mut open = grid.closed_off(b'#', shut).expect("rock is in the legend");
    for shaft in grid.marked(LIFT) {
        open.set_cell(shaft, LANDED_CAGE)
            .expect("the landed cage is in the legend");
    }
    open
}

fn turn_ahead(grid: &Grid, way: &[Tile]) -> Sign {
    let walking = heading(way[0], way[1]);
    for pair in way[1..].windows(2) {
        if straight(grid, pair[0]) {
            continue;
        }
        return match (heading(pair[0], pair[1]) - walking).rem_euclid(360.0) {
            90.0 => Sign::Right,
            270.0 => Sign::Left,
            _ => Sign::Ahead,
        };
    }
    Sign::Ahead
}

impl RoadNumber {
    pub(super) fn facing(&self) -> f64 {
        self.walking + 180.0
    }

    pub(super) fn on_the_cap(&self, grid: &Grid, pieces: &[laid::Piece]) -> Option<Vec<[f64; 3]>> {
        let along = tunnel_yaw(grid, self.tile)?;
        let wanted = offset(
            [0.0; 2],
            along,
            f64::from(self.step) * FRAME_SPACING_CM,
            0.0,
        );
        let away = |piece: &&laid::Piece| {
            let far = (piece.at[0] - wanted[0]).hypot(piece.at[1] - wanted[1]);
            (far * 10.0) as i64
        };
        let set = (pieces.iter())
            .filter(|piece| piece.is_set())
            .min_by_key(away)?;
        let [x, y] = centre(grid, self.tile);
        let middle = [x + set.at[0], y + set.at[1]];
        let turned = set.yaw - self.facing();
        let faces: Vec<_> = (self.signs.iter())
            .map(|(_, across)| cap_face(set.mesh(0), turned, *across))
            .collect();
        let known = faces.iter().flatten().next().copied()?;
        let places = self.signs.iter().zip(faces).map(|((_, across), face)| {
            let [depth, high] = face.unwrap_or(known);
            let [x, y] = offset(middle, self.facing(), depth, *across);
            [x, y, high + set.at[2]]
        });
        Some(places.collect())
    }

    pub(super) fn stains(
        &self,
        grid: &Grid,
        pieces: &[laid::Piece],
        look: &DecalLook,
    ) -> Option<Vec<Stain>> {
        let places = self.on_the_cap(grid, pieces)?;
        let (sin, cos) = self.facing().to_radians().sin_cos();
        let rotation = off_surface([cos, sin, 0.0], 0.0);
        let onto: Arc<[String]> = TIMBER.map(String::from).into();
        let stains = places.into_iter().enumerate().map(|(index, [x, y, high])| {
            let sign = self.signs[index].0;
            let before = self.signs[..index].iter().any(|(other, _)| *other == sign);
            let [x, y] = offset([x, y], self.facing(), -BEHIND_THE_FACE_CM, 0.0);
            let bounds = DecalBox {
                centre: [x, y, high],
                rotation,
                size: [CELL_CM, CELL_CM, DEEP_CM],
            };
            Stain {
                cell: cell_of(look.cells, sign.cell(before)),
                opacity: look.opacity,
                bumps: look.bumps,
                order: OVER_OTHER_STAINS,
                onto: Some(onto.clone()),
                ..Stain::new(MATERIAL, look.paints, bounds)
            }
        });
        Some(stains.collect())
    }
}

fn cap_face(set: &Mesh, turned: f64, across: f64) -> Option<[f64; 2]> {
    let mut met: Vec<[f64; 2]> = Vec::new();
    for part in &set.primitives {
        for triangle in part.indices.chunks_exact(3) {
            let corners = [0, 1, 2].map(|at| part.positions[triangle[at] as usize].map(f64::from));
            let high_enough = corners.iter().all(|corner| CAP_CM.contains(&corner[2]));
            let of_the_cap = corners.iter().any(|corner| corner[2] < CAP_UNDER_CM);
            if !high_enough || !of_the_cap {
                continue;
            }
            let seen = corners.map(|[x, y, high]| {
                let [out, aside] = offset([0.0; 2], turned, x, y);
                [out, aside - across, high]
            });
            for (from, to) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (seen[a], seen[b])) {
                if (from[1] > 0.0) != (to[1] > 0.0) {
                    let share = from[1] / (from[1] - to[1]);
                    met.push([0, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * share));
                }
            }
        }
    }
    let depth = met.iter().map(|point| point[0]).reduce(f64::max)?;
    let face = met.iter().filter(|point| point[0] > depth - FACE_CM);
    let (low, high) = face.fold((f64::MAX, f64::MIN), |(low, high), point| {
        (low.min(point[1]), high.max(point[1]))
    });
    Some([depth, f64::midpoint(low, high)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_render::decal::{Marks, Paints};
    use tickora_render::{MeshInstance, Primitive, Rotator};

    const SHEETS: &str = include_str!("../../../../specs/mine/look/stains.json");
    const LOOK: DecalLook = DecalLook {
        paints: Paints::Covers,
        opacity: 0.9,
        cells: [4, 4],
        bumps: 0.0,
    };
    const ROUND_CM: f32 = 9.0;
    const SIDES: u32 = 16;
    const CAP_HIGH_CM: f32 = 201.0;
    const CROOKED: f32 = 0.03;
    const NUDGED: f64 = 3.0;

    fn middle_of_the_log(across: f32) -> f32 {
        CAP_HIGH_CM + across * CROOKED
    }

    fn timber(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, indices: Vec<u32>) -> Primitive {
        Primitive {
            material: TIMBER[0].to_string(),
            base_color: [1.0; 4],
            uvs: vec![[0.0; 2]; positions.len()],
            positions,
            normals,
            colors: Vec::new(),
            indices,
            normal_map: None,
        }
    }

    fn round_cap() -> Arc<Mesh> {
        let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        for side in 0..SIDES {
            let turn = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            for across in [-100.0, 100.0] {
                let up = middle_of_the_log(across) + ROUND_CM * turn.sin();
                positions.push([ROUND_CM * turn.cos(), across, up]);
                normals.push([turn.cos(), 0.0, turn.sin()]);
            }
            let [here, next] = [side * 2, (side + 1) % SIDES * 2];
            indices.extend([here, here + 1, next + 1, here, next + 1, next]);
        }
        Arc::new(Mesh {
            name: "look_set_round".to_string(),
            primitives: vec![timber(positions, normals, indices)],
        })
    }

    fn upright_board(depth: f32, low: f32, high: f32) -> Primitive {
        let corners = [(-80.0, low), (80.0, low), (80.0, high), (-80.0, high)];
        timber(
            corners.map(|(across, up)| [depth, across, up]).to_vec(),
            vec![[1.0, 0.0, 0.0]; 4],
            vec![0, 1, 2, 0, 2, 3],
        )
    }

    #[test]
    fn a_road_number_stands_on_the_cap_and_not_on_the_boards_that_lie_over_it() {
        let set = Mesh {
            name: "set".to_string(),
            primitives: vec![
                upright_board(10.0, 193.0, 209.0),
                upright_board(24.0, 210.0, 216.0),
            ],
        };
        let [depth, high] = cap_face(&set, 0.0, 0.0).unwrap();
        assert!((depth - 10.0).abs() < 1e-6, "{depth}");
        assert!((high - 201.0).abs() < 1e-6, "{high}");
        assert_eq!(cap_face(&set, 0.0, 90.0), None);
    }

    #[test]
    fn every_road_number_lies_whole_on_a_round_and_crooked_cap_and_reads_from_the_left() {
        let grid = Grid::mine();
        let numbers = road_numbers(&grid);
        assert!((15..60).contains(&numbers.len()), "{}", numbers.len());
        for number in &numbers {
            let along = tunnel_yaw(&grid, number.tile).unwrap();
            let pieces = [laid::Piece::set_of(round_cap(), along + NUDGED)];
            let stains = number.stains(&grid, &pieces, &LOOK).unwrap();
            assert_eq!(stains.len(), number.signs.len());
            let [x, y] = centre(&grid, number.tile);
            let mut set = MeshInstance::new(round_cap(), [x, y, 0.0]);
            set.rotation = Rotator::new(0.0, along + NUDGED, 0.0);
            let (marks, reached) = Marks::cut(&[set.mesh.clone()], &set.model(), &stains);
            for one in &reached {
                assert!(one.triangles > 0 && one.left_out == 0, "{:?}", number.tile);
            }
            let marks = marks.unwrap();
            let corners = marks.levels().flatten().flat_map(|cut| &cut.corners);
            let mut strongest = 0.0_f32;
            for corner in corners {
                let [out, across, up] = corner.position;
                let away = out.hypot(up - middle_of_the_log(across));
                assert!((ROUND_CM - 0.5..ROUND_CM + 1.5).contains(&away), "{away}");
                strongest = strongest.max(corner.color[3]);
            }
            assert!(strongest > 0.95 * LOOK.opacity, "{strongest}");
            let (sin, cos) = number.walking.to_radians().sin_cos();
            let from_the_left = |stain: &Stain| {
                let [x, y, _] = stain.bounds.centre;
                y * cos - x * sin
            };
            for pair in stains.windows(2) {
                assert!(from_the_left(&pair[0]) + 5.0 < from_the_left(&pair[1]));
            }
            let [_, right, _] = stains[0].bounds.rotation.axes();
            assert!(right[1] * cos - right[0] * sin > 0.99, "{right:?}");
        }
    }

    #[test]
    fn every_sign_has_its_own_cell_in_the_sheet() {
        let sheets: serde_json::Value = serde_json::from_str(SHEETS).unwrap();
        let kind = &sheets["kinds"]["number"];
        assert_eq!(kind["cells"], serde_json::json!(LOOK.cells));
        let options = |sign: Sign, before| &kind["pieces"][sign.cell(before) as usize]["options"];
        for digit in 0..10 {
            for before in [false, true] {
                let told = &options(Sign::Digit(digit), before)["digits"];
                assert_eq!(*told, digit.to_string());
            }
        }
        for (sign, way) in [
            (Sign::Ahead, "ahead"),
            (Sign::Left, "left"),
            (Sign::Right, "right"),
        ] {
            assert_eq!(options(sign, false)["mark"], "arrow");
            assert_eq!(options(sign, false)["way"], way);
        }
        assert_ne!(Sign::Digit(1).cell(true), Sign::Digit(1).cell(false));
    }

    #[test]
    fn chalk_arrows_turn_the_way_the_lift_lies() {
        let grid = Grid::mine();
        let lift = grid.marked(LIFT)[0];
        let open = ways_to_the_lift(&grid, |_| false);
        let arrow = |row: i32, column: i32| {
            let way = whole_path(&open, Tile::new(row, column), lift).unwrap();
            turn_ahead(&grid, &way)
        };
        assert_eq!(arrow(20, 3), Sign::Right);
        assert_eq!(arrow(17, 5), Sign::Left);
        assert_eq!(arrow(16, 7), Sign::Ahead);
    }
}
