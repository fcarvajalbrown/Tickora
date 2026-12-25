use tickora_play::{Cell, Grid, Legend};

use crate::tuning::TILE_CM;

pub const START: &str = "start";
pub const CREATURE: &str = "creature";
pub const DOOR: &str = "door";
pub const EXIT: &str = "exit";
pub const FLASK: &str = "flask";
pub const STACK: &str = "stack";
pub const SHUT_DOOR: u8 = b'D';
pub const OPEN_DOOR: u8 = b'd';
const ROCK: u8 = b'#';
const FLOOR: u8 = b'.';

const LEGEND: [Cell; 9] = [
    Cell::wall(ROCK),
    Cell::open(FLOOR),
    Cell::open(b'S').marked(&[START]).exactly_one(),
    Cell::open(b'M').marked(&[CREATURE]).exactly_one(),
    Cell::open(b'E').marked(&[EXIT]).exactly_one(),
    Cell::wall(SHUT_DOOR).marked(&[DOOR]),
    Cell::open(OPEN_DOOR).marked(&[DOOR]),
    Cell::open(b'o').marked(&[FLASK]),
    Cell::solid(b'x').marked(&[STACK]),
];
const PLAIN: [Cell; 2] = [Cell::wall(ROCK), Cell::open(FLOOR)];
const MOST_TILES: i64 = 250_000;

pub fn parse(text: &str) -> Result<Grid, String> {
    let grid = Grid::parse(Legend::new(&LEGEND, ROCK, TILE_CM)?, text)?;
    match grid.marked(DOOR).len() {
        1 => Ok(grid),
        doors => Err(format!("the layout needs one door, found {doors}")),
    }
}

pub fn nothing() -> Result<Grid, String> {
    Grid::parse(Legend::new(&PLAIN, ROCK, TILE_CM)?, "#")
}

pub fn around(floors: &[[i64; 2]]) -> Result<Grid, String> {
    let tile = |place: i64| place.div_euclid(TILE_CM.into());
    let tiles: Vec<[i64; 2]> = floors.iter().map(|at| at.map(tile)).collect();
    let span = |axis: usize| {
        let along = tiles.iter().map(|tile| tile[axis]);
        along.clone().min().zip(along.max())
    };
    let ((back, front), (left, right)) = span(0)
        .zip(span(1))
        .ok_or("there is no floor to walk on: a level needs tiles or floor meshes")?;
    let (rows, columns) = (front - back + 1, right - left + 1);
    if rows * columns > MOST_TILES {
        return Err("the floors lie too far apart for one level".to_string());
    }
    let mut map = vec![vec![ROCK; columns as usize]; rows as usize];
    for [x, y] in tiles {
        map[(front - x) as usize][(y - left) as usize] = FLOOR;
    }
    let text = String::from_utf8_lossy(&map.join(&b'\n')).into_owned();
    let grid = Grid::parse(Legend::new(&PLAIN, ROCK, TILE_CM)?, &text)?;
    Ok(grid
        .with_origin_row(front as i32)
        .with_origin_column(-left as i32))
}
