use std::path::PathBuf;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::{Origin, Runner};
use tickora_objects::{Journal, MeterStates, Pack};
use tickora_project::{Going, Hundredths, Item, Mark, Meter, Move, Then, While};

const SEED: u64 = 1;
const HALL: &str = "levels/hall.level.json";
const YARD: &str = "levels/yard.level.json";

fn level(on: &str, objects: &str) -> String {
    let floors = [100, 300, 500].map(|x| {
        format!(
            r#"{{"id": "mesh-{x}", "kind": "mesh", "at": [{x}, 100, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
        )
    });
    format!(
        r#"{{"format": "tickora-level 0"{on}, "objects": [{}, {objects},
            {{"id": "start-a", "kind": "start", "at": [100, 100, 0]}}]}}"#,
        floors.join(",")
    )
}

fn exit(into: &str) -> String {
    format!(
        r#"{{"id": "exit-a", "kind": "exit", "name": "Way", "at": [500, 100, 100], "set": {{"leads_to": "{into}"}}}}"#
    )
}

fn air() -> Meter {
    let mut air = Meter::new("Air");
    air.starts_at = Hundredths::whole(100);
    air.moves = vec![Move {
        when: While::Always,
        within: Hundredths::ZERO,
        by: Hundredths::whole(-20),
    }];
    air.marks = vec![
        Mark {
            at: Hundredths::whole(50),
            going: Going::Down,
            then: Then::Run("gasps".to_string()),
            once: false,
        },
        Mark {
            at: Hundredths::ZERO,
            going: Going::Down,
            then: Then::Ends("You could not breathe.".to_string()),
            once: false,
        },
    ];
    air
}

fn open(name: &str) -> impl Fn() -> Cellar {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    for folder in ["levels", "items", "meters"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let door = r#"{"id": "door-a", "kind": "door", "at": [200, 100, 0], "turn": [0, 180, 0],
        "set": {"model": "meshes/door_leaf.glb", "width": 200, "locked": true, "opens_with": "fuse", "takes_it": true}}"#;
    let fuse = r#"{"id": "item-a", "kind": "item", "name": "Fuse", "at": [300, 100, 0], "set": {"item": "fuse"}}"#;
    let letter = r#"{"id": "note-a", "kind": "note", "name": "Letter", "at": [300, 100, 0],
        "set": {"model": "meshes/flask.glb", "text": ["Go back."]}}"#;
    let runs = |event: &str| format!(r#", "on": [{{"when": "{event}", "run": "{event}"}}]"#);
    let hall = level(&runs("started"), &format!("{}, {door}", exit(YARD)));
    let yard = level(
        &runs("entered"),
        &format!("{}, {fuse}, {letter}", exit(HALL)),
    );
    let about = r#"{"format": "tickora-project 0", "name": "Test", "reading": "goes_on"}"#;
    for (file, text) in [
        ("tickora.json", about.to_string()),
        (HALL, hall),
        (YARD, yard),
        (
            "levels/hall.rhai",
            "fn started(me, who) { after(1, \"goes\"); }\nfn goes(me, who) { object(\"Way\").leave(); }"
                .to_string(),
        ),
        (
            "levels/yard.rhai",
            "fn entered(me, who) { object(\"Fuse\").take(); object(\"Letter\").show(); after(1.5, \"goes\"); }\nfn goes(me, who) { object(\"Way\").leave(); }\nfn gasps(me, who) { set(\"gasped\", who.is_player); say(\"gasp\"); }"
                .to_string(),
        ),
        ("items/fuse.item.json", Item::new("fuse", "fuse.glb").write()),
        ("meters/air.meter.json", air().write()),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
    move || {
        let place = Place {
            project: Some(&root),
            start: Some("hall"),
        };
        Cellar::at(SEED, place).unwrap_or_else(|error| panic!("{error}"))
    }
}

fn air_left(cellar: &Cellar) -> Hundredths {
    let meters = cellar.player::<MeterStates>();
    meters.get("air").unwrap().value()
}

#[test]
fn his_pack_his_pages_and_his_meters_come_along_into_every_level() {
    let open = open("carried");
    let mut runner = Runner::new(open(), SEED);
    let mut log: InputLog<Command> = InputLog::new();
    let run_to = |runner: &mut Runner<Cellar>, file: &str| {
        let ticks = (0..200).find(|_| {
            runner.step(&InputLog::new());
            runner.sim().plan().file().as_str() == file
        });
        ticks.unwrap_or_else(|| panic!("never in {file}"))
    };
    run_to(&mut runner, YARD);
    assert_eq!(runner.sim().player::<Pack>().count_of("fuse"), 0);
    let air = air_left(runner.sim());
    assert!(air < Hundredths::whole(85), "{air}");
    run_to(&mut runner, HALL);
    assert!(air_left(runner.sim()) < air);
    let cellar = runner.sim();
    assert_eq!(cellar.player::<Pack>().count_of("fuse"), 1);
    let pages = cellar.player::<Journal>().pages();
    assert_eq!(pages.len(), 1);
    assert_eq!(
        (pages[0].level.as_str(), pages[0].note.as_str()),
        (YARD, "note-a")
    );

    let save = runner.save(Origin::default(), &log).unwrap();
    let (mut loaded, _) = Runner::load(open(), &save).unwrap();
    log.push(runner.tick(), Command::Use);
    for tick in 0..120 {
        runner.step(&log);
        loaded.step(&log);
        assert_eq!(runner.state_hash(), loaded.state_hash(), "{tick}");
    }
    let cellar = runner.sim();
    assert_eq!(cellar.player::<Pack>().count_of("fuse"), 0);
    let opened = cellar.things().unwrap().objects().trace();
    let opened = opened.filter(|it| it.event.as_deref() == Some("unlocked"));
    assert_eq!(opened.count(), 1);
    for _ in 0..300 {
        runner.step(&log);
    }
    assert_eq!(runner.sim().outcome(), Outcome::Caught);
    assert_eq!(runner.sim().ending_text(), Some("You could not breathe."));
}

#[test]
fn a_game_without_items_and_meters_has_no_place_for_them() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bare");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let about = r#"{"format": "tickora-project 0", "name": "Bare"}"#;
    std::fs::write(root.join("tickora.json"), about).unwrap();
    let room = include_str!("../levels/empty_room.level.json");
    std::fs::write(root.join("levels/empty_room.level.json"), room).unwrap();
    let place = Place {
        project: Some(&root),
        start: None,
    };
    let cellar = Cellar::at(SEED, place).unwrap();
    let names = cellar.what_there_is().component_names();
    for name in ["pack", "meters", "journal"] {
        assert!(!names.contains(&name), "{name}");
    }
}
