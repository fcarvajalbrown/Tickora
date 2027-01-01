use std::collections::BTreeMap;

use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::save::{Parts, SaveError};

const PART: &str = "map";

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Tile {
    pub row: i32,
    pub column: i32,
    #[serde(default, skip_serializing_if = "is_the_lowest")]
    pub floor: u16,
}

fn is_the_lowest(floor: &u16) -> bool {
    *floor == 0
}

impl Tile {
    pub const fn new(row: i32, column: i32) -> Tile {
        Tile {
            row,
            column,
            floor: 0,
        }
    }

    pub const fn on_floor(self, floor: u16) -> Tile {
        Tile { floor, ..self }
    }

    pub fn hash_into(self, hasher: &mut StateHasher) {
        hasher.write_i32(self.row);
        hasher.write_i32(self.column);
        if self.floor > 0 {
            hasher.write_u32(self.floor.into());
        }
    }

    pub fn neighbours(self) -> [Tile; 4] {
        [
            Tile::new(self.row - 1, self.column),
            Tile::new(self.row, self.column + 1),
            Tile::new(self.row + 1, self.column),
            Tile::new(self.row, self.column - 1),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Floor {
    Level(i32),
    Slope,
    LikeNeighbour,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub symbol: u8,
    pub blocks_walking: bool,
    pub blocks_sight: bool,
    pub marks: &'static [&'static str],
    pub exactly_one: bool,
    pub floor: Floor,
}

impl Cell {
    pub const fn open(symbol: u8) -> Cell {
        Cell {
            symbol,
            blocks_walking: false,
            blocks_sight: false,
            marks: &[],
            exactly_one: false,
            floor: Floor::Level(0),
        }
    }

    pub const fn wall(symbol: u8) -> Cell {
        Cell {
            blocks_walking: true,
            blocks_sight: true,
            ..Cell::open(symbol)
        }
    }

    pub const fn solid(symbol: u8) -> Cell {
        Cell {
            blocks_walking: true,
            ..Cell::open(symbol)
        }
    }

    pub const fn curtain(symbol: u8) -> Cell {
        Cell {
            blocks_sight: true,
            ..Cell::open(symbol)
        }
    }

    pub const fn marked(self, marks: &'static [&'static str]) -> Cell {
        Cell { marks, ..self }
    }

    pub const fn exactly_one(self) -> Cell {
        Cell {
            exactly_one: true,
            ..self
        }
    }

    pub const fn at_height(self, cm: i32) -> Cell {
        Cell {
            floor: Floor::Level(cm),
            ..self
        }
    }

    pub const fn sloping(self) -> Cell {
        Cell {
            floor: Floor::Slope,
            ..self
        }
    }

    pub const fn level_with_neighbour(self) -> Cell {
        Cell {
            floor: Floor::LikeNeighbour,
            ..self
        }
    }

    pub fn has_mark(&self, mark: &str) -> bool {
        self.marks.contains(&mark)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Legend {
    cells: Vec<Cell>,
    outside: usize,
    tile_cm: i32,
}

impl Legend {
    pub fn new(cells: &[Cell], outside: u8, tile_cm: i32) -> Result<Legend, String> {
        if tile_cm <= 0 {
            return Err(format!("a tile cannot be {tile_cm} cm wide"));
        }
        for (index, cell) in cells.iter().enumerate() {
            if cells[..index]
                .iter()
                .any(|other| other.symbol == cell.symbol)
            {
                return Err(format!(
                    "the legend has {:?} twice",
                    char::from(cell.symbol)
                ));
            }
        }
        let legend = Legend {
            cells: cells.to_vec(),
            outside: 0,
            tile_cm,
        };
        let outside = legend.index_of(outside).ok_or(format!(
            "the legend lacks its outside cell {:?}",
            char::from(outside)
        ))?;
        Ok(Legend { outside, ..legend })
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    fn index_of(&self, symbol: u8) -> Option<usize> {
        self.cells.iter().position(|cell| cell.symbol == symbol)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    legend: Legend,
    rows: i32,
    columns: i32,
    origin_row: i32,
    origin_column: i32,
    cells: Vec<usize>,
    changed_from: BTreeMap<Tile, usize>,
}

impl Grid {
    pub fn parse(legend: Legend, text: &str) -> Result<Grid, String> {
        let lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
        let columns = lines.first().map_or(0, |line| line.len());
        if columns == 0 {
            return Err("the layout is empty".to_string());
        }
        let mut cells = Vec::with_capacity(lines.len() * columns);
        for (row, line) in lines.iter().enumerate() {
            if line.len() != columns {
                return Err(format!(
                    "row {row} has {} columns, not {columns}",
                    line.len()
                ));
            }
            for symbol in line.bytes() {
                let index = legend.index_of(symbol).ok_or_else(|| {
                    format!("row {row} has an unknown cell {:?}", char::from(symbol))
                })?;
                cells.push(index);
            }
        }
        for (index, cell) in legend.cells.iter().enumerate() {
            let found = cells.iter().filter(|other| **other == index).count();
            if cell.exactly_one && found != 1 {
                return Err(format!(
                    "the layout needs one {:?}, found {found}",
                    char::from(cell.symbol)
                ));
            }
        }
        let rows = lines.len() as i32;
        Ok(Grid {
            legend,
            rows,
            columns: columns as i32,
            origin_row: rows - 1,
            origin_column: 0,
            cells,
            changed_from: BTreeMap::new(),
        })
    }

    pub fn with_origin_row(mut self, row: i32) -> Grid {
        self.origin_row = row;
        self
    }

    pub fn origin_row(&self) -> i32 {
        self.origin_row
    }

    pub fn with_origin_column(mut self, column: i32) -> Grid {
        self.origin_column = column;
        self
    }

    pub fn origin_column(&self) -> i32 {
        self.origin_column
    }

    pub fn closed_off(&self, symbol: u8, shut: impl Fn(Tile) -> bool) -> Result<Grid, String> {
        let mut grid = self.clone();
        for tile in self.tiles().filter(|tile| shut(*tile)) {
            grid.set_cell(tile, symbol)?;
        }
        Ok(grid)
    }

    pub fn rows(&self) -> i32 {
        self.rows
    }

    pub fn columns(&self) -> i32 {
        self.columns
    }

    pub fn tile_cm(&self) -> i32 {
        self.legend.tile_cm
    }

    pub fn legend(&self) -> &Legend {
        &self.legend
    }

    pub fn contains(&self, tile: Tile) -> bool {
        (0..self.rows).contains(&tile.row) && (0..self.columns).contains(&tile.column)
    }

    pub fn kind(&self, tile: Tile) -> &Cell {
        let index = if self.contains(tile) {
            self.cells[self.index(tile)]
        } else {
            self.legend.outside
        };
        &self.legend.cells[index]
    }

    pub fn cell(&self, tile: Tile) -> u8 {
        self.kind(tile).symbol
    }

    pub fn set_cell(&mut self, tile: Tile, symbol: u8) -> Result<(), String> {
        if !self.contains(tile) {
            return Err(format!("{tile:?} is off the map"));
        }
        let to = self
            .legend
            .index_of(symbol)
            .ok_or_else(|| format!("the legend has no cell {:?}", char::from(symbol)))?;
        let index = self.index(tile);
        let from = std::mem::replace(&mut self.cells[index], to);
        let original = *self.changed_from.entry(tile).or_insert(from);
        if original == to {
            self.changed_from.remove(&tile);
        }
        Ok(())
    }

    pub fn changed(&self) -> impl Iterator<Item = (Tile, u8)> + '_ {
        self.changed_from
            .keys()
            .map(|tile| (*tile, self.cell(*tile)))
    }

    pub fn undo_changes(&mut self) {
        for (tile, original) in std::mem::take(&mut self.changed_from) {
            let index = self.index(tile);
            self.cells[index] = original;
        }
    }

    fn print_as_drawn(&self) -> u64 {
        let mut hasher = StateHasher::new();
        for size in [self.rows, self.columns, self.origin_row, self.origin_column] {
            hasher.write_i32(size);
        }
        let mut cells = self.cells.clone();
        for (tile, original) in &self.changed_from {
            cells[self.index(*tile)] = *original;
        }
        for cell in cells {
            hasher.write_u8(self.legend.cells[cell].symbol);
        }
        hasher.finish()
    }

    pub fn save(&self, parts: &mut Parts) -> Result<(), SaveError> {
        let changed: Vec<(Tile, u8)> = self.changed().collect();
        parts.put(PART, &(self.print_as_drawn(), changed))
    }

    pub fn load(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        let (drawn, changed): (u64, Vec<(Tile, u8)>) = parts.take(PART)?;
        if drawn != self.print_as_drawn() {
            return Err(SaveError::misfit(PART, "the map has changed since"));
        }
        self.undo_changes();
        for (tile, symbol) in changed {
            self.set_cell(tile, symbol)
                .map_err(|reason| SaveError::misfit(PART, reason))?;
        }
        Ok(())
    }

    pub fn hash_changes(&self, hasher: &mut StateHasher) {
        for (tile, symbol) in self.changed() {
            hasher.write_i32(tile.row);
            hasher.write_i32(tile.column);
            hasher.write_u8(symbol);
        }
    }

    pub fn blocks_walking(&self, tile: Tile) -> bool {
        self.kind(tile).blocks_walking
    }

    pub fn blocks_sight(&self, tile: Tile) -> bool {
        self.kind(tile).blocks_sight
    }

    pub fn has_mark(&self, tile: Tile, mark: &str) -> bool {
        self.kind(tile).has_mark(mark)
    }

    pub fn tiles(&self) -> impl Iterator<Item = Tile> + '_ {
        (0..self.rows)
            .flat_map(move |row| (0..self.columns).map(move |column| Tile::new(row, column)))
    }

    pub fn find(&self, symbol: u8) -> Vec<Tile> {
        self.tiles()
            .filter(|tile| self.cell(*tile) == symbol)
            .collect()
    }

    pub fn marked(&self, mark: &str) -> Vec<Tile> {
        let wanted: Vec<bool> = self
            .legend
            .cells
            .iter()
            .map(|cell| cell.has_mark(mark))
            .collect();
        (0..)
            .zip(&self.cells)
            .filter(|(_, cell)| wanted[**cell])
            .map(|(index, _)| Tile::new(index / self.columns, index % self.columns))
            .collect()
    }

    pub fn centre(&self, tile: Tile) -> Location {
        let size = self.tile_cm();
        let half = size / 2;
        Location::new(
            Fx::from_int((self.origin_row - tile.row) * size + half),
            Fx::from_int((tile.column - self.origin_column) * size + half),
            Fx::ZERO,
        )
    }

    pub fn tile_at(&self, x: Fx, y: Fx) -> Tile {
        let index = |v: Fx| v.floor_to_int().div_euclid(i64::from(self.tile_cm())) as i32;
        Tile::new(self.origin_row - index(x), self.origin_column + index(y))
    }

    pub fn floor_height(&self, x: Fx, y: Fx) -> Fx {
        let tile = self.tile_at(x, y);
        match self.kind(tile).floor {
            Floor::Level(cm) => Fx::from_int(cm),
            Floor::Slope => self.slope_height(tile, x, y),
            Floor::LikeNeighbour => tile
                .neighbours()
                .into_iter()
                .find(|next| {
                    !self.blocks_walking(*next) && self.kind(*next).floor != Floor::LikeNeighbour
                })
                .map_or(Fx::ZERO, |next| {
                    let centre = self.centre(next);
                    let half = Fx::from_int(self.tile_cm() / 2);
                    let inside = |value: Fx, middle: Fx| {
                        value.clamp(middle - half, middle + half - Fx::EPSILON)
                    };
                    self.floor_height(inside(x, centre.x), inside(y, centre.y))
                }),
        }
    }

    fn slope_height(&self, tile: Tile, x: Fx, y: Fx) -> Fx {
        let size = i128::from(self.tile_cm()) * i128::from(Fx::ONE.raw());
        let along_x = i128::from(self.origin_row - tile.row + 1) * size - i128::from(x.raw());
        let along_y = i128::from(y.raw()) - i128::from(tile.column - self.origin_column) * size;
        let mut only_end = None;
        for (rows, columns, into) in [(1, 0, along_x), (0, 1, along_y)] {
            let before = self.end_of_slope(tile, -rows, -columns);
            let after = self.end_of_slope(tile, rows, columns);
            if let (Some((from, back)), Some((to, ahead))) = (before, after) {
                let length = (back + ahead - 1) * size;
                let done = (back - 1) * size + into;
                let rise = i128::from(to - from) * i128::from(Fx::ONE.raw());
                return Fx::from_int(from) + Fx::from_raw((rise * done / length) as i64);
            }
            only_end = only_end.or(before).or(after);
        }
        only_end.map_or(Fx::ZERO, |(height, _)| Fx::from_int(height))
    }

    fn end_of_slope(&self, from: Tile, rows: i32, columns: i32) -> Option<(i32, i128)> {
        let mut tile = from;
        let mut steps = 0;
        while self.kind(tile).floor == Floor::Slope {
            tile = Tile::new(tile.row + rows, tile.column + columns);
            steps += 1;
        }
        match self.kind(tile).floor {
            Floor::Level(height) if !self.blocks_walking(tile) => Some((height, steps)),
            _ => None,
        }
    }

    pub fn line_clear(&self, a: &Location, b: &Location) -> bool {
        let first = self.tile_at(a.x, a.y);
        let second = self.tile_at(b.x, b.y);
        let rows = first.row.min(second.row) - 1..=first.row.max(second.row) + 1;
        let columns = first.column.min(second.column) - 1..=first.column.max(second.column) + 1;
        rows.into_iter().all(|row| {
            columns.clone().all(|column| {
                let tile = Tile::new(row, column);
                !self.blocks_sight(tile) || !self.touches(tile, a, b)
            })
        })
    }

    fn touches(&self, tile: Tile, a: &Location, b: &Location) -> bool {
        let unit = i128::from(Fx::ONE.raw());
        let size = i128::from(self.tile_cm()) * unit;
        let low_x = i128::from(self.origin_row - tile.row) * size;
        let low_y = i128::from(tile.column - self.origin_column) * size;
        let (ax, ay) = (i128::from(a.x.raw()), i128::from(a.y.raw()));
        let (bx, by) = (i128::from(b.x.raw()), i128::from(b.y.raw()));
        if ax.max(bx) < low_x
            || ax.min(bx) > low_x + size
            || ay.max(by) < low_y
            || ay.min(by) > low_y + size
        {
            return false;
        }
        let side = |x: i128, y: i128| ((bx - ax) * (y - ay) - (by - ay) * (x - ax)).signum();
        let sides = [
            side(low_x, low_y),
            side(low_x + size, low_y),
            side(low_x, low_y + size),
            side(low_x + size, low_y + size),
        ];
        !(sides.iter().all(|s| *s > 0) || sides.iter().all(|s| *s < 0))
    }

    pub fn walking_distances(&self, to: Tile) -> Vec<Option<u32>> {
        self.walking_distances_through(to, |_| true)
    }

    pub fn walking_distances_through(
        &self,
        to: Tile,
        passable: impl Fn(Tile) -> bool,
    ) -> Vec<Option<u32>> {
        let mut distances = vec![None; self.cells.len()];
        if !self.can_stand(to) {
            return distances;
        }
        distances[self.index(to)] = Some(0);
        let mut reached = Vec::with_capacity(self.cells.len());
        reached.push((to, 0_u32));
        let mut done = 0;
        while let Some((tile, distance)) = reached.get(done).copied() {
            done += 1;
            for next in tile.neighbours() {
                if !self.contains(next) {
                    continue;
                }
                let index = self.index(next);
                let new = distances[index].is_none()
                    && !self.legend.cells[self.cells[index]].blocks_walking;
                if new && passable(next) {
                    distances[index] = Some(distance + 1);
                    reached.push((next, distance + 1));
                }
            }
        }
        distances
    }

    pub fn distance_in(&self, distances: &[Option<u32>], tile: Tile) -> Option<u32> {
        if !self.can_stand(tile) {
            return None;
        }
        distances[self.index(tile)]
    }

    pub fn next_step(&self, from: Tile, to: Tile) -> Option<Tile> {
        self.next_step_through(from, to, |_| true)
    }

    pub fn next_step_through(
        &self,
        from: Tile,
        to: Tile,
        passable: impl Fn(Tile) -> bool,
    ) -> Option<Tile> {
        let distances = self.walking_distances_through(to, passable);
        let here = self.distance_in(&distances, from)?;
        from.neighbours().into_iter().find(|next| {
            self.distance_in(&distances, *next)
                .is_some_and(|there| there + 1 == here)
        })
    }

    pub fn path(&self, from: Tile, to: Tile) -> Option<Vec<Tile>> {
        let distances = self.walking_distances(to);
        let mut left = self.distance_in(&distances, from)?;
        let mut tile = from;
        let mut path = Vec::with_capacity(left as usize);
        while left > 0 {
            left -= 1;
            tile = tile
                .neighbours()
                .into_iter()
                .find(|next| self.distance_in(&distances, *next) == Some(left))?;
            path.push(tile);
        }
        Some(path)
    }

    pub fn is_dead_end(&self, tile: Tile) -> bool {
        !self.blocks_walking(tile)
            && tile
                .neighbours()
                .into_iter()
                .filter(|next| !self.blocks_walking(*next))
                .count()
                <= 1
    }

    fn can_stand(&self, tile: Tile) -> bool {
        self.contains(tile) && !self.blocks_walking(tile)
    }

    fn index(&self, tile: Tile) -> usize {
        (tile.row * self.columns + tile.column) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELLS: [Cell; 10] = [
        Cell::open(b'_'),
        Cell::wall(b'X'),
        Cell::solid(b'='),
        Cell::curtain(b'~'),
        Cell::wall(b'D').marked(&["door"]),
        Cell::open(b'd').marked(&["door", "way"]),
        Cell::open(b'@').marked(&["start"]).exactly_one(),
        Cell::open(b'/').sloping(),
        Cell::solid(b'|').level_with_neighbour(),
        Cell::open(b'^').at_height(300),
    ];

    fn grid(text: &str) -> Grid {
        Grid::parse(Legend::new(&CELLS, b'X', 200).unwrap(), text).unwrap()
    }

    fn hash(grid: &Grid) -> u64 {
        let mut hasher = StateHasher::new();
        grid.hash_changes(&mut hasher);
        hasher.finish()
    }

    #[derive(serde::Serialize)]
    struct TileBeforeFloors {
        row: i32,
        column: i32,
    }

    #[test]
    fn the_lowest_floor_is_saved_and_hashed_as_before_there_were_floors() {
        let (row, column) = (3, -7);
        let lowest = Tile::new(row, column);
        let saved = |value: &dyn Fn(&mut Parts)| {
            let mut parts = Parts::default();
            value(&mut parts);
            parts
        };
        let before = TileBeforeFloors { row, column };
        let mut before = saved(&|parts| parts.put("tile", &before).unwrap());
        assert_eq!(saved(&|parts| parts.put("tile", &lowest).unwrap()), before);
        assert_eq!(before.take::<Tile>("tile").unwrap(), lowest);
        let upstairs = lowest.on_floor(1);
        let mut after = saved(&|parts| parts.put("tile", &upstairs).unwrap());
        assert_eq!(after.take::<Tile>("tile").unwrap(), upstairs);
        let hash = |write: &dyn Fn(&mut StateHasher)| {
            let mut hasher = StateHasher::new();
            write(&mut hasher);
            hasher.finish()
        };
        let as_before = hash(&|hasher| {
            hasher.write_i32(row);
            hasher.write_i32(column);
        });
        assert_eq!(hash(&|hasher| lowest.hash_into(hasher)), as_before);
        assert_ne!(hash(&|hasher| upstairs.hash_into(hasher)), as_before);
    }

    #[test]
    fn a_legend_refuses_repeats_a_missing_outside_and_a_flat_tile() {
        assert!(Legend::new(&[Cell::open(b'a'), Cell::wall(b'a')], b'a', 100).is_err());
        assert!(Legend::new(&[Cell::open(b'a')], b'b', 100).is_err());
        assert!(Legend::new(&[], b'b', 100).is_err());
        assert!(Legend::new(&[Cell::open(b'a')], b'a', 0).is_err());
    }

    #[test]
    fn a_layout_must_be_a_rectangle_of_known_cells_with_its_single_marks() {
        let parse = |text| Grid::parse(Legend::new(&CELLS, b'X', 200).unwrap(), text);
        assert!(parse("").is_err());
        assert!(parse("@_\n_").is_err());
        assert!(parse("@?").is_err());
        assert!(parse("__").is_err());
        assert!(parse("@@").is_err());
        assert!(parse("@_").is_ok());
    }

    #[test]
    fn walking_and_sight_follow_the_legend_separately() {
        let grid = grid("@=_\n_~_\n___");
        let clear = |a: Tile, b: Tile| grid.line_clear(&grid.centre(a), &grid.centre(b));
        assert!(clear(Tile::new(0, 0), Tile::new(0, 2)));
        assert!(!clear(Tile::new(1, 0), Tile::new(1, 2)));
        assert_eq!(grid.path(Tile::new(0, 0), Tile::new(0, 1)), None);
        assert_eq!(
            grid.path(Tile::new(0, 0), Tile::new(0, 2)).unwrap(),
            [(1, 0), (1, 1), (1, 2), (0, 2)].map(|(row, column)| Tile::new(row, column))
        );
    }

    #[test]
    fn an_open_cell_outside_the_map_is_never_walked() {
        let legend = Legend::new(&[Cell::open(b'_')], b'_', 100).unwrap();
        let grid = Grid::parse(legend, "__\n__").unwrap();
        let far = grid.walking_distances(Tile::new(0, 0));
        assert_eq!(far, [Some(0), Some(1), Some(1), Some(2)]);
        assert_eq!(grid.walking_distances(Tile::new(-1, 0)), [None; 4]);
        assert_eq!(grid.distance_in(&far, Tile::new(5, 5)), None);
    }

    #[test]
    fn a_cell_that_changes_opens_the_way_and_the_view_and_shows_in_the_hash() {
        let mut grid = grid("@D_");
        let (here, door, there) = (Tile::new(0, 0), Tile::new(0, 1), Tile::new(0, 2));
        let shut = grid.clone();
        let nothing = hash(&grid);
        assert_eq!(nothing, StateHasher::new().finish());
        assert_eq!(grid.path(here, there), None);
        grid.set_cell(door, b'd').unwrap();
        assert_eq!(grid.path(here, there).unwrap().len(), 2);
        assert!(grid.line_clear(&grid.centre(here), &grid.centre(there)));
        assert_eq!(grid.marked("door"), [door]);
        assert_eq!(grid.marked("way"), [door]);
        assert_eq!(grid.changed().collect::<Vec<_>>(), [(door, b'd')]);
        let open = hash(&grid);
        assert_ne!(open, nothing);
        grid.set_cell(there, b'X').unwrap();
        assert_ne!(hash(&grid), open);
        grid.undo_changes();
        assert_eq!(grid, shut);
        grid.set_cell(door, b'd').unwrap();
        grid.set_cell(door, b'D').unwrap();
        assert_eq!(grid, shut);
        assert!(grid.set_cell(Tile::new(0, 3), b'd').is_err());
        assert!(grid.set_cell(door, b'?').is_err());
        assert_eq!(grid, shut);
    }

    #[test]
    fn rows_added_below_the_origin_row_leave_every_coordinate_alone() {
        let before = grid("X@_\n___");
        let after = grid("X@_\n___\n_~_\nXXX").with_origin_row(1);
        for tile in before.tiles() {
            let centre = before.centre(tile);
            assert_eq!(after.centre(tile), centre);
            assert_eq!(after.tile_at(centre.x, centre.y), tile);
        }
        let below = after.centre(Tile::new(2, 0));
        assert_eq!(below.x, Fx::from_int(-100));
        assert_eq!(after.tile_at(below.x, below.y), Tile::new(2, 0));
        assert!(!after.line_clear(&below, &after.centre(Tile::new(2, 2))));
        assert!(after.line_clear(
            &after.centre(Tile::new(0, 2)),
            &after.centre(Tile::new(2, 2))
        ));
    }

    #[test]
    fn columns_added_before_the_origin_column_leave_every_coordinate_alone() {
        let before = grid("@__\n/X_\n^X_");
        let after = grid("_X@__\n_X/X_\n_X^X_").with_origin_column(2);
        for tile in before.tiles() {
            let centre = before.centre(tile);
            let moved = Tile::new(tile.row, tile.column + 2);
            assert_eq!(after.centre(moved), centre);
            assert_eq!(after.tile_at(centre.x, centre.y), moved);
            assert_eq!(
                after.floor_height(centre.x, centre.y),
                before.floor_height(centre.x, centre.y)
            );
            for other in before.tiles().map(|tile| before.centre(tile)) {
                assert_eq!(
                    after.line_clear(&centre, &other),
                    before.line_clear(&centre, &other)
                );
            }
        }
        let left = after.centre(Tile::new(0, 0));
        assert_eq!(left.y, Fx::from_int(-300));
        assert_eq!(after.tile_at(left.x, left.y), Tile::new(0, 0));
        assert!(!after.line_clear(&left, &after.centre(Tile::new(0, 2))));
        assert!(after.line_clear(&left, &after.centre(Tile::new(2, 0))));
        let sideways = |text: &str| grid(text).with_origin_column(1);
        let height = sideways("X@//^").floor_height(Fx::from_int(100), Fx::from_int(300));
        assert_eq!(height.to_f64(), 75.0);
    }

    #[test]
    fn a_ramp_joins_the_level_floors_at_its_ends_and_a_rail_beside_it_follows() {
        let height = |grid: &Grid, x: i32, y: i32| {
            grid.floor_height(Fx::from_int(x), Fx::from_int(y)).to_f64()
        };
        let down = grid("@X\n/|\n/|\n^|");
        for (x, expected) in [
            (700, 0.0),
            (600, 0.0),
            (500, 75.0),
            (300, 225.0),
            (199, 300.0),
        ] {
            assert!((height(&down, x, 100) - expected).abs() < 1e-6, "{x}");
        }
        assert_eq!(height(&down, 500, 300), 75.0);
        assert_eq!(height(&down, 250, 399), 262.5);
        assert_eq!(height(&down, 50, 300), 300.0);
        let up = grid("^X\n/X\n@X");
        assert_eq!(height(&up, 350, 100), 225.0);
        let sideways = grid("@//^");
        assert_eq!(height(&sideways, 100, 300), 75.0);
        assert_eq!(height(&sideways, 100, 500), 225.0);
        assert_eq!(height(&grid("@X\n^X\n/X"), 100, 100), 300.0);
        assert_eq!(height(&grid("@X/"), 100, 500), 0.0);
        assert_eq!(height(&grid("@X|"), 100, 500), 0.0);
        let shifted = grid("@X\n/X\n^X").with_origin_row(0);
        assert_eq!(height(&shifted, -100, 100), 150.0);
    }

    #[test]
    fn a_grid_closed_off_for_someone_leaves_the_first_one_open() {
        let whole = grid("@__\n___");
        let part = whole.closed_off(b'X', |tile| tile.row == 1).unwrap();
        assert!(part.blocks_sight(Tile::new(1, 0)));
        assert!(!part.blocks_walking(Tile::new(0, 2)));
        assert_eq!(whole.changed().count(), 0);
        assert!(whole.closed_off(b'?', |_| true).is_err());
    }

    #[test]
    fn dead_ends_have_one_way_out_at_most() {
        let grid = grid("XXXXX\nX@__X\nXX_XX\nXXXXX");
        let ends: Vec<Tile> = grid
            .tiles()
            .filter(|tile| grid.is_dead_end(*tile))
            .collect();
        assert_eq!(ends, [(1, 1), (1, 3), (2, 2)].map(|(r, c)| Tile::new(r, c)));
    }
}
