mod support;

use support::{Closures, Game, at, read};
use tickora_core::noise::Location;
use tickora_objects::Prompt;

fn button(id: &str, place: [i32; 3], more: &str) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "trigger", "at": {place:?}, "set": {{"size": [10, 10, 10], "prompt": "press {id}"{more}}}}}"#
    )
}

fn game(objects: &[String]) -> Game<Closures> {
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    Game::new(read(&objects), Closures::default())
}

fn here() -> Location {
    at(0, 0, 0)
}

fn offered(game: &Game<Closures>) -> Option<String> {
    game.prompt(here()).map(|(id, _)| id)
}

#[test]
fn of_two_things_in_reach_the_one_looked_at_wins_and_is_used() {
    let near = button("trigger-near", [70, 30, 170], "");
    let far = button("trigger-far", [110, 0, 170], "");
    let mut game = game(&[near, far]);
    let prompt = Prompt::offer("press trigger-far");
    assert_eq!(
        game.prompt(here()),
        Some(("trigger-far".to_string(), prompt))
    );
    assert_eq!(game.press(here()), Some("trigger-far".to_string()));
    let used = (0, "trigger-far".to_string(), "used".to_string());
    assert_eq!(game.happened(), [used]);
    game.gaze = at(0, 1, 0);
    assert_eq!(offered(&game), None);
    assert_eq!(game.press(here()), None);
    assert_eq!(game.happened().len(), 1);
}

#[test]
fn nothing_is_offered_through_a_wall() {
    let hidden = button("trigger-far", [110, 0, 170], "");
    let seen = button("trigger-near", [70, 25, 170], "");
    let mut game = game(&[hidden, seen]);
    assert_eq!(offered(&game).as_deref(), Some("trigger-far"));
    game.wall = Some(90);
    assert_eq!(offered(&game).as_deref(), Some("trigger-near"));
    game.wall = Some(50);
    assert_eq!(offered(&game), None);
    assert_eq!(game.press(here()), None);
    assert_eq!(game.happened(), []);
}

#[test]
fn of_two_that_are_the_same_the_lowest_id_wins_in_any_order_of_the_file() {
    let twins = ["trigger-a", "trigger-b"].map(|id| button(id, [100, 0, 170], ""));
    let mut turned = twins.clone();
    turned.reverse();
    for objects in [twins, turned] {
        assert_eq!(offered(&game(&objects)).as_deref(), Some("trigger-a"));
    }
}

#[test]
fn what_is_off_or_says_nothing_is_not_offered() {
    let off = button("trigger-off", [100, 0, 170], r#", "enabled": false"#);
    let silent = r#"{"id": "trigger-silent", "kind": "trigger", "at": [90, 0, 170]}"#.to_string();
    let walked = r#"{"id": "exit-walked", "kind": "exit", "at": [90, 0, 170], "set": {"leave_by": "walking_in"}}"#;
    assert_eq!(offered(&game(&[off, silent, walked.to_string()])), None);
}

#[test]
fn a_box_around_the_player_gives_way_to_what_he_looks_at() {
    let hatch = r#"{"id": "exit-hatch", "kind": "exit", "at": [0, 0, 100], "set": {"size": [200, 200, 200]}}"#;
    let button = button("trigger-a", [110, 20, 170], "");
    let mut game = game(&[hatch.to_string(), button]);
    assert_eq!(offered(&game).as_deref(), Some("trigger-a"));
    game.gaze = at(-1, 0, 0);
    let out = Some(("exit-hatch".to_string(), Prompt::offer("climb out")));
    assert_eq!(game.prompt(here()), out);
    assert_eq!(game.press(here()).as_deref(), Some("exit-hatch"));
    assert!(game.objects.has_ended());
    assert_eq!(game.prompt(here()), None);
}
