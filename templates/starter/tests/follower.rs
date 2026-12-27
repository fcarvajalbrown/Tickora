use std::path::{Path, PathBuf};

use starter_game::cellar::{Cellar, Wanted};
use starter_game::command::Command;
use tickora_app::Place;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::{Origin, Runner};
use tickora_objects::{Creature, HunterState};
use tickora_play::mover::distance;
use tickora_play::stalker::Mode;

const SEED: u64 = 1;
const HALL: &str = "levels/hall.level.json";
const YARD: &str = "levels/yard.level.json";
const PIT: &str = "levels/pit.level.json";
const HEAD_START: u32 = 180;

fn floors() -> String {
    let floors = (0..10).flat_map(|x| {
        (0..3).map(move |y| {
            let (east, north) = (100 + x * 200, 100 + y * 200);
            format!(
                r#"{{"id": "mesh-{x}x{y}", "kind": "mesh", "at": [{east}, {north}, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
            )
        })
    });
    floors.collect::<Vec<_>>().join(",")
}

fn exit(id: &str, y: i32, into: &str, more: &str) -> String {
    format!(
        r#"{{"id": "exit-{id}", "kind": "exit", "name": "{id}", "at": [200, {y}, 150],
            "set": {{"prompt": "{id}", "leads_to": "{into}", "arrives_at": "Mat"{more}}}}}"#
    )
}

fn creature(x: i32, more: &str) -> String {
    format!(
        r#"{{"id": "creature-a", "kind": "creature", "at": [{x}, 300, 0], "turn": [0, 180, 0],
            "set": {{"comes_along": "mare", "step_sound": "audio/creature_step_1.wav"{more}}}}}"#
    )
}

fn level(objects: &[String]) -> String {
    format!(
        r#"{{"format": "tickora-level 0", "objects": [{}, {},
            {{"id": "start-a", "kind": "start", "at": [120, 300, 0]}},
            {{"id": "arrival-a", "kind": "arrival", "name": "Mat", "at": [120, 300, 0],
              "set": {{"sound": "audio/door_open.wav"}}}}]}}"#,
        floors(),
        objects.join(",")
    )
}

struct Hunt {
    root: PathBuf,
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

fn open(root: &Path) -> Cellar {
    let place = Place {
        project: Some(root),
        start: Some("hall"),
    };
    Cellar::at(SEED, place).unwrap_or_else(|error| panic!("{error}"))
}

fn hunt(name: &str, far: i32, exits: &str, in_the_yard: &[String]) -> Hunt {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let about = r#"{"format": "tickora-project 0", "name": "Test"}"#;
    std::fs::write(root.join("tickora.json"), about).unwrap();
    let to_the_yard = exit("up", 300, YARD, exits);
    let mut yard = vec![exit("back", 300, HALL, "")];
    yard.extend_from_slice(in_the_yard);
    for (file, objects) in [
        (HALL, vec![to_the_yard, creature(far, "")]),
        (YARD, yard),
        (PIT, vec![exit("back", 300, YARD, "")]),
    ] {
        std::fs::write(root.join(file), level(&objects)).unwrap();
    }
    Hunt {
        runner: Runner::new(open(&root), SEED),
        root,
        log: InputLog::new(),
    }
}

impl Hunt {
    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn here(&self) -> &str {
        self.cellar().plan().file().as_str()
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn says(&mut self, command: Command) {
        self.log.push(self.runner.tick(), command);
        self.wait(1);
    }

    fn creature(&self) -> Option<Creature<'_>> {
        let cellar = self.cellar();
        let objects = cellar.things().unwrap().objects();
        objects.creatures(cellar.what_there_is()).next()
    }

    fn goes_through(&mut self) {
        let from = self.here().to_string();
        self.says(Command::Use);
        self.wait(1);
        assert_ne!(self.here(), from);
    }

    fn is_hunted_and_goes(&mut self) {
        self.wait(20);
        assert!(self.creature().unwrap().is_hunting);
        self.goes_through();
        assert_eq!(self.here(), YARD);
    }

    fn comes_after(&mut self) -> Option<u32> {
        (1..=600).find(|_| {
            self.wait(1);
            self.creature().is_some()
        })
    }

    fn gap(&self) -> Fx {
        let at: Location = *self.cellar().player();
        distance(self.creature().unwrap().at, at)
    }
}

fn body() -> Vec<String> {
    vec![creature(1_500, "")]
}

#[test]
fn a_hunter_comes_through_the_door_after_its_head_start_or_its_way() {
    let mut near = hunt("near", 700, "", &body());
    near.is_hunted_and_goes();
    assert!(near.creature().is_none());
    assert_eq!(near.comes_after(), Some(HEAD_START));
    assert!(near.gap() <= Fx::from_int(100));

    let mut far = hunt("far", 1_300, "", &body());
    far.wait(1);
    far.is_hunted_and_goes();
    let ticks = far.comes_after().unwrap();
    assert!((140..=200).contains(&ticks), "{ticks}");
}

#[test]
fn its_steps_and_the_door_are_heard_before_it_is_there() {
    let mut hunt = hunt("heard", 700, "", &body());
    hunt.is_hunted_and_goes();
    let mut heard: Vec<(u32, String, Location)> = Vec::new();
    for tick in 1..HEAD_START {
        hunt.wait(1);
        assert!(hunt.creature().is_none(), "{tick}");
        let objects = hunt.cellar().things().unwrap().objects();
        let sounds = objects.sounds().iter();
        heard.extend(sounds.map(|it| (tick, it.file.clone(), it.at)));
    }
    let doors: Vec<u32> = heard
        .iter()
        .filter(|(_, file, _)| file.contains("door"))
        .map(|(tick, ..)| *tick)
        .collect();
    assert_eq!(doors, [HEAD_START - 60]);
    let steps: Vec<Location> = heard
        .into_iter()
        .filter(|(_, file, _)| file.contains("step"))
        .map(|(_, _, at)| at)
        .collect();
    assert!(steps.len() >= 3, "{steps:?}");
    assert!(steps.windows(2).all(|two| two[0].x < two[1].x));
    assert!(steps.iter().all(|at| at.x < Fx::from_int(120)));
}

#[test]
fn it_stays_when_nothing_lets_it_follow() {
    for (name, exits, there) in [
        ("no_body", "", vec![]),
        ("not_followed", r#", "followed": false"#, body()),
    ] {
        let mut hunt = hunt(name, 700, exits, &there);
        hunt.is_hunted_and_goes();
        assert_eq!(hunt.comes_after(), None, "{name}");
        hunt.goes_through();
        assert_eq!(hunt.here(), HALL);
        assert!(hunt.creature().is_some());
        assert!(hunt.gap() >= Fx::from_int(390), "{:?}", hunt.gap());
    }
}

#[test]
fn he_who_turns_back_meets_it_but_not_at_the_door() {
    let mut hunt = hunt("turns_back", 700, "", &body());
    hunt.is_hunted_and_goes();
    hunt.wait(30);
    hunt.goes_through();
    assert_eq!(hunt.here(), HALL);
    let creature = hunt.creature().unwrap();
    assert!(creature.is_hunting);
    assert!(hunt.gap() >= Fx::from_int(390), "{:?}", hunt.gap());
}

#[test]
fn it_is_gone_from_the_level_it_left_and_comes_from_there_again() {
    let mut there = body();
    there.push(exit("far", 300, HALL, "").replace("[200,", "[900,"));
    let mut hunt = hunt("follows_twice", 700, "", &there);
    hunt.is_hunted_and_goes();
    hunt.says(Command::Move {
        forward: 1,
        right: 0,
    });
    hunt.wait(165);
    hunt.says(Command::Move {
        forward: 0,
        right: 0,
    });
    assert!(hunt.comes_after().is_some());
    hunt.wait(5);
    hunt.goes_through();
    assert_eq!(hunt.here(), HALL);
    assert!(hunt.creature().is_none());
    let ticks = hunt.comes_after().unwrap();
    assert!((61..HEAD_START).contains(&ticks), "{ticks}");
}

#[test]
fn a_checkpoint_waits_while_it_is_on_its_way_and_a_save_holds_it() {
    let mut hunt = hunt("saved", 700, "", &body());
    hunt.is_hunted_and_goes();
    let mut saves = Vec::new();
    let mut hashes = Vec::new();
    for tick in 1..HEAD_START {
        if tick % 20 == 1 {
            let save = hunt.runner.save(Origin::default(), &hunt.log).unwrap();
            saves.push((hashes.len(), save));
        }
        hunt.wait(1);
        assert_eq!(hunt.cellar().wanted_saves(), [], "{tick}");
        hashes.push(hunt.runner.state_hash());
    }
    for (after, save) in saves {
        let (mut loaded, _) = Runner::load(open(&hunt.root), &save).unwrap();
        for hash in &hashes[after..] {
            loaded.step(&hunt.log);
            assert_eq!(loaded.state_hash(), *hash, "saved after {after}");
        }
    }
}

#[test]
fn without_a_name_nothing_follows_and_the_checkpoint_comes_at_once() {
    let mut hunt = hunt("alone", 700, "", &[]);
    hunt.is_hunted_and_goes();
    hunt.wait(1);
    assert_eq!(hunt.cellar().wanted_saves(), [Wanted::Checkpoint]);
}

#[test]
fn a_level_changed_since_the_save_is_refused_by_name_also_when_he_is_elsewhere() {
    let mut hunt = hunt("changed", 700, "", &body());
    hunt.is_hunted_and_goes();
    let save = hunt.runner.save(Origin::default(), &hunt.log).unwrap();
    let hall = level(&[exit("up", 300, YARD, "")]);
    std::fs::write(hunt.root.join(HALL), hall).unwrap();
    let refused = Runner::load(open(&hunt.root), &save).err().unwrap();
    let refused = refused.to_string();
    assert!(refused.contains(HALL), "{refused}");
    assert!(
        refused.contains("creature-a is not in this level any more"),
        "{refused}"
    );
}

#[test]
fn a_creature_with_the_hunters_mind_and_the_shipped_tree_hunts_in_a_level() {
    let shipped = starter_game::assets::text_of_a_tree("trees/hunter.tree");
    assert_eq!(shipped.as_deref(), Some(tickora_play::HUNTER_TREE_TEXT));
    let missing = starter_game::assets::text_of_a_tree("trees/none.tree");
    assert_eq!(missing, None);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hunter_mind");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let about = r#"{"format": "tickora-project 0", "name": "Test"}"#;
    std::fs::write(root.join("tickora.json"), about).unwrap();
    let mind = r#", "mind": "hunter", "tree": "trees/hunter.tree""#;
    std::fs::write(root.join(HALL), level(&[creature(700, mind)])).unwrap();
    let mut runner = Runner::new(open(&root), SEED);
    let log: InputLog<Command> = InputLog::new();
    for _ in 0..60 {
        runner.step(&log);
    }
    let cellar = runner.sim();
    let world = cellar.what_there_is();
    let hunters = world.query::<HunterState>();
    let [(_, mind)] = hunters.as_slice() else {
        panic!("{hunters:?}");
    };
    assert_eq!(mind.hunter.mode(), Mode::Hunt);
    let objects = cellar.things().unwrap().objects();
    assert!(objects.creatures(world).next().unwrap().is_hunting);
}
