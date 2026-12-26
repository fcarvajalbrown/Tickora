use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::grid::{Cell, Grid, Legend, Tile};
use crate::mover::distance;

const OPEN: u8 = b'.';
const SHUT: u8 = b'#';
const LEGEND: [Cell; 2] = [Cell::open(OPEN), Cell::wall(SHUT)];

const MOST_FLOODS: usize = 16;
const MOST_WAYS_CLOSED: usize = 8;

#[derive(Debug)]
pub struct Nodes {
    grid: Grid,
    points: Arc<BTreeMap<Tile, Location>>,
    worked_out: Mutex<WorkedOut>,
}

#[derive(Debug, Default)]
struct WorkedOut {
    zones: Option<Arc<Zones>>,
    floods: Vec<Flood>,
    with_closed: Vec<(BTreeSet<Tile>, Arc<Nodes>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gates {
    all: Nodes,
    closes: Vec<BTreeSet<Tile>>,
    shut: Vec<bool>,
    left: Arc<Nodes>,
}

impl Gates {
    pub fn new(all: Nodes) -> Gates {
        Gates {
            left: Arc::new(all.clone()),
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
        self.left = self.all.with_closed(&closed);
    }

    pub fn all(&self) -> &Nodes {
        &self.all
    }

    pub fn left(&self) -> &Nodes {
        &self.left
    }
}

#[derive(Debug)]
struct Zones {
    rows: i32,
    columns: i32,
    zone_of: Vec<usize>,
    tiles: Vec<Vec<Tile>>,
}

#[derive(Debug)]
struct Flood {
    steps: Vec<u32>,
    reached: Vec<usize>,
    done: usize,
}

const CLOSED: usize = 0;
const NOT_REACHED: u32 = u32::MAX;

impl Zones {
    fn of(grid: &Grid) -> Zones {
        let (rows, columns) = (grid.rows(), grid.columns());
        let mut zones = Zones {
            rows,
            columns,
            zone_of: vec![CLOSED; ((rows + 2) * (columns + 2)) as usize],
            tiles: Vec::new(),
        };
        let open: Vec<bool> = (-1..=rows)
            .flat_map(|row| (-1..=columns).map(move |column| Tile::new(row, column)))
            .map(|tile| grid.contains(tile) && !grid.blocks_walking(tile))
            .collect();
        let mut waiting = Vec::new();
        let mut count = 0;
        for first in 0..open.len() {
            if !open[first] || zones.zone_of[first] != CLOSED {
                continue;
            }
            count += 1;
            zones.zone_of[first] = count;
            waiting.push(first);
            while let Some(index) = waiting.pop() {
                for next in zones.beside(index) {
                    if open[next] && zones.zone_of[next] == CLOSED {
                        zones.zone_of[next] = count;
                        waiting.push(next);
                    }
                }
            }
        }
        let mut tiles = vec![Vec::new(); count];
        for tile in grid.tiles() {
            if let Some(zone) = zones.zone(tile) {
                tiles[zone - 1].push(tile);
            }
        }
        Zones { tiles, ..zones }
    }

    fn beside(&self, index: usize) -> [usize; 4] {
        let row = self.columns as usize + 2;
        [index - row, index + 1, index + row, index - 1]
    }

    fn index(&self, tile: Tile) -> Option<usize> {
        let is_inside =
            (0..self.rows).contains(&tile.row) && (0..self.columns).contains(&tile.column);
        is_inside.then(|| ((tile.row + 1) * (self.columns + 2) + tile.column + 1) as usize)
    }

    fn zone(&self, tile: Tile) -> Option<usize> {
        let zone = self.zone_of[self.index(tile)?];
        (zone != CLOSED).then_some(zone)
    }
}

impl Flood {
    fn from(goal: usize, zones: &Zones) -> Flood {
        let mut steps = vec![NOT_REACHED; zones.zone_of.len()];
        steps[goal] = 0;
        Flood {
            steps,
            reached: vec![goal],
            done: 0,
        }
    }

    fn goal(&self) -> usize {
        self.reached[0]
    }

    fn steps_to(&mut self, index: usize, zones: &Zones) -> Option<u32> {
        while self.steps[index] == NOT_REACHED {
            let here = *self.reached.get(self.done)?;
            self.done += 1;
            for next in zones.beside(here) {
                if self.steps[next] == NOT_REACHED && zones.zone_of[next] != CLOSED {
                    self.steps[next] = self.steps[here] + 1;
                    self.reached.push(next);
                }
            }
        }
        Some(self.steps[index])
    }
}

impl Clone for Nodes {
    fn clone(&self) -> Nodes {
        Nodes {
            grid: self.grid.clone(),
            points: Arc::clone(&self.points),
            worked_out: Mutex::default(),
        }
    }
}

impl PartialEq for Nodes {
    fn eq(&self, other: &Nodes) -> bool {
        self.grid == other.grid && self.points().eq(other.points())
    }
}

impl Eq for Nodes {}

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
        Ok(Nodes {
            grid,
            points: Arc::new(points),
            worked_out: Mutex::default(),
        })
    }

    pub fn only(&self, keep: impl Fn(&Location) -> bool) -> Result<Nodes, String> {
        let kept: Vec<Location> = self.points().copied().filter(keep).collect();
        Nodes::new(self.grid.tile_cm(), &kept)
    }

    pub fn tiles_where(&self, wanted: impl Fn(&Location) -> bool) -> BTreeSet<Tile> {
        let points = self.points.iter();
        let points = points.filter(|(tile, at)| self.is_open(**tile) && wanted(at));
        points.map(|(tile, _)| *tile).collect()
    }

    pub fn without(&self, closed: &BTreeSet<Tile>) -> Nodes {
        let mut left = self.clone();
        for tile in closed {
            if left.is_open(*tile) {
                left.grid
                    .set_cell(*tile, SHUT)
                    .expect("every point lies on the map");
            }
        }
        left
    }

    pub fn with_closed(&self, closed: &BTreeSet<Tile>) -> Arc<Nodes> {
        let known = &mut self.worked_out().with_closed;
        let nodes = match known.iter().position(|(tiles, _)| tiles == closed) {
            Some(index) => known.remove(index),
            None => (closed.clone(), Arc::new(self.without(closed))),
        };
        let left = Arc::clone(&nodes.1);
        known.insert(0, nodes);
        known.truncate(MOST_WAYS_CLOSED);
        left
    }

    fn worked_out(&self) -> MutexGuard<'_, WorkedOut> {
        let worked_out = self.worked_out.lock();
        worked_out.unwrap_or_else(PoisonError::into_inner)
    }

    fn is_open(&self, tile: Tile) -> bool {
        !self.grid.blocks_walking(tile)
    }

    fn zones(&self) -> Arc<Zones> {
        let zones = &mut self.worked_out().zones;
        Arc::clone(zones.get_or_insert_with(|| Arc::new(Zones::of(&self.grid))))
    }

    pub fn joined(&self, here: Tile) -> impl Fn(Tile) -> bool + use<> {
        let zones = self.zones();
        let own = zones.zone(here);
        move |tile| own.is_some() && zones.zone(tile) == own
    }

    pub fn tiles_joined(&self, here: Tile) -> Vec<Tile> {
        let zones = self.zones();
        let own = zones.zone(here);
        own.map_or_else(Vec::new, |zone| zones.tiles[zone - 1].clone())
    }

    pub fn steps_between(&self, tile: Tile, goal: Tile) -> Option<u32> {
        let zones = self.zones();
        if zones.zone(goal).is_none() || zones.zone(tile) != zones.zone(goal) {
            return None;
        }
        let goal = zones.index(goal)?;
        let floods = &mut self.worked_out().floods;
        match floods.iter().position(|flood| flood.goal() == goal) {
            Some(0) => {}
            Some(index) => {
                let flood = floods.remove(index);
                floods.insert(0, flood);
            }
            None => {
                floods.insert(0, Flood::from(goal, &zones));
                floods.truncate(MOST_FLOODS);
            }
        }
        floods[0].steps_to(zones.index(tile)?, &zones)
    }

    pub fn nearest_where(&self, here: Tile, wanted: impl Fn(Tile) -> bool) -> Option<Tile> {
        let mut seen = BTreeSet::from([here]);
        let mut ring = seen.clone();
        ring.retain(|tile| self.is_open(*tile));
        while !ring.is_empty() {
            if let Some(tile) = ring.iter().find(|tile| wanted(**tile)) {
                return Some(*tile);
            }
            let next = ring.iter().flat_map(|tile| tile.neighbours());
            let next = next.filter(|tile| self.is_open(*tile) && seen.insert(*tile));
            ring = next.collect();
        }
        None
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn points(&self) -> impl Iterator<Item = &Location> {
        let points = self.points.iter();
        points.filter_map(|(tile, at)| self.is_open(*tile).then_some(at))
    }

    pub fn point(&self, tile: Tile) -> Option<Location> {
        self.points
            .get(&tile)
            .copied()
            .filter(|_| self.is_open(tile))
    }

    pub fn nearest(&self, at: Location, within_cm: i32, rise_cm: i32) -> Option<Tile> {
        let own = self.grid.tile_at(at.x, at.y);
        let rise = Fx::from_int(rise_cm);
        let level = |point: &Location| (point.z - at.z).abs() <= rise;
        if self.point(own).as_ref().is_some_and(level) {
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
            .filter(|(tile, _)| self.is_open(*tile))
            .filter(move |(_, point)| (point.z - at.z).abs() <= rise)
            .filter(move |(_, point)| distance(at, *point) <= within)
    }

    pub fn route(&self, from: Tile, to: Tile, most: usize) -> Vec<Location> {
        let route = self.steps(from, to, most).into_iter();
        route.map(|(_, point)| point).collect()
    }

    pub fn steps(&self, from: Tile, to: Tile, most: usize) -> Vec<(Tile, Location)> {
        let away = |tile: Tile| self.steps_between(tile, to);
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
    use tickora_core::rng::Rng;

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
    fn what_was_worked_out_before_gives_the_same_ways_as_the_whole_map() {
        let mut chance = Rng::from_seed(5);
        let mut points = Vec::new();
        for x in 0..30 {
            for y in 0..30 {
                if chance.chance(2, 3) {
                    points.push(at(x * 40 + 20, y * 40 + 20, 0));
                }
            }
        }
        let all = Nodes::new(40, &points).unwrap();
        let closed: BTreeSet<Tile> = all.tiles_where(|_| true).into_iter().step_by(9).collect();
        for nodes in [Arc::new(all.clone()), all.with_closed(&closed)] {
            assert_eq!(*nodes, *nodes.with_closed(&BTreeSet::new()));
            let grid = nodes.grid();
            for _ in 0..300 {
                let mut tile =
                    || Tile::new(chance.below(32) as i32 - 1, chance.below(32) as i32 - 1);
                let [here, goal] = [tile(), tile()];
                let to_goal = grid.walking_distances(goal);
                let steps = grid.distance_in(&to_goal, here);
                assert_eq!(nodes.steps_between(here, goal), steps);
                assert_eq!(nodes.joined(here)(goal), steps.is_some());
                let path = grid.path(here, goal).unwrap_or_default();
                let route = nodes.steps(here, goal, usize::MAX);
                let route: Vec<Tile> = route.into_iter().map(|(tile, _)| tile).collect();
                assert_eq!(route, path);
                let joined = grid.tiles();
                let joined = joined.filter(|tile| grid.distance_in(&to_goal, *tile).is_some());
                assert_eq!(nodes.tiles_joined(goal), joined.collect::<Vec<_>>());
                let wanted = |tile: Tile| (tile.row + tile.column) % 7 == 0;
                let nearest = grid.tiles().filter(|tile| wanted(*tile));
                let nearest = nearest
                    .filter_map(|tile| Some((grid.distance_in(&to_goal, tile)?, tile)))
                    .min();
                assert_eq!(nodes.nearest_where(goal, wanted), nearest.map(|it| it.1));
            }
        }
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
