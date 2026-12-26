use std::collections::{BTreeMap, BTreeSet};

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::grid::{Cell, Grid, Legend, Tile};
use crate::mover::distance;

const OPEN: u8 = b'.';
const SHUT: u8 = b'#';
const LEGEND: [Cell; 2] = [Cell::open(OPEN), Cell::wall(SHUT)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nodes {
    grid: Grid,
    points: BTreeMap<Tile, Location>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gates {
    all: Nodes,
    closes: Vec<BTreeSet<Tile>>,
    shut: Vec<bool>,
    left: Nodes,
}

impl Gates {
    pub fn new(all: Nodes) -> Gates {
        Gates {
            left: all.clone(),
            all,
            closes: Vec::new(),
            shut: Vec::new(),
        }
    }

    pub fn add(&mut self, closes: impl Fn(&Location) -> bool) {
        self.closes.push(self.all.tiles_where(closes));
        self.shut.push(false);
    }

    pub fn closes(&self, gate: usize) -> &BTreeSet<Tile> {
        &self.closes[gate]
    }

    pub fn shut(&mut self, shut: &[bool]) {
        if self.shut == shut {
            return;
        }
        self.shut = shut.to_vec();
        let gates = self.closes.iter().zip(shut).filter(|(_, shut)| **shut);
        let closed = gates.flat_map(|(tiles, _)| tiles).copied().collect();
        self.left = self.all.without(&closed);
    }

    pub fn all(&self) -> &Nodes {
        &self.all
    }

    pub fn left(&self) -> &Nodes {
        &self.left
    }
}

impl Nodes {
    pub fn new(cell_cm: i32, points: &[Location]) -> Result<Nodes, String> {
        let index = |part: Fx| part.floor_to_int().div_euclid(i64::from(cell_cm)) as i32;
        let cells: BTreeMap<(i32, i32), Location> = points
            .iter()
            .map(|at| ((index(at.x), index(at.y)), *at))
            .collect();
        let span = |of: fn(&(i32, i32)) -> i32| {
            let along = cells.keys().map(of);
            along.clone().min().zip(along.max())
        };
        let ((back, front), (left, right)) = span(|cell| cell.0)
            .zip(span(|cell| cell.1))
            .ok_or("there is no place to walk")?;
        let rows: Vec<String> = (back..=front)
            .rev()
            .map(|x| {
                (left..=right)
                    .map(|y| {
                        let open = cells.contains_key(&(x, y));
                        char::from(if open { OPEN } else { SHUT })
                    })
                    .collect()
            })
            .collect();
        let legend = Legend::new(&LEGEND, SHUT, cell_cm)?;
        let grid = Grid::parse(legend, &rows.join("\n"))?
            .with_origin_row(front)
            .with_origin_column(-left);
        let points = cells
            .into_values()
            .map(|at| (grid.tile_at(at.x, at.y), at))
            .collect();
        Ok(Nodes { grid, points })
    }

    pub fn only(&self, keep: impl Fn(&Location) -> bool) -> Result<Nodes, String> {
        let kept: Vec<Location> = self.points.values().copied().filter(keep).collect();
        Nodes::new(self.grid.tile_cm(), &kept)
    }

    pub fn tiles_where(&self, wanted: impl Fn(&Location) -> bool) -> BTreeSet<Tile> {
        let points = self.points.iter().filter(|(_, at)| wanted(at));
        points.map(|(tile, _)| *tile).collect()
    }

    pub fn without(&self, closed: &BTreeSet<Tile>) -> Nodes {
        let mut left = self.clone();
        for tile in closed {
            if left.points.remove(tile).is_some() {
                left.grid
                    .set_cell(*tile, SHUT)
                    .expect("every point lies on the map");
            }
        }
        left
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn points(&self) -> impl Iterator<Item = &Location> {
        self.points.values()
    }

    pub fn point(&self, tile: Tile) -> Option<Location> {
        self.points.get(&tile).copied()
    }

    pub fn nearest(&self, at: Location, within_cm: i32, rise_cm: i32) -> Option<Tile> {
        let own = self.grid.tile_at(at.x, at.y);
        let rise = Fx::from_int(rise_cm);
        let level = |point: &Location| (point.z - at.z).abs() <= rise;
        if self.points.get(&own).is_some_and(level) {
            return Some(own);
        }
        self.near(at, within_cm, rise_cm)
            .map(|(tile, point)| (distance(at, point), tile))
            .min()
            .map(|(_, tile)| tile)
    }

    pub fn near(
        &self,
        at: Location,
        within_cm: i32,
        rise_cm: i32,
    ) -> impl Iterator<Item = (Tile, Location)> {
        let own = self.grid.tile_at(at.x, at.y);
        let (within, rise) = (Fx::from_int(within_cm), Fx::from_int(rise_cm));
        let reach = within_cm / self.grid.tile_cm() + 1;
        (own.row - reach..=own.row + reach)
            .flat_map(move |row| {
                let low = Tile::new(row, own.column - reach);
                let high = Tile::new(row, own.column + reach);
                self.points.range(low..=high)
            })
            .map(|(tile, point)| (*tile, *point))
            .filter(move |(_, point)| (point.z - at.z).abs() <= rise)
            .filter(move |(_, point)| distance(at, *point) <= within)
    }

    pub fn route(&self, from: Tile, to: Tile, most: usize) -> Vec<Location> {
        let route = self.steps(from, to, most).into_iter();
        route.map(|(_, point)| point).collect()
    }

    pub fn steps(&self, from: Tile, to: Tile, most: usize) -> Vec<(Tile, Location)> {
        let distances = self.grid.walking_distances(to);
        let away = |tile: Tile| self.grid.distance_in(&distances, tile);
        let mut route = Vec::new();
        let mut here = from;
        while let Some(left) = away(here).filter(|left| *left > 0 && route.len() < most) {
            let next = here
                .neighbours()
                .into_iter()
                .find(|next| away(*next) == Some(left - 1));
            let Some((next, point)) = next.and_then(|next| Some((next, self.point(next)?))) else {
                break;
            };
            route.push((next, point));
            here = next;
        }
        route
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32, z: i32) -> Location {
        Location::new(Fx::from_int(x), Fx::from_int(y), Fx::from_int(z))
    }

    fn corner() -> Nodes {
        Nodes::new(
            40,
            &[
                at(-60, -20, 0),
                at(-20, -20, 0),
                at(20, -20, 10),
                at(25, 20, 20),
                at(20, 60, 100),
            ],
        )
        .unwrap()
    }

    #[test]
    fn a_route_goes_from_point_to_point_and_stops_where_it_is_told() {
        let nodes = corner();
        let tile = |x: i32, y: i32| nodes.grid().tile_at(Fx::from_int(x), Fx::from_int(y));
        let route = nodes.route(tile(-60, -20), tile(25, 20), 9);
        assert_eq!(route, [at(-20, -20, 0), at(20, -20, 10), at(25, 20, 20)]);
        assert_eq!(nodes.route(tile(-60, -20), tile(25, 20), 2), route[..2]);
        assert_eq!(nodes.route(tile(-60, -20), tile(-60, -20), 9), []);
        assert_eq!(nodes.route(tile(-60, -20), tile(-60, 60), 9), []);
        let cut = nodes.only(|point| point.x != Fx::from_int(20)).unwrap();
        assert_eq!(cut.points().count(), 3);
    }

    #[test]
    fn a_gate_closes_its_own_points_and_every_tile_keeps_its_name() {
        let mut gates = Gates::new(corner());
        gates.add(|point| point.x == Fx::from_int(-60));
        gates.add(|point| point.z == Fx::from_int(10));
        let all = corner();
        let tiles = |nodes: &Nodes| nodes.tiles_where(|_| true);
        for (shut, left) in [([true, false], 4), ([false, true], 4), ([true, true], 3)] {
            gates.shut(&shut);
            let closed: BTreeSet<Tile> = tiles(&all)
                .difference(&tiles(gates.left()))
                .copied()
                .collect();
            let wanted = (0..2).filter(|gate| shut[*gate]);
            let wanted = wanted.flat_map(|gate| gates.closes(gate)).copied();
            assert_eq!(closed, wanted.collect());
            assert_eq!(gates.left().points().count(), left);
            let place = at(25, 20, 20);
            let tile = |nodes: &Nodes| nodes.nearest(place, 10, 10);
            assert_eq!(tile(gates.left()), tile(&all));
        }
        gates.shut(&[false, false]);
        assert_eq!(gates.left(), &all);
    }

    #[test]
    fn the_nearest_node_is_at_about_the_same_height() {
        let nodes = corner();
        let near = |place: Location, within: i32| {
            nodes
                .nearest(place, within, 50)
                .and_then(|tile| nodes.point(tile))
        };
        assert_eq!(near(at(-61, -30, 0), 10), Some(at(-60, -20, 0)));
        assert_eq!(near(at(20, 60, 0), 100), Some(at(25, 20, 20)));
        assert_eq!(near(at(20, 60, 90), 100), Some(at(20, 60, 100)));
        assert_eq!(near(at(-100, -20, 0), 39), None);
        assert_eq!(near(at(-100, -20, 0), 40), Some(at(-60, -20, 0)));
        assert!(Nodes::new(40, &[]).is_err());
    }
}
