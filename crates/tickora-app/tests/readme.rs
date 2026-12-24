use std::collections::BTreeSet;

use tickora_render::{AdapterChoice, Renderer};

include!("../examples/look_around.rs");

const PICTURES: &str = "LOOK_AROUND_PICTURES";

#[test]
fn the_readme_shows_the_example_word_for_word() {
    let readme = include_str!("../README.md");
    let example = include_str!("../examples/look_around.rs");
    assert!(readme.contains(&format!("```rust,no_run\n{example}```\n")));
}

#[test]
fn turning_the_mouse_turns_the_lit_room() {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut game = LookAround::new(1, &Options::default());
    game.focus(true);
    let mut seen = BTreeSet::new();
    for turn in 0..4 {
        let picture = game.draw(640, 360);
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
        let shades: BTreeSet<_> = image.pixels.chunks(4).collect();
        assert!(shades.len() > 50, "turn {turn}: {} colours", shades.len());
        if let Some(folder) = std::env::var_os(PICTURES) {
            let path = std::path::Path::new(&folder).join(format!("look_around_{turn}.png"));
            std::fs::write(path, image.to_png().unwrap()).unwrap();
        }
        assert!(seen.insert(image.pixels), "turn {turn} changed nothing");
        game.mouse(1_800.0, 0.0);
        game.tick();
    }
    assert_eq!(game.stage().sim().yaw, 0);
}
