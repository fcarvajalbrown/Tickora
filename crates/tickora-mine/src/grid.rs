use std::ops::{Deref, DerefMut};

pub use tickora_play::Tile;
use tickora_play::{Cell, Legend, grid};

pub const TILE_CM: i32 = 300;
pub const CEILING_CM: i32 = 250;

pub const START: &str = "start";
pub const LIFT: &str = "lift";
pub const GENERATOR: &str = "generator";
pub const MONSTER: &str = "monster";
pub const FUEL_CAN: &str = "fuel_can";
pub const CEILING_LAMP: &str = "ceiling_lamp";

const ROCK: u8 = b'#';
const CELLS: [Cell; 8] = [
    Cell::wall(ROCK),
    Cell::open(b'.'),
    Cell::open(b'o').marked(&[CEILING_LAMP]),
    Cell::open(b'S').marked(&[START]).exactly_one(),
    Cell::open(b'L').marked(&[LIFT]).exactly_one(),
    Cell::solid(b'G').marked(&[GENERATOR]).exactly_one(),
    Cell::open(b'F').marked(&[FUEL_CAN]),
    Cell::open(b'M').marked(&[MONSTER]).exactly_one(),
];

const LAYOUT: &str = include_str!("../../../specs/mine/layout.txt");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid(grid::Grid);

impl Grid {
    pub fn mine() -> Grid {
        Grid::parse(LAYOUT).expect("specs/mine/layout.txt is a valid mine")
    }

    pub fn parse(text: &str) -> Result<Grid, String> {
        let legend = Legend::new(&CELLS, ROCK, TILE_CM)?;
        grid::Grid::parse(legend, text).map(Grid)
    }

    pub fn is_rock(&self, tile: Tile) -> bool {
        self.cell(tile) == ROCK
    }
}

impl Deref for Grid {
    type Target = grid::Grid;

    fn deref(&self) -> &grid::Grid {
        &self.0
    }
}

impl DerefMut for Grid {
    fn deref_mut(&mut self) -> &mut grid::Grid {
        &mut self.0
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
