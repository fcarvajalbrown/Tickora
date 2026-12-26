use std::collections::BTreeSet;

use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_play::mover::{approach, distance, heading, slide};

use crate::component::Hide;
use crate::grid::{Grid, LIFT, START, Tile, WEAK_ROOF};
use crate::lantern::Lantern;
use crate::look::sags;

pub const COMES_AT_MOST: u32 = 3;
pub const AFTER_THE_CAN_TICKS: u32 = 240;
pub const RETURNS_TICKS: u32 = 1_200;
pub const HUNTER_AT_LEAST_TILES: u32 = 6;
pub const WARNS_TICKS: u32 = 120;
pub const HEARD_WITHIN_CM: i32 = 1_000;
pub const CALM_TICKS: u32 = 1_800;
pub const FEELS_CM: i32 = 150;
pub const DROP_TICKS: u32 = 16;
pub const BURST_TICKS: u32 = 34;
pub const SHIES_AFTER_TICKS: u32 = 90;
pub const TAP_TICKS: u32 = 40;
pub const FLAP_TICKS: u32 = 15;
pub const ROOF_CM: i32 = 219;
pub const HANGS_BELOW_CM: i32 = 38;
const LOOKS_AGAIN_TICKS: u32 = 30;
const NEAREST_TILES: u32 = 3;
const FARTHEST_TILES: u32 = 6;
const CLOSE_TILES: u32 = 4;
const DARK_VIEW_CM: i32 = 450;
const LIGHT_REACH_CM: i32 = 600;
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
    pub lantern: Option<Lantern>,
    pub below: bool,
    pub hunter: Location,
    pub hunting: bool,
}

impl Felt {
    fn shines_on(&self, grid: &Grid, at: Location) -> bool {
        self.lantern.is_some_and(|lantern| {
            distance(self.player, at) <= Fx::from_int(LIGHT_REACH_CM)
                && lantern.lights(grid, at, -HANGS_BELOW_CM)
        })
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

    fn would_notice(&self, grid: &Grid, at: Location) -> bool {
        let near = distance(self.player, at) <= Fx::from_int(DARK_VIEW_CM);
        let lit = self
            .lantern
            .is_some_and(|lantern| lantern.lights(grid, at, -HANGS_BELOW_CM));
        (near || lit) && self.sees(grid, at)
    }

    fn hears(&self, at: Location) -> bool {
        distance(self.player, at) <= Fx::from_int(HEARD_WITHIN_CM)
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
    while !free.is_empty() {
        places.push(free.swap_remove(rng.below(free.len() as u32) as usize));
    }
    places
}

pub fn where_it_may_hang(grid: &Grid, lamplight: &BTreeSet<Tile>) -> Vec<Tile> {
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
        })
        .collect()
}

impl Hide {
    pub fn with_places(places: Vec<Tile>) -> Hide {
        Hide {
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

    pub fn the_can_is_taken(&mut self) {
        self.since_can = self.since_can.max(1);
    }

    pub fn is_awaited(&self) -> bool {
        !self.startled && self.comings < COMES_AT_MOST
    }

    fn follow_him(&mut self, grid: &Grid, felt: Felt) {
        let here = grid.tile_at(felt.player.x, felt.player.y);
        if here != self.he_is_at {
            self.he_was_at = self.he_is_at;
            self.he_is_at = here;
        }
    }

    fn lies_ahead(&self, grid: &Grid, tile: Tile) -> Option<u32> {
        let tiles = grid.distance_in(&grid.walking_distances(self.he_is_at), tile)?;
        let from_behind = grid.distance_in(&grid.walking_distances(self.he_was_at), tile);
        from_behind
            .is_none_or(|behind| behind > tiles)
            .then_some(tiles)
    }

    pub fn step(&mut self, grid: &Grid, at: &mut Location, felt: Felt) -> Option<Cue> {
        self.calm = self.calm.saturating_sub(1);
        self.since_can = self.since_can.saturating_add(u32::from(self.since_can > 0));
        self.follow_him(grid, felt);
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
        let too_soon = self.timer > 0 || self.since_can < AFTER_THE_CAN_TICKS;
        if too_soon || !self.is_awaited() || !felt.below || felt.hunting {
            return;
        }
        self.timer = LOOKS_AGAIN_TICKS;
        let place = self.place_within(grid, felt, CLOSE_TILES);
        let place = place.or_else(|| self.place_within(grid, felt, FARTHEST_TILES));
        if let Some(place) = place {
            self.tile = place;
            self.next = place
                .neighbours()
                .into_iter()
                .find(|next| !grid.blocks_walking(*next))
                .unwrap_or(place);
            *at = perch(grid, place);
            self.warned = 0;
            self.enter(Stage::Hanging);
        }
    }

    fn place_within(&self, grid: &Grid, felt: Felt, farthest: u32) -> Option<Tile> {
        self.places.iter().copied().find(|place| {
            !sags(grid, *place)
                && !felt.would_notice(grid, perch(grid, *place))
                && self
                    .lies_ahead(grid, *place)
                    .is_some_and(|tiles| (NEAREST_TILES..=farthest).contains(&tiles))
        })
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
        if under && self.warned >= WARNS_TICKS && felt.leaves_room(grid, self.tile) {
            self.comings += 1;
            self.calm = CALM_TICKS;
            self.enter(Stage::Dropping);
            return Some(Cue::LetsGo);
        }
        if self.timer.is_multiple_of(LOOKS_AGAIN_TICKS)
            && !felt.would_notice(grid, *at)
            && self
                .lies_ahead(grid, self.tile)
                .is_none_or(|tiles| tiles > FARTHEST_TILES)
        {
            self.enter(Stage::Away);
            return None;
        }
        if !felt.hears(*at) {
            return None;
        }
        self.warned += 1;
        (self.warned % TAP_TICKS == 1).then_some(Cue::Taps)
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
        self.startled = true;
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
            self.timer = RETURNS_TICKS;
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
