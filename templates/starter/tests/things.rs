mod letters;

use std::path::PathBuf;
use std::sync::Arc;

use letters::the_old_cellar;
use starter_game::assets::ASSETS;
use starter_game::cellar::{Cellar, Wanted};
use starter_game::command::Command;
use starter_game::level::{self, Plan};
use starter_game::parts::Outcome;
use starter_game::sounds;
use starter_game::things::Things;
use tickora_app::Place;
use tickora_audio::component::audio_rng;
use tickora_audio::{Attenuation, SoundEmitter};
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::Playable;
use tickora_play::{Charge, Mover};

const SMALL_ROOM: &str = "small_room";
const SEED: u64 = 1;
const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};
const STAND: Command = Command::Move {
    forward: 0,
    right: 0,
};

struct Play {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

fn small_room() -> Cellar {
    Cellar::at(SEED, Place::named(SMALL_ROOM)).unwrap_or_else(|error| panic!("{error}"))
}

fn open_ground(more: &[&str]) -> Cellar {
    let floors = [100, 300, 500, 700].into_iter().flat_map(|x| {
        [100, 300, 500].map(|y| {
            format!(
                r#"{{"id": "mesh-{x}x{y}", "kind": "mesh", "at": [{x}, {y}, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
            )
        })
    });
    let start = r#"{"id": "start-a", "kind": "start", "at": [100, 300, 0]}"#.to_string();
    let objects: Vec<String> = floors
        .chain([start])
        .chain(more.iter().map(ToString::to_string))
        .collect();
    let text = format!(
        r#"{{"format": "tickora-level 0", "objects": [{}]}}"#,
        objects.join(",")
    );
    let plan = Plan::read(text.as_bytes()).unwrap_or_else(|error| panic!("{error}"));
    Cellar::new(Arc::new(plan), audio_rng(SEED))
}

const NO_SHAPE: &str = r#", "collision": "none""#;

fn project(name: &str, floor: &str, on: &str, more: &[&str], script: &str) -> Cellar {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let floors = [100, 300, 500].map(|x| {
        format!(
            r#"{{"id": "mesh-{x}", "kind": "mesh", "at": [{x}, 100, 0], "set": {{"mesh": "meshes/floor.glb"{floor}}}}}"#
        )
    });
    let start = r#"{"id": "start-a", "kind": "start", "at": [100, 100, 0]}"#;
    let objects: Vec<&str> = floors
        .iter()
        .map(String::as_str)
        .chain([start])
        .chain(more.iter().copied())
        .collect();
    let level = format!(
        r#"{{"format": "tickora-level 0"{on}, "objects": [{}]}}"#,
        objects.join(",")
    );
    let about = r#"{"format": "tickora-project 0", "name": "Test"}"#;
    std::fs::write(root.join("tickora.json"), about).unwrap();
    std::fs::write(root.join("levels/hall.level.json"), level).unwrap();
    std::fs::write(root.join("levels/hall.rhai"), script).unwrap();
    let place = Place {
        project: Some(&root),
        start: None,
    };
    Cellar::at(SEED, place).unwrap_or_else(|error| panic!("{error}"))
}

impl Play {
    fn new(cellar: Cellar) -> Play {
        Play {
            runner: Runner::new(cellar, SEED),
            log: InputLog::new(),
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn things(&self) -> &Things {
        self.cellar().things().unwrap()
    }

    fn at(&self) -> [i64; 2] {
        let at: &Location = self.cellar().player();
        [at.x, at.y].map(Fx::floor_to_int)
    }

    fn says(&mut self, command: Command) {
        self.log.push(self.runner.tick(), command);
        self.wait(1);
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn turn_to(&mut self, yaw: i32, pitch: i32) {
        let mover: Mover = *self.cellar().player();
        let yaw = (yaw - mover.yaw + 18_000).rem_euclid(36_000) - 18_000;
        let pitch = pitch - mover.pitch;
        self.says(Command::Look { yaw, pitch });
    }

    fn walk(&mut self, ticks: u32) {
        self.says(AHEAD);
        self.wait(ticks - 1);
        self.says(STAND);
    }

    fn prompt(&self) -> Option<String> {
        self.cellar().prompt().map(|prompt| prompt.text.to_string())
    }

    fn said(&self) -> Option<&str> {
        self.things().objects().said()
    }

    fn takes_the_key(&mut self) {
        self.turn_to(2_660, 0);
        self.walk(122);
        self.turn_to(2_660, -6_500);
        assert_eq!(self.prompt().as_deref(), Some("take the door key"));
        self.says(Command::Use);
        assert_eq!(self.said(), Some("You have the door key"));
    }
}

#[test]
fn the_small_room_is_won_with_the_key() {
    let mut play = Play::new(small_room());
    assert!(play.cellar().plan().warnings.is_empty());
    play.takes_the_key();
    play.turn_to(-6_300, 0);
    play.walk(88);
    play.turn_to(0, 0);
    assert_eq!(play.prompt().as_deref(), Some("unlock the door"));
    play.says(Command::Use);
    play.wait(45);
    play.walk(80);
    assert_eq!(
        play.prompt().as_deref(),
        Some("climb out"),
        "{:?}",
        play.at()
    );
    play.says(Command::Use);
    assert_eq!(play.cellar().outcome(), Outcome::Escaped);
}

#[test]
fn who_stays_by_the_key_is_caught() {
    let mut play = Play::new(small_room());
    play.takes_the_key();
    play.wait(100);
    assert_eq!(play.cellar().outcome(), Outcome::Playing);
    play.wait(700);
    assert_eq!(play.cellar().outcome(), Outcome::Caught);
}

#[test]
fn the_door_does_not_open_without_the_key() {
    let mut play = Play::new(small_room());
    play.turn_to(-900, 0);
    play.walk(145);
    play.turn_to(0, 0);
    let offered = play.prompt();
    assert!(offered.is_some(), "{:?}", play.at());
    play.says(Command::Use);
    assert_eq!(play.said(), Some("It is locked."));
    play.walk(60);
    assert!(play.at()[0] < 800, "{:?}", play.at());
}

#[test]
fn the_player_stands_still_while_he_reads() {
    let mut play = Play::new(small_room());
    play.turn_to(14_800, 0);
    assert_eq!(play.prompt(), None);
    play.walk(20);
    assert_eq!(
        play.prompt().as_deref(),
        Some("read the letter"),
        "{:?}",
        play.at()
    );
    play.says(Command::Use);
    let page = play.things().objects().page().unwrap();
    assert_eq!(page.text[0], "The key is in the dark corner.");
    let (at, lamp) = (play.at(), *play.cellar().player::<Charge>());
    play.says(AHEAD);
    play.says(Command::Look {
        yaw: 9_000,
        pitch: 0,
    });
    play.wait(120);
    assert_eq!(play.at(), at);
    assert_eq!(*play.cellar().player::<Charge>(), lamp);
    play.says(Command::Look {
        yaw: 18_000,
        pitch: 0,
    });
    play.says(Command::Use);
    assert!(play.things().objects().page().is_none());
    play.says(Command::Look {
        yaw: 18_000,
        pitch: 0,
    });
    play.wait(30);
    assert_ne!(play.at(), at);
}

#[test]
fn a_flask_fills_the_lamp_and_a_checkpoint_and_a_save_place_save() {
    let cellar = open_ground(&[
        r#"{"id": "lamp_oil-a", "kind": "lamp_oil", "at": [180, 300, 150], "set": {"model": "meshes/flask.glb", "seconds": 10}}"#,
        r#"{"id": "save_place-a", "kind": "save_place", "at": [600, 300, 150]}"#,
        r#"{"id": "checkpoint-a", "kind": "checkpoint", "at": [350, 300, 0], "turn": [0, 45, 0], "set": {"size": [100, 100, 200]}}"#,
    ]);
    let mut play = Play::new(cellar);
    let before = play.cellar().player::<Charge>().left;
    assert_eq!(play.prompt().as_deref(), Some("fill the lamp"));
    play.says(Command::Use);
    assert_eq!(play.cellar().player::<Charge>().left, before + 599);
    let mut wanted = Vec::new();
    play.says(AHEAD);
    for _ in 0..105 {
        play.wait(1);
        wanted.extend_from_slice(play.cellar().wanted_saves());
    }
    assert_eq!(wanted, [Wanted::Checkpoint]);
    play.says(STAND);
    assert_eq!(
        play.prompt().as_deref(),
        Some("save the game"),
        "{:?}",
        play.at()
    );
    play.says(Command::Use);
    assert_eq!(play.cellar().wanted_saves(), [Wanted::ByHand]);
    play.wait(1);
    assert_eq!(play.cellar().wanted_saves(), []);
}

#[test]
fn the_small_room_saved_at_any_moment_goes_on_the_same() {
    let mut play = Play::new(small_room());
    play.takes_the_key();
    let mut saves = Vec::new();
    let mut hashes = Vec::new();
    play.turn_to(-6_300, 0);
    play.says(AHEAD);
    for tick in 0..600 {
        if tick == 88 {
            play.log.push(play.runner.tick(), STAND);
        }
        if tick == 95 {
            play.log.push(
                play.runner.tick(),
                Command::Look {
                    yaw: 6_300,
                    pitch: 0,
                },
            );
            play.log.push(play.runner.tick(), Command::Use);
        }
        if tick % 60 == 5 {
            saves.push((
                hashes.len(),
                play.runner.save(Origin::default(), &play.log).unwrap(),
            ));
        }
        play.wait(1);
        hashes.push(play.runner.state_hash());
    }
    for (after, save) in saves {
        let (mut loaded, _) = Runner::load(small_room(), &save).unwrap();
        for (tick, hash) in hashes.iter().enumerate().skip(after) {
            loaded.step(&play.log);
            assert_eq!(loaded.state_hash(), *hash, "saved after {after}, at {tick}");
        }
    }
}

#[test]
fn starting_again_puts_every_thing_back() {
    let mut play = Play::new(small_room());
    play.takes_the_key();
    play.says(Command::Restart);
    play.wait(2);
    assert!(play.things().objects().waiting().is_empty());
    play.takes_the_key();
}

#[test]
fn a_door_works_on_floors_without_a_shape_too() {
    let floors = [100, 300, 500].map(|x| {
        format!(
            r#"{{"id": "mesh-{x}", "kind": "mesh", "at": [{x}, 100, 0], "set": {{"mesh": "meshes/floor.glb", "collision": "none"}}}}"#
        )
    });
    let text = format!(
        r#"{{"format": "tickora-level 0", "objects": [{},
            {{"id": "start-a", "kind": "start", "at": [100, 100, 0]}},
            {{"id": "door-a", "kind": "door", "at": [300, 100, 0], "turn": [0, 180, 0], "set": {{"model": "meshes/door_leaf.glb", "width": 200}}}}]}}"#,
        floors.join(",")
    );
    let plan = Plan::read(text.as_bytes()).unwrap_or_else(|error| panic!("{error}"));
    let mut play = Play::new(Cellar::new(Arc::new(plan), audio_rng(SEED)));
    play.walk(120);
    assert!((200..300).contains(&play.at()[0]), "{:?}", play.at());
    play.says(Command::Use);
    play.wait(60);
    play.walk(60);
    assert!(play.at()[0] > 320, "{:?}", play.at());
}

#[test]
fn letters_say_that_other_things_do_nothing_among_them() {
    let plan = level::open(the_old_cellar()).unwrap();
    assert!(plan.warnings.is_empty());
    let mut level = plan.level().clone();
    let id = tickora_project::ObjectId::new("sound-a").unwrap();
    let mut sound =
        tickora_project::Object::new(id, "sound", [tickora_project::Hundredths::ZERO; 3]);
    let file = tickora_project::Value::Text("audio/lamp.wav".to_string());
    sound.set(plan.project().kinds(), "sound", file).unwrap();
    level.insert(plan.project().kinds(), sound).unwrap();
    let kinds = plan.project().kinds().clone();
    let plan = Plan::of(level, kinds, None).unwrap();
    assert_eq!(plan.warnings.len(), 1);
    assert!(plan.warnings[0].reason.contains("does nothing here"));
    assert!(
        Cellar::new(Arc::new(plan), audio_rng(SEED))
            .things()
            .is_none()
    );
}

#[test]
fn a_checkpoint_saves_and_a_function_runs_where_no_floor_is_solid() {
    let checkpoint = r#"{"id": "checkpoint-a", "kind": "checkpoint", "at": [100, 100, 0]}"#;
    let mut play = Play::new(project(
        "only_a_checkpoint",
        NO_SHAPE,
        "",
        &[checkpoint],
        "",
    ));
    assert_eq!(play.cellar().plan().warnings, []);
    play.wait(1);
    assert_eq!(play.cellar().wanted_saves(), [Wanted::Checkpoint]);

    let light = r#"{"id": "point_light-a", "kind": "point_light", "at": [300, 100, 180]}"#;
    let on = r#", "on": [{"when": "started", "run": "begin"}]"#;
    let script = r#"fn begin(me, who) { say("It is dark."); }"#;
    let mut play = Play::new(project("only_a_light", NO_SHAPE, on, &[light], script));
    play.wait(1);
    assert_eq!(play.said(), Some("It is dark."));
}

#[test]
fn a_noise_made_as_a_note_opens_is_heard_once_it_is_closed() {
    let mut play = Play::new(open_ground(&[
        r#"{"id": "note-a", "kind": "note", "at": [180, 300, 150], "set": {"model": "meshes/flask.glb", "text": ["Hush."]}}"#,
    ]));
    let heard = |play: &Play| play.things().objects().noises().len();
    play.log.push(play.runner.tick(), Command::Lamp);
    play.says(Command::Use);
    assert!(play.things().objects().stands_still());
    play.wait(20);
    assert_eq!(heard(&play), 1);
    play.says(Command::Use);
    assert!(!play.things().objects().stands_still());
    assert_eq!(heard(&play), 1);
    play.wait(1);
    assert_eq!(heard(&play), 0);
}

#[test]
fn letters_say_which_settings_do_nothing_among_them() {
    const ROWS: [&str; 2] = ["#####", "SMDE#"];
    let told = |place: &str, checkpoint: &str, on: &str| -> Vec<String> {
        let text = format!(
            r#"{{"format": "tickora-level 0"{on}, "objects": [
                {{"id": "tiles-a", "kind": "tiles", "at": [0, 0, 0], "set": {{"rows": {ROWS:?}}}}},
                {{"id": "save_place-a", "kind": "save_place", "at": [100, 100, 0]{place}}},
                {{"id": "checkpoint-a", "kind": "checkpoint", "at": [100, 100, 0]{checkpoint}}}]}}"#
        );
        let plan = Plan::read(text.as_bytes()).unwrap_or_else(|error| panic!("{error}"));
        plan.warnings.iter().map(ToString::to_string).collect()
    };
    assert_eq!(
        told("", r#", "set": {"size": [100, 100, 100]}"#, ""),
        [""; 0]
    );
    let told = told(
        r#", "set": {"times": 2, "enabled": false}, "on": [{"when": "saved", "run": "f"}]"#,
        r#", "set": {"once": false}, "on": [{"when": "reached", "run": "f"}]"#,
        r#", "on": [{"when": "started", "run": "f"}]"#,
    );
    let all = told.join("\n");
    assert_eq!(told.len(), 3, "{all}");
    for (id, names) in [
        ("save_place-a", &["\"enabled\"", "\"times\"", "\"on\""][..]),
        ("checkpoint-a", &["\"once\"", "\"on\""][..]),
    ] {
        let line = told.iter().find(|line| line.contains(id)).expect(&all);
        assert!(names.iter().all(|name| line.contains(name)), "{line}");
    }
    assert!(all.contains("of the level"), "{all}");
}

#[test]
fn starting_again_runs_what_started_runs_and_can_be_saved() {
    let on = r#", "on": [{"when": "started", "run": "begin"}]"#;
    let script = r#"fn begin(me, who) { say("Again."); after(1, "later"); } fn later(me, who) { say("Later."); }"#;
    let light = r#"{"id": "point_light-a", "kind": "point_light", "at": [300, 100, 180]}"#;
    let cellar = || project("again", "", on, &[light], script);
    let mut play = Play::new(cellar());
    play.wait(1);
    assert_eq!(play.said(), Some("Again."));
    play.wait(30);
    play.says(Command::Restart);
    play.wait(1);
    assert_eq!(play.said(), Some("Again."));
    play.wait(10);
    let save = play.runner.save(Origin::default(), &play.log).unwrap();
    let (mut loaded, log) = Runner::load(cellar(), &save).unwrap();
    for _ in 0..80 {
        play.wait(1);
        loaded.step(&log);
        assert_eq!(loaded.state_hash(), play.runner.state_hash());
    }
    assert!(play.things().objects().waiting().is_empty());
}

#[test]
fn a_function_that_fails_while_playing_is_told_once() {
    let on = r#", "on": [{"when": "started", "run": "begin"}]"#;
    let script = r#"fn begin(me, who) { after(1, "begin"); object("Nobody").open(); }"#;
    let light = r#"{"id": "point_light-a", "kind": "point_light", "at": [300, 100, 180]}"#;
    let mut play = Play::new(project("a_mistake", "", on, &[light], script));
    play.wait(200);
    let told: Vec<&str> = play.things().mistakes().collect();
    let [mistake, ..] = told.as_slice() else {
        panic!("nothing is told");
    };
    assert!(told.len() <= 2, "{told:?}");
    for word in ["begin", "Nobody"] {
        assert!(mistake.contains(word), "{mistake}");
    }
}

#[test]
fn a_placed_sound_without_a_reach_is_heard_everywhere() {
    let bank = sounds::bank(&ASSETS);
    let falls_off_by = |reach: i32| {
        let id = sounds::placed(&bank, "audio/lamp.wav", Fx::from_int(reach), true).unwrap();
        match bank.get(id).unwrap().attenuation {
            Attenuation::Linear {
                inner_radius,
                falloff_distance,
            } => Some(inner_radius + falloff_distance),
            _ => None,
        }
    };
    assert_eq!(falls_off_by(0), None);
    for (reach, kept) in [(1, 600), (600, 600), (601, 1_200), (90_000, 4_800)] {
        assert_eq!(falls_off_by(reach), Some(Fx::from_int(kept)));
    }
}

#[test]
fn a_sound_starts_over_when_it_is_played_again_and_never_repeats_under_a_note() {
    const FILE: &str = "audio/creature_alert.wav";
    let on = r#", "on": [{"when": "started", "run": "begin"}]"#;
    let script = r#"fn begin(me, who) { object("sound-a").play(); after(0.2, "begin"); }"#;
    let sound = format!(
        r#"{{"id": "sound-a", "kind": "sound", "at": [300, 100, 100], "set": {{"sound": "{FILE}"}}}}"#
    );
    let note = r#"{"id": "note-a", "kind": "note", "at": [180, 100, 150], "set": {"model": "meshes/flask.glb", "text": ["Hush."]}}"#;
    let mut play = Play::new(project("played_again", "", on, &[&sound, note], script));
    let id = sounds::placed(&sounds::bank(&ASSETS), FILE, Fx::from_int(1_000), false).unwrap();
    let seed = |play: &Play| {
        let emitters = play.cellar().what_there_is().query::<SoundEmitter>();
        let mut placed = emitters.iter().filter(|(_, it)| it.sound == id);
        placed.next().map(|(_, it)| it.seed)
    };
    play.wait(1);
    let first = seed(&play);
    assert!(first.is_some());
    play.wait(5);
    assert_eq!(seed(&play), first);
    play.wait(12);
    assert!(seed(&play).is_some() && seed(&play) != first);
    play.says(Command::Use);
    assert!(play.things().objects().stands_still());
    for _ in 0..200 {
        assert_eq!(seed(&play), None);
        play.wait(1);
    }
    play.says(Command::Use);
    play.wait(12);
    assert!(seed(&play).is_some());
}

#[test]
fn steps_ring_inside_an_echo_zone_and_the_state_of_the_game_does_not_know() {
    let in_a_room_with = |amount: u32| {
        let zone = format!(
            r#"{{"id": "echo_zone-a", "kind": "echo_zone", "at": [550, 300, 150], "set": {{"size": [400, 600, 400], "amount": {amount}}}}}"#
        );
        Play::new(open_ground(&[&zone]))
    };
    let (mut rings, mut is_dry) = (in_a_room_with(100), in_a_room_with(0));
    let mut mixers = [Cellar::mixer(), Cellar::mixer()];
    let mut echo_begins_at = None;
    for play in [&mut rings, &mut is_dry] {
        play.turn_to(0, 0);
        play.says(AHEAD);
    }
    for _ in 0..120 {
        rings.wait(1);
        is_dry.wait(1);
        assert_eq!(rings.runner.state_hash(), is_dry.runner.state_hash());
        let wet = Cellar::sound(&mut mixers[0], rings.cellar());
        let dry = Cellar::sound(&mut mixers[1], is_dry.cellar());
        if echo_begins_at.is_none() && wet.frames != dry.frames {
            echo_begins_at = Some(rings.at()[0]);
        }
    }
    let begins_at = echo_begins_at.expect("the steps are heard in the zone");
    assert!((350..550).contains(&begins_at), "{begins_at}");
}
