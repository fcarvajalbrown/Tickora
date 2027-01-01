use std::borrow::Cow;

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::grid::{Grid, Tile};
use crate::mover::distance;

pub const USE_REACH_CM: i32 = 130;
pub const TANGENT_OF_THIRTY_DEGREES: Fx = Fx::from_raw(2_479_700_525);
const SAME_ASIDE_BITS: u32 = 22;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub text: Cow<'static, str>,
    pub usable: bool,
}

impl Prompt {
    pub fn offer(text: impl Into<Cow<'static, str>>) -> Prompt {
        Prompt {
            text: text.into(),
            usable: true,
        }
    }

    pub fn notice(text: impl Into<Cow<'static, str>>) -> Prompt {
        Prompt {
            text: text.into(),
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

#[derive(Clone, Copy)]
pub struct View<'a> {
    pub feet: Location,
    pub eye: Location,
    pub gaze: Location,
    pub is_clear: &'a dyn Fn(Location, Location) -> bool,
    pub reach: Fx,
    pub most_aside: Fx,
}

fn way(from: Location, to: Location) -> Location {
    Location::new(to.x - from.x, to.y - from.y, to.z - from.z)
}

fn along(from: Location, way: Location, share: Fx) -> Location {
    Location::new(
        from.x + way.x * share,
        from.y + way.y * share,
        from.z + way.z * share,
    )
}

fn length(way: Location) -> Fx {
    (way.x * way.x + way.y * way.y + way.z * way.z).sqrt()
}

impl View<'_> {
    fn reaches(&self, at: Location) -> bool {
        let height = at.z.min(self.eye.z).max(self.feet.z);
        let beside = Location::new(self.feet.x, self.feet.y, height);
        length(way(beside, at)) <= self.reach
    }

    fn aside(&self, at: Location) -> Option<Fx> {
        if at == self.eye {
            return Some(self.most_aside);
        }
        let there = way(self.eye, at);
        let gaze = self.gaze;
        let ahead = there.x * gaze.x + there.y * gaze.y + there.z * gaze.z;
        if ahead <= Fx::ZERO {
            return None;
        }
        let middle = along(self.eye, gaze, ahead);
        let aside = length(way(middle, at)) / ahead;
        let told_apart = aside.raw() >> SAME_ASIDE_BITS << SAME_ASIDE_BITS;
        (aside <= self.most_aside).then(|| Fx::from_raw(told_apart))
    }

    fn sees(&self, at: Location) -> bool {
        let there = way(self.eye, at);
        let far = length(there);
        if far <= Fx::ONE {
            return true;
        }
        let just_before = along(self.eye, there, (far - Fx::ONE) / far);
        (self.is_clear)(self.eye, just_before)
    }
}

pub fn looked_at<T>(view: &View, points: impl IntoIterator<Item = (T, Location)>) -> Option<T> {
    let mut found: Vec<(Fx, Fx, T, Location)> = points
        .into_iter()
        .filter(|(_, at)| view.reaches(*at))
        .filter_map(|(what, at)| {
            let far = length(way(view.eye, at));
            Some((view.aside(at)?, far, what, at))
        })
        .collect();
    found.sort_by_key(|(aside, far, _, _)| (*aside, *far));
    let first = found.into_iter().find(|(_, _, _, at)| view.sees(*at));
    first.map(|(_, _, what, _)| what)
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

    fn point(x: i32, y: i32, z: i32) -> Location {
        Location::new(Fx::from_int(x), Fx::from_int(y), Fx::from_int(z))
    }

    fn view(is_clear: &dyn Fn(Location, Location) -> bool) -> View<'_> {
        View {
            feet: point(0, 0, 0),
            eye: point(0, 0, 170),
            gaze: point(1, 0, 0),
            is_clear,
            reach: Fx::from_int(USE_REACH_CM),
            most_aside: TANGENT_OF_THIRTY_DEGREES,
        }
    }

    #[test]
    fn the_middle_of_the_view_wins_then_the_nearest_then_the_first_listed() {
        let clear = |_: Location, _: Location| true;
        let view = view(&clear);
        let middle = ("middle", point(120, 5, 170));
        let near = ("near", point(60, 20, 170));
        assert_eq!(looked_at(&view, [near, middle]), Some("middle"));
        assert_eq!(looked_at(&view, [near]), Some("near"));
        let behind_it = ("behind it", point(130, 0, 170));
        let before_it = ("before it", point(90, 0, 170));
        assert_eq!(looked_at(&view, [behind_it, before_it]), Some("before it"));
        let left = ("left", point(100, -10, 170));
        let right = ("right", point(100, 10, 170));
        assert_eq!(looked_at(&view, [left, right]), Some("left"));
        assert_eq!(looked_at(&view, [right, left]), Some("right"));
        let around = ("around", view.eye);
        assert_eq!(looked_at(&view, [around, near]), Some("near"));
        assert_eq!(looked_at(&view, [around]), Some("around"));
    }

    #[test]
    fn thirty_degrees_and_a_hundred_and_thirty_centimetres_are_the_ends() {
        let clear = |_: Location, _: Location| true;
        let mut view = view(&clear);
        for (at, is_there) in [
            (point(130, 0, 170), true),
            (point(131, 0, 170), false),
            (point(100, 57, 170), true),
            (point(100, 58, 170), false),
            (point(-50, 0, 170), false),
        ] {
            assert_eq!(looked_at(&view, [((), at)]).is_some(), is_there, "{at:?}");
        }
        view.gaze = Location::new(Fx::from_ratio(3, 5), Fx::ZERO, Fx::from_ratio(-4, 5));
        assert_eq!(looked_at(&view, [((), point(110, 0, 0))]), Some(()));
        assert_eq!(looked_at(&view, [((), point(131, 0, 0))]), None);
    }

    #[test]
    fn what_a_wall_hides_gives_way_to_what_can_be_seen() {
        let wall = |_: Location, to: Location| to.x < Fx::from_int(80);
        let view = view(&wall);
        let hidden = ("hidden", point(100, 0, 170));
        let seen = ("seen", point(70, 25, 170));
        let on_the_wall = ("on the wall", point(80, 0, 170));
        assert_eq!(looked_at(&view, [hidden]), None);
        assert_eq!(looked_at(&view, [hidden, seen]), Some("seen"));
        assert_eq!(looked_at(&view, [seen, on_the_wall]), Some("on the wall"));
    }
}
