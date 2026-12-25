use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_mine::component::Player;
use tickora_mine::dream::component::Errand;
use tickora_mine::dream::place::{DAYLIGHT, Node};
use tickora_mine::dream::{GATE_TICKS, STAND_IN_CM_PER_TICK};
use tickora_mine::sim::KNOCK_WARNING_TICKS;
use tickora_mine::{Command, Dream, Mine, Outcome, Start, Tile, movement};
use tickora_play::Grid;

pub const MOST_TICKS: u64 = 60 * 60 * 6;
const MY_TICKS_PER_TILE: u32 = 21;
const HER_TICKS_PER_TILE: u32 = 27;
const TO_THE_DAYLIGHT_TICKS: u32 = 120;
const KEPT_AWAY_TILES: i32 = 2;
const TURN_PER_TICK: i32 = 700;
const WALKS_WITHIN: i32 = 1_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Drop,
    Slip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Night {
    pub outcome: Outcome,
    pub beast_fell: bool,
    pub ticks: u64,
    pub bells: usize,
    pub stranded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub rings_first: bool,
    pub leaves_at_tiles: u32,
    pub better_bells_left: usize,
    pub leaves_while_she_listens: bool,
}

const LEAVES_AT_TILES: [u32; 5] = [9, 14, 20, 27, 35];
const BELLS_WEIGHED: usize = 3;

pub fn plans() -> Vec<Plan> {
    let mut plans = Vec::new();
    for leaves_while_she_listens in [false, true] {
        for better_bells_left in 0..BELLS_WEIGHED {
            for rings_first in [true, false] {
                plans.extend(LEAVES_AT_TILES.map(|leaves_at_tiles| Plan {
                    rings_first,
                    leaves_at_tiles,
                    better_bells_left,
                    leaves_while_she_listens,
                }));
            }
        }
    }
    plans
}

pub struct Dreamer {
    pub runner: Runner<Mine>,
    pub log: InputLog<Command>,
    pub seed: u64,
    way: Way,
    plan: Plan,
    fleeing: Option<usize>,
    holding: bool,
    running: bool,
    pub stranded: bool,
}

impl Dreamer {
    pub fn new(seed: u64, way: Way) -> Self {
        let mine = Mine::starting(seed, Start::Dream).dreaming(Dream::with_a_stand_in);
        Dreamer::in_the(mine, seed, way)
    }

    pub fn in_the(mine: Mine, seed: u64, way: Way) -> Self {
        Dreamer {
            runner: Runner::new(mine, seed),
            log: InputLog::new(),
            seed,
            way,
            plan: plans()[0],
            fleeing: None,
            holding: false,
            running: false,
            stranded: false,
        }
    }

    pub fn with_plan(mut self, plan: Plan) -> Self {
        self.plan = plan;
        self
    }

    pub fn dream(&self) -> &Dream {
        self.runner.sim().dream().expect("it starts asleep")
    }

    pub fn night(mut self) -> Night {
        while self.dream().outcome() == Outcome::Playing && self.runner.tick() < MOST_TICKS {
            self.step();
        }
        let dream = self.dream();
        Night {
            outcome: dream.outcome(),
            beast_fell: dream.beast_fell(),
            ticks: self.runner.tick(),
            bells: dream.bells().filter(|bell| bell.rung).count(),
            stranded: self.stranded,
        }
    }

    pub fn step(&mut self) {
        let commands = self.decide();
        self.act(commands);
    }

    pub fn act(&mut self, commands: Vec<Command>) {
        for command in commands {
            self.log.push(self.runner.tick(), command);
        }
        self.runner.step(&self.log);
    }

    fn decide(&mut self) -> Vec<Command> {
        if self.dream().is_arriving() {
            return Vec::new();
        }
        if self.dream().gate_is_open() {
            let out = self.dream().grid().marked(DAYLIGHT)[0];
            return self.go(out);
        }
        match self.way {
            Way::Drop if self.dream().stand_in().is_some() && !self.dream().beast_fell() => {
                self.drop_her()
            }
            _ => self.slip_past(),
        }
    }

    fn drop_her(&mut self) -> Vec<Command> {
        let dream = self.dream();
        let place = dream.place();
        let (index, link) = place.drops()[0];
        let pillar = place.pillars[index];
        let tiles = &place.links[link].tiles;
        let rung = dream.bells().any(|bell| bell.pillar == index && bell.rung);
        if !rung {
            return self.ring(index);
        }
        let end = *tiles
            .iter()
            .min_by_key(|tile| steps(**tile, pillar.middle))
            .expect("a link has tiles");
        let beside = end
            .neighbours()
            .into_iter()
            .find(|next| place.node_at(*next) == Some(Node::Pillar(index)))
            .expect("a link touches its pillar");
        let middle = tiles[tiles.len() / 2];
        let Some((_, her)) = dream.stand_in() else {
            return self.go(beside);
        };
        let left = dream.grid().path(her, middle).map_or(0, |way| way.len());
        let reached = Fx::from_int(KNOCK_WARNING_TICKS as i32) * STAND_IN_CM_PER_TICK;
        let near = Fx::from_int(left as i32 * dream.grid().tile_cm()) <= reached;
        let ready = dream.player_tile() == beside;
        if ready && near {
            return vec![Command::Use];
        }
        self.go(beside)
    }

    fn slip_past(&mut self) -> Vec<Command> {
        let dream = self.dream();
        let first = self.first_bell();
        let hunted = dream.stand_in().is_some() && !dream.beast_fell();
        let none_rung = dream.bells().all(|bell| !bell.rung);
        if self.plan.rings_first && hunted && none_rung {
            return self.ring(first);
        }
        if let Some(bell) = self.fleeing {
            let rung = dream
                .bells()
                .any(|state| state.pillar == bell && state.rung);
            if !rung {
                return self.ring(bell);
            }
            self.fleeing = None;
        }
        let dream = self.dream();
        let crank = dream.place().crank();
        if let Some((state, her)) = dream.stand_in()
            && hunted
        {
            let distances = dream.grid().walking_distances(crank);
            let away = dream.grid().distance_in(&distances, her);
            let near = away.is_some_and(|away| away <= self.plan.leaves_at_tiles);
            let turns_left = GATE_TICKS - dream.gate().wound + TO_THE_DAYLIGHT_TICKS;
            let in_time = away.is_some_and(|away| away * HER_TICKS_PER_TILE > turns_left);
            let coming = state.errand == Errand::Crank
                || self.plan.leaves_while_she_listens && state.errand == Errand::Listening;
            if near && coming && !in_time {
                self.fleeing = self.next_bell(her);
                if let Some(bell) = self.fleeing {
                    return self.ring(bell);
                }
            }
        }
        if self.dream().player_tile() == crank {
            return self.hold(true);
        }
        self.go(crank)
    }

    fn first_bell(&self) -> usize {
        let place = self.dream().place();
        let from_the_crank = place.grid.walking_distances(place.crank());
        let mut bells: Vec<usize> = (0..place.pillars.len()).collect();
        bells.sort_by_key(|bell| {
            let away = place
                .grid
                .distance_in(&from_the_crank, place.pillars[*bell].stand);
            std::cmp::Reverse(away)
        });
        bells[self.plan.better_bells_left]
    }

    fn next_bell(&self, her: Tile) -> Option<usize> {
        let dream = self.dream();
        let safe = away_from(dream.grid(), her, dream.player_tile());
        let mine = safe.walking_distances(dream.player_tile());
        let hers = dream.grid().walking_distances(her);
        let crank = dream.place().crank();
        let back = dream.grid().walking_distances(crank);
        let mut choices: Vec<_> = dream
            .bells()
            .filter(|bell| !bell.rung)
            .filter_map(|bell| {
                let stand = dream.place().pillars[bell.pillar].stand;
                let walk = safe.distance_in(&mine, stand)?;
                let chase = dream.grid().distance_in(&hers, stand)?;
                let home = past_her(dream.grid(), her, stand, stand, crank);
                let hers = (chase + dream.grid().distance_in(&back, stand)?) * HER_TICKS_PER_TILE;
                let way = home.as_ref().map_or(walk, |way| way.len() as u32);
                let mine = (walk + way) * MY_TICKS_PER_TILE;
                let gained = i64::from(hers) - i64::from(mine);
                (chase * 4 > walk * 3 + 16).then_some((home.is_some(), gained, bell.pillar))
            })
            .collect();
        choices.sort_unstable();
        choices
            .iter()
            .rev()
            .nth(self.plan.better_bells_left)
            .or(choices.last())
            .map(|(_, _, pillar)| *pillar)
    }

    pub fn ring(&mut self, index: usize) -> Vec<Command> {
        let stand = self.dream().place().pillars[index].stand;
        if self.dream().player_tile() == stand
            && self.dream().line() == Some(tickora_mine::dream::words::Line::RingTheBell)
        {
            return vec![Command::Use];
        }
        self.go(stand)
    }

    fn hold(&mut self, on: bool) -> Vec<Command> {
        let mut commands = vec![Command::Move {
            forward: 0,
            right: 0,
        }];
        if self.holding != on {
            self.holding = on;
            commands.push(Command::Hold(on));
        }
        commands
    }

    pub fn go(&mut self, to: Tile) -> Vec<Command> {
        let mut commands = self.hold(false);
        let from = self.dream().player_tile();
        if self.dream().grid().path(from, to).is_none() {
            self.stranded = true;
        }
        let dream = self.dream();
        let here = dream.player_tile();
        let at = dream.location(dream.player());
        let hunted = dream
            .stand_in()
            .filter(|(state, _)| !matches!(state.errand, Errand::Away | Errand::Fallen));
        let way = match hunted {
            Some((state, her)) => past_her(dream.grid(), her, state.to, here, to)
                .or_else(|| away_from(dream.grid(), her, here).path(here, to))
                .or_else(|| retreat(dream.grid(), her, here)),
            None => dream.grid().path(here, to),
        };
        let Some(way) = way else {
            return commands;
        };
        let next = way.first().copied().unwrap_or(to);
        let target = dream.grid().centre(next);
        let player: &Player = dream.get(dream.player());
        let turn = turn_towards(at, target, player.yaw);
        let on_props = |tile: Tile| {
            dream
                .place()
                .link_at(tile)
                .is_some_and(|link| dream.place().links[link].is_gangway)
        };
        let runs = !on_props(here) && !on_props(next);
        let arrived = movement::distance(at, target) < Fx::from_int(8);
        commands.push(Command::Look {
            yaw: turn.clamp(-TURN_PER_TICK, TURN_PER_TICK),
            pitch: 0,
        });
        commands.push(Command::Move {
            forward: i8::from(turn.abs() < WALKS_WITHIN && !arrived),
            right: 0,
        });
        if runs != self.running {
            self.running = runs;
            commands.push(Command::Run(runs));
        }
        commands
    }
}

fn steps(a: Tile, b: Tile) -> i32 {
    (a.row - b.row).abs() + (a.column - b.column).abs()
}

fn away_from(grid: &Grid, her: Tile, here: Tile) -> Grid {
    let shut = |tile: Tile| {
        tile != here
            && (tile.row - her.row).abs() <= KEPT_AWAY_TILES
            && (tile.column - her.column).abs() <= KEPT_AWAY_TILES
    };
    grid.closed_off(b'#', shut).expect("rock is in the legend")
}

fn past_her(grid: &Grid, her: Tile, she_goes: Tile, here: Tile, to: Tile) -> Option<Vec<Tile>> {
    let hers = grid.path(her, she_goes)?;
    let shut =
        |tile: Tile| steps(tile, here) > KEPT_AWAY_TILES && (tile == her || hers.contains(&tile));
    grid.closed_off(b'#', shut)
        .expect("rock is in the legend")
        .path(here, to)
}

fn retreat(grid: &Grid, her: Tile, here: Tile) -> Option<Vec<Tile>> {
    let hers = grid.walking_distances(her);
    let safe = away_from(grid, her, here);
    let mine = safe.walking_distances(here);
    let farthest = grid
        .tiles()
        .filter(|tile| {
            let walk = safe.distance_in(&mine, *tile);
            let chase = grid.distance_in(&hers, *tile);
            matches!((walk, chase), (Some(walk), Some(chase)) if walk < chase)
        })
        .max_by_key(|tile| grid.distance_in(&hers, *tile))?;
    safe.path(here, farthest)
}

fn turn_towards(from: Location, to: Location, yaw: i32) -> i32 {
    let (dx, dy) = ((to.x - from.x).to_f64(), (to.y - from.y).to_f64());
    let wanted = (dy.atan2(dx).to_degrees() * 100.0) as i32;
    (wanted - yaw + 18_000).rem_euclid(36_000) - 18_000
}
