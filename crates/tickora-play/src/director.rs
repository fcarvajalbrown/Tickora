use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::hash::StateHasher;
use tickora_core::rng::Rng;

use crate::grid::{Grid, Tile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    pub quiet_ticks: u32,
    pub again_ticks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectorTuning {
    pub menace_most: u32,
    pub hunted_per_tick: u32,
    pub felt_per_tick: u32,
    pub eased_per_tick: u32,
    pub felt_tiles: u32,
    pub relax_ticks: u32,
    pub away_tiles: u32,
    pub shy: Pace,
    pub bold: Pace,
    pub ring_tiles: (u32, u32),
    pub area_tiles: u32,
    pub clear_tiles: u32,
    pub shakes_to_comb: u32,
    pub shakes_to_turn_back: u32,
    pub turn_back_ticks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Area {
    pub centre: Tile,
    pub tiles: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Order {
    Sweep(Area),
    Withdraw(Tile),
}

impl Order {
    pub fn name(self) -> &'static str {
        match self {
            Order::Sweep(_) => "sweep",
            Order::Withdraw(_) => "withdraw",
        }
    }

    fn place(self) -> Tile {
        match self {
            Order::Sweep(area) => area.centre,
            Order::Withdraw(tile) => tile,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    Comb,
    TurnBack,
    Lurk,
}

impl Trick {
    pub const ALL: [Trick; 3] = [Trick::Comb, Trick::TurnBack, Trick::Lurk];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tricks(u8);

impl Tricks {
    pub const NONE: Tricks = Tricks(0);

    pub fn with(self, trick: Trick) -> Tricks {
        Tricks(self.0 | 1 << trick as u8)
    }

    pub fn has(self, trick: Trick) -> bool {
        self.0 & 1 << trick as u8 != 0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub hunter: Tile,
    pub quarry: Tile,
    pub hunting: bool,
    pub in_view: bool,
    pub shy: bool,
    pub milestone: bool,
    pub clear: &'a [Tile],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lesson {
    pub shaken_at: Option<Tile>,
    pub order_done: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Director {
    pub menace: u32,
    pub relax: u32,
    pub quiet: u32,
    pub wait: u32,
    pub shaken: u32,
    pub back_in: u32,
    pub back_to: Option<Tile>,
    pub order: Option<Order>,
    pub tricks: Tricks,
}

impl Director {
    pub fn direct(
        &mut self,
        tuning: &DirectorTuning,
        grid: &Grid,
        scene: Scene,
        rng: &mut Rng,
    ) -> Option<Order> {
        if scene.milestone {
            self.tricks = self.tricks.with(Trick::Lurk);
        }
        let from_quarry = grid.walking_distances(scene.quarry);
        let apart = grid.distance_in(&from_quarry, scene.hunter);
        let felt =
            scene.hunting || scene.in_view || apart.is_some_and(|tiles| tiles <= tuning.felt_tiles);
        self.weigh(tuning, scene.hunting, felt);
        self.wait = self.wait.saturating_sub(1);
        if self.relax > 0 {
            self.relax -= 1;
            if self.relax == 0 {
                self.order = None;
                self.quiet = 0;
            }
            return self.order;
        }
        if self.menace >= tuning.menace_most && !scene.hunting {
            self.menace = 0;
            self.relax = tuning.relax_ticks;
            self.order = far_place(tuning, grid, &from_quarry, scene, rng).map(Order::Withdraw);
            self.back_to = None;
            return self.order;
        }
        if self.order.is_some() {
            return self.order;
        }
        if let Some(tile) = self.back_to {
            self.back_in = self.back_in.saturating_sub(1);
            if self.back_in == 0 && !scene.hunting {
                self.back_to = None;
                self.order = Some(Order::Sweep(Area {
                    centre: tile,
                    tiles: tuning.area_tiles,
                }));
                return self.order;
            }
        }
        let pace = if scene.shy { tuning.shy } else { tuning.bold };
        if self.quiet >= pace.quiet_ticks && self.wait == 0 {
            self.wait = pace.again_ticks;
            self.order = ring(tuning, grid, &from_quarry, scene, rng).map(|centre| {
                Order::Sweep(Area {
                    centre,
                    tiles: tuning.area_tiles,
                })
            });
        }
        self.order
    }

    pub fn call_off(&mut self, tuning: &DirectorTuning, grid: &Grid, scene: Scene, rng: &mut Rng) {
        let from_quarry = grid.walking_distances(scene.quarry);
        self.menace = 0;
        self.relax = tuning.relax_ticks;
        self.back_to = None;
        self.order = away_from_the_quarry(tuning, grid, &from_quarry, scene, rng)
            .or_else(|| far_place(tuning, grid, &from_quarry, scene, rng))
            .map(Order::Withdraw);
    }

    fn weigh(&mut self, tuning: &DirectorTuning, hunting: bool, felt: bool) {
        self.menace = if hunting {
            self.menace + tuning.hunted_per_tick
        } else if felt {
            self.menace + tuning.felt_per_tick
        } else {
            self.menace.saturating_sub(tuning.eased_per_tick)
        }
        .min(tuning.menace_most);
        self.quiet = if felt { 0 } else { self.quiet + 1 };
    }

    pub fn learn(&mut self, tuning: &DirectorTuning, lesson: Lesson) {
        if lesson.order_done && matches!(self.order, Some(Order::Sweep(_))) {
            self.order = None;
        }
        let Some(tile) = lesson.shaken_at else {
            return;
        };
        self.shaken += 1;
        if self.shaken >= tuning.shakes_to_comb {
            self.tricks = self.tricks.with(Trick::Comb);
        }
        if self.shaken >= tuning.shakes_to_turn_back {
            self.tricks = self.tricks.with(Trick::TurnBack);
            self.back_to = Some(tile);
            self.back_in = tuning.turn_back_ticks;
        }
    }
}

impl Component for Director {
    const NAME: &'static str = "director";

    fn hash_into(&self, hasher: &mut StateHasher) {
        for count in [
            self.menace,
            self.relax,
            self.quiet,
            self.wait,
            self.shaken,
            self.back_in,
            u32::from(self.tricks.0),
        ] {
            hasher.write_u32(count);
        }
        let order = self.order.map(Order::place);
        for tile in [self.back_to, order] {
            hasher.write_bool(tile.is_some());
            let tile = tile.unwrap_or(Tile::new(0, 0));
            hasher.write_i32(tile.row);
            hasher.write_i32(tile.column);
        }
        hasher.write_len_prefixed(self.order.map_or("none", Order::name).as_bytes());
    }

    fn fields(&self) -> Fields {
        let int = |value: u32| FieldValue::Int(i64::from(value));
        let order = self.order.map_or("none", Order::name);
        vec![
            ("menace", int(self.menace)),
            ("relax", int(self.relax)),
            ("quiet", int(self.quiet)),
            ("shaken", int(self.shaken)),
            ("order", FieldValue::Text(order.to_string())),
            ("combs", FieldValue::Bool(self.tricks.has(Trick::Comb))),
            (
                "turns_back",
                FieldValue::Bool(self.tricks.has(Trick::TurnBack)),
            ),
            ("lurks", FieldValue::Bool(self.tricks.has(Trick::Lurk))),
        ]
    }
}

pub(crate) fn near_any(tile: Tile, places: &[Tile], tiles: u32) -> bool {
    places.iter().any(|place| steps(tile, *place) <= tiles)
}

pub(crate) fn steps(a: Tile, b: Tile) -> u32 {
    a.row.abs_diff(b.row) + a.column.abs_diff(b.column)
}

fn reached(grid: &Grid, from: &[Option<u32>], open: impl Fn(Tile, u32) -> bool) -> Vec<Tile> {
    grid.tiles()
        .filter(|tile| {
            grid.distance_in(from, *tile)
                .is_some_and(|d| open(*tile, d))
        })
        .collect()
}

fn ring(
    tuning: &DirectorTuning,
    grid: &Grid,
    from_quarry: &[Option<u32>],
    scene: Scene,
    rng: &mut Rng,
) -> Option<Tile> {
    let (near, far) = tuning.ring_tiles;
    let clear = |tile| !near_any(tile, scene.clear, tuning.clear_tiles);
    let choices = reached(grid, from_quarry, |tile, tiles| {
        (near..=far).contains(&tiles) && clear(tile)
    });
    pick(&choices, rng)
}

fn far_place(
    tuning: &DirectorTuning,
    grid: &Grid,
    from_quarry: &[Option<u32>],
    scene: Scene,
    rng: &mut Rng,
) -> Option<Tile> {
    let clear = |tile| !near_any(tile, scene.clear, tuning.clear_tiles);
    let far = reached(grid, from_quarry, |tile, tiles| {
        tiles >= tuning.away_tiles && clear(tile)
    });
    pick(&far, rng).or_else(|| {
        grid.tiles()
            .filter(|tile| clear(*tile))
            .max_by_key(|tile| grid.distance_in(from_quarry, *tile))
    })
}

fn away_from_the_quarry(
    tuning: &DirectorTuning,
    grid: &Grid,
    from_quarry: &[Option<u32>],
    scene: Scene,
    rng: &mut Rng,
) -> Option<Tile> {
    let any_way = grid.walking_distances(scene.hunter);
    let keeping_off = grid.walking_distances_through(scene.hunter, |tile| {
        steps(tile, scene.quarry) > tuning.clear_tiles
    });
    let choices = reached(grid, from_quarry, |tile, tiles| {
        let way = grid.distance_in(&keeping_off, tile);
        tiles >= tuning.away_tiles
            && !near_any(tile, scene.clear, tuning.clear_tiles)
            && way.is_some()
            && way == grid.distance_in(&any_way, tile)
    });
    pick(&choices, rng)
}

pub(crate) fn pick(choices: &[Tile], rng: &mut Rng) -> Option<Tile> {
    match choices.len() {
        0 => None,
        count => Some(choices[rng.below(count as u32) as usize]),
    }
}
