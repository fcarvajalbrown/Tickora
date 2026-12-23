use std::fs;
use std::time::Duration;

use tickora_app::{advance, measure, run_from};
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
    let help = tickora_app::options::help(OneRoom::NAME, OneRoom::HAS_MENU, OneRoom::HELP);
    assert!(help.contains("--replay") && !help.contains("menu"));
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
    let text = measure::headless::<OneRoom>(&options, 0.2, choice).unwrap();
    assert!(text.contains("resolution: 320x240") && text.contains("median_ms"));
}
