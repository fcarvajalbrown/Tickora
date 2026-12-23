use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::grid::{Grid, Tile};
use crate::mover::distance;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub text: &'static str,
    pub usable: bool,
}

impl Prompt {
    pub const fn offer(text: &'static str) -> Prompt {
        Prompt { text, usable: true }
    }

    pub const fn notice(text: &'static str) -> Prompt {
        Prompt {
            text,
            usable: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot<T> {
    pub what: T,
    pub at: Location,
    pub half_width_cm: i32,
    pub reach_cm: i32,
    pub rank: u32,
}

impl<T> Spot<T> {
    pub fn item(what: T, at: Location, reach_cm: i32) -> Spot<T> {
        Spot {
            what,
            at,
            half_width_cm: 0,
            reach_cm,
            rank: 0,
        }
    }

    pub fn tile(what: T, grid: &Grid, tile: Tile, reach_cm: i32) -> Spot<T> {
        Spot {
            half_width_cm: grid.tile_cm() / 2,
            ..Spot::item(what, grid.centre(tile), reach_cm)
        }
    }

    pub fn ranked(self, rank: u32) -> Spot<T> {
        Spot { rank, ..self }
    }

    pub fn distance(&self, from: Location) -> Fx {
        let half = Fx::from_int(self.half_width_cm);
        let mut nearest = from;
        nearest.x = from.x.max(self.at.x - half).min(self.at.x + half);
        nearest.y = from.y.max(self.at.y - half).min(self.at.y + half);
        distance(from, nearest)
    }

    pub fn in_reach(&self, from: Location) -> bool {
        self.distance(from) <= Fx::from_int(self.reach_cm)
    }
}

pub fn choose<T>(from: Location, spots: impl IntoIterator<Item = Spot<T>>) -> Option<T> {
    spots
        .into_iter()
        .filter(|spot| spot.in_reach(from))
        .min_by_key(|spot| (spot.rank, spot.distance(from)))
        .map(|spot| spot.what)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> Location {
        Location::new(Fx::from_int(x), Fx::from_int(y), Fx::ZERO)
    }

    #[test]
    fn the_lowest_rank_wins_then_the_nearest_then_the_first_listed() {
        let far_item = Spot::item("key", at(90, 0), 100);
        let near_wide = Spot {
            half_width_cm: 50,
            ..Spot::item("door", at(60, 0), 20)
        }
        .ranked(1);
        assert_eq!(near_wide.distance(at(0, 0)), Fx::from_int(10));
        assert_eq!(choose(at(0, 0), [near_wide, far_item]), Some("key"));
        assert_eq!(choose(at(-9, 0), [near_wide, far_item]), Some("key"));
        assert_eq!(choose(at(-10, 0), [near_wide, far_item]), Some("key"));
        assert_eq!(choose(at(-11, 0), [near_wide, far_item]), None);
        assert_eq!(choose(at(20, 90), [near_wide, far_item]), None);
        let twin = Spot::item("twin", at(-90, 0), 100);
        assert_eq!(choose(at(0, 0), [far_item, twin]), Some("key"));
        assert_eq!(choose(at(0, 0), [twin, far_item]), Some("twin"));
        assert_eq!(choose(at(50, 0), [twin, far_item, near_wide]), Some("key"));
    }

    #[test]
    fn standing_inside_a_wide_spot_is_no_distance_at_all() {
        let wide = Spot {
            half_width_cm: 50,
            ..Spot::item((), at(0, 0), 0)
        };
        assert_eq!(wide.distance(at(49, -50)), Fx::ZERO);
        assert!(wide.in_reach(at(50, 50)));
        assert!(!wide.in_reach(at(51, 50)));
    }
}
