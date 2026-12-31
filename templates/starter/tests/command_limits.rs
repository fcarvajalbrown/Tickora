use starter_game::cellar::Cellar;
use starter_game::command::{Command, MOST_LOOK};
use tickora_app::{Place, Stage};
use tickora_core::save::Save;

fn cellar() -> Cellar {
    Cellar::at(3, Place::named("cellar")).unwrap()
}

#[test]
fn a_command_over_its_limit_never_makes_a_save_that_cannot_be_loaded() {
    let mut stage = Stage::new(cellar(), 3).started_at("cellar");
    stage.step([
        Command::Look {
            yaw: MOST_LOOK + 1,
            pitch: 0,
        },
        Command::Lamp,
    ]);
    stage.step([]);
    assert_eq!(
        stage.refused(),
        Some("\"yaw\" must be an integer from -36000 to 36000, and look had 36001")
    );
    assert_eq!(stage.log().len(), 1);
    let bytes = stage.to_save("starter-game").unwrap().to_bytes().unwrap();
    let save = Save::from_bytes(&bytes).unwrap();
    stage.load(cellar(), &save).unwrap();
    assert_eq!(stage.state_hash(), save.state_hash);
}
