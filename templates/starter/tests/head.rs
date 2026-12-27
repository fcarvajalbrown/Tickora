use std::time::Duration;

use starter_game::game::Window;
use tickora_app::settings::Field;
use tickora_app::{Game, KeyCode, KeyInput, Options, advance};

const FRAMES: usize = 90;

fn walks(steps_less: u32) -> (Vec<f64>, u64) {
    let options = Options {
        skip_menu: true,
        ..Options::default()
    };
    let mut game = Window::new(3, &options);
    for _ in 0..steps_less {
        game.front_mut().settings.turn(Field::HeadMovement, -1);
    }
    game.focus(true);
    game.key(KeyInput {
        code: KeyCode::KeyW,
        pressed: true,
        repeat: false,
        synthetic: false,
    });
    let mut heights = Vec::new();
    for _ in 0..FRAMES {
        advance(&mut game, Duration::from_millis(10), |_, _| {});
        heights.push(game.draw(320, 240).scene.camera.location[2]);
    }
    (heights, game.stage().state_hash())
}

#[test]
fn walking_sways_the_view_as_far_as_the_setting_says_and_never_changes_the_hash() {
    let (none, hash) = walks(10);
    let (half, hash_at_half) = walks(5);
    let (full, hash_at_full) = walks(0);
    assert_eq!([hash_at_half, hash_at_full], [hash; 2]);
    let mut deepest: f64 = 0.0;
    for frame in 0..FRAMES {
        let still = none[frame];
        assert!((still - none[0]).abs() < 0.5, "{still}");
        let [half, full] = [half[frame], full[frame]].map(|height| still - height);
        assert!((half * 2.0 - full).abs() < 1e-6, "{half} {full}");
        deepest = deepest.max(full);
    }
    assert!((1.5..=2.1).contains(&deepest), "{deepest}");
}
