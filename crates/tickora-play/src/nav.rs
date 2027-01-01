use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::grid::{Cell, Grid, Legend, Tile};
use crate::mover::{distance, distance_with_height};

const OPEN: u8 = b'.';
const SHUT: u8 = b'#';
const LEGEND: [Cell; 2] = [Cell::open(OPEN), Cell::wall(SHUT)];

const MOST_FLOODS: usize = 16;
const MOST_WAYS_CLOSED: usize = 8;

#[derive(Debug)]
pub struct Nodes {
    grid: Grid,
    land: Arc<Land>,
    open: Vec<bool>,
    worked_out: Mutex<WorkedOut>,
}

#[derive(Debug)]
struct Land {
    rows: i32,
    columns: i32,
    first_of_column: Vec<usize>,
    spots: Vec<Spot>,
    floors_apart: Fx,
}

#[derive(Debug)]
struct Spot {
    tile: Tile,
    at: Location,
    beside: [Option<usize>; 4],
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

impl Land {
    fn new(grid: &Grid, floors_apart: Fx, columns: Vec<Vec<Location>>) -> Land {
        let mut columns: Vec<(Tile, Vec<Location>)> = columns
            .into_iter()
            .map(|floors| (grid.tile_at(floors[0].x, floors[0].y), floors))
            .collect();
        columns.sort_unstable_by_key(|(tile, _)| *tile);
        let mut spots = Vec::new();
        let mut first_of_column = Vec::new();
        for (tile, mut floors) in columns {
            floors.sort_unstable_by_key(|at| at.z);
            first_of_column.resize(column_number(grid.columns(), tile) + 1, spots.len());
            spots.extend(floors.into_iter().zip(0..).map(|(at, floor)| Spot {
                tile: tile.on_floor(floor),
                at,
                beside: [None; 4],
            }));
        }
        let cells = (grid.rows() * grid.columns()) as usize;
        first_of_column.resize(cells + 1, spots.len());
        let mut land = Land {
            rows: grid.rows(),
            columns: grid.columns(),
            first_of_column,
            spots,
            floors_apart,
        };
        for index in 0..land.spots.len() {
            let Spot { tile, at, .. } = land.spots[index];
            let beside = tile.neighbours().map(|next| {
                let nearest = land.nearest_in_height(land.column(next), at.z);
                nearest.filter(|floor| land.is_on_one_floor(land.spots[*floor].at, at))
            });
            land.spots[index].beside = beside;
        }
        land
    }

    fn is_on_one_floor(&self, one: Location, other: Location) -> bool {
        (one.z - other.z).abs() < self.floors_apart
    }

    fn column(&self, tile: Tile) -> Range<usize> {
        self.columns_of_row(tile.row, tile.column..=tile.column)
    }

    fn columns_of_row(&self, row: i32, columns: std::ops::RangeInclusive<i32>) -> Range<usize> {
        let (low, high) = (
            (*columns.start()).max(0),
            (*columns.end()).min(self.columns - 1),
        );
        if !(0..self.rows).contains(&row) || low > high {
            return 0..0;
        }
        let first = column_number(self.columns, Tile::new(row, low));
        let last = column_number(self.columns, Tile::new(row, high));
        self.first_of_column[first]..self.first_of_column[last + 1]
    }

    fn index(&self, tile: Tile) -> Option<usize> {
        self.column(tile).nth(tile.floor.into())
    }

    fn beside(&self, index: usize) -> impl Iterator<Item = usize> {
        self.spots[index].beside.into_iter().flatten()
    }

    fn nearest_in_height(&self, floors: impl Iterator<Item = usize>, z: Fx) -> Option<usize> {
        floors.min_by_key(|floor| (self.spots[*floor].at.z - z).abs())
    }
}

fn column_number(columns: i32, tile: Tile) -> usize {
    (tile.row * columns + tile.column) as usize
}

impl Zones {
    fn of(land: &Land, open: &[bool]) -> Zones {
        let mut zone_of = vec![CLOSED; open.len()];
        let mut waiting = Vec::new();
        let mut count = 0;
        for first in 0..open.len() {
            if !open[first] || zone_of[first] != CLOSED {
                continue;
            }
            count += 1;
            zone_of[first] = count;
            waiting.push(first);
            while let Some(index) = waiting.pop() {
                for next in land.beside(index) {
                    if open[next] && zone_of[next] == CLOSED {
                        zone_of[next] = count;
                        waiting.push(next);
                    }
                }
            }
        }
        let mut tiles = vec![Vec::new(); count];
        for (spot, zone) in land.spots.iter().zip(&zone_of) {
            if *zone != CLOSED {
                tiles[zone - 1].push(spot.tile);
            }
        }
        Zones { zone_of, tiles }
    }

    fn zone(&self, land: &Land, tile: Tile) -> Option<usize> {
        let zone = self.zone_of[land.index(tile)?];
        (zone != CLOSED).then_some(zone)
    }
}

impl Flood {
    fn from(goal: usize, land: &Land) -> Flood {
        let mut steps = vec![NOT_REACHED; land.spots.len()];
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

    fn steps_to(&mut self, index: usize, land: &Land, open: &[bool]) -> Option<u32> {
        while self.steps[index] == NOT_REACHED {
            let here = *self.reached.get(self.done)?;
            self.done += 1;
            for next in land.beside(here) {
                if self.steps[next] == NOT_REACHED && open[next] {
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
            land: Arc::clone(&self.land),
            open: self.open.clone(),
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
        Nodes::with_floors(cell_cm, Fx::MAX, points)
    }

    pub fn with_floors(
        cell_cm: i32,
        floors_apart: Fx,
        points: &[Location],
    ) -> Result<Nodes, String> {
        let index = |part: Fx| part.floor_to_int().div_euclid(i64::from(cell_cm)) as i32;
        let mut cells: BTreeMap<(i32, i32), Vec<Location>> = BTreeMap::new();
        for at in points {
            let floors = cells.entry((index(at.x), index(at.y))).or_default();
            let is_same = |floor: &&mut Location| (floor.z - at.z).abs() < floors_apart;
            match floors.iter_mut().find(is_same) {
                Some(floor) => *floor = *at,
                None => floors.push(*at),
            }
        }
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
        let land = Land::new(&grid, floors_apart, cells.into_values().collect());
        Ok(Nodes {
            grid,
            open: vec![true; land.spots.len()],
            land: Arc::new(land),
            worked_out: Mutex::default(),
        })
    }

    pub fn tiles_where(&self, wanted: impl Fn(&Location) -> bool) -> BTreeSet<Tile> {
        let spots = self.open_spots();
        let spots = spots.filter(|spot| wanted(&spot.at));
        spots.map(|spot| spot.tile).collect()
    }

    pub fn without(&self, closed: &BTreeSet<Tile>) -> Nodes {
        let mut left = self.clone();
        for tile in closed {
            let Some(index) = self.land.index(*tile) else {
                continue;
            };
            left.open[index] = false;
            if !self.land.column(*tile).any(|floor| left.open[floor]) {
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

    fn open_spots(&self) -> impl Iterator<Item = &Spot> {
        let spots = self.land.spots.iter().zip(&self.open);
        spots.filter_map(|(spot, is_open)| is_open.then_some(spot))
    }

    pub fn is_open(&self, tile: Tile) -> bool {
        self.land.index(tile).is_some_and(|index| self.open[index])
    }

    pub fn neighbours(&self, tile: Tile) -> impl Iterator<Item = Tile> {
        let beside = self.land.index(tile).into_iter();
        let beside = beside.flat_map(|index| self.land.beside(index));
        let beside = beside.filter(|next| self.open[*next]);
        beside.map(|next| self.land.spots[next].tile)
    }

    pub fn is_dead_end(&self, tile: Tile) -> bool {
        self.is_open(tile) && self.neighbours(tile).count() <= 1
    }

    pub fn away(&self, from: Location, to: Location) -> Fx {
        if self.land.is_on_one_floor(from, to) {
            distance(from, to)
        } else {
            distance_with_height(from, to)
        }
    }

    pub fn is_on_one_floor(&self, one: Location, other: Location) -> bool {
        self.land.is_on_one_floor(one, other)
    }

    pub fn spot_at(&self, at: Location) -> Option<(Tile, Location)> {
        let floors = self.land.column(self.grid.tile_at(at.x, at.y));
        let nearest = self.land.nearest_in_height(floors, at.z)?;
        let spot = &self.land.spots[nearest];
        (self.land.is_on_one_floor(spot.at, at)).then_some((spot.tile, spot.at))
    }

    pub fn tile_under(&self, at: Location) -> Tile {
        let column = self.grid.tile_at(at.x, at.y);
        let mut floors = self.land.column(column).rev();
        let under = floors.find(|floor| self.land.spots[*floor].at.z <= at.z);
        under.map_or(column, |floor| self.land.spots[floor].tile)
    }

    fn zones(&self) -> Arc<Zones> {
        let zones = &mut self.worked_out().zones;
        Arc::clone(zones.get_or_insert_with(|| Arc::new(Zones::of(&self.land, &self.open))))
    }

    pub fn joined(&self, here: Tile) -> impl Fn(Tile) -> bool + use<> {
        let (zones, land) = (self.zones(), Arc::clone(&self.land));
        let own = zones.zone(&land, here);
        move |tile| own.is_some() && zones.zone(&land, tile) == own
    }

    pub fn tiles_joined(&self, here: Tile) -> Vec<Tile> {
        let zones = self.zones();
        let own = zones.zone(&self.land, here);
        own.map_or_else(Vec::new, |zone| zones.tiles[zone - 1].clone())
    }

    pub fn steps_between(&self, tile: Tile, goal: Tile) -> Option<u32> {
        let zones = self.zones();
        let (from, to) = (self.land.index(tile)?, self.land.index(goal)?);
        if zones.zone_of[to] == CLOSED || zones.zone_of[from] != zones.zone_of[to] {
            return None;
        }
        let floods = &mut self.worked_out().floods;
        match floods.iter().position(|flood| flood.goal() == to) {
            Some(0) => {}
            Some(index) => {
                let flood = floods.remove(index);
                floods.insert(0, flood);
            }
            None => {
                floods.insert(0, Flood::from(to, &self.land));
                floods.truncate(MOST_FLOODS);
            }
        }
        floods[0].steps_to(from, &self.land, &self.open)
    }

    pub fn nearest_where(&self, here: Tile, wanted: impl Fn(Tile) -> bool) -> Option<Tile> {
        let mut seen = BTreeSet::from([here]);
        let mut ring = seen.clone();
        ring.retain(|tile| self.is_open(*tile));
        while !ring.is_empty() {
            if let Some(tile) = ring.iter().find(|tile| wanted(**tile)) {
                return Some(*tile);
            }
            let next = ring.iter().flat_map(|tile| self.neighbours(*tile));
            let next = next.filter(|tile| seen.insert(*tile));
            ring = next.collect();
        }
        None
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn points(&self) -> impl Iterator<Item = &Location> {
        self.open_spots().map(|spot| &spot.at)
    }

    pub fn point(&self, tile: Tile) -> Option<Location> {
        let index = self.land.index(tile)?;
        self.open[index].then(|| self.land.spots[index].at)
    }

    pub fn nearest(&self, at: Location, within_cm: i32, rise_cm: i32) -> Option<Tile> {
        let own = self.grid.tile_at(at.x, at.y);
        let (within, rise) = (Fx::from_int(within_cm), Fx::from_int(rise_cm));
        let on_this_floor = |column: Tile| {
            let floors = self.land.column(column);
            let floors = floors.filter(|floor| self.open[*floor]);
            let nearest = self.land.nearest_in_height(floors, at.z)?;
            let spot = &self.land.spots[nearest];
            ((spot.at.z - at.z).abs() <= rise).then_some(spot)
        };
        if let Some(spot) = on_this_floor(own) {
            return Some(spot.tile);
        }
        let reach = within_cm / self.grid.tile_cm() + 1;
        (own.row - reach..=own.row + reach)
            .flat_map(|row| {
                let columns = own.column - reach..=own.column + reach;
                columns.map(move |column| Tile::new(row, column))
            })
            .filter_map(on_this_floor)
            .map(|spot| (distance(at, spot.at), spot.tile))
            .filter(|(away, _)| *away <= within)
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
                let columns = own.column - reach..=own.column + reach;
                self.land.columns_of_row(row, columns)
            })
            .filter(|index| self.open[*index])
            .map(|index| (self.land.spots[index].tile, self.land.spots[index].at))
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
            let next = self
                .neighbours(here)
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
    }

    #[test]
    fn a_floor_above_another_is_reached_only_where_the_heights_join() {
        let mut points = Vec::new();
        for step in 0..8 {
            points.push(at(step * 40 + 20, 20, step * 40));
            points.push(at(step * 40 + 20, 60, 0));
            points.push(at(step * 40 + 20, 60, 280));
        }
        points.push(at(-20, 20, 0));
        points.push(at(-20, 60, 0));
        let nodes = Nodes::with_floors(40, Fx::from_int(160), &points).unwrap();
        assert_eq!(nodes.points().count(), points.len());
        let near = |x: i32, z: i32| nodes.nearest(at(x, 60, z), 10, 100).unwrap();
        let (low, high) = (near(20, 0), near(20, 280));
        assert_eq!((low.floor, high.floor), (0, 1));
        assert_eq!((low.row, low.column), (high.row, high.column));
        let route = nodes.route(low, high, usize::MAX);
        assert_eq!(route.last(), Some(&at(20, 60, 280)));
        let rises = route.windows(2).map(|pair| (pair[1].z - pair[0].z).abs());
        assert!(rises.max() < Some(Fx::from_int(160)));
        let closed = nodes.tiles_where(|point| point.z == Fx::from_int(280));
        let left = nodes.with_closed(&closed);
        assert!(!left.is_open(high) && left.is_open(low));
        assert_eq!(left.steps_between(low, high), None);
        assert_eq!(left.points().count(), points.len() - closed.len());
        assert_eq!(nodes.tile_under(at(20, 60, 900)), high);
        assert_eq!(nodes.tile_under(at(20, 60, 200)), low);
        assert_eq!(nodes.away(at(0, 0, 0), at(30, 40, 50)), Fx::from_int(50));
        assert_eq!(nodes.away(at(0, 0, 0), at(0, 300, 400)), Fx::from_int(500));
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
