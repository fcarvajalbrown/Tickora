use std::path::Path;
use std::process::Command;

use serde_json::{Map, Value, json};
use starter_game::cellar::Cellar;
use starter_game::game::Window;
use starter_game::parts::Outcome;
use tickora_app::session::Summary;
use tickora_app::{Device, Game, Names, Options, Place};
use tickora_core::input::InputLog;
use tickora_mcp::scenario::{self, Check};
use tickora_mcp::shot::{self, Shot};
use tickora_mcp::{GameHost, Host};
use tickora_render::Viewport;

const WITH_PINNED_ENDS: [&str; 10] = [
    "door_scare",
    "look",
    "look_hanging_room",
    "look_store_room",
    "look_workshop",
    "lose",
    "small_room_lose",
    "small_room_win",
    "win",
    "workshop",
];

fn passes(scenario: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let run = Command::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(folder)
        .args(["scenario", scenario])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{report}{errors}");
}

#[test]
fn all_ten_scenarios_end_in_their_pinned_hashes() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("scenarios");
    let mut wrong = Vec::new();
    for name in WITH_PINNED_ENDS {
        let mut played = scenario::load(&folder.join(format!("{name}.json"))).unwrap();
        let last = played.run_to;
        played.expect.retain(|it| {
            it.at == last && matches!(it.check, Check::StateHash(_) | Check::ReplayHash(_))
        });
        let mut host = GameHost::<Cellar>::new(played.seed);
        let end = scenario::run(&mut host, &played).unwrap();
        let ends = [
            Check::StateHash(end.state_hash),
            Check::ReplayHash(end.replay_hash),
        ];
        let is_pinned = |end: &Check| played.expect.iter().any(|it| it.check == *end);
        if !end.passed || !ends.iter().all(is_pinned) {
            wrong.push(format!("{name} at {last}: {ends:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_player_can_win() {
    passes("scenarios/win.json");
}

#[test]
fn a_careless_player_loses() {
    passes("scenarios/lose.json");
}

#[test]
fn the_small_room_is_won_with_the_key_and_lost_in_the_corner() {
    passes("scenarios/small_room_win.json");
    passes("scenarios/small_room_lose.json");
}

#[test]
fn the_tools_show_the_text_of_the_window_to_the_ending_but_for_a_save_and_the_words_follow_the_device()
 {
    let scenario: Value = serde_json::from_str(include_str!("../scenarios/win.json")).unwrap();
    let seed = scenario["seed"].as_u64().unwrap_or_default();
    let ticks = scenario["run_to"].as_u64().unwrap() + 60;
    let mut host = GameHost::<Cellar>::new(seed);
    let mut shown = Vec::new();
    let mut at_the_door = None;
    for tick in 0..ticks {
        let batches = scenario["inputs"].as_array().unwrap().iter();
        let now = batches.filter(|batch| batch["at"] == json!(tick));
        let now: Vec<Value> = now
            .flat_map(|batch| batch["inputs"].as_array().unwrap().clone())
            .collect();
        let saves = host
            .sim()
            .prompt()
            .is_some_and(|it| it.text == "save the game");
        let now: Vec<Value> = now
            .into_iter()
            .filter(|input| !(saves && input["type"] == "use"))
            .collect();
        host.step(&now).unwrap();
        shown.push(host.overlay((640, 360)));
        let prompt = host.sim().prompt();
        let offers_the_door = prompt.is_some_and(|prompt| prompt.text == "unlock the door");
        if at_the_door.is_none() && offers_the_door {
            let picture = |overlay| {
                let shot = Shot {
                    overlay,
                    ..shot::from_args(&Map::new(), Viewport::Perspective).unwrap()
                };
                shot::capture(&host, &shot).unwrap().image
            };
            at_the_door = Some((picture(true), picture(false)));
        }
    }
    let (text, alone) = at_the_door.expect("the run opens the door");
    assert_ne!(text, alone);
    assert_eq!(host.sim().outcome(), Outcome::Escaped);

    let mut game = Window::new(
        seed,
        &Options {
            skip_menu: true,
            ..Options::default()
        },
    );
    let log = InputLog::from_bytes(&host.input_log()).unwrap();
    let summary = Summary {
        seed,
        start: None,
        broke: None,
        changed: None,
        level: None,
        ticks,
        state_hash: host.state_hash(),
        replay_hash: host.replay_hash(),
    };
    let sim = Cellar::at(seed, Place::default()).unwrap();
    game.stage_mut().follow_recording(sim, log, &summary);
    game.stage_mut().never_pause();
    for (tick, tools) in shown.iter().enumerate() {
        game.tick();
        let window = game.draw(640, 360).overlay;
        assert!(*tools == window, "the text differs at tick {tick}");
    }
    assert!(!shown[0].is_empty() && !shown[shown.len() - 1].is_empty());
    let with_keys = game.draw(640, 360).overlay;
    game.stage_mut().set_device(Device::Pad(Names::Xbox));
    let with_a_pad = game.draw(640, 360).overlay;
    game.stage_mut().set_device(Device::Pad(Names::PlayStation));
    assert_ne!(with_a_pad, with_keys);
    assert_ne!(game.draw(640, 360).overlay, with_a_pad);
}
