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
}
