use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Map, Value, json};
use starter_game::cellar::{Action as Near, Cellar};
use starter_game::game::{Key, Window};
use starter_game::parts::{Lamp, Outcome};
use starter_game::pause::Pick;
use tickora_app::bindings::Press;
use tickora_app::pad::Axis;
use tickora_app::session::{self, Summary};
use tickora_app::{
    Action, Device, Game, KeyCode, KeyInput, Names, Options, PadButton, PadEvent, Place, Running,
    advance,
};
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_mcp::shot::{self, Shot};
use tickora_mcp::{GameHost, Host};
use tickora_play::Mover;
use tickora_play::mover::distance;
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
fn the_tools_show_the_text_of_the_window_to_the_ending_and_the_words_follow_the_device() {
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
        broke: None,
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

fn plugged(data: Option<PathBuf>) -> Running<Window> {
    let options = Options {
        data,
        ..Options::default()
    };
    let mut running = Running::<Window>::start(3, &options).unwrap();
    running.focus(true);
    running.hold_mouse(true);
    running.pad(0, PadEvent::PluggedIn(Names::PlayStation));
    running
}

fn push(running: &mut Running<Window>, button: PadButton, pressed: bool) -> Action {
    running.pad(0, PadEvent::Button(button, pressed))
}

fn tap(running: &mut Running<Window>, button: PadButton) -> Action {
    let action = push(running, button, true);
    push(running, button, false);
    action
}

fn frames(running: &mut Running<Window>, count: u32) {
    (0..count).for_each(|_| {
        running.frame(Duration::from_millis(17));
    });
}

fn mover(running: &Running<Window>) -> Mover {
    *running.game().stage().sim().player()
}

#[test]
fn a_controller_walks_at_the_speed_of_its_stick_and_the_run_replays() {
    let walked = |up: f32| {
        let mut running = plugged(None);
        frames(&mut running, 2);
        let from: Location = *running.game().stage().sim().player();
        running.pad(0, PadEvent::Axis(Axis::MoveUp, up));
        frames(&mut running, 30);
        let stage = running.game().stage();
        let to: Location = *stage.sim().player();
        let again = session::replay(
            Cellar::at(3, Place::default()).unwrap(),
            stage.log(),
            3,
            stage.ticks(),
        );
        assert_eq!(again.replay_hash().hash, stage.summary().replay_hash);
        distance(from, to).to_f64()
    };
    let (slow, full) = (walked(0.6), walked(1.0));
    assert_eq!(walked(0.1), 0.0);
    assert!(
        full > 40.0 && (slow / full - 0.5).abs() < 0.05,
        "{slow} {full}"
    );
}

#[test]
fn a_controller_looks_runs_and_uses_the_lamp() {
    let mut running = plugged(None);
    let yaw = mover(&running).yaw;
    running.pad(0, PadEvent::Axis(Axis::LookRight, 1.0));
    frames(&mut running, 20);
    assert_ne!(mover(&running).yaw, yaw);
    running.pad(0, PadEvent::Axis(Axis::LookRight, 0.0));
    let lit = |running: &Running<Window>| running.game().stage().sim().player::<Lamp>().on;
    let before = lit(&running);
    tap(&mut running, PadButton::West);
    running.pad(0, PadEvent::Axis(Axis::MoveUp, 1.0));
    tap(&mut running, PadButton::LeftStick);
    frames(&mut running, 2);
    assert!(lit(&running) != before && mover(&running).running);
    running.pad(0, PadEvent::Axis(Axis::MoveUp, 0.0));
    frames(&mut running, 2);
    assert!(!mover(&running).running && mover(&running).lean == [0, 0]);
}

#[test]
fn a_controller_unplugged_while_walking_stops_the_player_and_opens_the_menu() {
    let mut running = plugged(None);
    running.pad(0, PadEvent::Axis(Axis::MoveUp, 1.0));
    push(&mut running, PadButton::LeftStick, true);
    frames(&mut running, 10);
    assert!(mover(&running).running);
    assert_eq!(running.pad(0, PadEvent::Unplugged), Action::ReleaseMouse);
    let ticks = running.game().stage().ticks();
    frames(&mut running, 10);
    assert_eq!(running.game().stage().ticks(), ticks);
    let go_on = KeyInput {
        code: KeyCode::Escape,
        pressed: true,
        repeat: false,
        synthetic: false,
    };
    assert_eq!(running.key(go_on), Action::TakeMouse);
    let at: Location = *running.game().stage().sim().player();
    frames(&mut running, 10);
    assert!(running.game().stage().ticks() > ticks);
    let mover = mover(&running);
    assert!(!mover.running && mover.lean == [0, 0]);
    assert_eq!(*running.game().stage().sim().player::<Location>(), at);
}

#[test]
fn the_controls_are_changed_with_a_controller_alone_and_kept_for_the_next_start() {
    let data = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("controls");
    let _ = std::fs::remove_dir_all(&data);
    let mut running = plugged(Some(data.clone()));
    tap(&mut running, PadButton::Start);
    let controls = running
        .game()
        .offers()
        .iter()
        .position(|pick| *pick == Pick::Controls);
    (0..controls.unwrap()).for_each(|_| {
        tap(&mut running, PadButton::Down);
    });
    tap(&mut running, PadButton::South);
    (0..5).for_each(|_| {
        tap(&mut running, PadButton::Down);
    });
    tap(&mut running, PadButton::South);
    running.pad(0, PadEvent::Axis(Axis::MoveUp, 1.0));
    running.pad(0, PadEvent::Axis(Axis::MoveUp, 0.0));
    tap(&mut running, PadButton::North);
    let north = Press::Pad(PadButton::North);
    assert_eq!(running.game().controls().act(north), Some(Key::Lamp));
    tap(&mut running, PadButton::East);
    assert_eq!(tap(&mut running, PadButton::East), Action::TakeMouse);
    drop(running);
    let running = plugged(Some(data));
    assert_eq!(running.game().controls().act(north), Some(Key::Lamp));
    let pad = Device::Pad(Names::PlayStation);
    assert_eq!(running.game().controls().shown(Key::Lamp, pad), "Triangle");
    assert_eq!(
        running.game().controls().shown(Key::Lamp, Device::Keys),
        "F"
    );
}
