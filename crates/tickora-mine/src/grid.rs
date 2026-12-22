use std::collections::VecDeque;

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

pub const TILE_CM: i32 = 300;
pub const CEILING_CM: i32 = 250;

const LAYOUT: &str = include_str!("../../../specs/mine/layout.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tile {
    pub row: i32,
    pub column: i32,
}

impl Tile {
    pub const fn new(row: i32, column: i32) -> Tile {
        Tile { row, column }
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    rows: i32,
    columns: i32,
    cells: Vec<u8>,
}

impl Grid {
    pub fn mine() -> Grid {
        Grid::parse(LAYOUT).expect("specs/mine/layout.txt is a valid mine")
    }

    pub fn parse(text: &str) -> Result<Grid, String> {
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
            if let Some(unknown) = line.bytes().find(|cell| !b"#.oSLGFM".contains(cell)) {
                return Err(format!(
                    "row {row} has an unknown cell {:?}",
                    unknown as char
                ));
            }
            cells.extend_from_slice(line.as_bytes());
        }
        let grid = Grid {
            rows: lines.len() as i32,
            columns: columns as i32,
            cells,
        };
        for wanted in *b"SLGM" {
            let found = grid.find(wanted).len();
            if found != 1 {
                return Err(format!(
                    "the layout needs one {:?}, found {found}",
                    wanted as char
                ));
            }
        }
        Ok(grid)
    }

    pub fn rows(&self) -> i32 {
        self.rows
    }

    pub fn columns(&self) -> i32 {
        self.columns
    }

    pub fn cell(&self, tile: Tile) -> u8 {
        if tile.row < 0 || tile.column < 0 || tile.row >= self.rows || tile.column >= self.columns {
            return b'#';
        }
        self.cells[(tile.row * self.columns + tile.column) as usize]
    }

    pub fn is_rock(&self, tile: Tile) -> bool {
        self.cell(tile) == b'#'
    }

    pub fn blocks_walking(&self, tile: Tile) -> bool {
        matches!(self.cell(tile), b'#' | b'G')
    }

    pub fn find(&self, cell: u8) -> Vec<Tile> {
        self.tiles()
            .filter(|tile| self.cell(*tile) == cell)
            .collect()
    }

    pub fn tiles(&self) -> impl Iterator<Item = Tile> + '_ {
        (0..self.rows)
            .flat_map(move |row| (0..self.columns).map(move |column| Tile::new(row, column)))
    }

    pub fn line_clear(&self, a: &Location, b: &Location) -> bool {
        let first = self.tile_at(a.x, a.y);
        let second = self.tile_at(b.x, b.y);
        let rows = first.row.min(second.row) - 1..=first.row.max(second.row) + 1;
        let columns = first.column.min(second.column) - 1..=first.column.max(second.column) + 1;
        rows.into_iter().all(|row| {
            columns.clone().all(|column| {
                let tile = Tile::new(row, column);
                !self.is_rock(tile) || !self.touches(tile, a, b)
            })
        })
    }

    fn touches(&self, tile: Tile, a: &Location, b: &Location) -> bool {
        let unit = i128::from(Fx::ONE.raw());
        let size = i128::from(TILE_CM) * unit;
        let low_x = i128::from(self.rows - 1 - tile.row) * size;
        let low_y = i128::from(tile.column) * size;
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
        let mut distances = vec![None; (self.rows * self.columns) as usize];
        if self.blocks_walking(to) {
            return distances;
        }
        distances[self.index(to)] = Some(0);
        let mut queue = VecDeque::from([(to, 0_u32)]);
        while let Some((tile, distance)) = queue.pop_front() {
            for next in tile.neighbours() {
                if !self.blocks_walking(next)
                    && passable(next)
                    && distances[self.index(next)].is_none()
                {
                    distances[self.index(next)] = Some(distance + 1);
                    queue.push_back((next, distance + 1));
                }
            }
        }
        distances
    }

    pub fn distance_in(&self, distances: &[Option<u32>], tile: Tile) -> Option<u32> {
        if self.blocks_walking(tile) {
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

    fn index(&self, tile: Tile) -> usize {
        (tile.row * self.columns + tile.column) as usize
    }

    pub fn centre(&self, tile: Tile) -> Location {
        let half = TILE_CM / 2;
        Location::new(
            Fx::from_int((self.rows - 1 - tile.row) * TILE_CM + half),
            Fx::from_int(tile.column * TILE_CM + half),
            Fx::ZERO,
        )
    }

    pub fn tile_at(&self, x: Fx, y: Fx) -> Tile {
        let index = |v: Fx| v.floor_to_int().div_euclid(i64::from(TILE_CM)) as i32;
        Tile::new(self.rows - 1 - index(x), index(y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_centre_maps_back_to_its_tile() {
        let grid = Grid::mine();
        for tile in grid.tiles() {
            let centre = grid.centre(tile);
            assert_eq!(grid.tile_at(centre.x, centre.y), tile);
        }
    }

    #[test]
    fn the_map_edge_is_rock_and_so_is_everything_past_it() {
        let grid = Grid::mine();
        for tile in grid.tiles() {
            let edge = tile.row == 0
                || tile.column == 0
                || tile.row == grid.rows() - 1
                || tile.column == grid.columns() - 1;
            assert!(!edge || grid.is_rock(tile));
        }
        assert!(grid.is_rock(Tile::new(-1, 3)));
        assert!(grid.is_rock(Tile::new(3, 999)));
    }

    #[test]
    fn layouts_missing_a_landmark_are_refused() {
        assert!(Grid::parse("").is_err());
        assert!(Grid::parse("###\n#S#\n###").is_err());
        assert!(Grid::parse("####\n#S#").is_err());
        assert!(Grid::parse("#x#").is_err());
    }

    #[test]
    fn rock_blocks_sight_both_ways_and_the_generator_does_not() {
        let grid = Grid::parse("######\n#S.G.#\n#.#..#\n#M..L#\n######\n").unwrap();
        let open: Vec<Tile> = grid.tiles().filter(|tile| !grid.is_rock(*tile)).collect();
        for a in &open {
            for b in &open {
                let (from, to) = (grid.centre(*a), grid.centre(*b));
                assert_eq!(grid.line_clear(&from, &to), grid.line_clear(&to, &from));
            }
        }
        let clear = |a: (i32, i32), b: (i32, i32)| {
            grid.line_clear(
                &grid.centre(Tile::new(a.0, a.1)),
                &grid.centre(Tile::new(b.0, b.1)),
            )
        };
        assert!(clear((1, 1), (1, 4)));
        assert!(clear((1, 1), (3, 1)));
        assert!(!clear((1, 2), (3, 2)));
        assert!(!clear((2, 1), (2, 3)));
        assert!(!clear((1, 1), (3, 3)));
    }

    #[test]
    fn a_path_goes_round_rock_and_the_generator() {
        let grid = Grid::parse("######\n#S.G.#\n#.#..#\n#M..L#\n######\n").unwrap();
        let path = grid.path(Tile::new(1, 2), Tile::new(1, 4)).unwrap();
        assert_eq!(path.len(), 8);
        assert_eq!(path.first(), Some(&Tile::new(1, 1)));
        assert_eq!(path.last(), Some(&Tile::new(1, 4)));
        assert_eq!(
            grid.next_step(Tile::new(1, 2), Tile::new(1, 4)),
            Some(Tile::new(1, 1))
        );
        assert_eq!(grid.path(Tile::new(1, 2), Tile::new(1, 3)), None);
        assert_eq!(grid.next_step(Tile::new(1, 2), Tile::new(1, 2)), None);
    }
}
