use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tickora_audio::wav;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mine::component::Collapse;
use tickora_mine::dream::place::{GANGWAY, Node};
use tickora_mine::grid::{DOOR, HAND_LAMPS};
use tickora_mine::lantern::Light;
use tickora_mine::{
    Command, Dream, FIRST_BELL_TICKS, GIVE_WAY_TICKS, KNOCK_WARNING_TICKS, LAST_WARNING_TICKS,
    Mine, Mode, Monster, Outcome, Player, SETTLE_WARNING_TICKS, Start, Tile, hide, look, monster,
    power, sounds,
};
use tickora_mine_mcp::bots::dreamer::{Dreamer, Way};
use tickora_mine_mcp::bots::{
    self, Bot, LIMIT, Nerve, Persona, careful, careless, fingerprint, ground, kit_of, mode,
};
use tickora_mine_mcp::sight::Sighting;
use tickora_mine_mcp::to_json;
use tickora_playtest::{Campaign, Job, campaign, report};
use tickora_render::{AdapterChoice, Renderer};

const CAGE_TICKS: u32 = power::HOIST_TUNING.travel_ticks;

trait Script {
    fn log(&self) -> &InputLog<Command>;
    fn seed(&self) -> u64;
    fn start(&self) -> Start;
    fn tick(&self) -> u64;

    fn batches(&self, run_to: u64) -> Vec<Value> {
        let mut batches: Vec<(u64, Vec<Value>)> = Vec::new();
        for event in self.log().events().iter().filter(|e| e.tick < run_to) {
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
        let start = json!(self.start().name());
        let text = format!(
            "{{\n  \"name\": {},\n  \"host\": \"mine\",\n  \"seed\": {},\n  \"start\": {start},\n  \"inputs\": [\n{}\n  ],\n  \"run_to\": {run_to},\n  \"expect\": [\n{}\n  ]\n}}\n",
            json!(name),
            self.seed(),
            block(&self.batches(run_to)),
            block(&expect),
        );
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scenarios")
            .join(file);
        fs::write(&path, text).expect("the scenarios folder is writable");
        println!("wrote {file}: seed {}, {run_to} ticks", self.seed());
    }
}

impl Script for Bot {
    fn log(&self) -> &InputLog<Command> {
        &self.log
    }

    fn seed(&self) -> u64 {
        self.seed
    }

    fn start(&self) -> Start {
        self.start
    }

    fn tick(&self) -> u64 {
        Bot::tick(self)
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

const FACED_FROM_CM: f64 = 700.0;
const FACED_AT_CM: f64 = 370.0;
const FACED_DOWN: i32 = -900;

fn turned_to_the_monster(bot: &Bot) -> Command {
    let mine = bot.mine();
    let (at, to) = (mine.location(mine.player()), mine.location(mine.monster()));
    let [along, across] = [(to.x - at.x).to_f64(), (to.y - at.y).to_f64()];
    let yaw = across.atan2(along).to_degrees().round() as i32 * 100;
    let facing = bot.player();
    Command::Look {
        yaw: (yaw - facing.yaw + 18_000).rem_euclid(36_000) - 18_000,
        pitch: FACED_DOWN - facing.pitch,
    }
}

fn faced(seed: u64) -> Option<(Bot, u64)> {
    let mut first = careless(seed);
    if first.mine().outcome() != Outcome::Caught || first.tick() > 6_000 {
        return None;
    }
    let events = std::mem::take(&mut first.log);
    let mut bot = Bot::new(seed);
    let mut events = events.events().iter().peekable();
    loop {
        while let Some(event) = events.next_if(|event| event.tick <= bot.tick()) {
            bot.press(event.input);
        }
        bot.wait(1);
        if !bot.playing() {
            return None;
        }
        let place = Sighting::places(bot.mine());
        if mode(&bot) == Mode::Hunt && place.in_the_open && place.apart_cm < FACED_FROM_CM {
            break;
        }
    }
    bot.halt();
    if !bot.mine().lamp_shining() {
        bot.press(Command::Lamp);
    }
    while bot.playing() && Sighting::places(bot.mine()).apart_cm > FACED_AT_CM {
        bot.press(turned_to_the_monster(&bot));
        bot.wait(1);
    }
    let seen = bot.tick();
    let shown =
        bot.playing() && bot.mine().lamp_shining() && Sighting::places(bot.mine()).is_well_placed();
    if !shown {
        return None;
    }
    let mut after = Bot::new(seed);
    after.log = bot.log.clone();
    after.wait(seen + 60);
    (after.mine().outcome() == Outcome::Caught).then_some((bot, seen))
}

fn write_monster() {
    let renderer = AdapterChoice::from_env()
        .and_then(Renderer::new)
        .expect("a graphics adapter");
    let (bot, at) = (0..2_000)
        .filter_map(faced)
        .find(|(bot, at)| {
            let mine = bot.mine();
            let scene = look::scene3(mine, *at, look::eye(mine));
            let seen = Sighting::drawn(&renderer, mine, &scene).expect("the picture is drawn");
            println!("monster: seed {} {seen:?}", bot.seed);
            seen.is_clear()
        })
        .expect("some hunted player turns and sees the monster");
    bot.write_until(
        at + 1,
        "mine-look-monster.json",
        "mine: the monster just before it catches the player, who has turned to it",
        vec![frame(at, "monster")],
    );
}

fn startled(seed: u64) -> Option<(Bot, u64)> {
    let first = careful(seed);
    let at = first.first(sounds::HIDE_SCREAM)?;
    let mut bot = Bot::new(seed);
    for event in first
        .log
        .events()
        .iter()
        .take_while(|event| event.tick < at)
    {
        bot.log.push(event.tick, event.input);
    }
    bot.wait(at + 1);
    let lit = bot.mine().lamp_shining();
    bot.wait(u64::from(hide::BURST_TICKS) + 60);
    let left_dark = lit && !bot.mine().lamp_shining();
    (left_dark && bot.playing()).then_some((bot, at))
}

fn write_hide() {
    let (bot, at) = (0..2_000)
        .find_map(startled)
        .expect("the hide startles some careful player who carries a lit lamp");
    let index = bot.mine().hide_entity().index();
    let gone = at + u64::from(hide::BURST_TICKS) + 30;
    bot.write_until(
        gone + 1,
        "mine-hide.json",
        "mine: the hide drops from the roof into the player's face, screams, puts the lamp out and leaves him alive",
        vec![
            field(at - 20, index, "hide.stage", json!("hanging")),
            frame(at - 20, "hide-hangs"),
            field(at + 1, index, "hide.stage", json!("bursting")),
            field(at + 1, 0, "lamp.on", json!(true)),
            heard(at, at + 2, sounds::HIDE_SCREAM, 1),
            frame(at + 8, "hide-bursts"),
            field(gone, index, "hide.comings", json!(1)),
            field(gone, 0, "lamp.on", json!(false)),
            field(gone, 0, "player.outcome", json!("playing")),
        ],
    );
}

impl Script for Dreamer {
    fn log(&self) -> &InputLog<Command> {
        &self.log
    }

    fn seed(&self) -> u64 {
        self.seed
    }

    fn start(&self) -> Start {
        Start::Dream
    }

    fn tick(&self) -> u64 {
        self.runner.tick()
    }
}

fn runs_onto_a_gangway(bot: &mut Dreamer) {
    let place = bot.dream().place().clone();
    let link = place
        .links
        .iter()
        .find(|link| link.is_gangway && link.ends.contains(&Node::Ledge))
        .or_else(|| place.links.iter().find(|link| link.is_gangway))
        .expect("every layout has gangways");
    let middle = link.tiles[link.tiles.len() / 2];
    while bot.dream().player_tile() != middle {
        let commands = bot.go(middle);
        bot.act(commands);
    }
    let run = vec![Command::Run(true)];
    bot.act(run);
    let still = Command::Move {
        forward: 0,
        right: 0,
    };
    bot.act(vec![Command::Run(false), still]);
    while bot.dream().outcome() == Outcome::Playing {
        bot.act(Vec::new());
    }
}

fn dream_until(bot: &mut Dreamer, done: impl Fn(&Dream) -> bool) {
    while !done(bot.dream()) {
        assert_eq!(
            bot.dream().outcome(),
            Outcome::Playing,
            "the night ended at tick {}",
            bot.tick()
        );
        bot.step();
    }
}

fn write_dream() {
    let seed = 3;
    let mut bot = Dreamer::in_the(Mine::starting(seed, Start::Dream), seed, Way::Drop);
    while bot.dream().is_arriving() {
        bot.act(Vec::new());
    }
    let opens = bot.tick();
    runs_onto_a_gangway(&mut bot);
    let falls = bot.tick();
    while bot.tick() < falls + 40 {
        bot.act(Vec::new());
    }
    bot.act(vec![Command::Restart]);
    let wakes = bot.tick();
    let ledge = Tile::new(38, 12);
    while bot.dream().player_tile() != ledge {
        let commands = bot.go(ledge);
        bot.act(commands);
    }
    let player: &Player = bot.dream().get(bot.dream().player());
    let ahead = Command::Look {
        yaw: (18_000 - player.yaw).rem_euclid(36_000) - 18_000,
        pitch: 0,
    };
    bot.act(vec![ahead]);
    let sees = bot.tick();
    dream_until(&mut bot, |dream| dream.bells().any(|bell| bell.rung));
    let rings = bot.tick();
    dream_until(&mut bot, |dream| {
        dream
            .mare_tile()
            .is_some_and(|tile| dream.grid().has_mark(tile, GANGWAY))
    });
    bot.step();
    let comes = bot.tick();
    dream_until(&mut bot, Dream::beast_fell);
    let drops = bot.tick();
    let hers = bot.dream().mare_tile().expect("she is there");
    while bot.tick() < drops + 45 {
        let commands = bot.watch(hers);
        bot.act(commands);
    }
    dream_until(&mut bot, |dream| dream.gate().wound >= 700);
    let cranks = bot.tick();
    while bot.dream().outcome() == Outcome::Playing {
        bot.step();
    }
    let out = bot.tick();
    let dream = bot.dream();
    let mare = dream.mare_entity().expect("she is there").index();
    let (player, sleep, gate) = (
        dream.player().index(),
        dream.sleep_entity().index(),
        dream.gate_entity().index(),
    );
    bot.write(
        "mine-dream.json",
        "mine: the dream after the lift. A run brings a gangway down, he wakes in the stable, rings a bell, knocks the prop out while the mare is on the gangway, cranks the gate and walks into the daylight",
        vec![
            field(opens, player, "player.outcome", json!("playing")),
            heard(0, 120, sounds::SHIFT_BELL, 1),
            frame(opens, "dream-cage"),
            field(falls, player, "player.outcome", json!("fallen")),
            frame(falls + 20, "dream-falls"),
            field(wakes, sleep, "sleep.deaths", json!(1)),
            field(wakes, player, "player.outcome", json!("playing")),
            frame(sees, "dream-chasm"),
            heard(rings - 2, rings + 1, sounds::SHIFT_BELL, 1),
            field(rings, sleep, "sleep.woken", json!(true)),
            field(comes, mare, "mare.stage", json!("awake")),
            frame(comes, "dream-mare"),
            field(drops, mare, "mare.stage", json!("fallen")),
            heard(drops - 2, drops + 1, sounds::MARE_FALLS, 1),
            frame(drops + 24, "dream-mare-falls"),
            field(cranks, gate, "gate.wound", json!(700)),
            frame(cranks, "dream-gate"),
            field(out, player, "player.outcome", json!("escaped")),
            field(out, sleep, "sleep.beast_fell", json!(true)),
        ],
    );
}

const PROP_LIES_AT: Tile = Tile { row: 13, column: 5 };
const CRACKED: Tile = Tile { row: 12, column: 2 };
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

fn stand_and_look(seed: u64, stand: Tile, at: u64, light: Option<Light>) -> Bot {
    let mut bot = Bot::new(seed);
    bot.follow(stand);
    bot.wait(at - bot.tick());
    if light == Some(Light::Glow) {
        bot.press(Command::Shutter);
    }
    if light.is_some() {
        bot.press(Command::Lamp);
    }
    bot.wait(u64::from(monster::NOTICE_TICKS) + 1);
    bot
}

fn write_light() {
    let stands = [Tile::new(20, 7), Tile::new(19, 7), Tile::new(20, 3)];
    let (seed, stand, at) = (0..400)
        .flat_map(|seed| stands.map(|stand| (seed, stand)))
        .find_map(|(seed, stand)| {
            let at = sighting(seed, stand)?;
            let lit = stand_and_look(seed, stand, at, Some(Light::Glow));
            let beam = stand_and_look(seed, stand, at, Some(Light::Beam));
            let dark = stand_and_look(seed, stand, at, None);
            (lit.playing()
                && mode(&lit) == Mode::Hunt
                && beam.playing()
                && mode(&beam) == Mode::Patrol
                && dark.playing()
                && mode(&dark) == Mode::Patrol)
                .then_some((seed, stand, at))
        })
        .expect("some seed shows the player to the monster");
    for (light, file, name) in [
        (
            Some(Light::Glow),
            "mine-light.json",
            "mine: the monster sees a player whose open lamp glows down its gallery",
        ),
        (
            Some(Light::Beam),
            "mine-light-beam.json",
            "mine: the same place and tick with the shutter closed and the beam turned away, and the monster does not see the player",
        ),
        (
            None,
            "mine-light-dark.json",
            "mine: the same place and tick in the dark, and the monster does not see the player",
        ),
    ] {
        let bot = stand_and_look(seed, stand, at, light);
        let (lamp, seen) = (light.is_some(), light == Some(Light::Glow));
        let end = bot.tick();
        let noticed = at + u64::from(monster::NOTICE_TICKS);
        bot.write(
            file,
            name,
            vec![
                field(at, 1, "monster.sees_player", json!(false)),
                field(at + 1, 0, "lamp.on", json!(lamp)),
                field(at + 1, 0, "lamp.shut", json!(!seen)),
                field(noticed - 1, 1, "monster.sees_player", json!(false)),
                field(noticed, 1, "monster.sees_player", json!(seen)),
                field(
                    noticed,
                    1,
                    "monster.mode",
                    json!(if seen { "hunt" } else { "patrol" }),
                ),
                heard(at, end, sounds::MONSTER_ALERT, usize::from(seen)),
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
    let beside = bot
        .beside_the_generator()
        .expect("the generator can be reached");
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

fn write_crank() {
    let (bot, [from, held, to], second) = (0..20_000)
        .find_map(cranked_out)
        .expect("some seed lets the player crank the cage down in two goes");
    let end = bot.tick();
    let first = (from, to);
    let kept = to - held;
    let pulls = json!(kept / u64::from(power::CRANK_TUNING.pull_ticks));
    bot.write(
        "mine-crank.json",
        "mine: with no fuel and no power the player cranks the cage down by hand, lets go, comes back and rides out",
        vec![
            field(first.0, 2, "generator.fuel", json!(0)),
            field(first.0, 2, "generator.running", json!(false)),
            field(first.0, 3, "crank.turning", json!(false)),
            field(first.0 + 1, 0, "brace.settled", json!(false)),
            field(held + 1, 0, "brace.settled", json!(true)),
            field(held, 3, "crank.turned", json!(0)),
            field(held + 1, 3, "crank.turning", json!(true)),
            field(first.1, 3, "crank.turned", json!(kept)),
            field(first.1, 3, "hoist.travelled", pulls.clone()),
            field(second, 3, "crank.turning", json!(false)),
            field(second, 3, "hoist.travelled", pulls),
            heard(held, held + 96, sounds::CRANK, 2),
            field(first.1, 1, "monster.mode", json!("investigate")),
            field(end, 3, "hoist.called", json!(false)),
            field(end, 3, "hoist.travelled", json!(CAGE_TICKS)),
            field(end, 2, "generator.fuel", json!(0)),
            field(end, 0, "player.outcome", json!("escaped")),
        ],
    );
}

fn cranked_out(seed: u64) -> Option<(Bot, [u64; 3], u64)> {
    let mut bot = Bot::new(seed);
    bot.forbidden.insert(bots::Tool::Cans);
    bot.follow(bots::landing(&bot));
    bot.wait(u64::from(power::START_FUEL).saturating_sub(bot.tick()) + 30);
    let from = bot.tick();
    bot.press(Command::Hold(true));
    while bot.playing() && !bot.mine().crank().turning {
        bot.wait(1);
    }
    let held = bot.tick() - 1;
    bot.wait(199);
    let to = bot.tick();
    let drawn = bot.playing() && mode(&bot) == Mode::Investigate;
    bot.press(Command::Hold(false));
    bot.wait(60);
    let back = bot.tick();
    if !drawn || !bot.playing() {
        return None;
    }
    bot.escape();
    (bot.mine().outcome() == Outcome::Escaped && bot.tick() < 14_000).then_some((
        bot,
        [from, held, to],
        back,
    ))
}

fn write_prop() {
    let (bot, roof, set, under) = (0..2_000)
        .find_map(shored_up)
        .expect("some seed lets the player prop a roof and run under it");
    let end = bot.tick();
    bot.write(
        "mine-prop.json",
        "mine: the player carries a prop to a cracked roof, props it, and runs under it",
        vec![
            field(set - 1, 0, "belt.prop", json!(1)),
            field(set - 1, roof, "collapse.stage", json!("standing")),
            heard(set - 1, set, sounds::PROP_SET, 1),
            field(set, 0, "belt.prop", json!(0)),
            field(under, 0, "player.run", json!(true)),
            heard(set, end, sounds::ROOF_CRACK, 0),
            field(end, roof, "collapse.stage", json!("propped")),
            field(end, 0, "player.outcome", json!("playing")),
        ],
    );
    let (bot, roof, knocked) = (0..2_000)
        .find_map(shut_behind)
        .expect("some hunted player drops a roof behind them and wins");
    let end = bot.tick();
    let fell = knocked + u64::from(KNOCK_WARNING_TICKS);
    bot.write(
        "mine-prop-drop.json",
        "mine: a hunted player knocks a prop out, the roof falls between them and the monster, and they win",
        vec![
            field(knocked, 1, "monster.mode", json!("hunt")),
            field(knocked, roof, "collapse.stage", json!("propped")),
            heard(knocked, knocked + 1, sounds::PROP_KNOCK, 1),
            field(knocked + 1, roof, "collapse.stage", json!("cracking")),
            heard(knocked, fell + 2, sounds::ROOF_FALL, 1),
            field(fell + 2, roof, "collapse.stage", json!("fallen")),
            field(end, 0, "player.outcome", json!("escaped")),
        ],
    );
}

fn shored_up(seed: u64) -> Option<(Bot, u32, u64, u64)> {
    let mut bot = Bot::new(seed);
    bot.follow(PROP_LIES_AT);
    bot.use_it();
    if !bot.playing() || !bot.mine().has_prop() {
        return None;
    }
    bot.follow(Tile::new(CRACKED.row + 1, CRACKED.column));
    bot.halt();
    bot.use_it();
    let set = bot.tick();
    let roof = roof_over(&bot, CRACKED);
    if !bot.playing() || bot.mine().has_prop() {
        return None;
    }
    bot.set_run(true);
    bot.step_to(CRACKED);
    let under = bot.tick();
    bot.step_to(Tile::new(CRACKED.row - 1, CRACKED.column));
    bot.halt();
    bot.wait(180);
    bot.playing().then_some((bot, roof, set, under))
}

fn shut_behind(seed: u64) -> Option<(Bot, u32, u64)> {
    let bot = bots::careful(seed);
    let knocked = bot.first(sounds::PROP_KNOCK)?;
    let fallen = bot
        .mine()
        .roofs()
        .find(|roof| roof.is_fallen() && Some(roof.tile) != bot.grid().arch())?;
    let once = bot.starts(0, bot.tick(), sounds::ROOF_FALL) == 1;
    let won = bot.mine().outcome() == Outcome::Escaped && bot.tick() < 14_000;
    let roof = roof_over(&bot, fallen.tile);
    (once && won).then_some((bot, roof, knocked))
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
                bot.nerve = Nerve::Careless;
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

struct Wanted {
    folder: PathBuf,
    bots: Vec<String>,
    variants: Vec<String>,
    seeds: std::ops::Range<u64>,
    threads: usize,
}

const PLAYTEST_USAGE: &str = "usage: mine_bot playtest <folder> [--bots careful,human,hurried] [--tools all,no-wind] [--seeds 2000 | --seeds 100..300] [--threads 6]";
const MOST_THREADS: usize = 6;
const WATCH_EACH: usize = 5;

fn wanted(args: &[String]) -> Result<Wanted, String> {
    let (folder, options) = args.split_first().ok_or(PLAYTEST_USAGE)?;
    let list = |text: &str| text.split(',').map(str::to_string).collect::<Vec<_>>();
    let mut wanted = Wanted {
        folder: PathBuf::from(folder),
        bots: list("careful,human,hurried"),
        variants: list("all"),
        seeds: 0..2_000,
        threads: MOST_THREADS,
    };
    for option in options.chunks(2) {
        let [name, value] = option else {
            return Err(PLAYTEST_USAGE.to_string());
        };
        let number = |text: &str| text.parse::<u64>().map_err(|_| PLAYTEST_USAGE.to_string());
        match name.as_str() {
            "--bots" => wanted.bots = list(value),
            "--tools" => wanted.variants = list(value),
            "--seeds" => {
                wanted.seeds = match value.split_once("..") {
                    Some((from, to)) => number(from)?..number(to)?,
                    None => 0..number(value)?,
                }
            }
            "--threads" => wanted.threads = (number(value)? as usize).clamp(1, MOST_THREADS),
            _ => return Err(PLAYTEST_USAGE.to_string()),
        }
    }
    if let Some(bot) = wanted.bots.iter().find(|bot| Persona::named(bot).is_none()) {
        return Err(format!("{bot} is not a bot"));
    }
    for variant in &wanted.variants {
        kit_of(variant)?;
    }
    Ok(wanted)
}

fn playtest(args: &[String]) -> Result<(), String> {
    let wanted = wanted(args)?;
    let mut jobs = Vec::new();
    for seed in wanted.seeds {
        for variant in &wanted.variants {
            for bot in &wanted.bots {
                jobs.push(Job {
                    variant: variant.clone(),
                    bot: bot.clone(),
                    seed,
                });
            }
        }
    }
    let campaign = Campaign::open(&wanted.folder, &fingerprint())?;
    let records = campaign.run(&jobs, wanted.threads, bots::play)?;
    let text = report::summary(&records)
        + &bots::fairness(&records)
        + &report::variants(&records, "all")
        + &report::examples(&records, WATCH_EACH);
    let path = wanted.folder.join("report.md");
    fs::write(&path, &text).map_err(|error| format!("{}: {error}", path.display()))?;
    println!("{text}");
    Ok(())
}

fn watch(args: &[String]) -> Result<(), String> {
    const USAGE: &str = "usage: mine_bot watch <bot> <seed> [tools]";
    let (bot, seed, tools) = match args {
        [bot, seed] => (bot, seed, "all"),
        [bot, seed, tools] => (bot, seed, tools.as_str()),
        _ => return Err(USAGE.to_string()),
    };
    kit_of(tools)?;
    Persona::named(bot).ok_or_else(|| format!("{bot} is not a bot"))?;
    let (lines, record) = bots::diary(&Job {
        variant: tools.to_string(),
        bot: bot.clone(),
        seed: seed.parse().map_err(|_| USAGE)?,
    });
    println!("{}\n{}", lines.join("\n"), record.to_line());
    Ok(())
}

fn compare(args: &[String]) -> Result<(), String> {
    let [before, after] = args else {
        return Err("usage: mine_bot compare <folder before> <folder after>".to_string());
    };
    let read = |folder: &str| campaign::read(Path::new(folder));
    print!(
        "{}",
        report::compare((before, after), &read(before)?, &read(after)?)
    );
    Ok(())
}

fn finish(result: Result<(), String>) {
    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

fn trace(args: &[String]) -> Result<(), String> {
    const USAGE: &str = "usage: mine_bot trace <bot> <seed> <file>";
    let [bot, seed, file] = args else {
        return Err(USAGE.to_string());
    };
    Persona::named(bot).ok_or_else(|| format!("{bot} is not a bot"))?;
    let (lines, record) = bots::trace(&Job {
        variant: "all".to_string(),
        bot: bot.clone(),
        seed: seed.parse().map_err(|_| USAGE)?,
    });
    fs::write(file, lines.join("\n") + "\n").map_err(|error| format!("{file}: {error}"))?;
    println!("{}", record.to_line());
    Ok(())
}

fn pictures(args: &[String]) -> Result<(), String> {
    const USAGE: &str = "usage: mine_bot pictures <bot> <seed> <folder>";
    const SIZE: (u32, u32) = (960, 540);
    let [bot, seed, folder] = args else {
        return Err(USAGE.to_string());
    };
    let persona = Persona::named(bot).ok_or_else(|| format!("{bot} is not a bot"))?;
    let seed: u64 = seed.parse().map_err(|_| USAGE)?;
    let mut played = persona.sent_in(seed, bots::Kit::default());
    persona.play(&mut played);
    let knock = played.first(sounds::MONSTER_KNOCK);
    let rear = played.first(sounds::MONSTER_REAR);
    let end = played.tick();
    let moments: Vec<(&str, u64)> = [
        ("1-start", Some(2)),
        ("2-knock", knock.map(|at| at + 5)),
        ("3-listen", knock.map(|at| at + 100)),
        ("4-found", rear.map(|at| at + 30)),
        ("5-end", Some(end.saturating_sub(30).max(3))),
    ]
    .into_iter()
    .filter_map(|(name, at)| Some((name, at?)))
    .filter(|(_, at)| *at <= end)
    .collect();
    let renderer = AdapterChoice::from_env().and_then(Renderer::new)?;
    fs::create_dir_all(folder).map_err(|error| format!("{folder}: {error}"))?;
    let mut again = Bot::new(seed);
    again.log = played.log.clone();
    for (name, at) in moments {
        while again.runner.tick() < at {
            again.runner.step(&again.log);
        }
        let mine = again.mine();
        let place = Sighting::places(mine);
        let ahead = look::eye(mine);
        let turned = look::Eye {
            yaw: ahead.yaw + place.aside_degrees,
            ..ahead
        };
        for (way, eye) in [("ahead", ahead), ("to-it", turned)] {
            let mut scene = look::scene3(mine, at, eye);
            if tickora_mine::trial::grey() {
                tickora_mine::trial::grey_boxes(&mut scene);
            }
            let (image, _) = renderer.render3(
                &scene,
                &scene.camera,
                tickora_render::ViewMode::Lit,
                &tickora_render::Display::default(),
                SIZE.0,
                SIZE.1,
            )?;
            let file = format!("{folder}/{bot}-{seed}-{name}-{way}.png");
            fs::write(&file, image.to_png()?).map_err(|error| format!("{file}: {error}"))?;
            let lamp: &tickora_mine::Lamp = mine.get(mine.player());
            println!(
                "{file}: tick {at}, it is {:.0} cm off, {} in a clear line, {:.0} degrees aside, lamp {} shutter {} outcome {}",
                place.apart_cm,
                if place.in_the_open { "" } else { "not" },
                place.aside_degrees,
                if lamp.shines() { "lit" } else { "out" },
                if lamp.shut { "shut" } else { "open" },
                mine.outcome().name(),
            );
        }
    }
    Ok(())
}

fn mix(args: &[String]) -> Result<(), String> {
    const USAGE: &str = "usage: mine_bot mix <bot> <seed> <file.wav>";
    let [bot, seed, file] = args else {
        return Err(USAGE.to_string());
    };
    let persona = Persona::named(bot).ok_or_else(|| format!("{bot} is not a bot"))?;
    let seed: u64 = seed.parse().map_err(|_| USAGE)?;
    let mut played = persona.sent_in(seed, bots::Kit::default());
    persona.play(&mut played);
    let ticks = played.tick() + 120;
    let (frames, clipped) = render(&played, ticks);
    let bytes = wav::encode(48_000, &frames)?;
    fs::write(file, bytes).map_err(|error| format!("{file}: {error}"))?;
    let bank = sounds::sound_bank();
    let mut again = Bot::new(seed);
    again.log = played.log.clone();
    let mut marks = Vec::new();
    while again.runner.tick() < played.tick() {
        let tick = again.runner.tick();
        again.runner.step(&again.log);
        let mine = again.mine();
        let apart = Sighting::places(mine).apart_cm;
        for (_, play) in mine.world().query::<tickora_audio::component::PlaySound>() {
            let name = bank.name(play.sound).unwrap_or("");
            if name.starts_with("monster") || name == sounds::CAUGHT {
                marks.push(json!({
                    "time_s": tick as f64 / 60.0,
                    "name": name,
                    "apart_cm": apart.round(),
                }));
            }
        }
    }
    let beside = format!("{file}.marks.json");
    fs::write(&beside, Value::Array(marks).to_string())
        .map_err(|error| format!("{beside}: {error}"))?;
    println!(
        "{file}: {} s, {clipped} clipped, {}",
        ticks / 60,
        played.mine().outcome().name()
    );
    Ok(())
}

fn open_the_trial(args: &mut Vec<String>) -> Result<(), String> {
    let mut taken = |flag: &str| {
        let at = args.iter().position(|arg| arg == flag)?;
        args.remove(at);
        (at < args.len()).then(|| args.remove(at))
    };
    let layout = taken("--layout");
    let mind = taken("--mind");
    let tune = taken("--tune");
    let Some(file) = layout else {
        return match mind.or(tune) {
            Some(_) => Err("--mind and --tune need --layout <file>".to_string()),
            None => Ok(()),
        };
    };
    let tune = tickora_mine::trial::Tune::read(tune.as_deref().unwrap_or(""))?;
    let text = fs::read_to_string(&file).map_err(|error| format!("{file}: {error}"))?;
    let knocks = match mind.as_deref() {
        Some("knocks") | None => true,
        Some("today") => false,
        Some(other) => return Err(format!("--mind is knocks or today, not {other}")),
    };
    tickora_mine::trial::open(tickora_mine::Trial {
        layout: text.leak(),
        knocks,
        grey: true,
        hide: false,
        tune,
    });
    Ok(())
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(message) = open_the_trial(&mut args) {
        eprintln!("{message}");
        std::process::exit(1);
    }
    match args.first().map(String::as_str) {
        Some("scenarios") => {
            let writers: [(&str, fn()); 13] = [
                ("win", write_win),
                ("surface", write_surface_win),
                ("lose", write_lose),
                ("noise", write_noise),
                ("light", write_light),
                ("fuel", write_fuel),
                ("roof", write_roof),
                ("shut-out", write_shut_out),
                ("crank", write_crank),
                ("monster", write_monster),
                ("prop", write_prop),
                ("hide", write_hide),
                ("dream", write_dream),
            ];
            for (name, write) in writers {
                if args.len() == 1 || args[1..].iter().any(|wanted| wanted == name) {
                    write();
                }
            }
        }
        Some("playtest") => finish(playtest(&args[1..])),
        Some("watch") => finish(watch(&args[1..])),
        Some("trace") => finish(trace(&args[1..])),
        Some("pictures") => finish(pictures(&args[1..])),
        Some("mix") => finish(mix(&args[1..])),
        Some("compare") => finish(compare(&args[1..])),
        Some("listen") => listen(Path::new(
            args.get(1).map_or("target/listen", String::as_str),
        )),
        _ => eprintln!(
            "usage: mine_bot scenarios [win|surface|lose|noise|light|fuel|roof|shut-out|crank|monster|prop|hide|dream ...] | playtest <folder> [options] | watch <bot> <seed> [tools] | trace <bot> <seed> <file> | pictures <bot> <seed> <folder> | mix <bot> <seed> <file.wav> | compare <before> <after> | listen [folder]; before any of these: --layout <file> [--mind knocks|today] [--tune name=number,...]"
        ),
    }
}
