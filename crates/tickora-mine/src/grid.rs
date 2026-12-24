use std::ops::{Deref, DerefMut};

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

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
pub const HAND_LAMPS: &str = "hand_lamps";
pub const DOOR: &str = "door";
pub const WAY_DOWN: &str = "way_down";
pub const VAULT: &str = "vault";
pub const ARCH: &str = "arch";
pub const WEAK_ROOF: &str = "weak_roof";
pub const CART_WRECK: &str = "cart_wreck";
pub const RUBBLE: &str = "rubble";
pub const WEAK_WALL: &str = "weak_wall";
pub const STORE: &str = "store";
pub const PICKAXE: &str = "pickaxe";
pub const PROPPED_ROOF: &str = "propped_roof";
pub const LOOSE_PROP: &str = "loose_prop";
pub const COAL_PILE: &str = "coal_pile";

pub const SURFACE_CM: i32 = 500;
pub const OPEN_DOOR: u8 = b'd';
pub const LANDED_CAGE: u8 = b'C';
pub const FALLEN_ROOF: u8 = b'*';
pub const FALLEN_ARCH: u8 = b'%';
pub const BROKEN_WALL: u8 = b'B';

pub const WET_TILES: [(i32, i32); 6] = [(13, 8), (8, 4), (14, 2), (18, 7), (5, 2), (10, 16)];
pub const DRAUGHTS: [(i32, i32); 4] = [(14, 7), (5, 16), (9, 2), (2, 13)];

const STOVE_FROM_START_CM: i32 = 120;
const ROCK: u8 = b'#';
const LIFT_SHAFT: u8 = b'L';
const SHAFT_FOOT: u8 = b'l';
const CELLS: [Cell; 34] = [
    Cell::wall(ROCK),
    Cell::open(b'.'),
    Cell::open(b'o').marked(&[CEILING_LAMP]),
    Cell::open(b'S')
        .marked(&[START])
        .exactly_one()
        .level_with_neighbour(),
    Cell::solid(LIFT_SHAFT).marked(&[LIFT]).exactly_one(),
    Cell::open(SHAFT_FOOT).marked(&[LIFT]),
    Cell::open(LANDED_CAGE).marked(&[LIFT]),
    Cell::solid(b'G').marked(&[GENERATOR]).exactly_one(),
    Cell::open(b'F').marked(&[FUEL_CAN]),
    Cell::open(b'M').marked(&[MONSTER]).exactly_one(),
    Cell::open(b'a').at_height(SURFACE_CM),
    Cell::open(b'h').at_height(SURFACE_CM),
    Cell::solid(b'x').at_height(SURFACE_CM),
    Cell::open(b'R').at_height(SURFACE_CM),
    Cell::wall(b'D').marked(&[DOOR]).at_height(SURFACE_CM),
    Cell::open(OPEN_DOOR).marked(&[DOOR]).at_height(SURFACE_CM),
    Cell::open(b'n').marked(&[HAND_LAMPS]).at_height(SURFACE_CM),
    Cell::open(b'c').at_height(SURFACE_CM),
    Cell::solid(b'r').level_with_neighbour(),
    Cell::open(b'v').sloping(),
    Cell::open(b'A').marked(&[VAULT, ARCH]).sloping(),
    Cell::wall(FALLEN_ARCH)
        .marked(&[VAULT, ARCH, RUBBLE])
        .sloping(),
    Cell::open(b'b').marked(&[VAULT]),
    Cell::open(b't').marked(&[VAULT, WAY_DOWN]),
    Cell::open(b'w').marked(&[WEAK_ROOF]),
    Cell::wall(FALLEN_ROOF).marked(&[RUBBLE]),
    Cell::solid(b'k').marked(&[CART_WRECK]),
    Cell::wall(b'W').marked(&[WEAK_WALL]),
    Cell::open(BROKEN_WALL).marked(&[WEAK_WALL]),
    Cell::open(b's').marked(&[STORE]),
    Cell::open(b'p').marked(&[PICKAXE]),
    Cell::open(b'P').marked(&[WEAK_ROOF, PROPPED_ROOF]),
    Cell::open(b'T').marked(&[LOOSE_PROP]),
    Cell::open(b'u').marked(&[COAL_PILE]),
];

const LAYOUT: &str = include_str!("../../../specs/mine/layout.txt");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Surface,
    Underground,
}

impl Start {
    pub const ALL: [Start; 2] = [Start::Surface, Start::Underground];

    pub fn name(self) -> &'static str {
        match self {
            Start::Surface => "surface",
            Start::Underground => "underground",
        }
    }

    pub fn from_name(name: &str) -> Option<Start> {
        Start::ALL.into_iter().find(|start| start.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tools {
    pub pickaxe: bool,
    pub props: bool,
    pub lumps: bool,
}

impl Tools {
    pub const ALL: Tools = Tools {
        pickaxe: true,
        props: true,
        lumps: true,
    };
    pub const NONE: Tools = Tools {
        pickaxe: false,
        props: false,
        lumps: false,
    };

    fn without_the_rest(self, cell: char) -> char {
        match cell {
            'W' | 's' if !self.pickaxe => '#',
            'p' if !self.pickaxe => '.',
            'P' | 'T' if !self.props => '.',
            'u' if !self.lumps => '.',
            other => other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    cells: grid::Grid,
    way_down: Option<Tile>,
    arch: Option<Tile>,
}

impl Grid {
    pub fn mine() -> Grid {
        Grid::mine_with(Tools::ALL)
    }

    pub fn mine_with(tools: Tools) -> Grid {
        let layout: String = LAYOUT
            .chars()
            .map(|cell| tools.without_the_rest(cell))
            .collect();
        Grid::parse(&layout).expect("specs/mine/layout.txt is a valid mine")
    }

    pub fn parse(text: &str) -> Result<Grid, String> {
        let legend = Legend::new(&CELLS, ROCK, TILE_CM)?;
        let cells = grid::Grid::parse(legend, text)?;
        let way_down = cells.marked(WAY_DOWN).first().copied();
        let cells = match way_down {
            Some(tile) => cells.with_origin_row(tile.row),
            None => cells,
        };
        let arch = cells.marked(ARCH).first().copied();
        Ok(Grid {
            cells,
            way_down,
            arch,
        })
    }

    pub fn way_down(&self) -> Option<Tile> {
        self.way_down
    }

    pub fn on_surface(&self, tile: Tile) -> bool {
        self.way_down.is_some_and(|way| tile.row >= way.row)
    }

    pub fn arch(&self) -> Option<Tile> {
        self.arch
    }

    pub fn is_sealed(&self) -> bool {
        self.arch.is_some_and(|arch| self.cell(arch) == FALLEN_ARCH)
    }

    pub fn out_of_reach(&self, tile: Tile) -> bool {
        let inside = |arch: Tile| self.is_sealed() && tile.row < arch.row;
        self.on_surface(tile) && !self.arch.is_some_and(inside)
    }

    pub fn stove(&self) -> Option<Location> {
        let mut at = self.centre(self.marked(START)[0]);
        at.x += Fx::from_int(STOVE_FROM_START_CM);
        (self.usual_start() == Start::Surface).then_some(at)
    }

    pub fn usual_start(&self) -> Start {
        if self.on_surface(self.marked(START)[0]) {
            Start::Surface
        } else {
            Start::Underground
        }
    }

    pub fn start_tile(&self, start: Start) -> Tile {
        match (start, self.way_down) {
            (Start::Underground, Some(way)) if self.usual_start() == Start::Surface => {
                Tile::new(way.row - 1, way.column)
            }
            _ => self.marked(START)[0],
        }
    }

    pub fn hunting_ground(&self) -> Grid {
        let shaft = |tile| self.cell(tile) == LIFT_SHAFT;
        self.ground_with(self.tiles().find(|tile| shaft(*tile)))
    }

    pub fn hunting_ground_with_the_shaft_shut(&self) -> Grid {
        self.ground_with(None)
    }

    fn ground_with(&self, open_shaft: Option<Tile>) -> Grid {
        let mut cells = self
            .cells
            .closed_off(ROCK, |tile| self.out_of_reach(tile))
            .expect("rock is in the legend");
        if let Some(shaft) = open_shaft {
            cells
                .set_cell(shaft, SHAFT_FOOT)
                .expect("the shaft foot is in the legend");
        }
        Grid {
            cells,
            way_down: self.way_down,
            arch: self.arch,
        }
    }

    pub fn is_rock(&self, tile: Tile) -> bool {
        self.cell(tile) == ROCK || self.is_weak_wall(tile)
    }

    pub fn is_weak_wall(&self, tile: Tile) -> bool {
        self.has_mark(tile, WEAK_WALL) && self.cell(tile) != BROKEN_WALL
    }

    pub fn store_behind(&self, wall: Tile) -> Option<Tile> {
        wall.neighbours()
            .into_iter()
            .find(|next| self.has_mark(*next, STORE))
    }

    pub fn beside_a_weak_wall(&self, tile: Tile) -> bool {
        tile.neighbours()
            .into_iter()
            .any(|next| self.has_mark(next, WEAK_WALL))
    }
}

impl Deref for Grid {
    type Target = grid::Grid;

    fn deref(&self) -> &grid::Grid {
        &self.cells
    }
}

impl DerefMut for Grid {
    fn deref_mut(&mut self) -> &mut grid::Grid {
        &mut self.cells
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
    fn the_surface_is_added_below_the_old_map_without_moving_it() {
        let grid = Grid::mine();
        assert_eq!((grid.rows(), grid.columns()), (34, 25));
        assert_eq!(grid.origin_row(), 21);
        let old_start = grid.centre(Tile::new(20, 3));
        assert_eq!(old_start.x, Fx::from_int(450));
        assert_eq!(old_start.y, Fx::from_int(1_050));
        let start = grid.centre(grid.start_tile(Start::Surface));
        assert_eq!(start.x, Fx::from_int(-2_550));
        assert_eq!(grid.start_tile(Start::Underground), Tile::new(20, 3));
        assert_eq!(grid.usual_start(), Start::Surface);
    }

    #[test]
    fn the_floor_falls_five_metres_between_the_landing_and_the_vault() {
        let grid = Grid::mine();
        let height = |row: i32, column: i32| {
            let at = grid.centre(Tile::new(row, column));
            grid.floor_height(at.x, at.y).to_f64()
        };
        for (row, column) in [
            (30, 6),
            (30, 4),
            (29, 6),
            (28, 3),
            (32, 2),
            (26, 3),
            (26, 2),
        ] {
            assert_eq!(height(row, column), 500.0, "{row} {column}");
        }
        for (row, expected) in [(25, 416.6), (24, 250.0), (23, 83.3)] {
            assert!((height(row, 3) - expected).abs() < 0.1, "{row}");
        }
        assert!((height(25, 2) - height(25, 3)).abs() < 1e-6);
        assert!((height(24, 2) - height(24, 3)).abs() < 1e-6);
        for row in [22, 21, 20, 17] {
            assert_eq!(height(row, 3), 0.0);
        }
    }

    #[test]
    fn only_an_open_door_joins_the_start_to_the_lift() {
        let mut grid = Grid::mine();
        let (start, lift) = (grid.start_tile(Start::Surface), grid.marked(LIFT)[0]);
        let landing = lift
            .neighbours()
            .into_iter()
            .find(|next| !grid.blocks_walking(*next))
            .unwrap();
        assert_eq!(grid.path(start, landing), None);
        assert!(grid.blocks_walking(lift));
        let door = grid.marked(DOOR)[0];
        grid.set_cell(door, OPEN_DOOR).unwrap();
        let way = grid.path(start, landing).unwrap();
        assert!(way.contains(&grid.way_down().unwrap()));
        assert_eq!(
            grid.floor_height(Fx::from_int(-2_550), Fx::from_int(1_350)),
            Fx::from_int(500)
        );
    }

    #[test]
    fn every_loss_of_the_weak_roofs_leaves_the_whole_mine_in_reach() {
        let whole = Grid::mine().hunting_ground();
        let weak = whole.marked(WEAK_ROOF);
        assert_eq!(weak.len(), 7);
        let monster = whole.marked(MONSTER)[0];
        for fallen in 0..1 << weak.len() {
            let grid = whole
                .closed_off(ROCK, |tile| {
                    weak.iter()
                        .position(|other| *other == tile)
                        .is_some_and(|index| fallen & (1 << index) != 0)
                })
                .unwrap();
            let open = |tile: &Tile| !grid.blocks_walking(*tile) && !grid.has_mark(*tile, STORE);
            for tile in grid.tiles().filter(open) {
                assert!(grid.path(monster, tile).is_some(), "{fallen} {tile:?}");
            }
        }
    }

    #[test]
    fn without_the_pickaxe_the_map_is_the_old_one_and_with_it_every_wall_opens_onto_something() {
        let bare = Grid::mine_with(Tools::NONE);
        for mark in [WEAK_WALL, STORE, PICKAXE] {
            assert!(bare.marked(mark).is_empty(), "{mark}");
        }
        let grid = Grid::mine();
        for wall in grid.marked(WEAK_WALL) {
            let sides = wall.neighbours().map(|next| !grid.blocks_walking(next));
            assert_eq!(sides.iter().filter(|open| **open).count(), 2, "{wall:?}");
        }
        let way = |grid: &Grid, to: Tile| grid.path(grid.start_tile(Start::Underground), to);
        for store in grid.marked(STORE) {
            assert_eq!(way(&grid, store), None);
            let mut opened = grid.clone();
            for wall in grid.marked(WEAK_WALL) {
                opened.set_cell(wall, BROKEN_WALL).unwrap();
            }
            assert!(way(&opened, store).is_some());
        }
        assert!(
            grid.path(grid.start_tile(Start::Underground), grid.marked(PICKAXE)[0])
                .is_some()
        );
    }

    #[test]
    fn the_monster_has_no_way_and_no_view_onto_the_surface() {
        let ground = Grid::mine().hunting_ground();
        for tile in ground.tiles().filter(|tile| tile.row >= 21) {
            assert!(ground.is_rock(tile), "{tile:?}");
        }
        assert!(!ground.is_rock(Tile::new(20, 3)));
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
