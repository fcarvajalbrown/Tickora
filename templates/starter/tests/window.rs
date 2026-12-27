use std::path::PathBuf;
use std::time::Duration;

use starter_game::cellar::Cellar;
use starter_game::game::{Key, Window};
use starter_game::parts::Lamp;
use tickora_app::bindings::Press;
use tickora_app::front::Pick;
use tickora_app::pad::Axis;
use tickora_app::session;
use tickora_app::{
    Action, Device, Game, KeyCode, KeyInput, Names, Options, PadButton, PadEvent, Place, Running,
    advance,
};
use tickora_core::noise::Location;
use tickora_play::Mover;
use tickora_play::mover::distance;

fn at_once() -> Options {
    Options {
        skip_menu: true,
        ..Options::default()
    }
}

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
    let mut game = Window::new(3, &at_once());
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
    let mut game = Window::new(3, &at_once());
    game.focus(true);
    run(&mut game, 5);
    let (opening, ticks) = (game.draw(640, 360).overlay.len(), game.stage().ticks());
    key(&mut game, KeyCode::Escape, true);
    run(&mut game, 60);
    assert_eq!(game.stage().ticks(), ticks);
    let paused = game.draw(640, 360).overlay.len();
    assert!(opening > 0 && paused > 0 && paused != opening);
}

fn plugged(data: Option<PathBuf>) -> Running<Window> {
    let options = Options { data, ..at_once() };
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
