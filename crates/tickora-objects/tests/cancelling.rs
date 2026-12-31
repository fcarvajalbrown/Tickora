mod support;

use support::{Game, at, level_with};
use tickora_core::noise::Location;
use tickora_core::path::AssetPath;
use tickora_objects::{Hands, Kept, Room, Scripts};
use tickora_project::graph::GraphFile;
use tickora_project::{Kinds, Project, Saving};
use tickora_script::check;

const LEVEL: &str = "levels/cellar.level.json";
const SCRIPT: &str = "levels/cellar.rhai";
const GRAPH: &str = "levels/cellar.graph.json";

const A: &str = r#"{"id": "trigger-aaaa", "kind": "trigger", "name": "A", "at": [600, 200, 0],
    "on": [{"when": "entered", "run": "start"}, {"when": "left", "run": "leaves"}]}"#;
const B: &str = r#"{"id": "trigger-bbbb", "kind": "trigger", "name": "B", "at": [600, 200, 0],
    "on": [{"when": "entered", "run": "start"}]}"#;
const BEGINS: &str = r#", "on": [{"when": "started", "run": "level_begins"}]"#;

const MARKS: &str = r#"
fn start(me, who) { after(2.0, "mark"); run("drawn"); }
fn mark(me, who) {
    let key = if me == level() { "level" } else if me == object("trigger-aaaa") { "a" } else { "b" };
    set(key, get(key, 0) + 1);
}
"#;

const DRAWN: &str = r#""drawn": {
    "boxes": {"wait-a": {"wait": 2}, "run-b": {"run": "mark"}},
    "wires": {"start": "wait-a", "wait-a": "run-b"}
}"#;

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn graph(functions: &str) -> String {
    format!(r#"{{"format": "tickora-graph 0", "functions": {{{functions}}}}}"#)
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

fn there() -> Location {
    at(600, 200, 0)
}

fn away() -> Location {
    at(0, 0, 0)
}

fn marks(level_begins: &str, leaves: &str, drawn_leaves: &str, with_loads: bool) -> [i64; 3] {
    let script = format!("{MARKS}\nfn level_begins(me, who) {{ {level_begins} }}\n{leaves}");
    let functions = if drawn_leaves.is_empty() {
        DRAWN.to_string()
    } else {
        format!("{DRAWN}, {drawn_leaves}")
    };
    let graph = graph(&functions);
    let files = [(SCRIPT, script.as_str()), (GRAPH, graph.as_str())];
    let mut game = game(BEGINS, &[A, B], &files);
    for tick in 0..300 {
        let feet = if (5..30).contains(&tick) {
            there()
        } else {
            away()
        };
        game.step(feet, None);
        assert_eq!(game.mistakes(), [""; 0]);
        if with_loads {
            game.load(game.save()).unwrap();
        }
    }
    assert!(game.objects.waiting().is_empty());
    let room = Room::with(game.objects);
    ["level", "a", "b"].map(|key| match Hands::get(&room, key) {
        Some(Kept::Whole(count)) => count,
        None => 0,
        other => panic!("{other:?}"),
    })
}

fn both(level_begins: &str, leaves: &str, drawn_leaves: &str) -> [i64; 3] {
    let alone = marks(level_begins, leaves, drawn_leaves, false);
    assert_eq!(alone, marks(level_begins, leaves, drawn_leaves, true));
    alone
}

#[test]
fn a_lamp_that_cancels_its_own_wait_leaves_the_wait_of_another_lamp_alone() {
    let script = r#"
fn begins(me, who) { after(1.0, "goes_dark"); }
fn goes_dark(me, who) { set("dark", get("dark", "") + if me == object("aaaa") { "a" } else { "b" }); }
fn saved(me, who) { cancel("goes_dark"); }
fn first(me, who) { object("aaaa").light(); object("bbbb").light(); after(0.5, "second"); }
fn second(me, who) { object("aaaa").put_out(); }
"#;
    let lamp = |id: &str, more: &str| {
        format!(
            r#"{{"id": "spot_light-{id}", "kind": "spot_light", "name": "{id}", "at": [0, 0, 0], "set": {{"lit": false}}, "on": [{{"when": "lit", "run": "begins"}}{more}]}}"#
        )
    };
    let first = lamp("aaaa", r#", {"when": "put_out", "run": "saved"}"#);
    let second = lamp("bbbb", "");
    let started = r#", "on": [{"when": "started", "run": "first"}]"#;
    let mut game = game(started, &[&first, &second], &[(SCRIPT, script)]);
    game.stay(away(), 200);
    assert_eq!(game.mistakes(), [""; 0]);
    let room = Room::with(game.objects);
    assert_eq!(Hands::get(&room, "dark"), Some(Kept::Text("b".to_string())));
}

#[test]
fn nothing_cancelled_runs_every_wait() {
    assert_eq!(
        both("start(me, who);", "fn leaves(me, who) {}", ""),
        [2, 2, 2]
    );
}

#[test]
fn cancel_stops_the_waits_that_this_object_started_by_after_and_by_a_graph() {
    let leaves = r#"fn leaves(me, who) { cancel("mark"); cancel("drawn"); }"#;
    assert_eq!(both("start(me, who);", leaves, ""), [2, 0, 2]);
}

#[test]
fn a_cancel_box_stops_the_waits_of_this_object_with_or_without_saying_so() {
    for of in ["", r#", "of": "me""#] {
        let drawn = format!(
            r#""leaves": {{
                "boxes": {{"cancel-a": {{"cancel": "mark"{of}}}, "cancel-b": {{"cancel": "drawn"{of}}}}},
                "wires": {{"start": "cancel-a", "cancel-a": "cancel-b"}}
            }}"#
        );
        assert_eq!(both("start(me, who);", "", &drawn), [2, 0, 2], "{of}");
    }
}

#[test]
fn the_level_is_an_owner_of_its_own() {
    let begins = r#"start(me, who); after(1.0, "level_stops");"#;
    let leaves = r#"fn leaves(me, who) {}
fn level_stops(me, who) { cancel("mark"); cancel("drawn"); }"#;
    assert_eq!(both(begins, leaves, ""), [0, 2, 2]);
}

#[test]
fn cancel_all_stops_the_waits_of_every_object_from_a_script_and_from_a_graph() {
    let leaves = r#"fn leaves(me, who) { cancel_all("mark"); cancel_all("drawn"); }"#;
    assert_eq!(both("start(me, who);", leaves, ""), [0, 0, 0]);
    let drawn = r#""leaves": {
        "boxes": {
            "cancel-a": {"cancel": "mark", "of": "all"},
            "cancel-b": {"cancel": "drawn", "of": "all"}
        },
        "wires": {"start": "cancel-a", "cancel-a": "cancel-b"}
    }"#;
    assert_eq!(both("start(me, who);", "", drawn), [0, 0, 0]);
}

#[test]
fn a_wait_belongs_to_the_object_that_runs_not_to_one_handed_to_a_function() {
    let script = r#"
fn hands_over(me, who) { waits(object("trigger-bbbb"), who); }
fn waits(me, who) { after(1.0, "mark"); }
fn mark(me, who) { set("ran", true); }
fn start(me, who) {}
fn leaves(me, who) { cancel("mark"); }
"#;
    let a = A.replace("\"run\": \"start\"", "\"run\": \"hands_over\"");
    let mut game = game("", &[&a, B], &[(SCRIPT, script)]);
    game.stay(there(), 10);
    assert_eq!(game.objects.waiting().len(), 1);
    game.stay(away(), 100);
    assert_eq!(game.mistakes(), [""; 0]);
    assert!(game.objects.waiting().is_empty());
    let room = Room::with(game.objects);
    assert_eq!(Hands::get(&room, "ran"), None);
}

#[test]
fn the_check_knows_cancel_all_as_it_knows_cancel() {
    let found = |files: &[(&str, &str)]| {
        let project = project(BEGINS, &[A, B], files);
        let found = check(&project, &path(LEVEL), Saving::Places).found;
        let found = found.iter().map(ToString::to_string);
        found
            .filter(|told| !told.contains("cannot be won"))
            .collect::<Vec<_>>()
    };
    let script = "fn level_begins(me, who) { cancel_all(\"start\"); }
fn start(me, who) {}
fn leaves(me, who) { cancel_all(\"nowhere\"); }";
    let told = found(&[(SCRIPT, script)]);
    assert_eq!(
        told,
        ["levels/cellar.rhai line 3: \"leaves\" cancels \"nowhere\", which is in no script"]
    );
    let drawn = graph(
        r#""leaves": {
            "boxes": {"cancel-a": {"cancel": "nowhere", "of": "all"}},
            "wires": {"start": "cancel-a"}
        }"#,
    );
    let script = "fn level_begins(me, who) {}\nfn start(me, who) {}";
    let told = found(&[(SCRIPT, script), (GRAPH, &drawn)]);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].contains("box cancel-a") && told[0].contains("\"nowhere\""),
        "{told:?}"
    );
}

#[test]
fn a_cancel_box_is_written_with_its_choice_only_when_it_is_of_all() {
    let written = |of: &str| {
        let text = graph(&format!(
            r#""f": {{"boxes": {{"cancel-a": {{"cancel": "g"{of}}}}}, "wires": {{}}}}"#
        ));
        GraphFile::read(&text).map(|(file, warnings)| {
            assert!(warnings.is_empty(), "{warnings:?}");
            file.write()
        })
    };
    let old = written("").unwrap();
    assert!(!old.contains("\"of\""), "{old}");
    assert_eq!(written(r#", "of": "me""#).unwrap(), old);
    let all = written(r#", "of": "all""#).unwrap();
    assert!(all.contains("\"of\": \"all\""), "{all}");
    assert_eq!(GraphFile::read(&all).unwrap().0.write(), all);
    let refused = written(r#", "of": "some""#).unwrap_err();
    assert!(refused.contains("\"of\" is \"me\" or \"all\""), "{refused}");
}
