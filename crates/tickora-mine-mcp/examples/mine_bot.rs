use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use tickora_audio::component::PlaySound;
use tickora_audio::wav;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mine::component::Collapse;
use tickora_mine::grid::{DOOR, HAND_LAMPS, LIFT};
use tickora_mine::power::Action;
use tickora_mine::{
    Command, FIRST_BELL_TICKS, FuelCan, GIVE_WAY_TICKS, Generator, Grid, LAST_WARNING_TICKS, Lamp,
    Mine, Mode, Monster, Outcome, Player, SETTLE_WARNING_TICKS, Start, Tile, monster, power,
    sounds,
};
use tickora_mine_mcp::to_json;

const LIMIT: u64 = 36_000;
const CAGE_TICKS: u32 = power::HOIST_TUNING.travel_ticks;
const BELL_TICKS: u32 = 121;
const ALARM_TILES: u32 = 7;
const CALM_TILES: u32 = 11;
const LEAVE_TILES: u32 = 10;
const HEED_TILES: u32 = 18;

struct Bot {
    runner: Runner<Mine>,
    log: InputLog<Command>,
    seed: u64,
    start: Start,
    yaw: i32,
    run: bool,
    heard: Vec<(u64, u32)>,
    closest_cm: f64,
    careful: bool,
}

impl Bot {
    fn new(seed: u64) -> Self {
        Bot::starting(seed, Start::Underground)
    }

    fn starting(seed: u64, start: Start) -> Self {
        let mine = Mine::starting(seed, start);
        let yaw = mine.get::<Player>(mine.player()).yaw.rem_euclid(36_000);
        Bot {
            runner: Runner::new(mine, seed),
            log: InputLog::new(),
            seed,
            start,
            yaw,
            run: false,
            heard: Vec::new(),
            closest_cm: f64::MAX,
            careful: true,
        }
    }

    fn mine(&self) -> &Mine {
        self.runner.sim()
    }

    fn grid(&self) -> &Grid {
        ground(self.mine())
    }

    fn tick(&self) -> u64 {
        self.runner.tick()
    }

    fn playing(&self) -> bool {
        self.mine().outcome() == Outcome::Playing && self.tick() < LIMIT
    }

    fn press(&mut self, command: Command) {
        self.log.push(self.tick(), command);
    }

    fn wait(&mut self, ticks: u64) {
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
        }
    }

    fn tile(&self) -> Tile {
        let at = self.mine().location(self.mine().player());
        self.grid().tile_at(at.x, at.y)
    }

    fn monster_tile(&self) -> Tile {
        let at = self.mine().location(self.mine().monster());
        self.grid().tile_at(at.x, at.y)
    }

    fn step_to(&mut self, next: Tile) {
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

    fn halt(&mut self) {
        self.press(Command::Move {
            forward: 0,
            right: 0,
        });
    }

    fn set_run(&mut self, on: bool) {
        self.run = on;
        self.press(Command::Run(on));
    }

    fn follow(&mut self, to: Tile) {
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

    fn exposed(&self) -> Vec<Tile> {
        let mine = self.mine();
        let grid = ground(mine);
        let from = mine.location(mine.monster());
        let watcher: &Monster = mine.get(mine.monster());
        grid.tiles()
            .filter(|tile| !grid.blocks_walking(*tile))
            .filter(|tile| {
                let at = grid.centre(*tile);
                let lamp = mine.lamp_shining();
                let lit = lamp || mine.lamps_powered() && power::is_lit(grid, &at);
                let quarry = monster::Quarry {
                    entity: mine.player(),
                    at,
                    lit,
                };
                monster::sees(grid, watcher, from, quarry)
            })
            .collect()
    }

    fn player(&self) -> Player {
        *self.mine().get(self.mine().player())
    }

    fn generator(&self) -> Generator {
        *self.mine().get(self.mine().generator())
    }

    fn hunted(&self) -> bool {
        mode(self) == Mode::Hunt
    }

    fn gap(&self, tile: Tile) -> u32 {
        let grid = self.grid();
        let distances = grid.walking_distances(self.monster_tile());
        grid.distance_in(&distances, tile).unwrap_or(u32::MAX)
    }

    fn use_it(&mut self) {
        self.press(Command::Use);
        self.wait(1);
    }

    fn lamp(&mut self, on: bool) {
        if self.mine().get::<Lamp>(self.mine().player()).on != on {
            self.press(Command::Lamp);
            self.wait(1);
        }
    }

    fn wind(&mut self) {
        self.halt();
        self.press(Command::Wind(true));
        while self.playing() {
            let (charge, full) = self.mine().lamp_charge();
            if charge >= full - 1 || self.careful && self.gap(self.tile()) <= ALARM_TILES {
                break;
            }
            self.wait(10);
        }
        self.press(Command::Wind(false));
        self.wait(1);
    }

    fn tend_lamp(&mut self) {
        if self.careful {
            let safe = !self.hunted() && self.gap(self.tile()) > CALM_TILES;
            self.lamp(safe && !self.mine().lamps_powered());
        } else {
            self.lamp(true);
        }
        let (charge, full) = self.mine().lamp_charge();
        if self.mine().lamp_shining() && charge < full / 2 || charge == 0 {
            self.wind();
        }
    }

    fn advance_one(&mut self, to: Tile) {
        let grid = self.grid().clone();
        let here = self.tile();
        if !self.careful {
            match grid.next_step(here, to) {
                Some(next) => self.step_to(next),
                None => {
                    self.halt();
                    self.wait(30);
                }
            }
            return;
        }
        let exposed = self.exposed();
        if self.hunted() {
            self.flee(&exposed);
            return;
        }
        if self.run {
            self.set_run(false);
        }
        let next = [(8, true), (6, true), (4, true), (3, true), (2, true)]
            .into_iter()
            .find_map(|(clearance, hidden)| {
                let seen: &[Tile] = if hidden { &exposed } else { &[] };
                self.safe_step(here, to, clearance, seen)
            });
        match (next, self.retreat(&exposed)) {
            (Some(next), _) => self.step_to(next),
            (None, Some(away)) if self.gap(here) <= ALARM_TILES => self.step_to(away),
            _ => {
                self.halt();
                self.wait(30);
            }
        }
    }

    fn flee(&mut self, exposed: &[Tile]) {
        let grid = self.grid().clone();
        let here = self.tile();
        let from_monster = grid.walking_distances(self.monster_tile());
        let monster_gap = |tile: Tile| grid.distance_in(&from_monster, tile).unwrap_or(u32::MAX);
        let ahead = |tile: Tile| {
            let steps =
                grid.walking_distances_through(tile, |next| next == here || monster_gap(next) > 2);
            grid.distance_in(&steps, here)
                .filter(|steps| monster_gap(tile) > *steps + 3)
        };
        let from_lift = grid.walking_distances(landing(self));
        let shelter = grid
            .tiles()
            .filter(|tile| !grid.blocks_walking(*tile) && !grid.is_dead_end(*tile))
            .filter_map(|tile| ahead(tile).map(|steps| (tile, steps)))
            .max_by_key(|(tile, steps)| {
                let away = grid
                    .distance_in(&from_lift, *tile)
                    .unwrap_or(0)
                    .min(HEED_TILES);
                let score = i64::from(monster_gap(*tile).min(HEED_TILES)) + i64::from(away) * 2
                    - i64::from(*steps) / 2;
                (!exposed.contains(tile), score)
            })
            .map(|(tile, _)| tile);
        let next = match shelter {
            Some(tile) => {
                grid.next_step_through(here, tile, |next| next == here || monster_gap(next) > 2)
            }
            None => self.retreat(exposed),
        };
        match next {
            Some(next) if next != here => {
                let urgent = self.hunted() || self.gap(here) <= ALARM_TILES;
                if self.run != urgent {
                    self.set_run(urgent);
                }
                self.step_to(next);
            }
            _ => {
                self.halt();
                self.wait(30);
            }
        }
    }

    fn safe_step(&self, from: Tile, to: Tile, clearance: u32, seen: &[Tile]) -> Option<Tile> {
        let grid = self.grid();
        let from_monster = grid.walking_distances(self.monster_tile());
        let safe = |tile: Tile| {
            !seen.contains(&tile)
                && grid
                    .distance_in(&from_monster, tile)
                    .is_none_or(|d| d >= clearance)
        };
        grid.next_step_through(from, to, |tile| tile == from || safe(tile))
            .filter(|next| safe(*next))
    }

    fn retreat(&self, exposed: &[Tile]) -> Option<Tile> {
        let grid = self.grid();
        let here = self.tile();
        here.neighbours()
            .into_iter()
            .filter(|t| !grid.blocks_walking(*t) && self.gap(*t) > self.gap(here))
            .max_by_key(|t| (!exposed.contains(t), self.gap(*t)))
    }

    fn go(&mut self, to: Tile) {
        while self.playing() && self.tile() != to {
            self.tend_lamp();
            self.advance_one(to);
        }
        self.halt();
    }

    fn nearest_can(&self) -> Option<Tile> {
        let mine = self.mine();
        let grid = ground(mine);
        mine.world()
            .query::<FuelCan>()
            .into_iter()
            .map(|(entity, _)| {
                let at = mine.location(entity);
                grid.tile_at(at.x, at.y)
            })
            .filter_map(|tile| grid.path(self.tile(), tile).map(|path| (path.len(), tile)))
            .min()
            .map(|(_, tile)| tile)
    }

    fn beside(&self, cell: u8) -> Tile {
        let grid = self.grid();
        let target = grid.find(cell)[0];
        target
            .neighbours()
            .into_iter()
            .filter(|tile| !grid.blocks_walking(*tile))
            .filter_map(|tile| grid.path(self.tile(), tile).map(|path| (path.len(), tile)))
            .min()
            .map(|(_, tile)| tile)
            .expect("the generator can be reached")
    }

    fn fetch(&mut self, cans: u32) {
        while self.playing() && self.player().cans < cans {
            let Some(can) = self.nearest_can() else {
                return;
            };
            self.go(can);
            if self.playing() {
                self.use_it();
            }
        }
    }

    fn feed(&mut self) {
        let engine = self.beside(b'G');
        self.go(engine);
        while self.playing() && self.mine().prompt() == Some(Action::Pour.prompt()) {
            self.use_it();
        }
        if self.playing() && !self.mine().lamps_powered() && self.generator().fuel > 0 {
            self.use_it();
        }
    }

    fn coming(&self) -> bool {
        self.hunted()
            || mode(self) == Mode::Investigate && self.gap(self.tile()) <= HEED_TILES
            || self.gap(self.tile()) <= LEAVE_TILES
    }

    fn hide(&mut self) {
        let lift = landing(self);
        while self.playing() && (self.coming() || self.gap(lift) <= LEAVE_TILES) {
            self.flee(&self.exposed());
        }
        if self.run {
            self.set_run(false);
        }
        self.halt();
    }

    fn ride(&mut self) {
        let to = landing(self);
        self.go(to);
        while self.playing() && (self.mine().lamps_powered() || self.mine().cage_is_here()) {
            if self.careful && self.coming() {
                self.hide();
                return;
            }
            if self.tile() != to {
                return;
            }
            if self.mine().cage_is_here() {
                self.step_to(cage(self));
                continue;
            }
            if !self.mine().hoist().called {
                self.use_it();
            }
            if !self.careful {
                self.tend_lamp();
            }
            self.wait(10);
        }
    }

    fn escape(&mut self) {
        while self.playing() {
            if self.mine().cage_is_here() {
                self.ride();
                continue;
            }
            let (done, needed) = self.mine().cage_fraction();
            let ringing = if self.mine().hoist().called {
                0
            } else {
                BELL_TICKS
            };
            let walk = self
                .grid()
                .path(self.tile(), landing(self))
                .map_or(0, |path| path.len() as u32);
            let pace = if self.careful { 75 } else { 40 };
            let wanted = needed - done + ringing + (walk + 1) * pace;
            let held = self.generator().fuel + self.player().cans * power::CAN_FUEL;
            if held < wanted && self.nearest_can().is_some() {
                let short = (wanted - held).div_ceil(power::CAN_FUEL);
                self.fetch(self.player().cans + short.min(2));
                continue;
            }
            if self.player().cans > 0 && self.generator().fuel <= power::MAX_FUEL - power::CAN_FUEL
                || !self.mine().lamps_powered()
            {
                if self.generator().fuel == 0 && self.player().cans == 0 {
                    return;
                }
                self.feed();
                continue;
            }
            self.ride();
        }
        self.halt();
    }

    fn starts(&self, from: u64, to: u64, sound: &str) -> usize {
        let id = sounds::sound_bank().id(sound).expect("a mine sound");
        self.heard
            .iter()
            .filter(|(tick, heard)| (from..to).contains(tick) && *heard == id.0)
            .count()
    }

    fn first(&self, sound: &str) -> Option<u64> {
        let id = sounds::sound_bank().id(sound).expect("a mine sound");
        self.heard
            .iter()
            .find(|(_, heard)| *heard == id.0)
            .map(|(tick, _)| *tick)
    }

    fn batches(&self, run_to: u64) -> Vec<Value> {
        let mut batches: Vec<(u64, Vec<Value>)> = Vec::new();
        for event in self.log.events().iter().filter(|e| e.tick < run_to) {
            match batches.last_mut() {
                Some((at, inputs)) if *at == event.tick => inputs.push(to_json(event.input)),
                _ => batches.push((event.tick, vec![to_json(event.input)])),
            }
        }
        batches
            .into_iter()
            .map(|(at, inputs)| json!({ "at": at, "inputs": inputs }))
            .collect()
    }

    fn write(&self, file: &str, name: &str, expect: Vec<Value>) {
        self.write_until(self.tick(), file, name, expect);
    }

    fn write_until(&self, run_to: u64, file: &str, name: &str, expect: Vec<Value>) {
        let line = |value: &Value| format!("    {value}");
        let block = |values: &[Value]| values.iter().map(line).collect::<Vec<_>>().join(",\n");
        let start = json!(self.start.name());
        let text = format!(
            "{{\n  \"name\": {},\n  \"host\": \"mine\",\n  \"seed\": {},\n  \"start\": {start},\n  \"inputs\": [\n{}\n  ],\n  \"run_to\": {run_to},\n  \"expect\": [\n{}\n  ]\n}}\n",
            json!(name),
            self.seed,
            block(&self.batches(run_to)),
            block(&expect),
        );
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scenarios")
            .join(file);
        fs::write(&path, text).expect("the scenarios folder is writable");
        println!("wrote {file}: seed {}, {run_to} ticks", self.seed);
    }
}

fn ground(mine: &Mine) -> &Grid {
    if mine.on_surface() {
        mine.grid()
    } else {
        mine.hunting_ground()
    }
}

fn cage(bot: &Bot) -> Tile {
    bot.mine().grid().marked(LIFT)[0]
}

fn landing(bot: &Bot) -> Tile {
    let grid = bot.mine().grid();
    cage(bot)
        .neighbours()
        .into_iter()
        .find(|tile| !grid.blocks_walking(*tile))
        .expect("the lift has a landing")
}

fn straight(seed: u64) -> Bot {
    let mut bot = Bot::new(seed);
    bot.set_run(true);
    bot.follow(landing(&bot));
    bot.use_it();
    bot.wait(u64::from(power::HOIST_TUNING.travel_ticks) * 2);
    bot.step_to(cage(&bot));
    bot
}

fn careless(seed: u64) -> Bot {
    let mut bot = Bot::new(seed);
    bot.careful = false;
    bot.set_run(true);
    bot.escape();
    bot
}

fn careful(seed: u64) -> Bot {
    let mut bot = Bot::new(seed);
    bot.escape();
    bot
}

fn balance(seeds: u64) {
    for (name, policy) in [
        ("straight to the lift, no can", straight as fn(u64) -> Bot),
        ("careless, running with the lamp on", careless),
        ("careful, knows where the monster is", careful),
    ] {
        let mut escaped = 0_u32;
        let mut caught = 0_u32;
        let mut crushed = 0_u32;
        let mut hunted = 0;
        let mut ticks = 0;
        let mut close = 0_u32;
        let mut heard = 0_u32;
        for seed in 0..seeds {
            let bot = policy(seed);
            hunted += u32::from(bot.first(sounds::MONSTER_ALERT).is_some());
            close += u32::from(bot.closest_cm < 1_500.0);
            heard += u32::from(bot.first(sounds::MONSTER_GROWL).is_some());
            match bot.mine().outcome() {
                Outcome::Escaped => {
                    escaped += 1;
                    ticks += bot.tick();
                }
                Outcome::Caught => caught += 1,
                Outcome::Crushed => crushed += 1,
                Outcome::Playing | Outcome::ShutOut => {}
            }
        }
        let mean = ticks.checked_div(u64::from(escaped)).unwrap_or(0) / 60;
        println!(
            "{name}: {escaped} escaped, {caught} caught, {crushed} crushed, {} neither, {hunted} hunted, {close} within 15 m, {heard} heard, of {seeds}; mean escape {mean} s",
            seeds - u64::from(escaped) - u64::from(caught) - u64::from(crushed)
        );
    }
}

fn field(at: u64, index: u32, field: &str, value: Value) -> Value {
    json!({ "at": at, "entity": { "index": index, "generation": 0 }, "field": field, "value": { "eq": value } })
}

fn heard(from: u64, to: u64, sound: &str, starts: usize) -> Value {
    json!({ "at": to, "audio": [from, to], "sound": sound, "starts": { "eq": starts } })
}

fn frame(at: u64, golden: &str) -> Value {
    json!({
        "at": at,
        "screenshot": format!("goldens/mine/{golden}"),
        "viewport": "perspective",
        "width": 640,
        "height": 360,
        "tolerance": "low"
    })
}

fn write_win() {
    let bot = (0..)
        .map(careful)
        .find(|bot| {
            bot.mine().outcome() == Outcome::Escaped
                && bot.first(sounds::MONSTER_GROWL).is_some()
                && bot.closest_cm < 1_500.0
                && bot.tick() < 12_000
        })
        .expect("some seed is winnable");
    let end = bot.tick();
    let bell = bot.first(sounds::BELL).expect("the player rang");
    println!("win: closest the monster came {:.0} cm", bot.closest_cm);
    bot.write(
        "mine-win.json",
        "mine: the player fuels the generator, rings for the cage, waits for it and steps in",
        vec![
            field(0, 0, "player.outcome", json!("playing")),
            field(bell, 3, "hoist.called", json!(false)),
            field(bell + 1, 3, "hoist.called", json!(true)),
            heard(bell, bell + 121, sounds::BELL, 4),
            field(end - 1, 0, "player.outcome", json!("playing")),
            field(end, 3, "hoist.travelled", json!(CAGE_TICKS)),
            field(end, 0, "player.outcome", json!("escaped")),
            heard(end - 60, end, sounds::ESCAPED, 1),
            heard(end - 60, end, sounds::CAUGHT, 0),
        ],
    );
    let shots = [1, end / 5, end * 2 / 5, end * 7 / 10, end - 38];
    bot.write_until(
        end - 37,
        "mine-look.json",
        "mine: what the player sees on the way out",
        shots
            .into_iter()
            .enumerate()
            .map(|(index, at)| frame(at, &format!("walk-{index}")))
            .collect(),
    );
}

struct Descent {
    bot: Bot,
    at_the_door: u64,
    at_the_lamps: u64,
    at_the_vault: u64,
}

fn descend(seed: u64) -> Descent {
    let mut bot = Bot::starting(seed, Start::Surface);
    let grid = bot.mine().grid().clone();
    let door = grid.marked(DOOR)[0];
    let lamps = grid.marked(HAND_LAMPS)[0];
    let vault = grid.way_down().expect("the mine has a way down");
    let before_the_door = Tile::new(door.row, door.column + 1);
    bot.follow(before_the_door);
    let at_the_door = bot.tick();
    bot.wait(60);
    bot.follow(lamps);
    let at_the_lamps = bot.tick();
    bot.use_it();
    bot.follow(vault);
    let at_the_vault = bot.tick();
    Descent {
        bot,
        at_the_door,
        at_the_lamps,
        at_the_vault,
    }
}

fn write_surface_win() {
    let Descent {
        bot,
        at_the_door,
        at_the_lamps,
        at_the_vault,
    } = (0..200)
        .map(|seed| {
            let mut descent = descend(seed);
            descent.bot.escape();
            descent
        })
        .find(|descent| descent.bot.mine().outcome() == Outcome::Escaped)
        .expect("some seed is winnable from the surface");
    let end = bot.tick();
    let door = bot
        .mine()
        .door_entity()
        .expect("the mine has a door")
        .index();
    let arch = bot.mine().grid().arch().expect("the mine has an arch");
    let roofs = roof_over(&bot, arch);
    bot.write(
        "mine-surface-win.json",
        "mine: from the lamp room the player takes a lamp, walks down the stair, the way in falls behind them and they ride the lift out",
        vec![
            field(0, 0, "lamp.held", json!(false)),
            field(0, door, "door.open", json!(false)),
            field(at_the_door + 30, door, "door.open", json!(false)),
            field(at_the_lamps, 0, "lamp.held", json!(false)),
            field(at_the_lamps + 1, 0, "lamp.held", json!(true)),
            field(at_the_lamps + 1, door, "door.open", json!(true)),
            heard(at_the_lamps, at_the_lamps + 3, sounds::CREAK, 1),
            field(at_the_lamps + 1, 0, "player.descended", json!(false)),
            field(
                at_the_lamps + 1,
                2,
                "generator.fuel",
                json!(power::START_FUEL),
            ),
            field(at_the_vault, 0, "player.descended", json!(true)),
            field(end - 1, 0, "player.outcome", json!("playing")),
            field(end, 3, "hoist.travelled", json!(CAGE_TICKS)),
            field(at_the_vault + 60, roofs, "collapse.stage", json!("fallen")),
            field(end, 0, "player.outcome", json!("escaped")),
        ],
    );
}

fn write_lose() {
    let bot = (0..)
        .map(careless)
        .find(|bot| bot.mine().outcome() == Outcome::Caught && bot.tick() < 6_000)
        .expect("some seed catches a runner");
    let end = bot.tick();
    let alert = bot.first(sounds::MONSTER_ALERT).expect("a hunt started");
    bot.write_until(
        end - 14,
        "mine-look-monster.json",
        "mine: the monster just before it catches the player",
        vec![frame(end - 15, "monster")],
    );
    let beats = bot.starts(end - 30, end, sounds::HEARTBEAT);
    assert!(beats > 0, "the hunt is heard in the player's chest");
    let mut bot = bot;
    bot.log.push(end, Command::Restart);
    bot.runner.step(&bot.log);
    bot.write(
        "mine-lose.json",
        "mine: running about with the lamp lit, the player is caught, and restart gives a new attempt",
        vec![
            field(alert + 1, 1, "monster.mode", json!("hunt")),
            field(end, 0, "player.outcome", json!("caught")),
            heard(alert, alert + 1, sounds::MONSTER_ALERT, 1),
            heard(end - 30, end, sounds::CAUGHT, 1),
            heard(end - 30, end, sounds::HEARTBEAT, beats),
            field(end + 1, 0, "player.outcome", json!("playing")),
            field(end + 1, 0, "player.forward", json!(0)),
            field(end + 1, 0, "player.run", json!(false)),
        ],
    );
}

const WEAK: Tile = Tile { row: 12, column: 2 };

fn roof_over(bot: &Bot, tile: Tile) -> u32 {
    let roofs = bot.mine().world().query::<Collapse>();
    let (entity, _) = roofs
        .into_iter()
        .find(|(_, roof)| roof.tile == tile)
        .expect("a roof can fall there");
    entity.index()
}

fn under_the_roof(seed: u64, run: bool, stop: bool) -> (Bot, u64) {
    let mut bot = Bot::new(seed);
    let near = Tile::new(WEAK.row + 1, WEAK.column);
    bot.follow(near);
    if run {
        bot.set_run(true);
    }
    let reached = bot.tick();
    bot.step_to(WEAK);
    if stop {
        bot.halt();
        bot.wait(120);
    } else {
        bot.follow(Tile::new(10, 2));
        bot.wait(60);
    }
    (bot, reached)
}

fn write_roof() {
    let quiet = |bot: &Bot| bot.starts(0, LIMIT, sounds::MONSTER_ALERT) == 0;
    let (seed, roof) = (0..400)
        .find_map(|seed| {
            let (dead, _) = under_the_roof(seed, true, true);
            let (alive, _) = under_the_roof(seed, false, false);
            let calm = dead.mine().outcome() == Outcome::Crushed
                && alive.playing()
                && quiet(&dead)
                && quiet(&alive);
            calm.then(|| (seed, roof_over(&dead, WEAK)))
        })
        .expect("some seed leaves the player alone with the roof");
    let (dead, reached) = under_the_roof(seed, true, true);
    let end = dead.tick();
    let crack = dead.first(sounds::ROOF_CRACK).expect("the roof cracked");
    dead.write(
        "mine-weak-roof.json",
        "mine: the player runs under a cracked roof and stops, it cracks, and it falls on them",
        vec![
            field(reached, roof, "collapse.stage", json!("standing")),
            field(crack + 1, roof, "collapse.stage", json!("cracking")),
            heard(crack, crack + 1, sounds::ROOF_CRACK, 1),
            field(end - 1, 0, "player.outcome", json!("playing")),
            field(end, 0, "player.outcome", json!("crushed")),
            field(end, roof, "collapse.stage", json!("fallen")),
            heard(end - 1, end, sounds::ROOF_FALL, 1),
        ],
    );
    let (alive, reached) = under_the_roof(seed, false, false);
    let end = alive.tick();
    let groans = alive.starts(reached, end, sounds::ROOF_GROAN);
    assert!(groans > 0, "the roof groans over a walker");
    alive.write(
        "mine-weak-roof-walk.json",
        "mine: the same roof and seed at a walk, and it only groans",
        vec![
            field(end, roof, "collapse.stage", json!("standing")),
            field(end, 0, "player.outcome", json!("playing")),
            heard(reached, end, sounds::ROOF_GROAN, groans),
            heard(reached, end, sounds::ROOF_CRACK, 0),
        ],
    );
}

fn write_shut_out() {
    let mut bot = Bot::starting(1, Start::Surface);
    bot.wait(u64::from(GIVE_WAY_TICKS + LAST_WARNING_TICKS) + 10);
    assert_eq!(bot.mine().outcome(), Outcome::ShutOut);
    let end = bot.tick();
    let (first, second) = (u64::from(FIRST_BELL_TICKS), u64::from(SETTLE_WARNING_TICKS));
    bot.write(
        "mine-shut-out.json",
        "mine: a player who never leaves the lamp room is called twice, warned, and shut out",
        vec![
            heard(first, first + 121, sounds::SHIFT_BELL, 4),
            heard(second, second + 1, sounds::ENTRANCE_CRACK, 1),
            heard(second, second + 301, sounds::SHIFT_BELL, 4),
            heard(
                u64::from(GIVE_WAY_TICKS),
                u64::from(GIVE_WAY_TICKS) + 1,
                sounds::ENTRANCE_CRACK,
                1,
            ),
            field(end - 1, 0, "player.outcome", json!("playing")),
            field(end, 0, "player.outcome", json!("shut_out")),
        ],
    );
}

fn pace(seed: u64, run: bool, before: u64) -> Bot {
    let mut bot = Bot::new(seed);
    bot.wait(before);
    bot.set_run(run);
    let east = Tile::new(20, 7);
    let west = Tile::new(20, 3);
    for _ in 0..2 {
        if bot.playing() {
            bot.follow(east);
            bot.follow(west);
        }
    }
    bot
}

fn mode(bot: &Bot) -> Mode {
    bot.mine().get::<Monster>(bot.mine().monster()).mode
}

fn write_noise() {
    let (seed, before) = (0..400)
        .flat_map(|seed| [600, 900, 1_200, 1_800].map(|before| (seed, before)))
        .find(|&(seed, before)| {
            let quiet = pace(seed, false, before);
            let loud = pace(seed, true, before);
            let mut early = Bot::new(seed);
            early.wait(before);
            mode(&early) == Mode::Patrol
                && quiet.playing()
                && quiet.starts(0, LIMIT, sounds::MONSTER_ALERT) == 0
                && mode(&quiet) == Mode::Patrol
                && loud.playing()
                && loud.starts(0, LIMIT, sounds::MONSTER_ALERT) == 0
                && mode(&loud) == Mode::Investigate
                && quiet.starts(0, LIMIT, sounds::MONSTER_GROWL) == 0
                && loud.starts(before, LIMIT, sounds::MONSTER_GROWL) == 1
        })
        .expect("some seed tells running from walking");
    for (run, file, name, wanted) in [
        (
            true,
            "mine-noise.json",
            "mine: running up and down the first gallery draws the monster to investigate",
            "investigate",
        ),
        (
            false,
            "mine-noise-quiet.json",
            "mine: the same seed and route at a walk leaves the monster on patrol",
            "patrol",
        ),
    ] {
        let bot = pace(seed, run, before);
        let end = bot.tick();
        let growl = bot
            .first(sounds::MONSTER_GROWL)
            .map_or((end - 300, end), |at| (at, at + 1));
        let steps = if run {
            sounds::STEP_RUN
        } else {
            sounds::STEP_WALK
        };
        bot.write(
            file,
            name,
            vec![
                field(before, 1, "monster.mode", json!("patrol")),
                field(end, 1, "monster.mode", json!(wanted)),
                field(end, 0, "player.outcome", json!("playing")),
                heard(end - 300, end, steps, bot.starts(end - 300, end, steps)),
                heard(end - 300, end, sounds::MONSTER_ALERT, 0),
                heard(growl.0, growl.1, sounds::MONSTER_GROWL, usize::from(run)),
            ],
        );
    }
}

fn sighting(seed: u64, stand: Tile) -> Option<u64> {
    let mut bot = Bot::new(seed);
    bot.follow(stand);
    let arrived = bot.tick();
    while bot.playing() && bot.tick() < 3_000 {
        let mine = bot.mine();
        let at = mine.location(mine.player());
        let from = mine.location(mine.monster());
        let watcher: &Monster = mine.get(mine.monster());
        let quarry = |lit| monster::Quarry {
            entity: mine.player(),
            at,
            lit,
        };
        let apart = (at.x - from.x).to_f64().hypot((at.y - from.y).to_f64());
        if bot.tick() > arrived
            && apart > 900.0
            && watcher.mode == Mode::Patrol
            && !mine.player_lit()
            && monster::sees(ground(mine), watcher, from, quarry(true))
        {
            return Some(bot.tick());
        }
        bot.wait(1);
    }
    None
}

fn stand_and_look(seed: u64, stand: Tile, at: u64, lamp: bool) -> Bot {
    let mut bot = Bot::new(seed);
    bot.follow(stand);
    bot.wait(at - bot.tick());
    if lamp {
        bot.press(Command::Lamp);
    }
    bot.wait(2);
    bot
}

fn write_light() {
    let stands = [Tile::new(20, 7), Tile::new(19, 7), Tile::new(20, 3)];
    let (seed, stand, at) = (0..400)
        .flat_map(|seed| stands.map(|stand| (seed, stand)))
        .find_map(|(seed, stand)| {
            let at = sighting(seed, stand)?;
            let lit = stand_and_look(seed, stand, at, true);
            let dark = stand_and_look(seed, stand, at, false);
            (lit.playing()
                && mode(&lit) == Mode::Hunt
                && dark.playing()
                && mode(&dark) == Mode::Patrol)
                .then_some((seed, stand, at))
        })
        .expect("some seed shows the player to the monster");
    for (lamp, file, name) in [
        (
            true,
            "mine-light.json",
            "mine: the monster sees a player who lights the lamp down its gallery",
        ),
        (
            false,
            "mine-light-dark.json",
            "mine: the same place and tick in the dark, and the monster does not see the player",
        ),
    ] {
        let bot = stand_and_look(seed, stand, at, lamp);
        let end = bot.tick();
        bot.write(
            file,
            name,
            vec![
                field(at, 1, "monster.sees_player", json!(false)),
                field(at + 1, 0, "lamp.on", json!(lamp)),
                field(at + 1, 1, "monster.sees_player", json!(lamp)),
                field(
                    at + 1,
                    1,
                    "monster.mode",
                    json!(if lamp { "hunt" } else { "patrol" }),
                ),
                heard(at, end, sounds::MONSTER_ALERT, usize::from(lamp)),
            ],
        );
    }
}

fn refuel(seed: u64) -> (Bot, [u64; 3]) {
    let mut bot = Bot::new(seed);
    let can = bot.nearest_can().expect("the mine has fuel cans");
    bot.follow(can);
    let picked = bot.tick();
    bot.use_it();
    let beside = bot.beside(b'G');
    bot.follow(beside);
    let dry = u64::from(power::START_FUEL);
    bot.wait((dry + 120).saturating_sub(bot.tick()));
    let poured = bot.tick();
    bot.press(Command::Use);
    bot.wait(60);
    (bot, [picked, dry, poured])
}

fn write_fuel() {
    let (bot, [picked, dry, poured]) = (0..2_000)
        .map(refuel)
        .find(|(bot, _)| bot.playing() && bot.generator().running && bot.player().cans == 0)
        .expect("some seed lets the player refuel");
    let end = bot.tick();
    let sputters = bot.starts(dry - 60, dry, sounds::SPUTTER);
    assert!(sputters > 0, "a dying generator sputters");
    bot.write(
        "mine-fuel.json",
        "mine: the generator runs dry after 20 s, a carried can starts it again and the lamps with it",
        vec![
            field(picked + 1, 0, "player.cans", json!(1)),
            field(dry - 1, 2, "generator.running", json!(true)),
            field(dry - 1, 2, "generator.fuel", json!(1)),
            field(dry, 2, "generator.running", json!(false)),
            field(dry, 2, "generator.fuel", json!(0)),
            heard(dry - 60, dry, sounds::SPUTTER, sputters),
            heard(dry - 60, dry, sounds::GENERATOR_STOP, 1),
            field(poured + 1, 2, "generator.running", json!(true)),
            field(poured + 1, 2, "generator.fuel", json!(power::CAN_FUEL - 1)),
            field(poured + 1, 0, "player.cans", json!(0)),
            heard(picked, picked + 3, sounds::CAN_PICKUP, 1),
            heard(poured, poured + 3, sounds::CAN_POUR, 1),
            heard(poured, poured + 3, sounds::GENERATOR_START, 1),
            heard(poured, poured + 3, sounds::GENERATOR_LOOP, 1),
            field(end, 0, "player.outcome", json!("playing")),
        ],
    );
}

fn render(bot: &Bot, to: u64) -> (Vec<[i32; 2]>, u32) {
    let mut runner = Runner::new(Mine::starting(bot.seed, bot.start), bot.seed);
    let mut mixer = sounds::mixer();
    let mut frames = Vec::new();
    let mut clipped = 0;
    for _ in 0..to {
        runner.step(&bot.log);
        let block = sounds::render(&mut mixer, runner.sim());
        clipped += block.summary.clipped;
        frames.extend(block.frames);
    }
    (frames, clipped)
}

fn waiting(seed: u64, before: u64, policy: impl Fn(&mut Bot)) -> Bot {
    let mut bot = Bot::new(seed);
    bot.wait(before);
    policy(&mut bot);
    bot
}

fn listen(folder: &Path) {
    let lost = (0..400)
        .map(|seed| {
            waiting(seed, 1_500, |bot| {
                bot.careful = false;
                bot.set_run(true);
                bot.escape();
            })
        })
        .filter(|bot| bot.mine().outcome() == Outcome::Caught)
        .max_by_key(|bot| {
            [
                sounds::MONSTER_GROWL,
                sounds::HEARTBEAT,
                sounds::BREATH,
                sounds::MONSTER_ALERT,
            ]
            .into_iter()
            .filter(|sound| bot.first(sound).is_some())
            .count()
        })
        .expect("some seed catches a runner");
    let won = (0..400)
        .map(|seed| waiting(seed, 600, Bot::escape))
        .find(|bot| bot.mine().outcome() == Outcome::Escaped && bot.closest_cm < 1_500.0)
        .expect("some seed is winnable");
    fs::create_dir_all(folder).expect("the listening folder can be made");
    for (name, bot) in [("mine-lost.wav", lost), ("mine-won.wav", won)] {
        let ticks = bot.tick() + 240;
        let (frames, clipped) = render(&bot, ticks);
        let peak = frames
            .iter()
            .flatten()
            .map(|sample| sample.unsigned_abs())
            .max()
            .unwrap_or(0);
        let bytes = wav::encode(48_000, &frames).expect("the run fits in a WAV");
        fs::write(folder.join(name), bytes).expect("the listening folder is writable");
        println!(
            "wrote {name}: seed {}, {} s, {:?}, peak {:.1} dBFS, {clipped} clipped",
            bot.seed,
            ticks / 60,
            bot.mine().outcome(),
            20.0 * (f64::from(peak) / f64::from(1 << 23)).log10(),
        );
        let heard: Vec<String> = sounds::LOOPS
            .into_iter()
            .chain(sounds::ONE_SHOTS)
            .map(|sound| (sound, bot.starts(0, ticks, sound)))
            .filter(|(_, starts)| *starts > 0)
            .map(|(sound, starts)| format!("{sound} {starts}"))
            .collect();
        println!("  one-shots: {}", heard.join(", "));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("scenarios") => {
            let writers: [(&str, fn()); 8] = [
                ("win", write_win),
                ("surface", write_surface_win),
                ("lose", write_lose),
                ("noise", write_noise),
                ("light", write_light),
                ("fuel", write_fuel),
                ("roof", write_roof),
                ("shut-out", write_shut_out),
            ];
            for (name, write) in writers {
                if args.len() == 1 || args[1..].iter().any(|wanted| wanted == name) {
                    write();
                }
            }
        }
        Some("balance") => balance(
            args.get(1)
                .and_then(|seeds| seeds.parse().ok())
                .unwrap_or(200),
        ),
        Some("listen") => listen(Path::new(
            args.get(1).map_or("target/listen", String::as_str),
        )),
        _ => eprintln!(
            "usage: mine_bot scenarios [win|surface|lose|noise|light|fuel|roof|shut-out ...] | balance [seeds] | listen [folder]"
        ),
    }
}
