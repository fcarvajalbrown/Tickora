use std::time::Duration;

use rooms::game::Window;
use tickora_app::{Game, KeyCode, KeyInput, Options, advance};
use tickora_core::noise::Location;
use tickora_physics::{CharacterMovement, Size};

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
fn keys_walk_jump_crouch_and_start_again() {
    let mut game = Window::new(3, &Options::default());
    game.focus(true);
    let feet = |game: &Window| *game.stage().sim().player::<Location>();
    let start = feet(&game);
    run(&mut game, 5);
    key(&mut game, KeyCode::Space, true);
    run(&mut game, 15);
    assert!((feet(&game).z - start.z).to_f64() > 20.0);
    key(&mut game, KeyCode::Space, false);
    run(&mut game, 100);
    key(&mut game, KeyCode::ControlLeft, true);
    key(&mut game, KeyCode::KeyW, true);
    run(&mut game, 60);
    let size = |game: &Window| game.stage().sim().player::<CharacterMovement>().size;
    assert_eq!(size(&game), Size::Crouching);
    assert_ne!(feet(&game), start);
    key(&mut game, KeyCode::ControlLeft, false);
    run(&mut game, 5);
    assert_eq!(size(&game), Size::Standing);
    key(&mut game, KeyCode::KeyW, false);
    key(&mut game, KeyCode::KeyR, true);
    run(&mut game, 5);
    assert_eq!(feet(&game), start);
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
