use std::sync::LazyLock;

use tickora_play::{Cell, Grid, Legend};

use crate::assets;
use crate::tuning::TILE_CM;

pub const START: &str = "start";
pub const CREATURE: &str = "creature";
pub const DOOR: &str = "door";
pub const EXIT: &str = "exit";
pub const BULB: &str = "bulb";
pub const FLASK: &str = "flask";
pub const STACK: &str = "stack";
pub const SHUT_DOOR: u8 = b'D';
pub const OPEN_DOOR: u8 = b'd';

const LEGEND: [Cell; 10] = [
    Cell::wall(b'#'),
    Cell::open(b'.'),
    Cell::open(b'S').marked(&[START]).exactly_one(),
    Cell::open(b'M').marked(&[CREATURE]).exactly_one(),
    Cell::open(b'E').marked(&[EXIT]).exactly_one(),
    Cell::wall(SHUT_DOOR).marked(&[DOOR]),
    Cell::open(OPEN_DOOR).marked(&[DOOR]),
    Cell::open(b'l').marked(&[BULB]),
    Cell::open(b'o').marked(&[FLASK]),
    Cell::solid(b'x').marked(&[STACK]),
];

static LAYOUT: LazyLock<Grid> = LazyLock::new(|| {
    let path = assets::folder().join("layout.txt");
    std::fs::read_to_string(&path)
        .map_err(|error| error.to_string())
        .and_then(|text| parse(&text))
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
});

pub fn layout() -> Grid {
    LAYOUT.clone()
}

pub fn parse(text: &str) -> Result<Grid, String> {
    let grid = Grid::parse(Legend::new(&LEGEND, b'#', TILE_CM)?, text)?;
    match grid.marked(DOOR).len() {
        1 => Ok(grid),
        doors => Err(format!("the layout needs one door, found {doors}")),
    }
}
