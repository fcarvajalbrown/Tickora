use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use tickora_audio::component::PlaySound;
use tickora_audio::wav;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mcp::mine::to_json;
use tickora_mine::{
    Command, Generator, Grid, Mine, Mode, Monster, Outcome, Player, SPUTTER_FUEL_TICKS, Tile,
    monster, power, sounds,
};

const LIMIT: u64 = 36_000;

struct Bot {
    runner: Runner<Mine>,
    log: InputLog<Command>,
    seed: u64,
    yaw: i32,
    run: bool,
    heard: Vec<(u64, u32)>,
    closest_cm: f64,
}

impl Bot {
    fn new(seed: u64) -> Self {
        Bot {
            runner: Runner::new(Mine::new(seed), seed),
            log: InputLog::new(),
            seed,
            yaw: 0,
            run: false,
            heard: Vec::new(),
            closest_cm: f64::MAX,
        }
    }

    fn mine(&self) -> &Mine {
        self.runner.sim()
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
        self.mine().grid().tile_at(at.x, at.y)
    }

    fn monster_tile(&self) -> Tile {
        let at = self.mine().location(self.mine().monster());
        self.mine().grid().tile_at(at.x, at.y)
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
            .mine()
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
        let grid = mine.grid();
        let from = mine.location(mine.monster());
        let watcher: &Monster = mine.get(mine.monster());
        grid.tiles()
            .filter(|tile| !grid.blocks_walking(*tile))
            .filter(|tile| {
                let at = grid.centre(*tile);
                let lit = mine.lamps_powered() && power::is_lit(grid, &at);
                let quarry = monster::Quarry {
                    entity: mine.player(),
                    at,
                    lit,
                };
                monster::sees(grid, watcher, from, quarry)
            })
            .collect()
    }

    fn sneak(&mut self, to: Tile) {
        while self.playing() && self.tile() != to {
            let grid = self.mine().grid().clone();
            let here = self.tile();
            let from_monster = grid.walking_distances(self.monster_tile());
            let exposed = self.exposed();
            let next = [(8, true), (6, true), (4, true), (3, true), (2, true)]
                .into_iter()
                .find_map(|(clearance, hidden)| {
                    let seen: &[Tile] = if hidden { &exposed } else { &[] };
                    safe_step(&grid, here, to, &from_monster, clearance, seen)
                });
            let gap = |tile: Tile| grid.distance_in(&from_monster, tile).unwrap_or(0);
            let away = here
                .neighbours()
                .into_iter()
                .filter(|t| !grid.blocks_walking(*t) && gap(*t) > gap(here))
                .max_by_key(|t| (!exposed.contains(t), gap(*t)));
            match (next, away) {
                (Some(next), _) => self.step_to(next),
                (None, Some(away)) if gap(here) <= 6 => self.step_to(away),
                _ => {
                    self.halt();
                    self.wait(30);
                }
            }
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
        let text = format!(
            "{{\n  \"name\": {},\n  \"host\": \"mine\",\n  \"seed\": {},\n  \"inputs\": [\n{}\n  ],\n  \"run_to\": {run_to},\n  \"expect\": [\n{}\n  ]\n}}\n",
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

fn safe_step(
    grid: &Grid,
    from: Tile,
    to: Tile,
    from_monster: &[Option<u32>],
    clearance: u32,
    seen: &[Tile],
) -> Option<Tile> {
    let mut rows: Vec<String> = (0..grid.rows())
        .map(|row| {
            (0..grid.columns())
                .map(|column| grid.cell(Tile::new(row, column)) as char)
                .collect()
        })
        .collect();
    for tile in grid.tiles() {
        let close = grid
            .distance_in(from_monster, tile)
            .is_some_and(|d| d < clearance)
            || seen.contains(&tile);
        let landmark = b"SLGM".contains(&grid.cell(tile));
        if close && !landmark && tile != from {
            rows[tile.row as usize].replace_range(tile.column as usize..=tile.column as usize, "#");
        }
    }
    let masked = Grid::parse(&rows.join("\n")).ok()?;
    let next = masked.next_step(from, to)?;
    let safe = !seen.contains(&next)
        && grid
            .distance_in(from_monster, next)
            .is_none_or(|d| d >= clearance);
    safe.then_some(next)
}

fn lift(bot: &Bot) -> Tile {
    bot.mine().grid().find(b'L')[0]
}

fn straight(seed: u64, run: bool) -> Bot {
    let mut bot = Bot::new(seed);
    bot.set_run(run);
    bot.follow(lift(&bot));
    bot
}

fn careful(seed: u64) -> Bot {
    let mut bot = Bot::new(seed);
    bot.sneak(lift(&bot));
    bot
}

fn balance(seeds: u64) {
    for (name, policy) in [
        (
            "straight run",
            (|seed| straight(seed, true)) as fn(u64) -> Bot,
        ),
        ("straight walk", |seed| straight(seed, false)),
        ("careful, knows where the monster is", careful),
    ] {
        let mut escaped = 0;
        let mut caught = 0;
        let mut ticks = 0;
        for seed in 0..seeds {
            let bot = policy(seed);
            match bot.mine().outcome() {
                Outcome::Escaped => {
                    escaped += 1;
                    ticks += bot.tick();
                }
                Outcome::Caught => caught += 1,
                Outcome::Playing => {}
            }
        }
        let mean = ticks.checked_div(escaped).unwrap_or(0) / 60;
        println!(
            "{name}: {escaped} escaped, {caught} caught, {} neither, of {seeds}; mean escape {mean} s",
            seeds - escaped - caught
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
                && bot.closest_cm < 1_500.0
                && bot.tick() < 5_000
        })
        .expect("some seed is winnable");
    let end = bot.tick();
    println!("win: closest the monster came {:.0} cm", bot.closest_cm);
    bot.write(
        "mine-win.json",
        "mine: keeping clear of the monster, the player walks from the start to the lift",
        vec![
            field(0, 0, "player.outcome", json!("playing")),
            field(end - 1, 0, "player.outcome", json!("playing")),
            field(end, 0, "player.outcome", json!("escaped")),
            heard(end - 60, end, sounds::ESCAPED, 1),
            heard(end - 60, end, sounds::CAUGHT, 0),
        ],
    );
    let shots = [1, 700, 1_400, 3_150, end - 38];
    bot.write_until(
        end - 37,
        "mine-look.json",
        "mine: what the player sees on the way to the lift",
        shots
            .into_iter()
            .enumerate()
            .map(|(index, at)| frame(at, &format!("walk-{index}")))
            .collect(),
    );
}

fn write_lose() {
    let bot = (0..)
        .map(|seed| straight(seed, true))
        .find(|bot| bot.mine().outcome() == Outcome::Caught)
        .expect("some seed catches a runner");
    let end = bot.tick();
    let alert = bot.first(sounds::MONSTER_ALERT).expect("a hunt started");
    bot.write_until(
        end - 14,
        "mine-look-monster.json",
        "mine: the monster just before it catches the player",
        vec![frame(end - 15, "monster")],
    );
    let beats = bot.starts(alert, end, sounds::HEARTBEAT);
    assert!(beats > 0, "the hunt is heard in the player's chest");
    let mut bot = bot;
    bot.log.push(end, Command::Restart);
    bot.runner.step(&bot.log);
    bot.write(
        "mine-lose.json",
        "mine: running straight for the lift, the player is caught, and restart gives a new attempt",
        vec![
            field(alert + 1, 1, "monster.mode", json!("hunt")),
            field(end, 0, "player.outcome", json!("caught")),
            heard(alert, alert + 1, sounds::MONSTER_ALERT, 1),
            heard(end - 30, end, sounds::CAUGHT, 1),
            heard(alert, end, sounds::HEARTBEAT, beats),
            field(end + 1, 0, "player.outcome", json!("playing")),
            field(end + 1, 0, "player.forward", json!(0)),
            field(end + 1, 0, "player.run", json!(false)),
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
                heard(before, end, sounds::MONSTER_GROWL, usize::from(run)),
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
            && monster::sees(mine.grid(), watcher, from, quarry(true))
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
    let grid = bot.mine().grid().clone();
    let can = grid
        .find(b'F')
        .into_iter()
        .min_by_key(|can| grid.path(bot.tile(), *can).map_or(usize::MAX, |p| p.len()))
        .expect("the mine has fuel cans");
    let engine = grid.find(b'G')[0];
    let beside = engine
        .neighbours()
        .into_iter()
        .filter(|tile| !grid.blocks_walking(*tile))
        .min_by_key(|tile| grid.path(can, *tile).map_or(usize::MAX, |p| p.len()))
        .expect("the generator can be reached");
    bot.follow(can);
    let picked = bot.tick();
    bot.press(Command::Use);
    bot.wait(1);
    bot.follow(beside);
    let facing = bot.tile();
    let lean = match (engine.row - facing.row, engine.column - facing.column) {
        (-1, 0) => 0,
        (0, 1) => 9_000,
        (1, 0) => 18_000,
        _ => 27_000,
    };
    bot.press(Command::Look {
        yaw: lean - bot.yaw,
        pitch: 0,
    });
    bot.press(Command::Move {
        forward: 1,
        right: 0,
    });
    bot.wait(20);
    bot.halt();
    let dry = 3_600;
    bot.wait(dry + 120 - bot.tick().min(dry + 120));
    let poured = bot.tick();
    bot.press(Command::Use);
    bot.wait(60);
    (bot, [picked, dry, poured])
}

fn write_fuel() {
    let (bot, [picked, dry, poured]) = (0..2_000)
        .map(refuel)
        .find(|(bot, _)| {
            let generator: &Generator = bot.mine().get(bot.mine().generator());
            let player: &Player = bot.mine().get(bot.mine().player());
            bot.playing() && generator.running && player.cans == 0
        })
        .expect("some seed lets the player refuel");
    let end = bot.tick();
    let sputtering = dry - u64::from(SPUTTER_FUEL_TICKS) - 1;
    let sputters = bot.starts(sputtering, dry, sounds::SPUTTER);
    assert!(sputters > 0, "a dying generator sputters");
    bot.write(
        "mine-fuel.json",
        "mine: the generator runs dry after 60 s, a carried can starts it again and the lamps with it",
        vec![
            field(picked + 1, 0, "player.cans", json!(1)),
            field(dry - 1, 2, "generator.running", json!(true)),
            field(dry - 1, 2, "generator.fuel", json!(1)),
            field(dry, 2, "generator.running", json!(false)),
            field(dry, 2, "generator.fuel", json!(0)),
            heard(0, sputtering, sounds::SPUTTER, 0),
            heard(sputtering, dry, sounds::SPUTTER, sputters),
            heard(dry - 2, dry, sounds::GENERATOR_STOP, 1),
            field(poured + 1, 2, "generator.running", json!(true)),
            field(poured + 1, 2, "generator.fuel", json!(2_699)),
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
    let mut runner = Runner::new(Mine::new(bot.seed), bot.seed);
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
                bot.press(Command::Lamp);
                bot.set_run(true);
                bot.follow(lift(bot));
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
        .map(|seed| waiting(seed, 600, |bot| bot.sneak(lift(bot))))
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
            write_win();
            write_lose();
            write_noise();
            write_light();
            write_fuel();
        }
        Some("balance") => balance(
            args.get(1)
                .and_then(|seeds| seeds.parse().ok())
                .unwrap_or(200),
        ),
        Some("listen") => listen(Path::new(
            args.get(1).map_or("target/listen", String::as_str),
        )),
        _ => eprintln!("usage: mine_bot scenarios | balance [seeds] | listen [folder]"),
    }
}
