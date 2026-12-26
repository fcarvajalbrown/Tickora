use tickora_audio::component::PlaySound;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::component::Player;
use tickora_mine::dream::mare::Stage;
use tickora_mine::dream::place::{DAYLIGHT, GANGWAY, Node};
use tickora_mine::dream::words::Line;
use tickora_mine::{Command, Dream, Mine, Outcome, Start, Tile, movement, sounds};
use tickora_play::Grid;

use super::tally::meets;

pub const MOST_TICKS: u64 = 60 * 60 * 10;
const STREAM: u64 = 0x6561_7273;
const EARSHOT_CM: i32 = 3_600;
const REACTS_AFTER_TICKS: u64 = 15;
const ERROR_PART: i32 = 8;
const REMEMBERS_TICKS: u64 = 600;
const RUNS_BEYOND_CM: i32 = 2_200;
const FREEZES_WITHIN_CM: i32 = 650;
const FREEZES_TICKS: u64 = 90;
const FLEES_TICKS: u64 = 150;
const LEAVES_THE_CRANK_CM: i32 = 1_300;
const COMES_BACK_CM: i32 = 1_500;
const HIDES_TICKS: u64 = 700;
const SILENCE_TICKS: u64 = 420;
const WAITS_FOR_HER_TICKS: u64 = 1_500;
const SEES_IT_FALL_TICKS: u64 = 120;
const SLOWEST_KNOCK_TICKS: u32 = 50;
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
enum Voice {
    Step,
    Snort,
    Scream,
    Groan,
}

#[derive(Clone, Copy, Debug)]
struct Sound {
    tick: u64,
    voice: Voice,
    tile: Tile,
    away_cm: i32,
}

#[derive(Clone, Copy, Debug)]
struct Trap {
    pillar: usize,
    link: usize,
    since: u64,
    knocks_at: Option<u64>,
}

pub struct Dreamer {
    pub runner: Runner<Mine>,
    pub log: InputLog<Command>,
    pub seed: u64,
    pub stranded: bool,
    way: Way,
    rings_first: bool,
    rng: Rng,
    on_the_way: Vec<Sound>,
    last: Option<Sound>,
    screamed: Option<u64>,
    groaned: Option<u64>,
    trap: Option<Trap>,
    hidden: Option<(Tile, u64)>,
    holding: bool,
    running: bool,
}

impl Dreamer {
    pub fn new(seed: u64) -> Self {
        let way = if Rng::new(seed, STREAM).below(2) == 0 {
            Way::Drop
        } else {
            Way::Slip
        };
        Dreamer::set_on(seed, way)
    }

    pub fn set_on(seed: u64, way: Way) -> Self {
        Dreamer::in_the(Mine::starting(seed, Start::Dream), seed, way)
    }

    pub fn in_the(mine: Mine, seed: u64, way: Way) -> Self {
        let mut rng = Rng::new(seed, STREAM + 1);
        Dreamer {
            runner: Runner::new(mine, seed),
            log: InputLog::new(),
            seed,
            stranded: false,
            way,
            rings_first: rng.below(2) == 0,
            rng,
            on_the_way: Vec::new(),
            last: None,
            screamed: None,
            groaned: None,
            trap: None,
            hidden: None,
            holding: false,
            running: false,
        }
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

    pub(super) fn goes_on_to_meet_the_mare(
        seed: u64,
        runner: Runner<Mine>,
        log: InputLog<Command>,
    ) -> bool {
        let mut dreamer = Dreamer {
            runner,
            log,
            ..Dreamer::new(seed)
        };
        while dreamer.runner.sim().dream().is_none() {
            dreamer.runner.step(&dreamer.log);
        }
        let until = dreamer.runner.tick() + MOST_TICKS;
        while dreamer.dream().outcome() == Outcome::Playing && dreamer.runner.tick() < until {
            dreamer.step();
            if dreamer.meets_the_mare() {
                return true;
            }
        }
        false
    }

    fn meets_the_mare(&self) -> bool {
        let dream = self.dream();
        let (Some(mare), Some(at)) = (dream.mare(), dream.mare_location()) else {
            return false;
        };
        let player = dream.location(dream.player());
        mare.stage == Stage::Awake && meets(dream.grid(), mare.hunts(), player, at)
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
        self.listen();
    }

    fn here(&self) -> Tile {
        self.dream().player_tile()
    }

    fn listen(&mut self) {
        let now = self.runner.tick();
        let ears = self.dream().location(self.dream().player());
        let bank = sounds::sound_bank();
        let voices = [
            (sounds::MARE_STEP, Voice::Step),
            (sounds::MARE_SNORT, Voice::Snort),
            (sounds::MARE_SCREAM, Voice::Scream),
            (sounds::GANGWAY_GROAN, Voice::Groan),
        ]
        .map(|(name, voice)| (bank.id(name).expect("a mine sound"), voice));
        let on_planks = self.dream().grid().has_mark(self.here(), GANGWAY);
        let played: Vec<(Voice, Location)> = self
            .dream()
            .world()
            .query::<PlaySound>()
            .into_iter()
            .filter_map(|(_, played)| {
                let (_, voice) = voices.iter().find(|(id, _)| *id == played.sound)?;
                (*voice != Voice::Groan || !on_planks).then_some((*voice, played.location))
            })
            .collect();
        for (voice, at) in played {
            let away = movement::distance(ears, at);
            if away > Fx::from_int(EARSHOT_CM) {
                continue;
            }
            let away_cm = away.to_f64() as i32;
            let blur = away_cm / ERROR_PART;
            let mut off = || Fx::from_int(self.rng.below(2 * blur as u32 + 1) as i32 - blur);
            let (x, y) = (at.x + off(), at.y + off());
            let guess = self.dream().grid().tile_at(x, y);
            self.on_the_way.push(Sound {
                tick: now + REACTS_AFTER_TICKS,
                voice,
                tile: self.nearest_ground(guess),
                away_cm,
            });
        }
        let known: Vec<Sound> = self
            .on_the_way
            .iter()
            .copied()
            .filter(|sound| sound.tick <= now)
            .collect();
        self.on_the_way.retain(|sound| sound.tick > now);
        for sound in known {
            self.last = Some(sound);
            match sound.voice {
                Voice::Scream => self.screamed = Some(now),
                Voice::Groan => self.groaned = Some(now),
                Voice::Step | Voice::Snort => {}
            }
        }
    }

    fn nearest_ground(&self, guess: Tile) -> Tile {
        self.dream()
            .grid()
            .tiles()
            .filter(|tile| !self.dream().grid().blocks_walking(*tile))
            .min_by_key(|tile| steps(*tile, guess))
            .expect("the dream has ground")
    }

    fn since(&self, then: Option<u64>) -> u64 {
        then.map_or(u64::MAX, |then| self.runner.tick().saturating_sub(then))
    }

    fn silence(&self) -> u64 {
        self.since(self.last.map(|sound| sound.tick))
    }

    fn her(&self) -> Option<Tile> {
        self.last
            .filter(|_| self.silence() < REMEMBERS_TICKS)
            .map(|sound| sound.tile)
    }

    fn away_cm(&self) -> i32 {
        self.last
            .filter(|_| self.silence() < REMEMBERS_TICKS)
            .map_or(i32::MAX, |sound| sound.away_cm)
    }

    fn decide(&mut self) -> Vec<Command> {
        if self.dream().is_arriving() {
            return Vec::new();
        }
        if self.dream().gate_is_open() {
            let out = self.dream().grid().marked(DAYLIGHT)[0];
            return self.go(out);
        }
        if self.dream().beast_fell() {
            return self.crank();
        }
        if self.last.is_some() && self.dream().lamp().on {
            return vec![Command::Lamp];
        }
        if self.since(self.screamed) < FLEES_TICKS {
            return self.steal_away();
        }
        if self.dream().gate().wound == 0 && self.way == Way::Slip && self.rings_first {
            let first = self.dream().place().farthest_bell();
            if let Some(bell) = first.filter(|_| self.dream().bells().all(|bell| !bell.rung)) {
                return self.ring(bell);
            }
        }
        match self.way {
            Way::Drop => self.lay_the_trap(),
            Way::Slip => self.slip_past(),
        }
    }

    fn lay_the_trap(&mut self) -> Vec<Command> {
        let now = self.runner.tick();
        let Some(mut trap) = self.trap.or_else(|| self.choose_a_trap()) else {
            self.way = Way::Slip;
            return self.hold(false);
        };
        self.trap = Some(trap);
        let place = self.dream().place();
        let pillar = place.pillars[trap.pillar];
        let rung = self
            .dream()
            .bells()
            .any(|bell| bell.pillar == trap.pillar && bell.rung);
        if !rung {
            trap.since = now;
            self.trap = Some(trap);
            self.groaned = None;
            return self.ring(trap.pillar);
        }
        let end = *place.links[trap.link]
            .tiles
            .iter()
            .min_by_key(|tile| steps(**tile, pillar.middle))
            .expect("a link has tiles");
        let beside = end
            .neighbours()
            .into_iter()
            .find(|next| place.node_at(*next) == Some(Node::Pillar(trap.pillar)))
            .expect("a link touches its pillar");
        if let Some(knocks_at) = trap.knocks_at {
            if now >= knocks_at && self.dream().line() == Some(Line::KnockThePropOut) {
                return vec![Command::Use];
            }
            if now > knocks_at + SEES_IT_FALL_TICKS {
                self.way = Way::Slip;
            }
            return self.hold(false);
        }
        if self.groaned.is_some_and(|tick| tick > trap.since) {
            let slow = u64::from(self.rng.below(SLOWEST_KNOCK_TICKS));
            trap.knocks_at = Some(now + 1 + slow);
            self.trap = Some(trap);
        }
        if now > trap.since + WAITS_FOR_HER_TICKS {
            self.way = Way::Slip;
        }
        if self.dream().line() == Some(Line::KnockThePropOut) {
            return self.watch(end);
        }
        self.go(beside)
    }

    pub fn watch(&mut self, tile: Tile) -> Vec<Command> {
        let mut commands = self.hold(false);
        let dream = self.dream();
        let at = dream.location(dream.player());
        let player: &Player = dream.get(dream.player());
        let turn = turn_towards(at, dream.grid().centre(tile), player.yaw);
        commands.push(Command::Look {
            yaw: turn.clamp(-TURN_PER_TICK, TURN_PER_TICK),
            pitch: 0,
        });
        commands
    }

    fn choose_a_trap(&self) -> Option<Trap> {
        let dream = self.dream();
        let place = dream.place();
        let from = self.her().unwrap_or_else(|| place.lair());
        let mine = dream.grid().walking_distances(self.here());
        let propped = |link: usize| {
            dream
                .gangways()
                .any(|gangway| gangway.link == link && gangway.fall.is_propped())
        };
        dream
            .bells()
            .filter(|bell| !bell.rung)
            .filter_map(|bell| {
                let stand = place.pillars[bell.pillar].stand;
                let way = dream.grid().path(from, stand)?;
                let link = way.iter().rev().find_map(|tile| place.link_at(*tile))?;
                let walk = dream.grid().distance_in(&mine, stand)?;
                propped(link).then_some((walk, bell.pillar, link))
            })
            .min()
            .map(|(_, pillar, link)| Trap {
                pillar,
                link,
                since: self.runner.tick(),
                knocks_at: None,
            })
    }

    fn slip_past(&mut self) -> Vec<Command> {
        let crank = self.dream().place().crank();
        let from_the_crank = self.her().map_or(i32::MAX, |her| {
            steps(her, crank) * self.dream().grid().tile_cm()
        });
        if let Some((place, since)) = self.hidden {
            let gone = from_the_crank > COMES_BACK_CM && self.silence() < REMEMBERS_TICKS;
            let quiet = self.silence() > SILENCE_TICKS;
            let waited = self.since(Some(since));
            if waited > FREEZES_TICKS && (gone || quiet || waited > HIDES_TICKS) {
                self.hidden = None;
            } else if self.here() == place {
                return self.hold(false);
            } else {
                return self.walk_to(place, false);
            }
        }
        let near = steps(self.here(), crank) <= 3;
        let recent = self.silence() < FREEZES_TICKS;
        if near && recent && self.away_cm() < LEAVES_THE_CRANK_CM {
            let place = self.corner_away_from_her();
            self.hidden = Some((place, self.runner.tick()));
            return self.hold(false);
        }
        self.crank()
    }

    fn corner_away_from_her(&self) -> Tile {
        let dream = self.dream();
        let crank = dream.place().crank();
        let mine = dream.grid().walking_distances(self.here());
        let her = self.her().unwrap_or(crank);
        let way = dream.grid().path(her, crank).unwrap_or_default();
        dream
            .grid()
            .tiles()
            .filter(|tile| dream.place().node_at(*tile) == Some(Node::GateLedge))
            .filter(|tile| {
                let walk = dream.grid().distance_in(&mine, *tile);
                walk.is_some_and(|walk| walk <= 9) && steps(*tile, crank) >= 5
            })
            .max_by_key(|tile| {
                let off = way.iter().map(|step| steps(*step, *tile)).min();
                off.unwrap_or(0).min(6)
            })
            .unwrap_or(crank)
    }

    fn crank(&mut self) -> Vec<Command> {
        let crank = self.dream().place().crank();
        if self.here() == crank {
            return self.hold(true);
        }
        self.go(crank)
    }

    fn steal_away(&mut self) -> Vec<Command> {
        let her = self.her().unwrap_or(self.here());
        let here = self.here();
        let away = {
            let grid = self.dream().grid();
            let mine = away_from(grid, her, here).walking_distances(here);
            grid.tiles()
                .filter(|tile| {
                    let walk = grid.distance_in(&mine, *tile);
                    walk.is_some_and(|walk| (3..=7).contains(&walk))
                })
                .max_by_key(|tile| steps(*tile, her).min(8) + steps(*tile, here).min(4))
        };
        match away {
            Some(tile) => self.walk_to(tile, false),
            None => self.hold(false),
        }
    }

    pub fn ring(&mut self, index: usize) -> Vec<Command> {
        let stand = self.dream().place().pillars[index].stand;
        if self.here() == stand && self.dream().line() == Some(Line::RingTheBell) {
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
        let escapes = self.dream().gate_is_open();
        let near = self.away_cm() < FREEZES_WITHIN_CM && self.silence() < FREEZES_TICKS;
        if near && !escapes && !self.dream().beast_fell() {
            return self.hold(false);
        }
        let far = self.away_cm() > RUNS_BEYOND_CM || self.dream().beast_fell();
        self.walk_to(to, far || escapes)
    }

    fn walk_to(&mut self, to: Tile, may_run: bool) -> Vec<Command> {
        let mut commands = self.hold(false);
        let from = self.here();
        let dream = self.dream();
        let Some(open) = dream.grid().path(from, to) else {
            self.stranded = true;
            return commands;
        };
        let around = self
            .her()
            .filter(|_| !dream.beast_fell())
            .and_then(|her| away_from(dream.grid(), her, from).path(from, to));
        let way = around.unwrap_or(open);
        let next = way.first().copied().unwrap_or(to);
        let target = dream.grid().centre(next);
        let at = dream.location(dream.player());
        let player: &Player = dream.get(dream.player());
        let turn = turn_towards(at, target, player.yaw);
        let on_props = |tile: Tile| dream.grid().has_mark(tile, GANGWAY);
        let runs = may_run && !on_props(from) && !on_props(next);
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

fn turn_towards(from: Location, to: Location, yaw: i32) -> i32 {
    let (dx, dy) = ((to.x - from.x).to_f64(), (to.y - from.y).to_f64());
    let wanted = (dy.atan2(dx).to_degrees() * 100.0) as i32;
    (wanted - yaw + 18_000).rem_euclid(36_000) - 18_000
}
