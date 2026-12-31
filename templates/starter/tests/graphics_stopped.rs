use std::path::{Path, PathBuf};
use std::time::Duration;

use starter_game::game::Window;
use starter_game::parts::Outcome;
use tickora_app::front::{BY_HAND, CHECKPOINT, Pick};
use tickora_app::{Game, KeyCode, KeyInput, Options, Saves, advance};
use tickora_project::Saving;

const HAND_BEFORE: &str = "hand_before";

fn corridor(name: &str, saving: Saving) -> PathBuf {
    let project =
        std::env::temp_dir().join(format!("starter-graphics-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(project.join("levels")).unwrap();
    let about = format!(
        r#"{{"format": "tickora-project 0", "name": "Corridor", "saving": "{}"}}"#,
        saving.name()
    );
    std::fs::write(project.join("tickora.json"), about).unwrap();
    let floors = [100, 300, 500, 700, 900].into_iter().flat_map(|x| {
        [100, 300, 500].map(|y| {
            format!(
                r#"{{"id": "mesh-{x}x{y}", "kind": "mesh", "at": [{x}, {y}, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
            )
        })
    });
    let things = [
        r#"{"id": "start-a", "kind": "start", "at": [100, 300, 0]}"#,
        r#"{"id": "creature-a", "kind": "creature", "at": [800, 300, 0], "set": {"catches_at": 200, "prowl_speed": 0, "search_speed": 0, "hunt_speed": 0, "hears_to": 0, "sees_lit_to": 0, "sees_dark_to": 0}}"#,
    ];
    let objects: Vec<String> = floors.chain(things.map(str::to_string)).collect();
    let level = format!(
        r#"{{"format": "tickora-level 0", "objects": [{}]}}"#,
        objects.join(",")
    );
    std::fs::write(project.join("levels/corridor.level.json"), level).unwrap();
    project
}

fn opened(project: &Path, at_the_title: bool) -> Window {
    let options = Options {
        data: Some(project.join("data")),
        project: Some(project.to_path_buf()),
        skip_menu: !at_the_title,
        ..Options::default()
    };
    let mut game = Window::new(3, &options);
    game.focus(true);
    game
}

fn saves(project: &Path) -> Saves {
    Saves::new(&project.join("data"), Window::NAME)
}

fn run(game: &mut Window, frames: u32) {
    for _ in 0..frames {
        advance(game, Duration::from_millis(17), |_, _| {});
    }
}

fn walks_until_caught(game: &mut Window) {
    game.key(KeyInput {
        code: KeyCode::KeyW,
        pressed: true,
        repeat: false,
        synthetic: false,
    });
    for _ in 0..600 {
        if game.stage().sim().outcome() == Outcome::Caught {
            return;
        }
        run(game, 1);
    }
    panic!("the creature never caught the player");
}

fn saved_by_hand_before(project: &Path, game: &mut Window) -> u64 {
    run(game, 10);
    let save = game.stage().to_save(Window::NAME).unwrap();
    saves(project).write(BY_HAND, &save).unwrap();
    save.tick
}

#[test]
fn a_game_that_may_be_saved_from_the_menu_is_saved_and_the_older_save_is_kept() {
    let project = corridor("menu", Saving::Menu);
    let mut game = opened(&project, false);
    let older = saved_by_hand_before(&project, &mut game);
    run(&mut game, 40);
    let tick = game.stage().ticks();
    let state = game.stage().state_hash();
    let said = game.keep_progress();
    assert!(said.contains("was saved just now"), "{said}");
    let newest = saves(&project).read(BY_HAND).unwrap();
    assert_eq!((newest.tick, newest.state_hash), (tick, state));
    assert_eq!(saves(&project).read(HAND_BEFORE).unwrap().tick, older);
    drop(game);
    let again = opened(&project, true);
    assert_eq!(again.offers()[0], Pick::Continue);
}

#[test]
fn a_game_that_forbids_saving_here_is_not_saved_and_says_what_is_kept() {
    for saving in [Saving::Places, Saving::Automatic] {
        let project = corridor(saving.name(), saving);
        let mut game = opened(&project, false);
        run(&mut game, 40);
        let said = game.keep_progress();
        assert!(said.contains("no saved game"), "{said}");
        assert!(!saves(&project).path(BY_HAND).exists());
        assert!(!saves(&project).path(CHECKPOINT).exists());
        let older = saved_by_hand_before(&project, &mut game);
        run(&mut game, 40);
        let said = game.keep_progress();
        assert!(said.contains("saved before are kept"), "{said}");
        assert_eq!(saves(&project).read(BY_HAND).unwrap().tick, older);
    }
}

#[test]
fn the_title_screen_and_a_caught_player_overwrite_no_save() {
    let project = corridor("title", Saving::Menu);
    let mut game = opened(&project, false);
    let older = saved_by_hand_before(&project, &mut game);
    drop(game);
    let mut at_the_title = opened(&project, true);
    run(&mut at_the_title, 40);
    at_the_title.keep_progress();
    assert_eq!(saves(&project).read(BY_HAND).unwrap().tick, older);
    drop(at_the_title);

    let mut game = opened(&project, false);
    walks_until_caught(&mut game);
    let said = game.keep_progress();
    assert!(said.contains("saved before are kept"), "{said}");
    assert_eq!(saves(&project).read(BY_HAND).unwrap().tick, older);
    assert!(!saves(&project).path(HAND_BEFORE).exists());
}

#[test]
fn a_game_paused_since_the_card_was_lost_is_saved_when_it_is_given_up() {
    let project = corridor("dark", Saving::Menu);
    let mut game = opened(&project, false);
    run(&mut game, 40);
    let tick = game.stage().ticks();
    game.focus(false);
    let said = game.keep_progress();
    assert!(said.contains("was saved just now"), "{said}");
    assert_eq!(saves(&project).read(BY_HAND).unwrap().tick, tick);
}
