use rooms::game::Window;
use tickora_app::pictures::{hold, play_in_pictures, tap};
use tickora_app::{Action, Game, KeyCode, Options, Running};

#[test]
fn every_picture_of_a_walk_a_jump_the_dark_and_the_pause_can_be_drawn() {
    let mut running = Running::<Window>::start(3, &Options::default()).unwrap();
    running.focus(true);
    running.hold_mouse(true);
    let shown = play_in_pictures(&mut running, 900, |running, tick| {
        if (100..460).contains(&tick) {
            running.mouse(8.0, if tick < 280 { 1.0 } else { -1.0 });
        }
        match tick {
            30 => hold(running, KeyCode::KeyW, true),
            90 => tap(running, KeyCode::Space),
            200 => hold(running, KeyCode::ControlLeft, true),
            300 => hold(running, KeyCode::ControlLeft, false),
            400 => tap(running, KeyCode::KeyF),
            500 | 540 => tap(running, KeyCode::Escape),
            600 => tap(running, KeyCode::KeyF),
            800 => tap(running, KeyCode::KeyR),
            _ => Action::Stay,
        };
        (running.game().stage().paused(), tick / 100)
    })
    .unwrap_or_else(|error| panic!("{error}"));
    println!("{shown:?}");
    assert_eq!(shown.parts.len(), 10);
}
