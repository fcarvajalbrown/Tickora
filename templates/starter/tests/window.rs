use std::time::Duration;

use serde_json::{Map, Value, json};
use starter_game::cellar::{Action as Near, Cellar};
use starter_game::game::Window;
use starter_game::parts::{Lamp, Outcome};
use tickora_app::session::Summary;
use tickora_app::{Game, KeyCode, KeyInput, Options, advance};
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_mcp::shot::{self, Shot};
use tickora_mcp::{GameHost, Host};
use tickora_render::Viewport;

fn key(game: &mut Window, code: KeyCode, pressed: bool) {
    game.key(KeyInput {
        code,
        pressed,
        repeat: false,
        synthetic: false,
    });
}

fn run(game: &mut Window, frames: u32) {
    for _ in 0..frames {
        advance(game, Duration::from_millis(10), |_, _| {});
    }
}

#[test]
fn keys_walk_switch_the_lamp_and_start_again() {
    let mut game = Window::new(3, &Options::default());
    game.focus(true);
    let start: Location = *game.stage().sim().player();
    key(&mut game, KeyCode::KeyF, true);
    key(&mut game, KeyCode::KeyW, true);
    run(&mut game, 60);
    let cellar = game.stage().sim();
    assert_ne!(*cellar.player::<Location>(), start);
    assert!(!cellar.player::<Lamp>().on);
    key(&mut game, KeyCode::KeyW, false);
    key(&mut game, KeyCode::KeyR, true);
    run(&mut game, 5);
    assert_eq!(*game.stage().sim().player::<Location>(), start);
}

#[test]
fn a_paused_game_stands_still_and_says_so() {
    let mut game = Window::new(3, &Options::default());
    game.focus(true);
    let opening = game.draw(640, 360).overlay.len();
    key(&mut game, KeyCode::Escape, true);
    run(&mut game, 60);
    assert_eq!(game.stage().ticks(), 0);
    let paused = game.draw(640, 360).overlay.len();
    assert!(opening > 0 && paused > 0 && paused != opening);
}

#[test]
fn the_tools_show_the_text_of_the_window_from_the_opening_to_the_ending() {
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
        host.step(&now).unwrap();
        shown.push(host.overlay((640, 360)));
        if at_the_door.is_none() && host.sim().action() == Some(Near::OpenDoor) {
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

    let mut game = Window::new(seed, &Options::default());
    let log = InputLog::from_bytes(&host.input_log()).unwrap();
    let summary = Summary {
        seed,
        start: None,
        level: None,
        ticks,
        state_hash: host.state_hash(),
        replay_hash: host.replay_hash(),
    };
    let sim = Cellar::at(seed, None).unwrap();
    game.stage_mut().follow_recording(sim, log, &summary);
    game.stage_mut().never_pause();
    for (tick, tools) in shown.iter().enumerate() {
        game.tick();
        let window = game.draw(640, 360).overlay;
        assert!(*tools == window, "the text differs at tick {tick}");
    }
    assert!(!shown[0].is_empty() && !shown[shown.len() - 1].is_empty());
}
