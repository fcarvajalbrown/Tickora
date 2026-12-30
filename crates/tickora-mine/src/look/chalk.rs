use std::collections::BTreeSet;
use std::sync::Arc;

use tickora_render::decal::{DecalBox, DecalLook, Stain, cell_of};
use tickora_render::marks::off_surface;

use super::dressing::{dressed_tiles, has_a_hung_sign, heading, whole_path};
use super::gallery::{FRAME_SPACING_CM, offset};
use super::{EYE_HEIGHT_CM, centre, hash, laid, straight, tunnel_yaw};
use crate::grid::{CEILING_LAMP, Grid, LANDED_CAGE, LIFT, Tile, WEAK_ROOF};

pub(super) const MATERIAL: &str = "marks/number";
const TIMBER: [&str; 2] = ["look_timber", "look_timber_limed"];
const STEP_CM: f64 = 10.5;
const ARROW_CM: f64 = 15.0;
const ROW_GALLERIES_FROM: i32 = 20;
const POST_CM: std::ops::Range<i32> = 112..150;
const MOST_BEFORE_THE_SET_CM: f64 = 45.0;
const LOWEST_CM: f64 = 125.0;
const TOP_SIGN_CM: f64 = 166.0;
const BELOW_CM: f64 = 13.0;
const CHALK_LIES_WITHIN_CM: [f64; 2] = [0.0, 1.5];
const READ_FROM_CM: [f64; 2] = [150.0, 300.0];
const CLEAR_CM: f64 = 2.0;
const ROUND_CM: f64 = 5.0;
const SAMPLES: [f64; 3] = [-1.0, 0.0, 1.0];
const FACE_CM: f64 = 4.0;
const CELL_CM: f64 = 18.0;
const CELL_OF_A_TURN_CM: f64 = 15.0;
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

    fn cell_cm(self) -> f64 {
        match self {
            Sign::Left | Sign::Right => CELL_OF_A_TURN_CM,
            Sign::Digit(_) | Sign::Ahead => CELL_CM,
        }
    }

    fn half_cm(self) -> [f64; 2] {
        match self {
            Sign::Digit(_) => [2.7, 5.4],
            Sign::Ahead => [3.8, 6.5],
            Sign::Left | Sign::Right => [5.5, 3.1],
        }
    }

    fn samples(self, [aside, up]: [f64; 2]) -> Vec<[f64; 2]> {
        let [wide, high] = self.half_cm();
        let row = |part: f64| SAMPLES.map(|across| [aside + across * wide, up + part * high]);
        SAMPLES.into_iter().flat_map(row).collect()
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

    pub(super) fn tile_before(&self) -> Tile {
        self.tile.neighbours()[(self.walking / 90.0) as usize ^ 2]
    }

    fn seen_by_the_walker(&self, grid: &Grid, near: &[(Tile, &[laid::Piece])]) -> Vec<Face> {
        let here = centre(grid, self.tile);
        let mut faces = Vec::new();
        for (tile, pieces) in near {
            let there = centre(grid, *tile);
            for (index, piece) in pieces.iter().enumerate() {
                let set = (*tile == self.tile && piece.is_set()).then_some(index);
                let middle = [0, 1].map(|axis| there[axis] - here[axis] + piece.at[axis]);
                for part in &piece.mesh(0).primitives {
                    let wood_of = set.filter(|_| TIMBER.contains(&part.material.as_str()));
                    let placed: Vec<[f64; 3]> = (part.positions.iter())
                        .map(|position| {
                            let [ahead, right, up] = position.map(f64::from);
                            let [x, y] = offset(middle, piece.yaw, ahead, right);
                            let [out, aside] = offset([0.0; 2], -self.facing(), x, y);
                            [out, aside, up + piece.at[2]]
                        })
                        .collect();
                    let corners = (part.indices.chunks_exact(3))
                        .map(|triangle| [0, 1, 2].map(|at| placed[triangle[at] as usize]))
                        .filter(|corners| corners.iter().any(|corner| corner[2] > LOWEST_CM));
                    faces.extend(corners.map(|corners| Face { corners, wood_of }));
                }
            }
        }
        faces
    }

    pub(super) fn on_a_post(
        &self,
        grid: &Grid,
        near: &[(Tile, &[laid::Piece])],
    ) -> Option<Vec<[f64; 3]>> {
        let (_, pieces) = near.iter().find(|(tile, _)| *tile == self.tile)?;
        let along = tunnel_yaw(grid, self.tile)?;
        let step = f64::from(self.step) * FRAME_SPACING_CM;
        let wanted = offset([0.0; 2], along, step, 0.0);
        let away = |set: &usize| {
            let at = pieces[*set].at;
            ((at[0] - wanted[0]).hypot(at[1] - wanted[1]) * 10.0) as i64
        };
        let mut sets: Vec<usize> = (0..pieces.len())
            .filter(|index| pieces[*index].is_set())
            .collect();
        sets.sort_by_key(away);
        let faces = self.seen_by_the_walker(grid, near);
        let first = match self.signs.last() {
            Some((Sign::Left, _)) => 1.0,
            _ => -1.0,
        };
        let whole = self.signs.len() * SAMPLES.len().pow(2);
        let mut best: Option<(usize, Vec<[f64; 3]>)> = None;
        let posts = sets.iter().flat_map(|set| [(*set, first), (*set, -first)]);
        for (set, side) in posts {
            let [x, y, _] = pieces[set].at;
            let [middle, _] = offset([0.0; 2], -self.facing(), x, y);
            let post = Post { set, middle, side };
            let Some((seen, places)) = self.written_on(&post, &faces) else {
                continue;
            };
            if best.as_ref().is_none_or(|(most, _)| seen > *most) {
                best = Some((seen, places));
            }
            if seen == whole {
                break;
            }
        }
        let here = centre(grid, self.tile);
        let places = best?.1.into_iter().map(|[out, aside, up]| {
            let [x, y] = offset(here, self.facing(), out, aside);
            [x, y, up]
        });
        Some(places.collect())
    }

    fn written_on(&self, post: &Post, faces: &[Face]) -> Option<(usize, Vec<[f64; 3]>)> {
        let mut seen = 0;
        let mut places = Vec::new();
        for (index, (sign, _)) in self.signs.iter().enumerate() {
            let up = TOP_SIGN_CM - BELOW_CM * index as f64;
            let aside = post.middle_at(faces, up)?;
            let points: Vec<[f64; 3]> = (sign.samples([aside, up]).into_iter())
                .filter_map(|at| Some([post.front(faces, at)?, at[0], at[1]]))
                .collect();
            let depth = points.iter().map(|point| point[0]).reduce(f64::max)?;
            let reads = |point: &&[f64; 3]| {
                let is_clear = |away: &f64| {
                    CHALK_LIES_WITHIN_CM.iter().all(|before| {
                        let chalk = [point[0] + before, point[1], point[2]];
                        !is_hidden(faces, [chalk[0] + away, 0.0, EYE_HEIGHT_CM], chalk)
                    })
                };
                point[0] > depth - ROUND_CM && READ_FROM_CM.iter().all(is_clear)
            };
            seen += points.iter().filter(reads).count();
            places.push([depth, aside, up]);
        }
        Some((seen, places))
    }

    pub(super) fn stains(
        &self,
        grid: &Grid,
        near: &[(Tile, &[laid::Piece])],
        look: &DecalLook,
    ) -> Option<Vec<Stain>> {
        let places = self.on_a_post(grid, near)?;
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
                size: [sign.cell_cm(), sign.cell_cm(), DEEP_CM],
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

struct Face {
    corners: [[f64; 3]; 3],
    wood_of: Option<usize>,
}

struct Post {
    set: usize,
    middle: f64,
    side: f64,
}

impl Post {
    fn front(&self, faces: &[Face], at: [f64; 2]) -> Option<f64> {
        (faces.iter())
            .filter(|face| face.wood_of == Some(self.set))
            .filter_map(|face| depth_at(&face.corners, at))
            .filter(|out| *out < self.middle + MOST_BEFORE_THE_SET_CM)
            .reduce(f64::max)
    }

    fn middle_at(&self, faces: &[Face], up: f64) -> Option<f64> {
        let across: Vec<[f64; 2]> = POST_CM
            .filter_map(|cm| {
                let aside = self.side * f64::from(cm);
                Some([self.front(faces, [aside, up])?, aside])
            })
            .collect();
        let nearest = across.iter().map(|point| point[0]).reduce(f64::max)?;
        let face = across.iter().filter(|point| point[0] > nearest - FACE_CM);
        let (low, high) = face.fold((f64::MAX, f64::MIN), |(low, high), point| {
            (low.min(point[1]), high.max(point[1]))
        });
        Some(f64::midpoint(low, high))
    }
}

pub(super) fn depth_at([a, b, c]: &[[f64; 3]; 3], [aside, up]: [f64; 2]) -> Option<f64> {
    let turn = |from: &[f64; 3], to: &[f64; 3]| {
        (from[1] - aside) * (to[2] - up) - (from[2] - up) * (to[1] - aside)
    };
    let shares = [turn(b, c), turn(c, a), turn(a, b)];
    let whole: f64 = shares.iter().sum();
    let is_inside =
        shares.iter().all(|share| *share >= 0.0) || shares.iter().all(|share| *share <= 0.0);
    (is_inside && whole.abs() > 1e-9)
        .then(|| (a[0] * shares[0] + b[0] * shares[1] + c[0] * shares[2]) / whole)
}

fn is_hidden(faces: &[Face], eye: [f64; 3], point: [f64; 3]) -> bool {
    let away = eye[0] - point[0];
    faces.iter().any(|face| {
        let along_the_look = face.corners.map(|[out, aside, up]| {
            let share = (out - point[0]) / away;
            [
                out,
                aside - (eye[1] - point[1]) * share,
                up - (eye[2] - point[2]) * share,
            ]
        });
        depth_at(&along_the_look, [point[1], point[2]])
            .is_some_and(|out| out > point[0] + CLEAR_CM && out < eye[0])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_render::decal::{Marks, Paints};
    use tickora_render::{Mesh, MeshInstance, Primitive, Rotator};

    const SHEETS: &str = include_str!("../../../../specs/mine/look/stains.json");
    const LOOK: DecalLook = DecalLook {
        paints: Paints::Covers,
        opacity: 0.9,
        cells: [4, 4],
        bumps: 0.0,
    };
    const ROUND: f32 = 9.0;
    const SIDES: u32 = 16;
    const POST_OUT: f32 = 137.0;
    const LEANS: f32 = 6.0;
    const CAP_HIGH: f32 = 202.0;
    const NUDGED: f64 = 3.0;
    const LEAST_SEEN: usize = 8;
    const LEAST_CHALK: f32 = 0.3;

    fn log(ends: [[f32; 3]; 2], aside: [f32; 3]) -> Primitive {
        let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        for side in 0..SIDES {
            let (sin, cos) = (side as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
            let out = [cos + sin * aside[0], sin * aside[1], sin * aside[2]];
            for end in ends {
                positions.push([0, 1, 2].map(|axis| end[axis] + ROUND * out[axis]));
                normals.push(out);
            }
            let [here, next] = [side * 2, (side + 1) % SIDES * 2];
            indices.extend([here, here + 1, next + 1, here, next + 1, next]);
        }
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

    fn round_set(name: &str) -> Arc<Mesh> {
        let post = |out: f32| {
            let ends = [[0.0, out, -3.0], [LEANS, out, CAP_HIGH - 3.0]];
            log(ends, [0.0, 1.0, 0.0])
        };
        let cap = [[LEANS, -150.0, CAP_HIGH], [LEANS, 150.0, CAP_HIGH]];
        let primitives = [-POST_OUT, POST_OUT].map(post);
        let primitives = [primitives.to_vec(), vec![log(cap, [0.0, 0.0, 1.0])]].concat();
        Arc::new(Mesh {
            name: name.to_string(),
            primitives,
        })
    }

    fn sets_alone(name: &str) -> Option<Arc<Mesh>> {
        if name.starts_with("look_set_") {
            return Some(round_set(name));
        }
        Some(Arc::new(Mesh {
            name: name.to_string(),
            primitives: Vec::new(),
        }))
    }

    fn placed(grid: &Grid, tile: Tile, piece: &laid::Piece) -> MeshInstance {
        let [x, y] = centre(grid, tile);
        let at = [x + piece.at[0], y + piece.at[1], piece.at[2]];
        let mut instance = MeshInstance::new(piece.mesh(0).clone(), at);
        instance.rotation = Rotator::new(0.0, piece.yaw, 0.0);
        instance
    }

    fn chalk_of(number: &RoadNumber, grid: &Grid, set: &MeshInstance, stain: &Stain) -> Vec<Face> {
        let model = set.model();
        let mesh = std::slice::from_ref(&set.mesh);
        let (marks, _) = Marks::cut(mesh, &model, std::slice::from_ref(stain));
        let here = centre(grid, number.tile);
        let mut chalk = Vec::new();
        for cut in marks.iter().flat_map(Marks::levels).flatten() {
            for triangle in cut.indices.chunks_exact(3) {
                let corners = [0, 1, 2].map(|at| &cut.corners[triangle[at] as usize]);
                let strength: f32 = corners.iter().map(|corner| corner.color[3]).sum();
                if strength < 3.0 * LEAST_CHALK {
                    continue;
                }
                let corners = corners.map(|corner| {
                    let [x, y, up] = corner.position.map(f64::from);
                    let [x, y, up, _] = model.apply([x, y, up, 1.0]);
                    let [out, aside] = offset([0.0; 2], -number.facing(), x - here[0], y - here[1]);
                    [out, aside, up]
                });
                chalk.push(Face {
                    corners,
                    wood_of: None,
                });
            }
        }
        chalk
    }

    fn unread(number: &RoadNumber, grid: &Grid, near: &[(Tile, &[laid::Piece])]) -> Vec<String> {
        let Some(stains) = number.stains(grid, near, &LOOK) else {
            return vec![format!("{:?}: no post", number.tile)];
        };
        let faces = number.seen_by_the_walker(grid, near);
        let here = centre(grid, number.tile);
        let own = near.iter().find(|(tile, _)| *tile == number.tile).unwrap();
        let sets: Vec<MeshInstance> = (own.1.iter())
            .filter(|piece| piece.is_set())
            .map(|piece| placed(grid, number.tile, piece))
            .collect();
        let mut missed = Vec::new();
        for (stain, (sign, _)) in stains.iter().zip(&number.signs) {
            let chalk: Vec<Face> = (sets.iter())
                .flat_map(|set| chalk_of(number, grid, set, stain))
                .collect();
            let [x, y, up] = stain.bounds.centre;
            let [_, aside] = offset([0.0; 2], -number.facing(), x - here[0], y - here[1]);
            let reads = |at: &[f64; 2]| {
                let met = chalk.iter().filter_map(|face| depth_at(&face.corners, *at));
                let Some(out) = met.reduce(f64::max) else {
                    return false;
                };
                READ_FROM_CM.iter().all(|away| {
                    let eye = [out + away, 0.0, EYE_HEIGHT_CM];
                    !is_hidden(&faces, eye, [out, at[0], at[1]])
                })
            };
            let points = sign.samples([aside, up]);
            let seen = points.iter().filter(|at| reads(at)).count();
            if seen < LEAST_SEEN {
                missed.push(format!("{:?} {sign:?}: {seen} of 9", number.tile));
            }
        }
        missed
    }

    #[test]
    fn every_road_number_is_seen_whole_past_the_sets_before_it() {
        let grid = Grid::mine();
        let tiles = laid::tiles_of_the_table(sets_alone);
        let mut missed = Vec::new();
        let mut written = 0;
        for number in road_numbers(&grid) {
            let near = laid::near_the_number(&tiles, &number);
            if near.iter().any(|(tile, _)| *tile == number.tile) {
                missed.extend(unread(&number, &grid, &near));
                written += 1;
            }
        }
        assert!(written >= 15, "{written}");
        assert!(missed.is_empty(), "{}", missed.join("\n"));
    }

    #[test]
    fn every_road_number_is_seen_whole_on_the_posts_of_the_kit() {
        let Some(kit) = laid::kit() else {
            println!("no kit here: name its folder in {}", laid::SWITCH);
            return;
        };
        let grid = Grid::mine();
        let mut missed = Vec::new();
        for number in road_numbers(&grid) {
            if kit.pieces(number.tile).is_none() {
                continue;
            }
            if !kit.has_a_laid_number(number.tile) {
                missed.push(format!("{:?}: no chalk of the sheet", number.tile));
            }
            missed.extend(unread(&number, &grid, &kit.near_the_number(&number)));
        }
        assert!(missed.is_empty(), "{}", missed.join("\n"));
    }

    #[test]
    fn a_cap_hides_the_upper_half_of_the_next_one_from_a_walker() {
        let grid = Grid::mine();
        let tiles = laid::tiles_of_the_table(sets_alone);
        let number = RoadNumber {
            tile: Tile::new(1, 10),
            walking: 90.0,
            step: 0,
            signs: vec![(Sign::Digit(1), 0.0)],
        };
        let near = laid::near_the_number(&tiles, &number);
        let faces = number.seen_by_the_walker(&grid, &near);
        let post = f64::from(ROUND + LEANS);
        let eye = [post + 300.0, 0.0, EYE_HEIGHT_CM];
        let sees = |up: f64| !is_hidden(&faces, eye, [post, 0.0, up]);
        assert!(sees(196.0));
        assert!(!sees(207.0));
    }

    #[test]
    fn every_road_number_lies_on_a_round_and_leaning_post_and_reads_downwards() {
        let grid = Grid::mine();
        let numbers = road_numbers(&grid);
        assert!((15..60).contains(&numbers.len()), "{}", numbers.len());
        for number in &numbers {
            let along = tunnel_yaw(&grid, number.tile).unwrap();
            let pieces = [laid::Piece::set_of(
                round_set("look_set_round"),
                along + NUDGED,
            )];
            let near = [(number.tile, pieces.as_slice())];
            let stains = number.stains(&grid, &near, &LOOK).unwrap();
            assert_eq!(stains.len(), number.signs.len());
            let set = placed(&grid, number.tile, &pieces[0]);
            let mesh = std::slice::from_ref(&set.mesh);
            let (marks, reached) = Marks::cut(mesh, &set.model(), &stains);
            for one in &reached {
                assert!(one.triangles > 0 && one.left_out == 0, "{:?}", number.tile);
            }
            let marks = marks.unwrap();
            let strongest = (marks.levels().flatten())
                .flat_map(|cut| &cut.corners)
                .map(|corner| corner.color[3])
                .fold(0.0_f32, f32::max);
            assert!(strongest > 0.95 * LOOK.opacity, "{strongest}");
            for pair in stains.windows(2) {
                let [upper, lower] = [&pair[0], &pair[1]].map(|stain| stain.bounds.centre[2]);
                assert!(upper > lower + 11.0, "{upper} {lower}");
            }
            let (sin, cos) = number.walking.to_radians().sin_cos();
            let [middle_x, middle_y] = centre(&grid, number.tile);
            let [x, y, _] = stains[0].bounds.centre;
            let to_the_right = (y - middle_y) * cos - (x - middle_x) * sin;
            match number.signs.last().unwrap().0 {
                Sign::Left => assert!(to_the_right < -110.0, "{to_the_right}"),
                _ => assert!(to_the_right > 110.0, "{to_the_right}"),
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
