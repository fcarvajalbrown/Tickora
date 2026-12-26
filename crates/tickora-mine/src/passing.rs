use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_play::mover::{approach, distance};

use crate::component::Hide;
use crate::dream::mare::{ANSWER_CM_PER_TICK, PROWL_CM_PER_TICK, walks};
use crate::grid::{Grid, Tile};
use crate::hide;
use crate::lantern::Lantern;

pub const HOOVES_AFTER_TICKS: u32 = hide::BURST_TICKS + 150;
pub const HOOVES_AT_LATEST_TICKS: u32 = 3_600;
pub const HOOVES_LAST_TICKS: u32 = 300;
pub const HOOVES_TILES: (u32, u32) = (4, 7);
pub const CROSSES_TILES: (i32, i32) = (4, 6);
pub const FACES_WITHIN: i32 = 2_500;
pub const HUNTER_AT_LEAST_TILES: u32 = 6;
const COMES_FROM_CM: i32 = 400;
const GOES_TO_CM: i32 = 450;
const QUARTER: i32 = 9_000;
const BODY_CM: i32 = 120;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    #[default]
    Waiting,
    Heard,
    Due,
    Crossing,
    Gone,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Waiting => "waiting",
            Stage::Heard => "heard",
            Stage::Due => "due",
            Stage::Crossing => "crossing",
            Stage::Gone => "gone",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Passing {
    pub stage: Stage,
    pub timer: u32,
    pub gait: Fx,
    pub to: Location,
    pub under_a_lamp: bool,
    rng: Rng,
}

#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub player: Location,
    pub yaw: i32,
    pub below: bool,
    pub lantern: Lantern,
    pub lamps: bool,
    pub hunter: Location,
    pub hunting: bool,
}

impl Seen {
    fn is_calm(&self, grid: &Grid) -> bool {
        let from = grid.tile_at(self.hunter.x, self.hunter.y);
        let here = grid.tile_at(self.player.x, self.player.y);
        self.below
            && !self.hunting
            && grid
                .distance_in(&grid.walking_distances(from), here)
                .is_none_or(|tiles| tiles >= HUNTER_AT_LEAST_TILES)
    }
}

impl Passing {
    pub fn new(rng: Rng) -> Passing {
        Passing {
            stage: Stage::Waiting,
            timer: 0,
            gait: Fx::ZERO,
            to: Location::default(),
            under_a_lamp: false,
            rng,
        }
    }

    pub fn due(mut self) -> Passing {
        self.stage = Stage::Due;
        self
    }

    pub fn is_seen(&self) -> bool {
        self.stage == Stage::Crossing
    }

    pub fn step(
        &mut self,
        grid: &Grid,
        at: &mut Location,
        hide: &Hide,
        seen: Seen,
        lit: impl Fn(Location) -> bool,
    ) -> usize {
        match self.stage {
            Stage::Waiting => {
                self.timer += u32::from(hide.startled);
                let time = self.timer >= HOOVES_AFTER_TICKS
                    || hide.since_can >= HOOVES_AT_LATEST_TICKS
                        && !hide.stage.comes_at_the_player();
                if time && seen.below && !seen.hunting {
                    self.walk_off(grid, at, seen);
                }
                0
            }
            Stage::Heard => {
                self.timer += 1;
                if self.timer >= HOOVES_LAST_TICKS {
                    self.enter(Stage::Due);
                }
                self.walk(at, PROWL_CM_PER_TICK)
            }
            Stage::Due => {
                if seen.is_calm(grid) {
                    self.cross(grid, at, seen, lit);
                }
                0
            }
            Stage::Crossing => {
                let hooves = self.walk(at, ANSWER_CM_PER_TICK);
                if *at == self.to {
                    self.enter(Stage::Gone);
                }
                hooves
            }
            Stage::Gone => 0,
        }
    }

    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.timer = 0;
    }

    fn walk(&mut self, at: &mut Location, speed: Fx) -> usize {
        let from = *at;
        *at = approach(from, self.to, speed);
        walks(&mut self.gait, distance(from, *at))
    }

    fn walk_off(&mut self, grid: &Grid, at: &mut Location, seen: Seen) {
        let steps = grid.walking_distances(grid.tile_at(seen.player.x, seen.player.y));
        let away = |tile: Tile| grid.distance_in(&steps, tile);
        let (nearest, farthest) = HOOVES_TILES;
        let ways: Vec<(Tile, Tile)> = grid
            .tiles()
            .filter(|tile| !grid.line_clear(&seen.player, &grid.centre(*tile)))
            .filter_map(|tile| Some((tile, away(tile)?)))
            .filter(|(_, tiles)| (nearest..=farthest).contains(tiles))
            .flat_map(|(tile, tiles)| {
                tile.neighbours()
                    .into_iter()
                    .filter(move |next| away(*next).is_some_and(|further| further > tiles))
                    .map(move |next| (tile, next))
            })
            .filter(|(_, next)| !grid.line_clear(&seen.player, &grid.centre(*next)))
            .collect();
        if ways.is_empty() {
            return;
        }
        let (tile, next) = ways[self.rng.below(ways.len() as u32) as usize];
        *at = grid.centre(tile);
        self.to = beyond(grid, next, tile);
        self.enter(Stage::Heard);
    }

    fn cross(
        &mut self,
        grid: &Grid,
        at: &mut Location,
        seen: Seen,
        lit: impl Fn(Location) -> bool,
    ) {
        let Some((middle, sides)) = crossing_ahead(grid, seen) else {
            return;
        };
        self.under_a_lamp = seen.lamps && lit(grid.centre(middle));
        let in_the_beam = seen.lantern.lights(grid, grid.centre(middle), BODY_CM);
        if !self.under_a_lamp && !in_the_beam {
            return;
        }
        let first = self.rng.below(2) as usize;
        let (from, to) = (sides[first], sides[1 - first]);
        *at = off(grid, middle, from, COMES_FROM_CM);
        self.to = off(grid, middle, to, GOES_TO_CM);
        self.gait = Fx::ZERO;
        self.enter(Stage::Crossing);
    }
}

pub fn crossing_ahead(grid: &Grid, seen: Seen) -> Option<(Tile, [Tile; 2])> {
    let here = grid.tile_at(seen.player.x, seen.player.y);
    let yaw = seen.yaw.rem_euclid(4 * QUARTER);
    let quarter = (yaw + QUARTER / 2) / QUARTER;
    if (yaw - quarter * QUARTER).abs() > FACES_WITHIN {
        return None;
    }
    let (down, right) = match quarter % 4 {
        0 => (-1, 0),
        1 => (0, 1),
        2 => (1, 0),
        _ => (0, -1),
    };
    let (nearest, farthest) = CROSSES_TILES;
    (1..=farthest)
        .map(|tiles| Tile::new(here.row + down * tiles, here.column + right * tiles))
        .take_while(|tile| !grid.blocks_walking(*tile))
        .skip(nearest as usize - 1)
        .map(|tile| {
            let side = |way: i32| Tile::new(tile.row + right * way, tile.column + down * way);
            (tile, [side(1), side(-1)])
        })
        .find(|(tile, sides)| {
            grid.line_clear(&seen.player, &grid.centre(*tile))
                && sides.iter().all(|side| {
                    !grid.blocks_walking(*side)
                        && !grid.is_dead_end(*side)
                        && !grid.line_clear(&seen.player, &grid.centre(*side))
                })
        })
}

fn beyond(grid: &Grid, tile: Tile, from: Tile) -> Location {
    let (next, back) = (grid.centre(tile), grid.centre(from));
    let far = Fx::from_int(3);
    Location::new(
        back.x + (next.x - back.x) * far,
        back.y + (next.y - back.y) * far,
        next.z,
    )
}

fn off(grid: &Grid, middle: Tile, side: Tile, cm: i32) -> Location {
    let (from, to) = (grid.centre(middle), grid.centre(side));
    let part = Fx::from_ratio(i64::from(cm), i64::from(grid.tile_cm()));
    Location::new(
        from.x + (to.x - from.x) * part,
        from.y + (to.y - from.y) * part,
        from.z,
    )
}

impl Component for Passing {
    const NAME: &'static str = "passing";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.stage.name().as_bytes());
        hasher.write_u32(self.timer);
        for part in [self.gait, self.to.x, self.to.y, self.to.z] {
            part.hash_into(hasher);
        }
        hasher.write_bool(self.under_a_lamp);
        let (state, increment) = self.rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(increment);
    }

    fn fields(&self) -> Fields {
        vec![
            ("stage", FieldValue::Text(self.stage.name().to_string())),
            ("timer", FieldValue::Int(i64::from(self.timer))),
            ("gait", FieldValue::Fx(self.gait)),
        ]
    }
}
