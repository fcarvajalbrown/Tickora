mod bait;
mod dig;
mod navigate;
mod plan;
mod playtest;
mod roster;
mod senses;
mod shore;
mod tally;
mod trial;

use std::collections::BTreeSet;

use tickora_audio::component::PlaySound;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mine::grid::{GENERATOR, LIFT};
use tickora_mine::{
    Command, Generator, Grid, Mine, Mode, Monster, Outcome, Player, Start, Tile, Tools,
};

pub use playtest::{diary, fingerprint, kit_of, play};
pub use roster::{Persona, ROSTER, careful, careless};
use senses::Senses;
pub use senses::{REACTION_TICKS, Threat};
use tally::{Moment, Tally};
use trial::Trial;

pub const LIMIT: u64 = 36_000;
const DRY_LIMIT: u64 = 3 * LIMIT;
const DIARY_EVERY_TICKS: u64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tool {
    Wind,
    Run,
    Crank,
    Cans,
    Pickaxe,
    Props,
    Lumps,
}

impl Tool {
    pub const ALL: [Tool; 7] = [
        Tool::Wind,
        Tool::Run,
        Tool::Crank,
        Tool::Cans,
        Tool::Pickaxe,
        Tool::Props,
        Tool::Lumps,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Wind => "wind",
            Tool::Run => "run",
            Tool::Crank => "crank",
            Tool::Cans => "cans",
            Tool::Pickaxe => "pickaxe",
            Tool::Props => "props",
            Tool::Lumps => "lumps",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nerve {
    Careless,
    Careful,
    Hurried,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kit {
    pub forbidden: BTreeSet<Tool>,
    pub placed: Tools,
}

impl Default for Kit {
    fn default() -> Kit {
        Kit {
            forbidden: BTreeSet::new(),
            placed: Tools::ALL,
        }
    }
}

pub struct Bot {
    pub runner: Runner<Mine>,
    pub log: InputLog<Command>,
    pub seed: u64,
    pub start: Start,
    pub heard: Vec<(u64, u32)>,
    pub closest_cm: f64,
    pub nerve: Nerve,
    pub patience: u64,
    pub forbidden: BTreeSet<Tool>,
    yaw: i32,
    run: bool,
    by_the_chalk: bool,
    prop_trips: u32,
    dig_trips: u32,
    coal_trip_tiles: u32,
    next_lure: u64,
    quiet_until: u64,
    senses: Option<Senses>,
    tally: Tally,
    diary: Option<Vec<String>>,
    trial: Option<Trial>,
}

impl Bot {
    pub fn new(seed: u64) -> Self {
        Bot::starting(seed, Start::Underground)
    }

    pub fn starting(seed: u64, start: Start) -> Self {
        Bot::supplied(seed, start, Tools::ALL)
    }

    pub fn supplied(seed: u64, start: Start, tools: Tools) -> Self {
        let mine = Mine::supplied(seed, start, tools);
        let yaw = mine.get::<Player>(mine.player()).yaw.rem_euclid(36_000);
        Bot {
            runner: Runner::new(mine, seed),
            log: InputLog::new(),
            seed,
            start,
            heard: Vec::new(),
            closest_cm: f64::MAX,
            nerve: Nerve::Careful,
            patience: LIMIT,
            forbidden: BTreeSet::new(),
            yaw,
            run: false,
            by_the_chalk: false,
            prop_trips: 0,
            dig_trips: 0,
            coal_trip_tiles: bait::ON_THE_WAY_TILES,
            next_lure: 0,
            quiet_until: 0,
            senses: None,
            tally: Tally::default(),
            diary: None,
            trial: None,
        }
    }

    pub fn mine(&self) -> &Mine {
        self.runner.sim()
    }

    pub fn grid(&self) -> &Grid {
        ground(self.mine())
    }

    pub fn tick(&self) -> u64 {
        self.runner.tick()
    }

    pub fn playing(&self) -> bool {
        self.mine().outcome() == Outcome::Playing && self.tick() < self.deadline()
    }

    pub fn deadline(&self) -> u64 {
        self.tally
            .dry_at
            .map_or(self.patience, |dry| dry + DRY_LIMIT)
    }

    pub fn press(&mut self, command: Command) {
        self.log.push(self.tick(), command);
    }

    pub fn wait(&mut self, ticks: u64) {
        for _ in 0..ticks {
            if !self.playing() {
                return;
            }
            let tick = self.tick();
            self.runner.step(&self.log);
            let mine = self.runner.sim();
            for (_, play) in mine.world().query::<PlaySound>() {
                self.heard.push((tick, play.sound.0));
            }
            let (a, b) = (mine.location(mine.player()), mine.location(mine.monster()));
            let apart = (a.x - b.x).to_f64().hypot((a.y - b.y).to_f64());
            self.closest_cm = self.closest_cm.min(apart);
            self.tally.note(tick, mine, &self.forbidden);
            self.tally.follow_the_watches(tick, mine, apart);
            if let Some(senses) = &mut self.senses {
                senses.perceive(tick, mine);
            }
            if self.diary.is_some() && self.tick().is_multiple_of(DIARY_EVERY_TICKS) {
                self.write_diary();
            }
        }
    }

    fn write_diary(&mut self) {
        let show = |tile: Tile| format!("{},{}", tile.row, tile.column);
        let mine = self.mine();
        let at = mine.location(mine.monster());
        let believed = self.threat().map_or("nothing".to_string(), |threat| {
            format!("{} at {}", threat.mode.name(), show(threat.tile))
        });
        let line = format!(
            "{:>5} s  player {:<6} {}{}{} cans {} fuel {:<5} monster {:<6} {:<12} believed {believed}",
            self.tick() / DIARY_EVERY_TICKS,
            show(self.tile()),
            if self.run { "running " } else { "" },
            if mine.lamp_shining() { "lamp " } else { "" },
            if mine.lamps_powered() {
                "power"
            } else {
                "dark"
            },
            self.player().cans,
            self.generator().fuel,
            show(self.grid().tile_at(at.x, at.y)),
            mode(self).name(),
        );
        self.diary.get_or_insert_default().push(line);
    }

    fn watch(&mut self, moment: &'static Moment) {
        let mine = self.runner.sim();
        let (a, b) = (mine.location(mine.player()), mine.location(mine.monster()));
        let apart = (a.x - b.x).to_f64().hypot((a.y - b.y).to_f64());
        self.tally.watch(moment, self.tick(), apart);
    }

    pub fn tile(&self) -> Tile {
        let at = self.mine().location(self.mine().player());
        self.grid().tile_at(at.x, at.y)
    }

    pub fn step_to(&mut self, next: Tile) {
        let here = self.tile();
        let yaw = match (next.row - here.row, next.column - here.column) {
            (-1, 0) => 0,
            (0, 1) => 9_000,
            (1, 0) => 18_000,
            _ => 27_000,
        };
        if yaw != self.yaw {
            self.press(Command::Look {
                yaw: yaw - self.yaw,
                pitch: 0,
            });
            self.yaw = yaw;
        }
        self.press(Command::Move {
            forward: 1,
            right: 0,
        });
        self.wait(if self.run { 40 } else { 75 });
    }

    pub fn facing_yaw(&self) -> i32 {
        self.yaw
    }

    pub fn halt(&mut self) {
        self.press(Command::Move {
            forward: 0,
            right: 0,
        });
    }

    pub fn set_run(&mut self, on: bool) {
        let on = on && !self.forbidden.contains(&Tool::Run);
        self.run = on;
        self.press(Command::Run(on));
    }

    pub fn follow(&mut self, to: Tile) {
        let path = self
            .grid()
            .path(self.tile(), to)
            .expect("the tile is reachable");
        for next in path {
            if !self.playing() {
                return;
            }
            self.step_to(next);
        }
        self.halt();
    }

    pub fn player(&self) -> Player {
        *self.mine().get(self.mine().player())
    }

    pub fn generator(&self) -> Generator {
        *self.mine().get(self.mine().generator())
    }

    pub fn use_it(&mut self) {
        self.press(Command::Use);
        self.wait(1);
    }

    pub fn starts(&self, from: u64, to: u64, sound: &str) -> usize {
        let id = tickora_mine::sounds::sound_bank()
            .id(sound)
            .expect("a mine sound");
        self.heard
            .iter()
            .filter(|(tick, heard)| (from..to).contains(tick) && *heard == id.0)
            .count()
    }

    pub fn first(&self, sound: &str) -> Option<u64> {
        let id = tickora_mine::sounds::sound_bank()
            .id(sound)
            .expect("a mine sound");
        self.heard
            .iter()
            .find(|(_, heard)| *heard == id.0)
            .map(|(tick, _)| *tick)
    }
}

pub fn ground(mine: &Mine) -> &Grid {
    if mine.on_surface() {
        mine.grid()
    } else {
        mine.hunting_ground()
    }
}

pub fn mode(bot: &Bot) -> Mode {
    bot.mine().get::<Monster>(bot.mine().monster()).mode
}

pub fn cage(bot: &Bot) -> Tile {
    bot.mine().grid().marked(LIFT)[0]
}

pub fn landing(bot: &Bot) -> Tile {
    let grid = bot.mine().grid();
    cage(bot)
        .neighbours()
        .into_iter()
        .find(|tile| !grid.blocks_walking(*tile))
        .expect("the lift has a landing")
}

fn engine(grid: &Grid) -> Tile {
    grid.marked(GENERATOR)[0]
}
