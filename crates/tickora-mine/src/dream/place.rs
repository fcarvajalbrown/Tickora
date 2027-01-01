use std::collections::BTreeSet;

use tickora_core::rng::Rng;
use tickora_play::{Cell, Grid, Legend, Tile};

pub const TILE_CM: i32 = 150;
pub const BELL: &str = "bell";
pub const GATE: &str = "gate";
pub const DAYLIGHT: &str = "daylight";
pub const CAGE: &str = "cage";
pub const WATER: &str = "water";
pub const ROCK_BRIDGE: &str = "rock_bridge";
pub const GANGWAY: &str = "gangway";
pub const VOID: &str = "void";

pub const LEVEL_CM: i32 = 60;
pub const GATE_LEVEL: i32 = 5;
pub const LANES: i32 = 3;
pub const RANKS: i32 = 4;
pub const HALF_WAY_RANK: i32 = 2;
pub const PILLAR_TILES: i32 = 3;

pub const ROCK_CELL: u8 = b'#';
pub const VOID_CELL: u8 = b'~';
pub const RAISED_GATE: u8 = b'e';
const SHUT_GATE: u8 = b'g';
const ROCK_BRIDGE_CELL: u8 = b'=';
const GANGWAY_CELL: u8 = b'-';
const WATER_CELL: u8 = b'w';
const CAGE_CELL: u8 = b'C';
const DAYLIGHT_CELL: u8 = b'D';
const GROUND: [u8; 6] = *b"012345";
const STUMP: [u8; 6] = *b"abcdfh";

const COLUMNS: i32 = 26;
const PITCH: i32 = 7;
const FIRST_LANE: i32 = 5;
const DAYLIGHT_ROWS: [i32; 2] = [1, 2];
const GATE_ROW: i32 = 3;
const GATE_LEDGE_ROWS: [i32; 2] = [4, 6];
const LAST_RANK_ROW: i32 = 11;
const LEDGE_ROWS: [i32; 2] = [37, 39];
const LEDGE_COLUMNS: [i32; 2] = [4, 21];
pub const GALLERY_COLUMNS: [i32; 2] = [12, 13];
pub const GALLERY_ROWS: [i32; 2] = [40, 69];
const CAGE_ROWS: [i32; 2] = [70, 71];
pub const STALL_ROWS: [i32; 5] = [46, 50, 54, 58, 62];
const ROWS: i32 = 73;
const FEWEST_LINKS_ON_ROCK: usize = 6;
const LEFT_OUT: u32 = 3;
const FEWEST_BELLS_OFF_HER_WAY: usize = 2;
const FEWEST_GANGWAYS: u32 = 5;
const MOST_TRIES: u32 = 2_000;

const CELLS: [Cell; 21] = [
    Cell::wall(ROCK_CELL),
    Cell::solid(VOID_CELL).marked(&[VOID]),
    Cell::open(WATER_CELL).marked(&[WATER]),
    Cell::open(CAGE_CELL).marked(&[CAGE]),
    Cell::solid(SHUT_GATE)
        .marked(&[GATE])
        .at_height(GATE_LEVEL * LEVEL_CM),
    Cell::open(RAISED_GATE)
        .marked(&[GATE])
        .at_height(GATE_LEVEL * LEVEL_CM),
    Cell::open(DAYLIGHT_CELL)
        .marked(&[DAYLIGHT])
        .at_height(GATE_LEVEL * LEVEL_CM),
    Cell::open(ROCK_BRIDGE_CELL)
        .marked(&[ROCK_BRIDGE])
        .sloping(),
    Cell::open(GANGWAY_CELL).marked(&[GANGWAY]).sloping(),
    ground(0),
    ground(1),
    ground(2),
    ground(3),
    ground(4),
    ground(5),
    stump(0),
    stump(1),
    stump(2),
    stump(3),
    stump(4),
    stump(5),
];

const fn ground(level: usize) -> Cell {
    Cell::open(GROUND[level]).at_height(level as i32 * LEVEL_CM)
}

const fn stump(level: usize) -> Cell {
    Cell::solid(STUMP[level])
        .marked(&[BELL])
        .at_height(level as i32 * LEVEL_CM)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Node {
    Ledge,
    Pillar(usize),
    GateLedge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pillar {
    pub lane: i32,
    pub rank: i32,
    pub middle: Tile,
    pub level: i32,
    pub bell: Tile,
    pub stand: Tile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub ends: [Node; 2],
    pub tiles: Vec<Tile>,
    pub is_gangway: bool,
    pub along_x: bool,
}

impl Link {
    pub fn other_end(&self, node: Node) -> Option<Node> {
        match self.ends {
            [a, b] if a == node => Some(b),
            [a, b] if b == node => Some(a),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub grid: Grid,
    pub pillars: Vec<Pillar>,
    pub links: Vec<Link>,
}

impl Place {
    pub fn drawn(rng: &mut Rng) -> Place {
        (0..MOST_TRIES)
            .find_map(|_| Place::attempt(rng).filter(Place::can_be_won_both_ways))
            .expect("a layout that can be won in both ways turns up within the tries")
    }

    fn attempt(rng: &mut Rng) -> Option<Place> {
        let mut pillars = stand_pillars(rng);
        let mut links = possible_links(&pillars, rng);
        for index in (1..links.len()).rev() {
            links.swap(index, rng.below(index as u32 + 1) as usize);
        }
        let rock = spanning_tree(&pillars, &links)?;
        let gangways = FEWEST_GANGWAYS + rng.below(4);
        let mut taken = 0;
        let links: Vec<Link> = links
            .into_iter()
            .enumerate()
            .filter_map(|(index, mut link)| {
                link.is_gangway = !rock.contains(&index);
                taken += u32::from(link.is_gangway);
                (!link.is_gangway || taken <= gangways).then_some(link)
            })
            .collect();
        for pillar in &mut pillars {
            pillar.bell = free_corner(pillar, &links, rng)?;
        }
        let grid = Grid::parse(
            Legend::new(&CELLS, ROCK_CELL, TILE_CM).ok()?,
            &text(&pillars, &links),
        )
        .ok()?;
        Some(Place {
            grid,
            pillars,
            links,
        })
    }

    fn can_be_won_both_ways(&self) -> bool {
        self.rock_way().len() >= FEWEST_LINKS_ON_ROCK
            && self.bells_off_her_way() >= FEWEST_BELLS_OFF_HER_WAY
            && !self.drops().is_empty()
            && self.farthest_bell().is_some()
    }

    pub fn start(&self) -> Tile {
        Tile::new(CAGE_ROWS[0], GALLERY_COLUMNS[0])
    }

    pub fn stable(&self) -> Tile {
        Tile::new(STALL_ROWS[4] + 3, GALLERY_COLUMNS[0])
    }

    pub fn lair(&self) -> Tile {
        Tile::new(STALL_ROWS[0], GALLERY_COLUMNS[0])
    }

    pub fn ledge(&self) -> Tile {
        Tile::new(LEDGE_ROWS[0] + 1, GALLERY_COLUMNS[0])
    }

    pub fn gate(&self) -> [Tile; 2] {
        GALLERY_COLUMNS.map(|column| Tile::new(GATE_ROW, column))
    }

    pub fn crank(&self) -> Tile {
        Tile::new(GATE_LEDGE_ROWS[0], GALLERY_COLUMNS[1] + 1)
    }

    pub fn node_at(&self, tile: Tile) -> Option<Node> {
        let across = (LEDGE_COLUMNS[0]..=LEDGE_COLUMNS[1]).contains(&tile.column);
        if across && (LEDGE_ROWS[0]..=LEDGE_ROWS[1]).contains(&tile.row) {
            return Some(Node::Ledge);
        }
        if across && (GATE_LEDGE_ROWS[0]..=GATE_LEDGE_ROWS[1]).contains(&tile.row) {
            return Some(Node::GateLedge);
        }
        let on = |pillar: &Pillar| {
            (tile.row - pillar.middle.row).abs() <= 1
                && (tile.column - pillar.middle.column).abs() <= 1
        };
        self.pillars.iter().position(on).map(Node::Pillar)
    }

    pub fn is_half_way(&self, tile: Tile) -> bool {
        match self.node_at(tile) {
            Some(Node::Pillar(index)) => self.pillars[index].rank >= HALF_WAY_RANK,
            Some(Node::GateLedge) => true,
            _ => false,
        }
    }

    pub fn link_at(&self, tile: Tile) -> Option<usize> {
        self.links
            .iter()
            .position(|link| link.tiles.contains(&tile))
    }

    pub fn bells_off_her_way(&self) -> usize {
        let Some(way) = self.grid.path(self.lair(), self.crank()) else {
            return 0;
        };
        let walked: Vec<Option<Node>> = way.iter().map(|tile| self.node_at(*tile)).collect();
        let shut = |tile: Tile| match self.node_at(tile) {
            Some(Node::GateLedge) => false,
            Some(node) => walked.contains(&Some(node)),
            None => way.contains(&tile),
        };
        let Ok(rest) = self.grid.closed_off(ROCK_CELL, shut) else {
            return 0;
        };
        let distances = rest.walking_distances(self.crank());
        self.pillars
            .iter()
            .filter(|pillar| rest.distance_in(&distances, pillar.stand).is_some())
            .count()
    }

    fn rock_way(&self) -> Vec<Node> {
        let mut way = vec![Node::GateLedge];
        let mut came: Vec<(Node, Node)> = vec![(Node::Ledge, Node::Ledge)];
        let mut at = 0;
        while let Some(&(node, _)) = came.get(at) {
            for link in self.links.iter().filter(|link| !link.is_gangway) {
                if let Some(next) = link.other_end(node)
                    && !came.iter().any(|(known, _)| *known == next)
                {
                    came.push((next, node));
                }
            }
            at += 1;
        }
        while let Some((_, before)) = way
            .last()
            .filter(|last| **last != Node::Ledge)
            .and_then(|last| came.iter().find(|(node, _)| node == last))
        {
            way.push(*before);
        }
        way
    }

    pub fn drops(&self) -> Vec<(usize, usize)> {
        let mut drops = Vec::new();
        for (index, pillar) in self.pillars.iter().enumerate() {
            let Some(way) = self.grid.path(self.lair(), pillar.stand) else {
                continue;
            };
            let last = way.iter().rev().find_map(|tile| self.link_at(*tile));
            if let Some(link) = last.filter(|link| self.links[*link].is_gangway)
                && pillar.rank >= HALF_WAY_RANK
            {
                drops.push((index, link));
            }
        }
        drops
    }

    pub fn farthest_bell(&self) -> Option<usize> {
        let distances = self.grid.walking_distances(self.crank());
        (0..self.pillars.len()).max_by_key(|index| {
            self.grid
                .distance_in(&distances, self.pillars[*index].stand)
        })
    }
}

fn stand_pillars(rng: &mut Rng) -> Vec<Pillar> {
    let mut left_out = BTreeSet::new();
    for _ in 0..LEFT_OUT {
        left_out.insert((
            rng.below(LANES as u32) as i32,
            rng.below(RANKS as u32) as i32,
        ));
    }
    let mut pillars = Vec::new();
    for rank in 0..RANKS {
        for lane in 0..LANES {
            let aside = |rng: &mut Rng| rng.below(3) as i32 - 1;
            let middle = Tile::new(
                LAST_RANK_ROW + (RANKS - 1 - rank) * PITCH + aside(rng),
                FIRST_LANE + lane * PITCH + aside(rng),
            );
            let level = rank + rng.below(2) as i32;
            if left_out.contains(&(lane, rank)) {
                continue;
            }
            pillars.push(Pillar {
                lane,
                rank,
                middle,
                level,
                bell: middle,
                stand: middle,
            });
        }
    }
    pillars
}

fn free_corner(pillar: &Pillar, links: &[Link], rng: &mut Rng) -> Option<Tile> {
    let Tile { row, column, .. } = pillar.middle;
    let mut corners: Vec<Tile> = [(-1, -1), (-1, 1), (1, -1), (1, 1)]
        .map(|(down, right)| Tile::new(row + down, column + right))
        .into();
    corners.retain(|corner| {
        !corner
            .neighbours()
            .iter()
            .any(|next| links.iter().any(|link| link.tiles.contains(next)))
    });
    let chosen = rng.below(corners.len().max(1) as u32) as usize;
    corners.get(chosen).copied()
}

fn possible_links(pillars: &[Pillar], rng: &mut Rng) -> Vec<Link> {
    let mut links = Vec::new();
    let mut add = |ends: [Node; 2], tiles: Vec<Tile>, along_x: bool| {
        if !tiles.is_empty() {
            links.push(Link {
                ends,
                tiles,
                is_gangway: false,
                along_x,
            });
        }
    };
    let across = |rng: &mut Rng, pillar: &Pillar, from: i32, to: i32| {
        let columns: Vec<i32> = (pillar.middle.column - 1..=pillar.middle.column + 1)
            .filter(|column| (LEDGE_COLUMNS[0]..=LEDGE_COLUMNS[1]).contains(column))
            .collect();
        let column = columns[rng.below(columns.len() as u32) as usize];
        (from..to).map(|row| Tile::new(row, column)).collect()
    };
    for (index, pillar) in pillars.iter().enumerate() {
        let here = Node::Pillar(index);
        if pillar.rank == 0 {
            let tiles = across(rng, pillar, pillar.middle.row + 2, LEDGE_ROWS[0]);
            add([Node::Ledge, here], tiles, true);
        }
        if pillar.rank == RANKS - 1 {
            let tiles = across(rng, pillar, GATE_LEDGE_ROWS[1] + 1, pillar.middle.row - 1);
            add([here, Node::GateLedge], tiles, true);
        }
        for (other, next) in pillars.iter().enumerate() {
            let there = Node::Pillar(other);
            if next.lane == pillar.lane && next.rank == pillar.rank + 1 {
                let low = pillar.middle.column.max(next.middle.column) - 1;
                let high = pillar.middle.column.min(next.middle.column) + 1;
                let column = low + rng.below((high - low + 1) as u32) as i32;
                let rows = next.middle.row + 2..pillar.middle.row - 1;
                add(
                    [here, there],
                    rows.map(|row| Tile::new(row, column)).collect(),
                    true,
                );
            }
            if next.rank == pillar.rank && next.lane == pillar.lane + 1 {
                let low = pillar.middle.row.max(next.middle.row) - 1;
                let high = pillar.middle.row.min(next.middle.row) + 1;
                let row = low + rng.below((high - low + 1) as u32) as i32;
                let columns = pillar.middle.column + 2..next.middle.column - 1;
                add(
                    [here, there],
                    columns.map(|column| Tile::new(row, column)).collect(),
                    false,
                );
            }
        }
    }
    links
}

fn spanning_tree(pillars: &[Pillar], links: &[Link]) -> Option<BTreeSet<usize>> {
    let number = |node: Node| match node {
        Node::Pillar(index) => index,
        Node::Ledge => pillars.len(),
        Node::GateLedge => pillars.len() + 1,
    };
    let mut group: Vec<usize> = (0..pillars.len() + 2).collect();
    let mut tree = BTreeSet::new();
    for (index, link) in links.iter().enumerate() {
        let [a, b] = link.ends.map(|end| group[number(end)]);
        if a != b {
            tree.insert(index);
            for part in &mut group {
                if *part == b {
                    *part = a;
                }
            }
        }
    }
    group.iter().all(|part| *part == group[0]).then_some(tree)
}

fn text(pillars: &[Pillar], links: &[Link]) -> String {
    let mut cells = vec![vec![ROCK_CELL; COLUMNS as usize]; ROWS as usize];
    let mut fill = |rows: [i32; 2], columns: [i32; 2], cell: u8| {
        for row in rows[0]..=rows[1] {
            for column in columns[0]..=columns[1] {
                cells[row as usize][column as usize] = cell;
            }
        }
    };
    fill(
        [GATE_LEDGE_ROWS[0], LEDGE_ROWS[1]],
        [1, COLUMNS - 2],
        VOID_CELL,
    );
    fill(DAYLIGHT_ROWS, GALLERY_COLUMNS, DAYLIGHT_CELL);
    fill([GATE_ROW; 2], GALLERY_COLUMNS, SHUT_GATE);
    fill(GATE_LEDGE_ROWS, LEDGE_COLUMNS, GROUND[GATE_LEVEL as usize]);
    fill(LEDGE_ROWS, LEDGE_COLUMNS, GROUND[0]);
    fill(GALLERY_ROWS, GALLERY_COLUMNS, WATER_CELL);
    for row in STALL_ROWS {
        let [left, right] = GALLERY_COLUMNS;
        fill([row, row + 1], [left - 1, left - 1], WATER_CELL);
        fill([row, row + 1], [right + 1, right + 1], WATER_CELL);
    }
    fill(CAGE_ROWS, GALLERY_COLUMNS, CAGE_CELL);
    for pillar in pillars {
        let Tile { row, column, .. } = pillar.middle;
        let level = pillar.level as usize;
        fill([row - 1, row + 1], [column - 1, column + 1], GROUND[level]);
        let bell = pillar.bell;
        fill([bell.row; 2], [bell.column; 2], STUMP[level]);
    }
    for link in links {
        let cell = if link.is_gangway {
            GANGWAY_CELL
        } else {
            ROCK_BRIDGE_CELL
        };
        for tile in &link.tiles {
            fill([tile.row; 2], [tile.column; 2], cell);
        }
    }
    let lines: Vec<String> = cells
        .into_iter()
        .map(|line| line.into_iter().map(char::from).collect())
        .collect();
    lines.join("\n")
}
