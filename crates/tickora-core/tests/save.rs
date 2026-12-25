use std::path::PathBuf;
use std::process::Command as Process;

use tickora_core::ecs::{Component, Entity, Fields, World};
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent, InputLog};
use tickora_core::rng::Rng;
use tickora_core::save::{FORMAT, Parts, Save, SaveError};
use tickora_core::sim::{Origin, Runner, Sim};

const SEEDS: u64 = 40;
const TICKS_AFTER: u64 = 600;
const CHILD: &str = "TICKORA_SAVE_CHILD";

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Weight(u32);

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Friend(Entity);

impl Component for Weight {
    const NAME: &'static str = "weight";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.0);
    }

    fn fields(&self) -> Fields {
        Vec::new()
    }
}

impl Component for Friend {
    const NAME: &'static str = "friend";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.0.index());
        hasher.write_u32(self.0.generation());
    }

    fn fields(&self) -> Fields {
        Vec::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Feed(u8);

impl InputCodec for Feed {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.0);
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [amount] => Some(Feed(*amount)),
            _ => None,
        }
    }
}

struct Herd {
    world: World,
}

impl Herd {
    fn new() -> Herd {
        let mut world = World::new();
        world.register::<Weight>();
        world.register::<Friend>();
        Herd { world }
    }
}

impl Sim for Herd {
    type Input = Feed;

    fn step(&mut self, _: u64, inputs: &[InputEvent<Feed>], rng: &mut Rng) {
        let herd: Vec<Entity> = self.world.entities().collect();
        if herd.len() < 40 && rng.chance(1, 3) {
            let born = self.world.spawn();
            self.world.insert(born, Weight(rng.below(50))).unwrap();
            if let Some(friend) = herd.first() {
                self.world.insert(born, Friend(*friend)).unwrap();
            }
        }
        if !herd.is_empty() && rng.chance(1, 4) {
            self.world
                .despawn(herd[rng.below(herd.len() as u32) as usize]);
        }
        for event in inputs {
            for (_, weight) in self.world.query_mut::<Weight>() {
                weight.0 = weight.0.wrapping_mul(31).wrapping_add(event.input.0.into());
            }
        }
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.save(parts)
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.load(parts)
    }
}

fn origin(seed: u64) -> Origin<'static> {
    Origin {
        game: "herd",
        seed,
        ..Origin::default()
    }
}

fn meal(seed: u64, tick: u64) -> Option<Feed> {
    let mut rng = Rng::new(seed ^ tick.wrapping_mul(977), 3);
    rng.chance(1, 5).then(|| Feed(rng.below(200) as u8))
}

fn go_on(runner: &mut Runner<Herd>, log: &mut InputLog<Feed>, seed: u64, ticks: u64) {
    for _ in 0..ticks {
        if let Some(feed) = meal(seed, runner.tick()) {
            log.push(runner.tick(), feed);
        }
        runner.step(log);
    }
}

fn played(seed: u64) -> (Runner<Herd>, InputLog<Feed>) {
    let ticks = u64::from(Rng::new(seed, 9).below(900));
    let (mut runner, mut log) = (Runner::new(Herd::new(), seed), InputLog::new());
    go_on(&mut runner, &mut log, seed, ticks);
    (runner, log)
}

fn saved(seed: u64) -> Vec<u8> {
    let (runner, log) = played(seed);
    let save = runner.save(origin(seed), &log).unwrap();
    save.to_bytes().unwrap()
}

fn after_loading(bytes: &[u8]) -> (u64, u64, usize) {
    let save = Save::from_bytes(bytes).unwrap();
    let (mut runner, mut log) = Runner::load(Herd::new(), &save).unwrap();
    assert_eq!(runner.state_hash(), save.state_hash);
    assert_eq!(runner.tick(), save.tick);
    go_on(&mut runner, &mut log, save.seed, TICKS_AFTER);
    (runner.state_hash(), runner.replay_hash().hash, log.len())
}

fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_save_from_any_tick_goes_on_the_same_in_a_fresh_process() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    let folder = folder("fresh_process");
    let mut wanted = String::new();
    for seed in 0..SEEDS {
        std::fs::write(folder.join(format!("{seed}.tksave")), saved(seed)).unwrap();
        let (mut runner, mut log) = played(seed);
        go_on(&mut runner, &mut log, seed, TICKS_AFTER);
        let end = (runner.state_hash(), runner.replay_hash().hash, log.len());
        wanted += &format!("{seed} {end:?}\n");
    }
    let child = Process::new(std::env::current_exe().unwrap())
        .args(["--exact", "the_other_process_goes_on"])
        .env(CHILD, &folder)
        .output()
        .unwrap();
    assert!(child.status.success(), "{child:?}");
    let found = std::fs::read_to_string(folder.join("ends.txt")).unwrap();
    assert_eq!(found, wanted);
}

#[test]
fn the_other_process_goes_on() {
    let Some(folder) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let mut ends = String::new();
    for seed in 0..SEEDS {
        let bytes = std::fs::read(folder.join(format!("{seed}.tksave"))).unwrap();
        ends += &format!("{seed} {:?}\n", after_loading(&bytes));
    }
    std::fs::write(folder.join("ends.txt"), ends).unwrap();
}

#[test]
fn every_changed_or_missing_byte_is_refused() {
    let bytes = saved(1);
    for at in 0..bytes.len() {
        let mut damaged = bytes.clone();
        damaged[at] ^= 1;
        let wanted = if at < 4 {
            SaveError::NotASave
        } else {
            SaveError::Damaged
        };
        assert_eq!(Save::from_bytes(&damaged), Err(wanted), "byte {at}");
    }
    for length in 0..bytes.len() {
        assert!(Save::from_bytes(&bytes[..length]).is_err(), "{length}");
    }
}

#[test]
fn a_newer_save_is_refused_as_newer_and_not_as_damaged() {
    let mut bytes = saved(1);
    bytes.truncate(bytes.len() - 8);
    bytes[4..8].copy_from_slice(&(FORMAT + 1).to_le_bytes());
    let mut check = StateHasher::new();
    check.write_bytes(&bytes);
    bytes.extend(check.finish().to_le_bytes());
    let error = Save::from_bytes(&bytes).unwrap_err();
    assert_eq!(error, SaveError::Newer(FORMAT + 1));
    assert!(error.to_string().contains("newer"));
}

#[test]
fn a_game_with_other_parts_refuses_and_names_them() {
    let save = Save::from_bytes(&saved(1)).unwrap();
    let load = |save: &Save| Runner::load(Herd::new(), save).err().unwrap().to_string();
    let mut more = save.clone();
    more.parts.put("component wings", &1).unwrap();
    assert!(load(&more).contains("component wings"));
    let mut less = save.clone();
    less.parts
        .take::<Vec<(u32, Weight)>>("component weight")
        .unwrap();
    assert!(load(&less).contains("component weight"));
    less.parts.put("component weight", &"heavy").unwrap();
    assert!(load(&less).contains("component weight"));
}

#[test]
fn a_part_for_a_thing_that_is_gone_is_refused() {
    let mut save = Save::from_bytes(&saved(1)).unwrap();
    save.parts
        .take::<Vec<(u32, Weight)>>("component weight")
        .unwrap();
    let lost = vec![(5_000_u32, Weight(1))];
    save.parts.put("component weight", &lost).unwrap();
    let error = Runner::load(Herd::new(), &save).err().unwrap();
    assert!(error.to_string().contains("something gone"), "{error}");
}
