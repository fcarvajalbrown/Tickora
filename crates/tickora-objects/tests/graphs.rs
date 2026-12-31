mod support;

use support::{Game, at, level_with};
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_objects::{Hands, Kept, LampState, Room, Scripts};
use tickora_project::{Kinds, Project, Saving};
use tickora_script::check;

const LEVEL: &str = "levels/cellar.level.json";
const SCRIPT: &str = "levels/cellar.rhai";
const GRAPH: &str = "levels/cellar.graph.json";
const SHARED: &str = "graphs/doors.graph.json";
const SAME_GRAPHS: u64 = 405_855_086_520_284_454;

const TRIGGER: &str = r#"{"id": "trigger-m4kd", "kind": "trigger", "name": "Half way", "at": [600, 200, 0],
    "on": [{"when": "entered", "run": "lights_out", "once": true}]}"#;
const LAMP: &str =
    r#"{"id": "spot_light-a2b3", "kind": "spot_light", "name": "Corridor lamp", "at": [0, 0, 0]}"#;
const DOOR: &str = r#"{"id": "door-n7qe", "kind": "door", "name": "Cellar door", "at": [0, 0, 0],
    "set": {"model": "a.glb", "starts_open": true}}"#;
const STARTED: &str = r#", "on": [{"when": "started", "run": "f"}]"#;

const SCARE_AS_A_SCRIPT: &str = "fn lights_out(me, who) {
    object(\"Corridor lamp\").put_out();
    after(1.5, \"door_slams\");
}
fn door_slams(me, who) {
    object(\"Cellar door\").shut();
    set(\"slams\", get(\"slams\", 0) + 1);
}";

const SCARE_AS_A_GRAPH: &str = r#"{
  "format": "tickora-graph 0",
  "functions": {
    "lights_out": {
      "boxes": {
        "do-k3f9": {"do": "put_out", "object": "spot_light-a2b3"},
        "do-m2pq": {"do": "shut", "object": "door-n7qe"},
        "set-c8rt": {"set": "slams", "add": 1},
        "wait-h6xs": {"wait": 1.5}
      },
      "wires": {
        "do-k3f9": "wait-h6xs",
        "do-m2pq": "set-c8rt",
        "start": "do-k3f9",
        "wait-h6xs": "do-m2pq"
      }
    }
  }
}"#;

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn project(on: &str, objects: &[&str], files: &[(&str, &str)]) -> Project {
    let level = level_with(on, objects);
    let files = files
        .iter()
        .map(|(file, text)| (path(file), text.to_string()));
    Project::new(Kinds::engine(), [(path(LEVEL), level)])
        .and_then(|project| project.with_scripts(files))
        .unwrap()
}

fn game(on: &str, objects: &[&str], files: &[(&str, &str)]) -> Game<Scripts> {
    let project = project(on, objects, files);
    let level = project.level(&path(LEVEL)).unwrap().clone();
    Game::new(level, Scripts::read(&project, &path(LEVEL)))
}

fn graph(functions: &str) -> String {
    format!(r#"{{"format": "tickora-graph 0", "functions": {{{functions}}}}}"#)
}

fn started(functions: &str, script: &str) -> Game<Scripts> {
    let graph = graph(functions);
    let files = [(GRAPH, graph.as_str()), (SCRIPT, script)];
    game(STARTED, &[TRIGGER, LAMP, DOOR], &files)
}

fn away() -> Location {
    at(0, 0, 0)
}

fn there() -> Location {
    at(600, 200, 0)
}

fn kept(game: Game<Scripts>, name: &str) -> Option<Kept> {
    let room = Room::with(game.objects);
    Hands::get(&room, name)
}

fn found(on: &str, files: &[(&str, &str)]) -> Vec<String> {
    let locked = DOOR.replace("\"starts_open\": true", "\"locked\": true");
    let project = project(on, &[TRIGGER, LAMP, locked.as_str()], files);
    let found = check(&project, &path(LEVEL), Saving::Places).found;
    found.iter().map(ToString::to_string).collect()
}

#[test]
fn a_graph_puts_the_lamp_out_waits_and_shuts_the_door_as_the_script_does() {
    let play = |file: &str, text: &str| {
        let mut game = game("", &[TRIGGER, LAMP, DOOR], &[(file, text)]);
        let mut hashes = Vec::new();
        for tick in 0..300 {
            let feet = if tick < 100 { away() } else { there() };
            game.step(feet, None);
            hashes.push(game.hash());
        }
        assert_eq!(game.mistakes(), [""; 0]);
        let lamps = game.world.query::<LampState>();
        assert!(!lamps[0].1.lit);
        let is_shut = {
            let mut trace = game.objects.trace();
            trace.any(|it| it.tick == 191 && it.object == "door-n7qe" && it.what == "shut")
        };
        assert!(is_shut);
        let ran: Vec<u64> = game.ran().iter().map(|(tick, _)| *tick).collect();
        assert_eq!(ran, [101, 191]);
        assert_eq!(kept(game, "slams"), Some(Kept::Whole(1)));
        hashes
    };
    let written = play(SCRIPT, SCARE_AS_A_SCRIPT);
    let drawn = play(GRAPH, SCARE_AS_A_GRAPH);
    assert_eq!(written[..101], drawn[..101]);
    assert_ne!(written[150], drawn[150]);
    assert_eq!(written[191..], drawn[191..]);
}

#[test]
fn a_save_made_while_a_wait_counts_goes_on_the_same_after_loading() {
    let functions = r#""f": {
        "boxes": {
            "set-a": {"set": "a", "add": 1},
            "wait-a": {"wait": 0.5},
            "set-b": {"set": "a", "add": 1},
            "wait-b": {"wait": 0},
            "set-c": {"set": "a", "add": 1.5},
            "wait-c": {"wait": 2},
            "say-d": {"say": "Done."},
            "check-e": {"check": "a", "is": "at_least", "to": 3.5, "missing": 0},
            "set-f": {"set": "done", "to": true},
            "set-g": {"set": "done", "to": "no"}
        },
        "wires": {
            "start": "set-a", "set-a": "wait-a", "wait-a": "set-b", "set-b": "wait-b",
            "wait-b": "set-c", "set-c": "wait-c", "wait-c": "say-d", "say-d": "check-e",
            "check-e.yes": "set-f", "check-e.no": "set-g"
        }
    }"#;
    let play = |with_loads: bool| {
        let mut game = started(functions, "");
        let mut hashes = Vec::new();
        let mut waited_at = Vec::new();
        for _ in 0..200 {
            game.step(away(), None);
            hashes.push(game.hash());
            let boxes = game.objects.waiting().iter();
            waited_at.extend(boxes.filter_map(|call| call.at.clone()));
            if with_loads {
                game.load(game.save()).unwrap();
            }
        }
        waited_at.dedup();
        assert_eq!(waited_at, ["wait-a", "wait-b", "wait-c"]);
        assert_eq!(game.mistakes(), [""; 0]);
        if !with_loads {
            let ran: Vec<u64> = game.ran().iter().map(|(tick, _)| *tick).collect();
            assert_eq!(ran, [0, 30, 31, 151]);
        }
        (hashes, game)
    };
    let (alone, game) = play(false);
    let (loaded, _) = play(true);
    assert_eq!(alone, loaded);
    let room = Room::with(game.objects);
    assert_eq!(Hands::get(&room, "a"), Some(Kept::Hundredths(350)));
    assert_eq!(Hands::get(&room, "done"), Some(Kept::Flag(true)));
}

#[test]
fn a_script_runs_a_graph_a_graph_runs_a_script_and_cancel_ends_the_wait_of_a_graph() {
    let functions = r#""drawn": {
        "boxes": {
            "set-a": {"set": "steps", "add": 1},
            "run-b": {"run": "written"},
            "wait-c": {"wait": 1},
            "set-d": {"set": "steps", "add": 100}
        },
        "wires": {"start": "set-a", "set-a": "run-b", "run-b": "wait-c", "wait-c": "set-d"}
    }"#;
    let script = "fn f(me, who) { run(\"drawn\"); set(\"seen\", get(\"steps\", 0)); }
    fn written(me, who) { set(\"steps\", get(\"steps\", 0) + 10); }
    fn lights_out(me, who) { cancel_all(\"drawn\"); }";
    let play = |cancels: bool| {
        let mut game = started(functions, script);
        game.stay(away(), 30);
        let feet = if cancels { there() } else { away() };
        game.stay(feet, 100);
        assert_eq!(game.mistakes(), [""; 0]);
        let room = Room::with(game.objects);
        assert_eq!(Hands::get(&room, "seen"), Some(Kept::Whole(11)));
        Hands::get(&room, "steps")
    };
    assert_eq!(play(false), Some(Kept::Whole(111)));
    assert_eq!(play(true), Some(Kept::Whole(11)));
}

#[test]
fn what_goes_wrong_in_a_graph_names_its_box_and_what_goes_wrong_in_a_script_its_line() {
    let said = |functions: &str, script: &str| {
        let mut game = started(functions, script);
        game.stay(away(), 3);
        let mistakes = game.mistakes();
        assert_eq!(mistakes.len(), 1, "{mistakes:?}");
        mistakes[0].clone()
    };
    let ring = r#""f": {
        "boxes": {"say-a": {"say": "a"}, "say-b": {"say": "b"}},
        "wires": {"start": "say-a", "say-a": "say-b", "say-b": "say-a"}
    }"#;
    assert_eq!(
        said(ring, ""),
        "levels/cellar.graph.json, \"f\", box say-a: was stopped after 10000 operations"
    );
    let deep = r#""f": {"boxes": {"run-a": {"run": "f"}}, "wires": {"start": "run-a"}}"#;
    let too_deep = said(deep, "");
    assert!(
        too_deep.ends_with("functions inside functions"),
        "{too_deep}"
    );
    let lost = r#""f": {
        "boxes": {"do-a": {"do": "shut", "object": "door-zzzz"}},
        "wires": {"start": "do-a"}
    }"#;
    let from_a_graph = said(lost, "");
    let place = "levels/cellar.graph.json, \"f\", box do-a: ";
    assert!(from_a_graph.starts_with(place), "{from_a_graph}");
    assert!(from_a_graph.ends_with("no object has the id \"door-zzzz\""));
    let through_a_script = said(
        &lost.replace("\"f\"", "\"drawn\""),
        "fn f(me, who) {\n    run(\"drawn\");\n}",
    );
    let place = "levels/cellar.graph.json, \"drawn\", box do-a: ";
    assert!(through_a_script.starts_with(place), "{through_a_script}");
    let runs = r#""f": {"boxes": {"run-a": {"run": "bad"}}, "wires": {"start": "run-a"}}"#;
    let from_a_script = said(runs, "fn bad(me, who) {\n    object(\"Nobody\").shut();\n}");
    let place = "levels/cellar.rhai line 2, \"bad\": ";
    assert!(from_a_script.starts_with(place), "{from_a_script}");
    let number = r#""f": {
        "boxes": {"ask-a": {"ask": "is_open", "object": "who"}},
        "wires": {"start": "ask-a"}
    }"#;
    let nobody = said(number, "");
    assert!(nobody.contains("box ask-a: "), "{nobody}");
    assert!(nobody.contains("who is nobody here"), "{nobody}");
}

#[test]
fn mistakes_in_a_graph_are_told_before_play_with_the_box_and_in_plain_words() {
    let functions = r#""f": {
        "boxes": {
            "do-a": {"do": "shut", "object": "Cellar door"},
            "do-b": {"do": "shut", "object": "door-zzzz"},
            "do-c": {"do": "light", "object": "door-n7qe"},
            "ask-d": {"ask": "is_open", "object": "door-n7qe"},
            "ask-e": {"ask": "is_locked", "object": "door-n7qe", "is": "less", "to": 2},
            "check-f": {"check": "a", "is": "more", "to": "x", "missing": 0},
            "say-g": {"say": "g"},
            "say-h": {"say": "h"},
            "say-i": {"say": "i"},
            "run-j": {"run": "nowhere"}
        },
        "wires": {
            "start": "do-a", "do-a": "do-b", "do-b": "do-c", "do-c": "ask-d",
            "ask-d.maybe": "ask-e", "ask-d.yes": "ask-e", "ask-e.no": "check-f",
            "check-f.yes": "wait-1", "check-f.no": "say-g", "say-g": "say-h", "say-h": "say-g",
            "ask-e.yes": "run-j"
        }
    }"#;
    let found = found(STARTED, &[(GRAPH, &graph(functions))]);
    let place = "levels/cellar.graph.json, \"f\", box ";
    for wanted in [
        format!("{place}do-a: \"Cellar door\" is the name of an object; write its id, \"door-n7qe\""),
        format!("{place}do-b: no object has the id \"door-zzzz\""),
        format!(
            "{place}do-c: the door \"Cellar door\" cannot \"light\"; it can open, shut, toggle, lock, unlock, switch_on and switch_off"
        ),
        format!("{place}ask-d: has the exits yes and no, not \"maybe\""),
        format!("{place}ask-e: \"is_locked\" answers yes or no, and it is compared with a number"),
        format!(
            "{place}check-f: \"more\" puts numbers in order, and a text is none; use equal or not_equal"
        ),
        format!("{place}say-i: nothing leads here"),
        format!(
            "{place}say-g: boxes say-g and say-h run each other with no wait and no question between them"
        ),
        "levels/cellar.graph.json: \"f\", wire \"check-f.yes\" leads to \"wait-1\", which is not there"
            .to_string(),
        format!("{place}run-j: \"f\" runs \"nowhere\", which is in no script"),
    ] {
        assert!(found.contains(&wanted), "{wanted}\n{found:#?}");
    }
}

#[test]
fn a_graph_and_a_script_share_one_list_of_names_and_a_shared_graph_names_no_object() {
    let one = graph(r#""f": {"boxes": {}, "wires": {}}"#);
    let twice = found(STARTED, &[(GRAPH, &one), (SCRIPT, "fn f(me, who) {}")]);
    let wanted = "\"f\" is in levels/cellar.graph.json and in levels/cellar.rhai line 1";
    assert!(twice.iter().any(|it| it == wanted), "{twice:#?}");
    let mut game = game(STARTED, &[], &[(GRAPH, &one), (SCRIPT, "fn f(me, who) {}")]);
    game.step(away(), None);
    assert_eq!(game.mistakes(), ["\"f\" is in no script that it may use"]);

    let broken = one.replace(
        "\"wires\": {}",
        "\"wires\": {\"start\": \"a\", \"start\": \"b\"}",
    );
    let refused = found(STARTED, &[(GRAPH, &broken)]);
    let wanted = "levels/cellar.graph.json: \"start\" is there twice (a wire or a box; the file is not used until it is mended)";
    assert!(refused.iter().any(|it| it == wanted), "{refused:#?}");

    let shared = graph(
        r#""f": {"boxes": {"do-a": {"do": "unlock", "object": "door-n7qe"}}, "wires": {"start": "do-a"}}"#,
    );
    let told = found(STARTED, &[(SHARED, &shared)]);
    let wanted = "graphs/doors.graph.json, \"f\", box do-a: a shared graph cannot name an object of a level; use me, who or level";
    assert!(told.iter().any(|it| it == wanted), "{told:#?}");
    assert!(told.iter().any(|it| it.contains("nobody can open it")));
    let own = found(STARTED, &[(GRAPH, &shared)]);
    assert!(
        !own.iter().any(|it| it.contains("nobody can open it")),
        "{own:#?}"
    );
    assert!(!own.iter().any(|it| it.contains(".graph.json")), "{own:#?}");
}

#[test]
fn graphs_give_one_hash_everywhere_and_a_load_on_every_tick_changes_nothing() {
    let hall = r#"{"id": "trigger-hall", "kind": "trigger", "name": "Hall", "at": [0, 0, 0], "turn": [0, 30, 0], "set": {"who": "anyone"},
        "on": [{"when": "entered", "run": "come"}, {"when": "left", "run": "gone"}]}"#;
    let functions = r#""come": {
        "boxes": {
            "set-a": {"set": "visits", "add": 1},
            "ask-b": {"ask": "is_creature", "object": "who"},
            "set-c": {"set": "by", "to": "a creature"},
            "set-d": {"set": "by", "to": "the player"},
            "check-e": {"check": "visits", "is": "at_least", "to": 3, "missing": 0},
            "run-f": {"run": "flip"},
            "wait-g": {"wait": 0.25},
            "do-h": {"do": "toggle", "object": "spot_light-a2b3"}
        },
        "wires": {
            "start": "set-a", "set-a": "ask-b", "ask-b.yes": "set-c", "ask-b.no": "set-d",
            "set-c": "check-e", "set-d": "check-e", "check-e.yes": "run-f", "run-f": "wait-g",
            "wait-g": "do-h"
        }
    },
    "gone": {
        "boxes": {
            "ask-a": {"ask": "is_occupied", "object": "me"},
            "wait-b": {"wait": 1},
            "set-c": {"set": "waited", "add": 0.1},
            "cancel-d": {"cancel": "come"},
            "say-e": {"say": "Gone."},
            "run-f": {"run": "back"},
            "ask-g": {"ask": "is_lit", "object": "spot_light-a2b3", "is": "equal", "to": false},
            "do-h": {"do": "light", "object": "spot_light-a2b3"}
        },
        "wires": {
            "start": "ask-a", "ask-a.no": "wait-b", "wait-b": "set-c", "set-c": "cancel-d",
            "cancel-d": "say-e", "say-e": "run-f", "ask-a.yes": "ask-g", "ask-g.yes": "do-h"
        }
    }"#;
    let script = "fn flip(me, who) {
        object(\"Corridor lamp\").toggle();
        set(\"rolled\", dice(6) + get(\"rolled\", 0));
        if get(\"rolled\", 0) > 30 { set(\"rolled\", 0); run(\"gone\"); }
    }
    fn back(me, who) { set(\"backs\", get(\"backs\", 0) + 1); }";
    let graph = graph(functions);
    let files = [(GRAPH, graph.as_str()), (SCRIPT, script)];
    let objects = [hall, LAMP, DOOR];
    let play = |ticks: u32, with_loads: bool| {
        let mut game = game("", &objects, &files);
        let mut steps = Rng::from_seed(5);
        let mut hashes = StateHasher::new();
        let mut place = [0, 0];
        for _ in 0..ticks {
            for part in &mut place {
                *part = (*part + steps.below(61) as i32 - 30).clamp(-250, 250);
            }
            game.creatures = vec![("creature-x".to_string(), at(-place[1], place[0], 0))];
            game.step(at(place[0], place[1], 0), None);
            hashes.write_u64(game.hash());
            if with_loads {
                assert_eq!(game.mistakes(), [""; 0]);
                game.load(game.save()).unwrap();
            }
        }
        assert_eq!(game.mistakes(), [""; 0]);
        hashes.finish()
    };
    assert_eq!(play(1_500, true), play(1_500, false));
    assert_eq!(play(10_000, false), SAME_GRAPHS);
}

#[test]
fn the_boxes_that_ran_are_told_once_and_taking_them_changes_no_hash() {
    let pair = |id: &str| ("lights_out".to_string(), id.to_string());
    let play = |every: u64| {
        let mut game = game("", &[TRIGGER, LAMP, DOOR], &[(GRAPH, SCARE_AS_A_GRAPH)]);
        let (mut hashes, mut told, mut left) = (Vec::new(), Vec::new(), Vec::new());
        for tick in 0..300 {
            let feet = if tick < 100 { away() } else { there() };
            game.step(feet, None);
            hashes.push(game.hash());
            if tick % every != every - 1 {
                continue;
            }
            let ran = game.objects.take_boxes_run();
            if !ran.is_empty() {
                let waits = game.objects.waiting().iter();
                let of_the_box = waits.filter(|call| call.at.as_deref() == Some("wait-h6xs"));
                left.extend(of_the_box.map(|call| call.ticks_left));
                told.push(ran);
            }
        }
        assert_eq!(game.mistakes(), [""; 0]);
        (hashes, told, left)
    };
    let (taken, told, left) = play(5);
    let first = vec![pair("do-k3f9"), pair("wait-h6xs")];
    let second = vec![pair("do-m2pq"), pair("set-c8rt")];
    assert_eq!(told, [first.clone(), second.clone()]);
    assert_eq!(left.len(), 1);
    assert!((85..=90).contains(&left[0]), "{left:?}");
    let (kept, at_the_end, _) = play(300);
    assert_eq!(at_the_end, [[first, second].concat()]);
    assert_eq!(taken, kept);
}
