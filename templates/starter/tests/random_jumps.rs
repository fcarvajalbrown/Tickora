use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::thread;

use serde_json::Value;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_core::save::Save;
use tickora_core::sim::{Loaded, Origin, Runner};
use tickora_objects::{CheckpointState, ItemState, KeyState, OilState, Pack, Placed};
use tickora_play::Mover;

const LEVELS: [&str; 13] = [
    "drop_room",
    "dust_room",
    "glass_room",
    "mirror_room",
    "cellar",
    "workshop",
    "machine_room",
    "hanging_room",
    "hiding_room",
    "breaking_room",
    "store_room",
    "small_room",
    "graph_room",
];
const SEEDS: u64 = 8;
const TICKS: u64 = 3_600;
const TICKS_BETWEEN_SAVES: u64 = 211;
const TICKS_AFTER_A_LOAD: u64 = 45;
const DEEPEST_CM: i64 = -300;
const LEAST_GRABS: u32 = 10;
const QUIET: [&str; 5] = ["mesh", "point_light", "spot_light", "start", "arrival"];

struct RandomPlayer {
    level: &'static str,
    seed: u64,
    runner: Runner<Cellar>,
    log: InputLog<Command>,
    rng: Rng,
    targets: Vec<[f64; 3]>,
    grabs: u32,
    saves: u32,
}

#[derive(Default)]
struct Tally {
    grabs: u32,
    saves: u32,
    wrong: Vec<String>,
}

fn targets(file: &str) -> Vec<[f64; 3]> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    let level: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let objects = level["objects"].as_array().unwrap().iter();
    let objects = objects.filter(|it| !QUIET.contains(&it["kind"].as_str().unwrap()));
    objects
        .map(|it| [0, 1, 2].map(|axis| it["at"][axis].as_f64().unwrap()))
        .collect()
}

fn opened(level: &str, seed: u64) -> Cellar {
    Cellar::at(seed, Place::named(level)).unwrap()
}

impl RandomPlayer {
    fn new(level: &'static str, seed: u64) -> RandomPlayer {
        let cellar = opened(level, seed);
        RandomPlayer {
            level,
            seed,
            targets: targets(cellar.plan().file().as_str()),
            runner: Runner::new(cellar, seed),
            log: InputLog::new(),
            rng: Rng::new(seed, 77),
            grabs: 0,
            saves: 0,
        }
    }

    fn turns_to(&mut self) -> Option<Command> {
        let count = u32::try_from(self.targets.len()).unwrap();
        if count == 0 {
            return None;
        }
        let [x, y, z] = self.targets[self.rng.below(count) as usize];
        let height = f64::from(self.rng.below(120));
        let cellar = self.runner.sim();
        let (eye, mover) = (cellar.eye(), cellar.player::<Mover>());
        let (dx, dy) = (x - eye.x.to_f64(), y - eye.y.to_f64());
        let yaw = (dy.atan2(dx).to_degrees() * 100.0) as i32 - mover.yaw;
        let yaw = (yaw + 18_000).rem_euclid(36_000) - 18_000;
        let up = z + height - eye.z.to_f64();
        let pitch = (up.atan2(dx.hypot(dy)).to_degrees() * 100.0) as i32 - mover.pitch;
        Some(Command::Look { yaw, pitch })
    }

    fn acts(&mut self) -> Vec<Command> {
        let is_held = self.runner.sim().holds().is_some();
        let row = self.rng.below(4) as u16;
        let with = self.rng.below(4) as u16;
        let aside = |rng: &mut Rng| rng.below(1_200) as i32 - 600;
        if is_held && self.rng.chance(3, 4) {
            let (yaw, pitch) = (aside(&mut self.rng), aside(&mut self.rng));
            return vec![Command::Look { yaw, pitch }];
        }
        if !self.rng.chance(1, 12) {
            return Vec::new();
        }
        match self.rng.below(48) {
            0..=9 => {
                let walk = Command::Move {
                    forward: 1,
                    right: 0,
                };
                self.turns_to().into_iter().chain([walk]).collect()
            }
            10..=19 => self.turns_to().into_iter().chain([Command::Use]).collect(),
            20..=22 => vec![Command::Move {
                forward: self.rng.below(3) as i8 - 1,
                right: self.rng.below(3) as i8 - 1,
            }],
            23 | 24 => vec![Command::Throw],
            25 | 26 => vec![Command::LetGo],
            27 => vec![Command::Farther {
                notches: self.rng.below(9) as i32 - 4,
            }],
            28 => vec![Command::Turn {
                yaw: aside(&mut self.rng),
                pitch: aside(&mut self.rng),
            }],
            29 => vec![Command::Pack],
            30 => vec![Command::Journal],
            31 => vec![Command::Page(row)],
            32 | 33 => vec![Command::Close],
            34 => vec![Command::UseItem(row)],
            35 => vec![Command::Combine { row, with }],
            36 => vec![Command::Drop(row)],
            37 => vec![Command::Run(self.rng.chance(1, 2))],
            38 => vec![Command::Lamp],
            40..=43 => vec![Command::Jump],
            44..=46 => vec![Command::Crouch(self.rng.chance(1, 2))],
            _ => vec![Command::Lean {
                forward: 60,
                right: -40,
            }],
        }
    }

    fn step(&mut self, other: Option<&mut Runner<Cellar>>) {
        let held_before = self.runner.sim().holds().is_some();
        let mut commands = self.acts();
        if self.runner.sim().outcome() != Outcome::Playing {
            commands = vec![Command::Restart];
        }
        for command in commands {
            self.log.push(self.runner.tick(), command);
        }
        self.runner.step(&self.log);
        if let Some(other) = other {
            other.step(&self.log);
        }
        self.grabs += u32::from(!held_before && self.runner.sim().holds().is_some());
    }

    fn save(&self) -> Vec<u8> {
        let origin = Origin {
            game: "random-play",
            start: Some(self.level),
            seed: self.seed,
        };
        let save = self.runner.save(origin, &self.log).unwrap();
        save.to_bytes().unwrap()
    }

    fn who_fell_out(&self) -> Option<String> {
        let world = self.runner.sim().what_there_is();
        let feet: &Location = self.runner.sim().player();
        if feet.z.floor_to_int() < DEEPEST_CM {
            return Some(format!("the player is at {feet:?}"));
        }
        let mut placed = world.query::<Placed>().into_iter();
        placed.find_map(|(entity, it)| {
            let at = self.runner.sim().physics().body(entity)?.place.at;
            (at.z.floor_to_int() < DEEPEST_CM).then(|| format!("{} is at {at:?}", it.id))
        })
    }

    fn plays(&mut self) -> Result<(), String> {
        while self.runner.tick() < TICKS {
            self.step(None);
            if let Some(fallen) = self.who_fell_out() {
                return Err(fallen);
            }
            if !self.runner.tick().is_multiple_of(TICKS_BETWEEN_SAVES) {
                continue;
            }
            let at = self.runner.tick();
            let save = Save::from_bytes(&self.save()).unwrap();
            let (mut loaded, _) = Runner::load(opened(self.level, self.seed), &save)
                .map_err(|error| format!("the save of tick {at} is refused: {error}"))?;
            self.saves += 1;
            for _ in 0..TICKS_AFTER_A_LOAD {
                if loaded.state_hash() != self.runner.state_hash() {
                    let held = self.runner.sim().holds();
                    return Err(format!("apart from the save of tick {at}, held {held:?}"));
                }
                self.step(Some(&mut loaded));
            }
        }
        Ok(())
    }
}

fn plays_the_level(level: &'static str) -> Tally {
    let mut tally = Tally::default();
    for seed in 1..=SEEDS {
        let mut player = RandomPlayer::new(level, seed);
        let result = catch_unwind(AssertUnwindSafe(|| player.plays()));
        tally.grabs += player.grabs;
        tally.saves += player.saves;
        let said = match result {
            Ok(Ok(())) => continue,
            Ok(Err(reason)) => reason,
            Err(panic) => {
                let text = panic.downcast_ref::<String>().cloned();
                let text = text.or_else(|| panic.downcast_ref::<&str>().map(|it| it.to_string()));
                format!("panic: {text:?}")
            }
        };
        let tick = player.runner.tick();
        let failure = format!("level {level}, seed {seed}, tick {tick}: {said}");
        println!("{failure}");
        tally.wrong.push(failure);
    }
    tally
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "too slow without optimisation, the release jobs run it"
)]
fn whatever_a_player_does_no_level_breaks_and_a_save_of_any_moment_goes_on_the_same() {
    let tallies: Vec<Tally> = thread::scope(|scope| {
        let playing = LEVELS.map(|level| scope.spawn(move || plays_the_level(level)));
        playing.map(|one| one.join().unwrap()).into()
    });
    let grabs: u32 = tallies.iter().map(|tally| tally.grabs).sum();
    let saves: u32 = tallies.iter().map(|tally| tally.saves).sum();
    let wrong: Vec<String> = tallies.into_iter().flat_map(|tally| tally.wrong).collect();
    println!("{grabs} grabs, {saves} saves loaded back");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(grabs >= LEAST_GRABS, "only {grabs} grabs");
}

const UPDATED: [&str; 7] = [
    "hiding_room",
    "breaking_room",
    "cellar",
    "workshop",
    "machine_room",
    "store_room",
    "small_room",
];
const UPDATE_SEEDS: u64 = if cfg!(debug_assertions) { 1 } else { 4 };
const UPDATES: u64 = if cfg!(debug_assertions) { 1 } else { 4 };
const TICKS_BEFORE_AN_UPDATE: u64 = 400;
const TICKS_AFTER_AN_UPDATE: u64 = 120;
const NEVER_TAKEN_AWAY: [&str; 6] = ["mesh", "start", "arrival", "exit", "door", "lift"];

fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        std::fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
    }
}

fn project(level: &str, seed: u64) -> PathBuf {
    let home = Path::new(env!("CARGO_MANIFEST_DIR"));
    let name = format!("jumps_updated_{level}_{seed}");
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    for folder in ["levels", "items"] {
        copied(&home.join(folder), &root.join(folder));
    }
    std::fs::copy(home.join("tickora.json"), root.join("tickora.json")).unwrap();
    root
}

fn updated(root: &Path, file: &str, rng: &mut Rng, number: u64) {
    let path = root.join(file);
    let mut level: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let objects = level["objects"].as_array_mut().unwrap();
    let kind = |object: &Value| object["kind"].as_str().unwrap().to_string();
    for _ in 0..3 {
        let at = rng.below(objects.len() as u32) as usize;
        if !["start", "mesh", "loose_thing"].contains(&kind(&objects[at]).as_str()) {
            let axis = rng.below(2) as usize;
            let by = f64::from(rng.below(40)) - 20.0;
            let place = objects[at]["at"][axis].as_f64().unwrap();
            objects[at]["at"][axis] = (place + by).into();
        }
    }
    let at = rng.below(objects.len() as u32) as usize;
    if !NEVER_TAKEN_AWAY.contains(&kind(&objects[at]).as_str()) {
        objects.remove(at);
    }
    let start = objects.iter().find(|it| kind(it) == "start").unwrap();
    let above = |cm: f64| {
        let [x, y, z] = [0, 1, 2].map(|axis| start["at"][axis].as_f64().unwrap());
        serde_json::json!([x, y, z + cm])
    };
    let lamp = serde_json::json!({
        "id": format!("point_light-new{number}"), "kind": "point_light", "at": above(230.0)
    });
    objects.push(lamp);
    std::fs::write(&path, serde_json::to_vec(&level).unwrap()).unwrap();
}

fn open_updated(root: &Path, level: &str, seed: u64) -> Result<Cellar, String> {
    let place = Place {
        project: Some(root),
        start: Some(level),
    };
    Cellar::at(seed, place)
}

fn carried_in_all(cellar: &Cellar) -> BTreeMap<String, u32> {
    let mut all = BTreeMap::new();
    let pack = cellar.what_there_is().query::<Pack>().into_iter();
    for row in pack.flat_map(|(_, pack)| pack.rows()) {
        *all.entry(row.item.clone()).or_insert(0) += row.count;
    }
    for one in cellar.things().objects().dropped() {
        *all.entry(one.item.clone()).or_insert(0) += 1;
    }
    all
}

fn taken(cellar: &Cellar) -> BTreeMap<String, String> {
    let world = cellar.what_there_is();
    let placed = world.query::<Placed>().into_iter();
    let states = placed.filter_map(|(entity, placed)| {
        let key = world.get::<KeyState>(entity).map(|it| format!("{it:?}"));
        let item = world.get::<ItemState>(entity).map(|it| format!("{it:?}"));
        let oil = world.get::<OilState>(entity).map(|it| format!("{it:?}"));
        let once = world.get::<CheckpointState>(entity);
        let once = once.map(|it| format!("{}", it.reached));
        Some((placed.id.clone(), key.or(item).or(oil).or(once)?))
    });
    states.collect()
}

fn plays_through_updates(level: &'static str, seed: u64) -> Result<u32, String> {
    let root = project(level, seed);
    let mut player = RandomPlayer::new(level, seed);
    player.runner = Runner::new(open_updated(&root, level, seed)?, seed);
    let mut changes = Rng::new(seed, 91);
    let mut carried = 0;
    for number in 0..UPDATES {
        for _ in 0..TICKS_BEFORE_AN_UPDATE {
            player.step(None);
        }
        let save = Save::from_bytes(&player.save()).unwrap();
        let before = player.runner.sim();
        let had = (carried_in_all(before), taken(before), before.outcome());
        let file = before.plan().file().to_string();
        let whole = std::fs::read(root.join(&file)).unwrap();
        updated(&root, &file, &mut changes, number);
        let Ok(cellar) = open_updated(&root, level, seed) else {
            std::fs::write(root.join(&file), whole).unwrap();
            continue;
        };
        let opened = Runner::open(cellar, &save)
            .map_err(|error| format!("update {number} of {file}: {error}"))?;
        if !matches!(opened.loaded, Loaded::WithProgress { .. }) {
            return Err(format!("update {number} of {file}: {:?}", opened.loaded));
        }
        carried += 1;
        let after = opened.runner.sim();
        if carried_in_all(after) != had.0 || after.outcome() != had.2 {
            let has = carried_in_all(after);
            return Err(format!("update {number}: he had {had:?} and has {has:?}"));
        }
        for (id, state) in taken(after) {
            if had.1.get(&id).is_some_and(|before| *before != state) {
                return Err(format!("update {number}: {id} is {state}, was {had:?}"));
            }
        }
        let feet: Location = *after.player();
        let person = starter_game::tuning::person();
        if person.stand(after.physics(), feet).is_none() {
            return Err(format!("update {number}: he cannot stand at {feet:?}"));
        }
        (player.runner, player.log) = (opened.runner, opened.log);
        for _ in 0..TICKS_AFTER_AN_UPDATE {
            player.step(None);
            if let Some(fallen) = player.who_fell_out() {
                return Err(format!("update {number}: {fallen}"));
            }
        }
    }
    Ok(carried)
}

#[test]
fn whatever_an_update_changes_a_save_goes_on_and_no_item_is_doubled_or_lost() {
    let played: Vec<Result<u32, String>> = thread::scope(|scope| {
        let playing = UPDATED.map(|level| {
            scope.spawn(move || {
                let seeds = 1..=UPDATE_SEEDS;
                let played = seeds.map(|seed| {
                    let said = plays_through_updates(level, seed);
                    said.map_err(|reason| format!("level {level}, seed {seed}: {reason}"))
                });
                played.collect::<Vec<_>>()
            })
        });
        let played = playing.map(|one| one.join().unwrap());
        played.into_iter().flatten().collect()
    });
    let carried: u32 = played.iter().filter_map(|one| one.as_ref().ok()).sum();
    let wrong: Vec<String> = played.into_iter().filter_map(Result::err).collect();
    println!("{carried} saves went on in a changed level");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(carried >= UPDATED.len() as u32, "only {carried}");
}
