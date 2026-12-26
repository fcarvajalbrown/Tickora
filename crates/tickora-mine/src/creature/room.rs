use tickora_play::{Grid, Tile};

use super::{smooth, turn};
use crate::dream::place::{GALLERY_COLUMNS, GALLERY_ROWS, ROCK_CELL};

pub const BENDS_DEGREES: f64 = 50.0;
pub const NECK_JOINTS: usize = 5;
const BEHIND_CM: f64 = 179.0;
const HALF_BODY_CM: f64 = 33.0;
const HALF_HEAD_CM: f64 = 14.0;
const NECK_FROM_CM: f64 = 17.0;
const NECK_STEP_CM: f64 = 15.0;
const GATE_WAY_ROWS: [i32; 2] = [1, 3];
const CAGE_ENDS_ROW: i32 = GALLERY_ROWS[1] + 2;
const STEPS_ACROSS: f64 = 0.5;
const SETTLES: usize = 12;
const SETTLES_BY: f64 = 0.7;

fn in_the_gallery(tile: Tile) -> bool {
    let within = |[from, to]: [i32; 2]| (from..=to).contains(&tile.row);
    (GALLERY_COLUMNS[0]..=GALLERY_COLUMNS[1]).contains(&tile.column)
        && (within([GALLERY_ROWS[0], CAGE_ENDS_ROW]) || within(GATE_WAY_ROWS))
}

fn in_a_stall(tile: Tile) -> bool {
    [GALLERY_COLUMNS[0] - 1, GALLERY_COLUMNS[1] + 1].contains(&tile.column)
        && (GALLERY_ROWS[0]..=GALLERY_ROWS[1]).contains(&tile.row)
}

pub fn way_along(tile: Tile) -> Option<f64> {
    match (in_the_gallery(tile), in_a_stall(tile)) {
        (true, _) => Some(0.0),
        (_, true) => Some(90.0),
        _ => None,
    }
}

pub fn heading_along(way: Option<f64>, faces: f64, wanted: f64, stands: bool) -> f64 {
    let Some(way) = way else {
        return wanted;
    };
    let steps_across = turn(way, wanted).to_radians().cos().abs() < STEPS_ACROSS;
    let kept = if stands || steps_across {
        faces
    } else {
        wanted
    };
    if turn(kept, way).abs() <= 90.0 {
        way
    } else {
        way + 180.0
    }
}

pub fn bend_to(way: Option<f64>, heading: f64, wanted: f64) -> f64 {
    match way {
        Some(_) => turn(heading, wanted).clamp(-BENDS_DEGREES, BENDS_DEGREES),
        None => 0.0,
    }
}

pub fn neck_share(joint: usize, rest_ahead_cm: f64) -> f64 {
    const FROM_AND_OVER: [[f64; 2]; NECK_JOINTS] = [
        [56.0, 16.0],
        [65.0, 14.0],
        [85.0, 14.0],
        [102.0, 14.0],
        [117.0, 14.0],
    ];
    let [from, over] = FROM_AND_OVER[joint];
    smooth((rest_ahead_cm - from) / over)
}

fn outline(neck: &[[f64; 2]]) -> Vec<([f64; 2], f64)> {
    let rump = HALF_BODY_CM - BEHIND_CM;
    let mut discs: Vec<([f64; 2], f64)> = (0..4)
        .map(|part| {
            let along = f64::from(part) / 3.0;
            ([rump + (NECK_FROM_CM - rump) * along, 0.0], HALF_BODY_CM)
        })
        .collect();
    for pair in neck.windows(2) {
        let [from, to] = [pair[0], pair[1]];
        let way = [to[0] - from[0], to[1] - from[1]];
        let steps = (way[0].hypot(way[1]) / NECK_STEP_CM).ceil() as usize;
        discs.extend((1..=steps).map(|step| {
            let along = step as f64 / steps as f64;
            let at = [from[0] + way[0] * along, from[1] + way[1] * along];
            (at, HALF_HEAD_CM)
        }));
    }
    discs
}

struct Walls<'a> {
    grid: &'a Grid,
    keeps_to_the_gallery: bool,
}

impl Walls<'_> {
    fn stand_at(&self, tile: Tile) -> bool {
        self.grid.cell(tile) == ROCK_CELL || self.keeps_to_the_gallery && in_a_stall(tile)
    }

    fn push(&self, centre: [f64; 2], radius: f64) -> [[f64; 2]; 2] {
        let mut pushes = [[0.0f64; 2]; 2];
        let here = tile_under(self.grid, centre);
        for tile in (-1..=1).flat_map(|down| {
            (-1..=1).map(move |right| Tile::new(here.row + down, here.column + right))
        }) {
            if !self.stand_at(tile) {
                continue;
            }
            let push = self.out_of(tile, centre, radius);
            for (axis, part) in push.into_iter().enumerate() {
                pushes[0][axis] = pushes[0][axis].min(part);
                pushes[1][axis] = pushes[1][axis].max(part);
            }
        }
        pushes
    }

    fn out_of(&self, tile: Tile, centre: [f64; 2], radius: f64) -> [f64; 2] {
        let half = f64::from(self.grid.tile_cm()) / 2.0;
        let middle = self.grid.centre(tile);
        let off = [centre[0] - middle.x.to_f64(), centre[1] - middle.y.to_f64()];
        let nearest = off.map(|part| part.clamp(-half, half));
        let away = [off[0] - nearest[0], off[1] - nearest[1]];
        let gap = away[0].hypot(away[1]);
        if gap >= radius {
            return [0.0; 2];
        }
        if gap > 0.0 {
            return away.map(|part| part / gap * (radius - gap));
        }
        let ways = [
            ([1.0, 0.0], Tile::new(tile.row - 1, tile.column)),
            ([-1.0, 0.0], Tile::new(tile.row + 1, tile.column)),
            ([0.0, 1.0], Tile::new(tile.row, tile.column + 1)),
            ([0.0, -1.0], Tile::new(tile.row, tile.column - 1)),
        ];
        ways.into_iter()
            .filter(|(_, next)| !self.stand_at(*next))
            .map(|(way, _)| (way, half - off[0] * way[0] - off[1] * way[1] + radius))
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map_or([0.0; 2], |(way, far)| way.map(|part| part * far))
    }
}

pub fn tile_under(grid: &Grid, at: [f64; 2]) -> Tile {
    use tickora_core::fx::Fx;
    let [x, y] = at.map(|part| Fx::from_int(part.floor() as i32));
    grid.tile_at(x, y)
}

pub fn aside(grid: &Grid, tile: Tile, at: [f64; 2], heading: f64, neck: &[[f64; 2]]) -> [f64; 2] {
    let walls = Walls {
        grid,
        keeps_to_the_gallery: in_the_gallery(tile),
    };
    let (sine, cosine) = heading.to_radians().sin_cos();
    let discs = outline(neck);
    let mut moved = [0.0; 2];
    for _ in 0..SETTLES {
        let mut both = [[0.0f64; 2]; 2];
        for ([ahead, right], radius) in &discs {
            let centre = [
                at[0] + moved[0] + ahead * cosine - right * sine,
                at[1] + moved[1] + ahead * sine + right * cosine,
            ];
            let [least, most] = walls.push(centre, *radius);
            for axis in 0..2 {
                both[0][axis] = both[0][axis].min(least[axis]);
                both[1][axis] = both[1][axis].max(most[axis]);
            }
        }
        for (axis, part) in moved.iter_mut().enumerate() {
            *part += (both[0][axis] + both[1][axis]) * SETTLES_BY;
        }
    }
    moved
}

#[cfg(test)]
pub fn sunk_in_rock(grid: &Grid, at: [f64; 2]) -> f64 {
    let walls = Walls {
        grid,
        keeps_to_the_gallery: false,
    };
    let tile = tile_under(grid, at);
    if !walls.stand_at(tile) {
        return 0.0;
    }
    let [x, y] = walls.out_of(tile, at, 0.001);
    if x == 0.0 && y == 0.0 {
        f64::from(grid.tile_cm())
    } else {
        x.abs().max(y.abs())
    }
}
