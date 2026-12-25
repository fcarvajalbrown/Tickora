use std::fs;
use std::time::Duration;

use tickora_app::{Running, advance, measure, run_from};
use tickora_render::{AdapterChoice, Renderer};

use super::*;

const FRAME: Duration = Duration::from_millis(10);

fn key(code: KeyCode, pressed: bool) -> KeyInput {
    KeyInput {
        code,
        pressed,
        repeat: false,
        synthetic: false,
    }
}

fn started() -> OneRoom {
    let mut game = OneRoom::new(3, &Options::default());
    game.focus(true);
    game
}

fn walk(game: &mut OneRoom, code: KeyCode, frames: u32) -> u32 {
    let mut sound = OneRoom::sound().unwrap();
    let mut loudest = 0;
    game.key(key(code, true));
    for _ in 0..frames {
        advance(game, FRAME, |room, _| {
            let block = (sound.render)(&mut sound.mixer, room);
            loudest = loudest.max(block.summary.peak[0]);
        });
    }
    game.key(key(code, false));
    loudest
}

#[test]
fn the_player_walks_looks_and_stops_in_the_far_corner() {
    let mut game = started();
    let start = game.stage().sim().at;
    assert_eq!(walk(&mut game, KeyCode::KeyQ, 20), 0);
    assert_eq!(game.stage().sim().at, start);
    assert!(walk(&mut game, KeyCode::KeyW, 600) > 0);
    let wall = Fx::from_int(5 * TILE_CM - WALKER.half_width_cm);
    let corner = game.stage().sim().at;
    assert_eq!((corner.x, corner.y), (wall, wall));
    let before = game.draw(320, 240).scene.camera;
    game.mouse(200.0, 0.0);
    let looked = game.draw(320, 240).scene.camera;
    assert!((looked.rotation.yaw - before.rotation.yaw - 10.0).abs() < 1e-9);
    walk(&mut game, KeyCode::KeyQ, 5);
    assert_eq!(game.stage().sim().mover.yaw, ACROSS_THE_ROOM + 1_000);
}

#[test]
fn escape_and_a_lost_focus_pause_and_a_click_goes_on() {
    let mut game = started();
    assert!(game.draw(320, 240).overlay.is_empty());
    assert_eq!(game.key(key(KeyCode::Escape, true)), Action::ReleaseMouse);
    walk(&mut game, KeyCode::KeyW, 20);
    assert_eq!(game.stage().ticks(), 0);
    assert!(!game.wants_mouse() && !game.draw(320, 240).overlay.is_empty());
    assert_eq!(game.click(), Action::TakeMouse);
    walk(&mut game, KeyCode::KeyW, 20);
    let ticks = game.stage().ticks();
    assert!(ticks > 0);
    game.focus(false);
    assert!(!game.focus(true));
    walk(&mut game, KeyCode::KeyW, 20);
    assert_eq!(game.stage().ticks(), ticks);
}

#[test]
fn a_saved_session_replays_from_the_command_line() {
    let directory = std::env::temp_dir().join(format!("one-room-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    let path = directory.join("1.tkil");
    let mut game = started();
    game.stage_mut().record_to(path.clone());
    walk(&mut game, KeyCode::KeyW, 60);
    game.mouse(300.0, -40.0);
    walk(&mut game, KeyCode::KeyD, 60);
    drop(game);
    let replay = || {
        let arguments = ["--replay".to_string(), path.display().to_string()];
        run_from::<OneRoom>(arguments)
    };
    assert_eq!(replay(), 0);
    let sidecar = path.with_extension("txt");
    let text = fs::read_to_string(&sidecar).unwrap();
    fs::write(&sidecar, text.replace("seed=3", "seed=4")).unwrap();
    assert_eq!(replay(), 1);
    fs::remove_file(&sidecar).unwrap();
    assert_eq!(replay(), 2);
    fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn the_command_line_offers_only_what_the_game_has() {
    let run = |line: &str| run_from::<OneRoom>(line.split_whitespace().map(str::to_string));
    assert_eq!(run("--help"), 0);
    assert_eq!(run("--skip-menu"), 2);
    assert_eq!(run("--start attic"), 2);
    let help = tickora_app::options::help(
        OneRoom::NAME,
        tickora_app::options::Offers::default(),
        &OneRoom::starts(None),
        OneRoom::HELP,
    );
    assert!(
        help.contains("--replay") && help.contains("begin: room, hall\n") && !help.contains("menu")
    );
}

#[test]
fn the_room_is_drawn_and_measured_with_no_window() {
    let choice = AdapterChoice::from_env().unwrap();
    {
        let renderer = Renderer::new(choice).unwrap();
        let picture = started().draw(640, 360);
        let (image, _) = renderer
            .render3(
                &picture.scene,
                &picture.scene.camera,
                picture.view,
                &picture.display,
                640,
                360,
            )
            .unwrap();
        let shades: std::collections::BTreeSet<_> = image.pixels.chunks(4).collect();
        assert!(shades.len() > 50, "{} colours", shades.len());
        if let Some(path) = std::env::var_os("ONE_ROOM_PICTURE") {
            fs::write(path, image.to_png().unwrap()).unwrap();
        }
    }
    let options = Options {
        size: Some((320, 240)),
        ..Options::default()
    };
    let text = measure::headless::<OneRoom>(&options, 0.2, choice)
        .unwrap()
        .text;
    assert!(text.contains("resolution: 320x240") && text.contains("median_ms"));
    assert!(text.contains("gpu_shadows: ") || text.contains("effects: not timed"));
}

enum Did {
    Key(KeyCode, bool),
    Mouse(f64, f64),
    Frames(u32),
}

const WALK: [Did; 9] = [
    Did::Key(KeyCode::KeyW, true),
    Did::Frames(90),
    Did::Mouse(301.5, -40.25),
    Did::Frames(1),
    Did::Key(KeyCode::KeyD, true),
    Did::Frames(77),
    Did::Key(KeyCode::KeyW, false),
    Did::Mouse(-1_700.0, 12.0),
    Did::Frames(140),
];

fn walked_directly() -> OneRoom {
    let mut game = started();
    for did in &WALK {
        match *did {
            Did::Key(code, pressed) => {
                let _ = game.key(key(code, pressed));
            }
            Did::Mouse(dx, dy) => game.mouse(dx, dy),
            Did::Frames(count) => (0..count).for_each(|_| advance(&mut game, FRAME, |_, _| {})),
        }
    }
    game
}

fn walk_through(running: &mut Running<OneRoom>) {
    for did in &WALK {
        match *did {
            Did::Key(code, pressed) => {
                let _ = running.key(key(code, pressed));
            }
            Did::Mouse(dx, dy) => running.mouse(dx, dy),
            Did::Frames(count) => {
                for _ in 0..count {
                    let _ = running.frame(FRAME);
                }
            }
        }
    }
}

fn hosted(options: &Options) -> Running<OneRoom> {
    let mut running = Running::start(3, options).unwrap();
    assert_eq!(running.focus(true), Action::TakeMouse);
    running.hold_mouse(true);
    running
}

#[test]
fn a_host_without_a_window_gets_the_same_hashes_as_the_game_alone() {
    let mut running = hosted(&Options::default());
    walk_through(&mut running);
    let direct = walked_directly().stage().summary();
    let through = running.game().stage().summary();

    assert_eq!(direct.ticks, 184);
    assert_eq!(direct.replay_hash, 0x8637_e8e6_49a5_c18c);
    assert_eq!(
        (through.ticks, through.state_hash, through.replay_hash),
        (direct.ticks, direct.state_hash, direct.replay_hash)
    );
}

#[test]
fn a_named_level_is_played_saved_and_replayed_without_a_window() {
    let directory = std::env::temp_dir().join(format!("one-room-hall-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    let path = directory.join("1.tkil");
    let options = Options {
        start: Some("hall".to_string()),
        ..Options::default()
    };
    let mut running = hosted(&options);
    running.game_mut().stage_mut().record_to(path.clone());
    walk_through(&mut running);
    assert_eq!(running.draw(320, 240).scene.instances.len(), 48);
    let end = running.game().stage().sim().at;
    assert_eq!(end.x, Fx::from_int(2 * TILE_CM - WALKER.half_width_cm));
    assert!(end.y > Fx::from_int(4 * TILE_CM), "{end:?}");
    drop(running);
    let saved = fs::read_to_string(path.with_extension("txt")).unwrap();
    assert!(saved.contains("start=hall\nlevel="), "{saved}");
    let arguments = ["--replay".to_string(), path.display().to_string()];
    assert_eq!(run_from::<OneRoom>(arguments), 0);
    fs::remove_dir_all(&directory).unwrap();
}
