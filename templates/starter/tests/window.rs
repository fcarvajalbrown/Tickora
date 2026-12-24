use std::time::Duration;

use starter_game::game::Window;
use starter_game::parts::Lamp;
use tickora_app::{Game, KeyCode, KeyInput, Options, advance};
use tickora_core::noise::Location;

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
