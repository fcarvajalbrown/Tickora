use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::level::{Plan, names, open};
use starter_game::look;
use tickora_app::{Game, Options};
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_mcp::Playable;
use tickora_render::Scene3;

const ROOM: &str = "empty_room";

fn level(objects: &str) -> Result<Plan, String> {
    let text =
        format!(r#"{{"format": "tickora-level 0", "name": "Test", "objects": [{objects}]}}"#);
    Plan::read(text.as_bytes())
}

fn refusal(objects: &str) -> String {
    level(objects).err().expect("the level is refused")
}

fn floor(id: &str, at: [i32; 3]) -> String {
    format!(
        r#"{{"id": "{id}", "kind": "mesh", "at": {at:?}, "set": {{"mesh": "meshes/floor.glb"}}}}"#
    )
}

fn start(id: &str, x: i32, y: i32) -> String {
    format!(r#"{{"id": "{id}", "kind": "start", "at": [{x}, {y}, 0], "turn": [0, -90, 0]}}"#)
}

fn picture(cellar: &Cellar) -> Scene3 {
    look::scene(cellar, 0, look::eye(cellar))
}

fn walked(level: &str, ticks: u32, commands: &[Command]) -> Location {
    let mut runner = Runner::new(Cellar::at(1, Some(level)).unwrap(), 1);
    let mut log = InputLog::new();
    for command in commands {
        log.push(0, *command);
    }
    for _ in 0..ticks {
        runner.step(&log);
    }
    *runner.sim().player()
}

const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};

#[test]
fn every_level_opens_and_shows_all_it_holds() {
    let names = names();
    assert!(!names.is_empty());
    assert_eq!(Window::starts(), names);
    for name in names {
        let cellar = Cellar::at(1, Some(&name)).unwrap_or_else(|error| panic!("{error}"));
        let warnings = &cellar.plan().parts().warnings;
        assert!(warnings.is_empty(), "{name}: {warnings:?}");
        assert!(!picture(&cellar).instances.is_empty(), "{name}");
        let options = Options {
            start: Some(name.clone()),
            ..Options::default()
        };
        let window = Window::new(1, &options);
        assert_eq!(window.stage().start(), Some(name.as_str()));
        assert!(Window::level(Some(&name)).is_some());
    }
    assert!(Cellar::at(1, Some("attic")).is_err());
    assert_eq!(Window::level(Some("attic")), None);
}

#[test]
fn a_game_with_no_level_named_starts_in_the_first_one() {
    let first = Cellar::start(1);
    let named = Cellar::at(1, Some("cellar")).unwrap();
    assert_eq!(first.plan().grid, named.plan().grid);
    assert_eq!(Window::level(None), Window::level(Some("cellar")));
    assert_ne!(Window::level(None), Window::level(Some(ROOM)));
}

#[test]
fn the_player_walks_in_the_empty_room_and_its_walls_stop_him() {
    let from = walked(ROOM, 0, &[]);
    let near = walked(ROOM, 30, &[AHEAD]);
    assert_eq!((near.x - from.x).floor_to_int(), 120);
    assert_eq!(near.y, from.y);
    let far = walked(ROOM, 600, &[AHEAD]);
    assert_eq!(far.x.floor_to_int(), 800 - 30);
    let sideways = Command::Look {
        yaw: 9_000,
        pitch: 0,
    };
    let right = walked(ROOM, 600, &[sideways, AHEAD]);
    assert_eq!(right.y.floor_to_int(), 800 - 30);
}

#[test]
fn nothing_hunts_and_nothing_ends_in_the_empty_room() {
    let cellar = Cellar::at(1, Some(ROOM)).unwrap();
    assert!(cellar.creature::<Location>().is_none());
    assert_eq!(cellar.action(), None);
    let options = |start: &str| Options {
        start: Some(start.to_string()),
        ..Options::default()
    };
    let opening = |start: &str| {
        let mut window = Window::new(1, &options(start));
        window.focus(true);
        window.draw(640, 360).overlay.len()
    };
    assert_eq!(opening(ROOM), 0);
    assert!(opening("cellar") > 0);
}

#[test]
fn a_floor_opens_the_ground_under_it_wherever_it_lies() {
    let floors = [
        floor("mesh-a", [-300, -500, 0]),
        floor("mesh-b", [-90, -510, 0]),
        floor("mesh-c", [100, -500, 40]),
    ];
    let plan = level(&format!(
        "{}, {}",
        floors.join(","),
        start("start-a", -320, -480)
    ))
    .unwrap();
    let open: Vec<[f64; 2]> = plan
        .grid
        .tiles()
        .filter(|tile| !plan.grid.blocks_walking(*tile))
        .map(|tile| look::flat(&plan.grid.centre(tile)))
        .collect();
    assert_eq!(open, [[-100.0, -500.0], [-300.0, -500.0]]);
    assert_eq!(look::flat(&plan.start), [-320.0, -480.0]);
    assert_eq!(plan.facing, 27_000);
}

#[test]
fn a_level_that_cannot_be_played_is_refused_in_words() {
    let ground = floor("mesh-a", [100, 100, 0]);
    let begin = start("start-a", 100, 100);
    let rock = "#".repeat(5);
    let tiles = |at: &str, set: &str| {
        format!(
            r##"{{"id": "tiles-a", "kind": "tiles", "at": {at}, "set": {{"rows": ["{rock}", "SMDE#"]{set}}}}}"##
        )
    };
    assert!(level(&tiles("[0, 0, 0]", "")).is_ok());
    assert!(level(&format!("{ground}, {begin}")).is_ok());
    for (objects, words) in [
        (String::new(), "no start"),
        (begin.clone(), "no floor to walk on"),
        (
            format!("{ground}, {}", start("start-a", 180, 100)),
            "inside a wall",
        ),
        (
            format!("{ground}, {begin}, {}", start("start-b", 100, 100)),
            "start-b is one too many",
        ),
        (
            format!(
                "{ground}, {begin}, {}",
                floor("mesh-b", [900_000, 900_000, 0])
            ),
            "too far apart",
        ),
        (
            format!("{}, {begin}", tiles("[0, 0, 0]", "")),
            "start-a has to go",
        ),
        (tiles("[200, 0, 0]", ""), "should stay at 0, 0, 0"),
        (tiles("[0, 0, 0]", r#", "tile": 300"#), "200 cm wide"),
    ] {
        let error = refusal(&objects);
        assert!(error.contains(words), "{words}: {error}");
    }
}

#[test]
fn a_lamp_of_the_level_is_what_the_creature_sees_by_and_what_is_drawn() {
    let cellar = Cellar::start(1);
    let plan = cellar.plan();
    let lamps: Vec<[f64; 2]> = plan.lamps.iter().map(look::flat).collect();
    let drawn = picture(&cellar).spots;
    assert_eq!(lamps.len(), 2);
    for [x, y] in lamps {
        assert!(drawn.iter().any(|spot| spot.location == [x, y, 198.0]));
    }
    assert_eq!(open(Some(ROOM)).unwrap().lamps.len(), 1);
}

#[test]
fn a_level_without_any_ambient_light_can_still_be_drawn() {
    let objects = format!(
        r#"{}, {}, {{"id": "spot_light-a", "kind": "spot_light", "at": [100, 100, 198], "turn": [-90, 0, 0]}}"#,
        floor("mesh-a", [100, 100, 0]),
        start("start-a", 100, 100)
    );
    let plan = std::sync::Arc::new(level(&objects).unwrap());
    let cellar = Cellar::new(plan, tickora_audio::component::audio_rng(1));
    let colors = picture(&cellar).instances;
    let colors = colors.iter().filter_map(|instance| instance.color);
    let parts: Vec<f32> = colors.flatten().collect();
    assert_eq!(parts.len(), 4);
    assert!(parts.iter().all(|part| part.is_finite()));
}
