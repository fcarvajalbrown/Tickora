use std::collections::{BTreeMap, VecDeque};

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::character::{CharacterTuning, Size};
use crate::query::QueryParams;
use crate::shape::{Placement, Shape};
use crate::world::PhysicsWorld;

const STRIDE: Fx = Fx::from_int(20);
const BESIDE_CM: [i32; 5] = [0, 5, -5, 10, -10];
const WAYS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

type Cell = (i32, i32);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Walkable {
    pub points: Vec<Location>,
    pub is_whole: bool,
}

fn with_height(at: Location, z: Fx) -> Location {
    Location::new(at.x, at.y, z)
}

impl CharacterTuning {
    pub fn floors_apart(&self) -> Fx {
        self.standing_height - self.max_step_height
    }

    pub fn stand(
        &self,
        world: &PhysicsWorld,
        feet: Location,
        drop: Fx,
        params: &QueryParams,
    ) -> Option<Location> {
        let floor = self.floor_below(world, feet, feet.z - drop, params)?;
        let feet = with_height(feet, floor.height);
        self.fits(world, feet, Size::Standing, params)
            .then_some(feet)
    }

    pub fn walks_straight(
        &self,
        world: &PhysicsWorld,
        from: Location,
        to: Location,
        params: &QueryParams,
    ) -> Option<Location> {
        let (x, y) = (to.x - from.x, to.y - from.y);
        let length = (x * x + y * y).sqrt();
        let strides = (length / STRIDE).floor_to_int() + 1;
        let radius = self.radius - Fx::ONE;
        let half_height = (self.standing_height - self.max_step_height - Fx::ONE)
            .saturating_mul(Fx::from_ratio(1, 2))
            .max(radius);
        let body = Shape::Capsule {
            radius,
            half_height,
        };
        let middle = self.max_step_height + half_height;
        let mut feet = from;
        for stride in 1..=strides {
            let share = Fx::from_ratio(stride, strides);
            let next = Location::new(from.x + x * share, from.y + y * share, feet.z);
            let lowest = feet.z - self.max_step_height;
            let height = self.floor_below(world, next, lowest, params)?.height;
            if height - feet.z > self.max_step_height {
                return None;
            }
            let above = middle + feet.z.max(height);
            let start = Placement::at(with_height(feet, above));
            let end = with_height(next, above);
            if !matches!(world.sweep(&body, start, end, params), Ok(None)) {
                return None;
            }
            feet = with_height(next, height);
        }
        Some(feet)
    }

    pub fn walkable(
        &self,
        world: &PhysicsWorld,
        from: Location,
        cell_cm: i32,
        most: usize,
        params: &QueryParams,
    ) -> Walkable {
        let index = |part: Fx| part.floor_to_int().div_euclid(i64::from(cell_cm)) as i32;
        let first = (index(from.x), index(from.y));
        let mut found: BTreeMap<Cell, Vec<Location>> = BTreeMap::new();
        let mut count = 0;
        let mut queue = VecDeque::new();
        let middle = |index: i32| Fx::from_int(index * cell_cm + cell_cm / 2);
        if self.fits(world, from, Size::Standing, params) {
            found.insert(first, vec![from]);
            count += 1;
            queue.push_back((first, from));
        }
        let beside: Vec<(i32, i32)> = BESIDE_CM
            .iter()
            .flat_map(|x| BESIDE_CM.iter().map(move |y| (*x, *y)))
            .filter(|(x, y)| x.abs().max(y.abs()) <= cell_cm / 4)
            .collect();
        let is_near =
            |one: Location, other: Location| (one.z - other.z).abs() < self.floors_apart();
        while let Some((cell, here)) = queue.pop_front() {
            for (x, y) in WAYS {
                let next = (cell.0 + x, cell.1 + y);
                let is_known = |at: Location| {
                    let floors = found.get(&next);
                    floors.is_some_and(|floors| floors.iter().any(|floor| is_near(*floor, at)))
                };
                if is_known(here) {
                    continue;
                }
                let place = |(aside_x, aside_y): &(i32, i32)| {
                    let to = Location::new(
                        middle(next.0) + Fx::from_int(*aside_x),
                        middle(next.1) + Fx::from_int(*aside_y),
                        here.z,
                    );
                    let to = self.walks_straight(world, here, to, params)?;
                    let joined = WAYS
                        .iter()
                        .filter_map(|(x, y)| found.get(&(next.0 + x, next.1 + y)))
                        .flatten()
                        .filter(|other| is_near(**other, to))
                        .all(|other| {
                            let there = self.walks_straight(world, to, *other, params);
                            let back = self.walks_straight(world, *other, to, params);
                            there.zip(back).is_some_and(|(there, back)| {
                                (there.z - other.z).abs() <= Fx::ONE
                                    && (back.z - to.z).abs() <= Fx::ONE
                            })
                        });
                    joined.then_some(to)
                };
                let point = beside.iter().find_map(place);
                let Some(point) = point.filter(|point| !is_known(*point)) else {
                    continue;
                };
                if count == most {
                    return Walkable {
                        points: found.into_values().flatten().collect(),
                        is_whole: false,
                    };
                }
                found.entry(next).or_default().push(point);
                count += 1;
                queue.push_back((next, point));
            }
        }
        Walkable {
            points: found.into_values().flatten().collect(),
            is_whole: true,
        }
    }
}
