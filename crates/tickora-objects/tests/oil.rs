mod support;

use support::{Closures, Game, at, read};
use tickora_core::fx::Fx;
use tickora_objects::{OilState, Prompt};
use tickora_play::Charge;
use tickora_project::WhileReading;

const OIL: &str = r#"{"id": "lamp_oil-a", "kind": "lamp_oil", "at": [80, 0, 170],
    "set": {"model": "flask.glb", "seconds": 45, "sound": "pour.wav"}}"#;

#[test]
fn oil_fills_the_lamp_once_and_what_is_too_much_is_lost() {
    for reading in WhileReading::ALL {
        for (left, wanted) in [(0, 45 * 60), (30 * 60, 60 * 60)] {
            let mut game = Game::reading(read(&[OIL]), reading, Closures::default());
            let mut lamp = Charge::new(left, 60 * 60);
            let here = at(0, 0, 0);
            let prompt = game.prompt(here).map(|(_, prompt)| prompt);
            assert_eq!(prompt, Some(Prompt::offer("fill the lamp")));
            assert_eq!(game.press(here).as_deref(), Some("lamp_oil-a"));
            lamp.fill(game.objects.oil_ticks());
            assert_eq!(lamp.left, wanted);
            assert_eq!(game.objects.sounds(), ["pour.wav"]);
            let noise = game.objects.noises()[0];
            assert_eq!(noise.loudness, Fx::from_int(15) / Fx::from_int(100));
            assert_eq!(game.prompt(here), None);
            game.load(game.save()).unwrap();
            assert_eq!(
                *game.world.query::<OilState>()[0].1,
                OilState { taken: true }
            );
            game.step(here, Some("lamp_oil-a"));
            assert_eq!(game.objects.oil_ticks(), 0);
            assert_eq!(game.happened(), []);
        }
    }
}
