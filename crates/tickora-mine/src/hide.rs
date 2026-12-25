use std::collections::BTreeSet;

use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_play::mover::{approach, distance, heading, slide};

use crate::component::Hide;
use crate::grid::{Grid, LIFT, START, Start, Tile, WEAK_ROOF};
use crate::look::sags;

pub const COMES_AT_MOST: u32 = 3;
pub const REST_TICKS: u32 = 5_400;
pub const FIRST_REST_TICKS: u32 = 900;
pub const HUNTER_AT_LEAST_TILES: u32 = 14;
pub const FEELS_CM: i32 = 150;
pub const DROP_TICKS: u32 = 16;
pub const BURST_TICKS: u32 = 34;
pub const SHIES_AFTER_TICKS: u32 = 90;
pub const TAP_TICKS: u32 = 170;
pub const FLAP_TICKS: u32 = 15;
pub const ROOF_CM: i32 = 219;
pub const HANGS_BELOW_CM: i32 = 38;
const PLACES: usize = 14;
const PLACES_APART: i32 = 3;
const PLACE_FROM_START: i32 = 5;
const LOOKS_AGAIN_TICKS: u32 = 30;
const NEAREST_TILES: u32 = 4;
const FARTHEST_TILES: u32 = 8;
const LIGHT_REACH_CM: i32 = 600;
const LIGHT_COSINE_SQUARED: (i64, i64) = (98, 100);
const EYE_CM: i32 = 170;
const FACE_AHEAD_CM: i32 = 66;
const FACE_BELOW_EYE_CM: i32 = 6;
const HALF_WIDTH_CM: i32 = 15;
const KEEPS_UP_CM_PER_TICK: i32 = 24;
const FLIES_CM_PER_TICK: i32 = 9;
const FLIES_AT_CM: i32 = 172;
const CRAWLS_CM_PER_TICK: i32 = 3;
const UNDER_THE_LINTEL_CM: i32 = 190;
const LINTEL_HALF_CM: i32 = 45;
const GONE_CM: i32 = 2_000;
const PEEPS_CM: i32 = 90;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    #[default]
    Away,
    Hanging,
    Dropping,
    Bursting,
    Flying,
    Crawling,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Away => "away",
            Stage::Hanging => "hanging",
            Stage::Dropping => "dropping",
            Stage::Bursting => "bursting",
            Stage::Flying => "flying",
            Stage::Crawling => "crawling",
        }
    }

    pub fn on_the_roof(self) -> bool {
        matches!(self, Stage::Hanging | Stage::Crawling)
    }

    pub fn comes_at_the_player(self) -> bool {
        matches!(self, Stage::Dropping | Stage::Bursting)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Taps,
    LetsGo,
    Screams,
    PutsTheLightOut,
    Flaps,
    Shies,
}

#[derive(Clone, Copy, Debug)]
pub struct Felt {
    pub player: Location,
    pub yaw: i32,
    pub pitch: i32,
    pub held_beam: bool,
    pub below: bool,
    pub hunter: Location,
    pub hunting: bool,
}

impl Felt {
    fn shines_on(&self, grid: &Grid, at: Location) -> bool {
        if !self.held_beam || distance(self.player, at) > Fx::from_int(LIGHT_REACH_CM) {
            return false;
        }
        let body = at.z - Fx::from_int(HANGS_BELOW_CM);
        let to = [
            at.x - self.player.x,
            at.y - self.player.y,
            body - self.player.z - Fx::from_int(EYE_CM),
        ];
        let ([ahead, aside], [level, up]) = (heading(self.yaw), heading(self.pitch));
        let along = to[0] * ahead * level + to[1] * aside * level + to[2] * up;
        let square = to[0] * to[0] + to[1] * to[1] + to[2] * to[2];
        let (part, whole) = LIGHT_COSINE_SQUARED;
        along > Fx::ZERO
            && along * along >= square * Fx::from_ratio(part, whole)
            && grid.line_clear(&self.player, &at)
    }

    fn face(&self, grid: &Grid) -> Location {
        let ahead = heading(self.yaw).map(|part| part * Fx::from_int(FACE_AHEAD_CM));
        let mut face = slide(grid, HALF_WIDTH_CM, self.player, ahead);
        face.z = self.player.z + Fx::from_int(EYE_CM - FACE_BELOW_EYE_CM);
        face
    }

    fn sees(&self, grid: &Grid, at: Location) -> bool {
        let peep = Fx::from_int(PEEPS_CM);
        let none = Fx::ZERO;
        distance(self.player, at) <= Fx::from_int(GONE_CM)
            && [
                (none, none),
                (peep, none),
                (-peep, none),
                (none, peep),
                (none, -peep),
            ]
            .into_iter()
            .map(|(x, y)| Location::new(at.x + x, at.y + y, at.z))
            .any(|part| grid.line_clear(&self.player, &part))
    }

    fn leaves_room(&self, grid: &Grid, tile: Tile) -> bool {
        let from = grid.tile_at(self.hunter.x, self.hunter.y);
        !self.hunting
            && grid
                .distance_in(&grid.walking_distances(from), tile)
                .is_none_or(|tiles| tiles >= HUNTER_AT_LEAST_TILES)
    }
}

pub fn perch(grid: &Grid, tile: Tile) -> Location {
    let mut at = grid.centre(tile);
    at.z = Fx::from_int(ROOF_CM);
    at
}

pub fn draw_places(grid: &Grid, lamplight: &BTreeSet<Tile>, rng: &mut Rng) -> Vec<Tile> {
    let mut free = where_it_may_hang(grid, lamplight);
    let mut places = Vec::new();
    while places.len() < PLACES && !free.is_empty() {
        let place = free[rng.below(free.len() as u32) as usize];
        free.retain(|tile| apart(*tile, place) >= PLACES_APART);
        places.push(place);
    }
    places
}

fn apart(a: Tile, b: Tile) -> i32 {
    (a.row - b.row).abs() + (a.column - b.column).abs()
}

pub fn where_it_may_hang(grid: &Grid, lamplight: &BTreeSet<Tile>) -> Vec<Tile> {
    let start = grid.start_tile(Start::Underground);
    grid.tiles()
        .filter(|tile| {
            !grid.blocks_walking(*tile)
                && !grid.on_surface(*tile)
                && !lamplight.contains(tile)
                && !grid.is_dead_end(*tile)
                && !sags(grid, *tile)
                && [LIFT, WEAK_ROOF, START]
                    .iter()
                    .all(|mark| !grid.has_mark(*tile, mark))
                && apart(*tile, start) >= PLACE_FROM_START
        })
        .collect()
}

impl Hide {
    pub fn with_places(places: Vec<Tile>) -> Hide {
        Hide {
            timer: FIRST_REST_TICKS,
            places,
            ..Hide::default()
        }
    }

    pub fn hanging_at(tile: Tile) -> Hide {
        Hide {
            stage: Stage::Hanging,
            tile,
            next: tile,
            places: vec![tile],
            ..Hide::default()
        }
    }

    pub fn step(&mut self, grid: &Grid, at: &mut Location, felt: Felt) -> Option<Cue> {
        match self.stage {
            Stage::Away => {
                self.wait_out_of_sight(grid, at, felt);
                None
            }
            Stage::Hanging => self.hang(grid, at, felt),
            Stage::Dropping => self.drop_on(grid, at, felt),
            Stage::Bursting => self.burst(grid, at, felt),
            Stage::Flying | Stage::Crawling => self.leave(grid, at, felt),
        }
    }

    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.timer = 0;
        self.lit = 0;
    }

    fn wait_out_of_sight(&mut self, grid: &Grid, at: &mut Location, felt: Felt) {
        self.timer = self.timer.saturating_sub(1);
        if self.timer > 0 || self.comings >= COMES_AT_MOST || !felt.below {
            return;
        }
        self.timer = LOOKS_AGAIN_TICKS;
        let from = grid.tile_at(felt.player.x, felt.player.y);
        let steps = grid.walking_distances(from);
        let near = self
            .places
            .iter()
            .filter_map(|place| Some((grid.distance_in(&steps, *place)?, *place)))
            .filter(|(tiles, place)| {
                (NEAREST_TILES..=FARTHEST_TILES).contains(tiles)
                    && !felt.sees(grid, perch(grid, *place))
                    && felt.leaves_room(grid, *place)
            })
            .min();
        if let Some((_, place)) = near {
            self.tile = place;
            self.next = place
                .neighbours()
                .into_iter()
                .find(|next| !grid.blocks_walking(*next))
                .unwrap_or(place);
            *at = perch(grid, place);
            self.enter(Stage::Hanging);
        }
    }

    fn hang(&mut self, grid: &Grid, at: &Location, felt: Felt) -> Option<Cue> {
        self.timer += 1;
        self.lit = if felt.shines_on(grid, *at) {
            self.lit + 1
        } else {
            self.lit.saturating_sub(1)
        };
        if self.lit >= SHIES_AFTER_TICKS || grid.blocks_walking(self.tile) {
            self.comings += 1;
            self.set_off(grid, Stage::Crawling, felt);
            return Some(Cue::Shies);
        }
        let under = distance(felt.player, *at) <= Fx::from_int(FEELS_CM)
            && grid.line_clear(&felt.player, at);
        if under && felt.leaves_room(grid, self.tile) {
            self.comings += 1;
            self.enter(Stage::Dropping);
            return Some(Cue::LetsGo);
        }
        if self.timer.is_multiple_of(LOOKS_AGAIN_TICKS) && !felt.sees(grid, *at) {
            let from = grid.tile_at(felt.player.x, felt.player.y);
            let steps = grid.distance_in(&grid.walking_distances(from), self.tile);
            if steps.is_none_or(|tiles| tiles > FARTHEST_TILES) {
                self.enter(Stage::Away);
                return None;
            }
        }
        self.timer.is_multiple_of(TAP_TICKS).then_some(Cue::Taps)
    }

    fn drop_on(&mut self, grid: &Grid, at: &mut Location, felt: Felt) -> Option<Cue> {
        if felt.hunting {
            self.set_off(grid, Stage::Flying, felt);
            return Some(Cue::Flaps);
        }
        let face = felt.face(grid);
        let left = i64::from(DROP_TICKS - self.timer);
        for (from, to) in [
            (&mut at.x, face.x),
            (&mut at.y, face.y),
            (&mut at.z, face.z),
        ] {
            *from += (to - *from) * Fx::from_ratio(1, left);
        }
        self.timer += 1;
        if self.timer < DROP_TICKS {
            return None;
        }
        self.enter(Stage::Bursting);
        Some(Cue::Screams)
    }

    fn burst(&mut self, grid: &Grid, at: &mut Location, felt: Felt) -> Option<Cue> {
        self.timer += 1;
        if felt.hunting || self.timer >= BURST_TICKS {
            self.set_off(grid, Stage::Flying, felt);
            return Some(Cue::PutsTheLightOut);
        }
        let face = felt.face(grid);
        *at = approach(*at, face, Fx::from_int(KEEPS_UP_CM_PER_TICK));
        at.z = face.z;
        None
    }

    fn set_off(&mut self, grid: &Grid, stage: Stage, felt: Felt) {
        self.enter(stage);
        self.next = self.tile;
        self.go_on(grid, felt);
    }

    fn go_on(&mut self, grid: &Grid, felt: Felt) {
        let from = grid.tile_at(felt.player.x, felt.player.y);
        let steps = grid.walking_distances(from);
        let here = self.next;
        let onward = here
            .neighbours()
            .into_iter()
            .filter(|next| !grid.blocks_walking(*next) && *next != self.tile)
            .filter_map(|next| Some((grid.distance_in(&steps, next)?, next)))
            .max();
        if let Some((_, next)) = onward {
            self.tile = here;
            self.next = next;
        }
    }

    fn leave(&mut self, grid: &Grid, at: &mut Location, felt: Felt) -> Option<Cue> {
        self.timer += 1;
        let flies = self.stage == Stage::Flying;
        let (speed, height) = if flies {
            (FLIES_CM_PER_TICK, FLIES_AT_CM)
        } else if near_a_lintel(grid, *at) {
            (CRAWLS_CM_PER_TICK, UNDER_THE_LINTEL_CM)
        } else {
            (CRAWLS_CM_PER_TICK, ROOF_CM)
        };
        let to = grid.centre(self.next);
        *at = approach(*at, to, Fx::from_int(speed));
        let climb = Fx::from_int(CRAWLS_CM_PER_TICK);
        at.z += (Fx::from_int(height) - at.z).clamp(-climb, climb);
        if !felt.sees(grid, *at) {
            self.enter(Stage::Away);
            self.timer = REST_TICKS;
            return None;
        }
        if at.x == to.x && at.y == to.y {
            self.go_on(grid, felt);
        }
        (flies && self.timer.is_multiple_of(FLAP_TICKS)).then_some(Cue::Flaps)
    }
}

fn near_a_lintel(grid: &Grid, at: Location) -> bool {
    let middle = grid.centre(grid.tile_at(at.x, at.y));
    let edge = Fx::from_int(grid.tile_cm() / 2 - LINTEL_HALF_CM);
    (at.x - middle.x).abs() > edge || (at.y - middle.y).abs() > edge
}
