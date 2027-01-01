mod support;

use std::collections::BTreeSet;

use support::{Game, at, level_with};
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_objects::{Hands, Kept, LampState, Room, Scripts};
use tickora_project::graph::{GraphFile, Input, Sort, Step};
use tickora_project::{Author, Kinds, Project, Saving};
use tickora_script::check;
use tickora_script::graph_functions::{self, Reshape};

const LEVEL: &str = "levels/cellar.level.json";
const SCRIPT: &str = "levels/cellar.rhai";
const GRAPH: &str = "levels/cellar.graph.json";
const SHARED: &str = "graphs/scares.graph.json";
const LAMP: &str =
    r#"{"id": "spot_light-a2b3", "kind": "spot_light", "name": "Corridor lamp", "at": [0, 0, 0]}"#;
const DOOR: &str = r#"{"id": "door-n7qe", "kind": "door", "name": "Cellar door", "at": [0, 0, 0],
    "set": {"model": "a.glb", "starts_open": true}}"#;
const STARTED: &str = r#", "on": [{"when": "started", "run": "f"}]"#;

const SCARE: &str = r#""scare": {
    "takes": [
        {"name": "lamp", "kind": "object"},
        {"name": "door", "kind": "object"},
        {"name": "seconds", "kind": "number"}
    ],
    "boxes": {
        "do-a": {"do": "put_out", "object": "me"},
        "wait-b": {"wait": 0},
        "do-c": {"do": "shut", "object": "me"}
    },
    "wires": {"start": "do-a", "do-a": "wait-b", "wait-b": "do-c"},
    "values": {"do-a.object": "start.lamp", "wait-b.wait": "start.seconds", "do-c.object": "start.door"}
}"#;
const RUNS_THE_SCARE: &str = r#""f": {
    "boxes": {"run-a": {"run": "scare", "with":
        {"lamp": "spot_light-a2b3", "door": "door-n7qe", "seconds": 0.5}}},
    "wires": {"start": "run-a"}
}"#;
const ENOUGH: &str = r#""enough": {
    "takes": [{"name": "wanted", "kind": "number"}],
    "gives": "yes_or_no",
    "boxes": {
        "check-a": {"check": "levers", "is": "at_least", "to": 0, "missing": 0},
        "give-b": {"give": true},
        "give-c": {"give": false}
    },
    "wires": {"start": "check-a", "check-a.yes": "give-b", "check-a.no": "give-c"},
    "values": {"check-a.to": "start.wanted"}
}"#;
const SLOW: &str = r#""slow": {
    "gives": "number",
    "boxes": {"wait-b": {"wait": 0.5}, "give-c": {"give": 7}},
    "wires": {"start": "wait-b", "wait-b": "give-c"}
}"#;
const ASKS_THE_SLOW: &str = r#""f": {
    "boxes": {"run-a": {"run": "slow", "until": "done"}, "set-d": {"set": "got", "to": 0}},
    "wires": {"start": "run-a", "run-a": "set-d"},
    "values": {"set-d.to": "run-a"}
}"#;

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn graph(functions: &[&str]) -> String {
    let functions = functions.join(",");
    format!(r#"{{"format": "tickora-graph 0", "functions": {{{functions}}}}}"#)
}

fn project(files: &[(&str, &str)]) -> Project {
    let level = level_with(STARTED, &[LAMP, DOOR]);
    let files = files
        .iter()
        .map(|(file, text)| (path(file), text.to_string()));
    Project::new(Kinds::engine(), [(path(LEVEL), level)])
        .and_then(|project| project.with_scripts(files))
        .unwrap()
}

fn play(project: &Project) -> Game<Scripts> {
    let level = project.level(&path(LEVEL)).unwrap().clone();
    Game::new(level, Scripts::read(project, &path(LEVEL)))
}

fn stays(game: &mut Game<Scripts>, ticks: u32) {
    game.stay(at(0, 0, 0), ticks);
}

fn kept(game: Game<Scripts>, name: &str) -> Option<Kept> {
    let room = Room::with(game.objects);
    Hands::get(&room, name)
}

fn found(files: &[(&str, &str)]) -> Vec<String> {
    let found = check(&project(files), &path(LEVEL), Saving::Places).found;
    let told = found.iter().map(ToString::to_string);
    told.filter(|it| !it.contains("cannot be won")).collect()
}

fn mistake(files: &[(&str, &str)], ticks: u32) -> String {
    let mut game = play(&project(files));
    stays(&mut game, ticks);
    let mistakes = game.mistakes();
    assert_eq!(mistakes.len(), 1, "{mistakes:?}");
    mistakes[0].clone()
}

#[test]
fn a_function_of_every_level_gets_its_lamp_and_door_and_keeps_them_while_it_waits() {
    let (shared, own) = (graph(&[SCARE]), graph(&[RUNS_THE_SCARE]));
    let files = [(SHARED, shared.as_str()), (GRAPH, own.as_str())];
    assert_eq!(found(&files), [""; 0]);
    let project = project(&files);
    let hashes = |with_loads: bool| {
        let mut game = play(&project);
        let mut hashes = Vec::new();
        for _ in 0..60 {
            stays(&mut game, 1);
            hashes.push(game.hash());
            if with_loads {
                game.load(game.save()).unwrap();
            }
        }
        assert_eq!(game.mistakes(), [""; 0]);
        if !with_loads {
            assert!(!game.world.query::<LampState>()[0].1.lit);
            let mut trace = game.objects.trace();
            let is_shut =
                trace.any(|it| it.object == "door-n7qe" && it.what == "shut" && it.tick == 30);
            assert!(is_shut);
        }
        hashes
    };
    assert_eq!(hashes(false), hashes(true));
}

#[test]
fn what_a_function_gives_is_asked_by_a_graph_and_by_a_script() {
    let asks = r#""f": {
        "boxes": {
            "set-a": {"set": "levers", "to": 3},
            "run-b": {"run": "enough", "with": {"wanted": 2}},
            "compare-c": {"compare": false, "is": "equal", "to": true},
            "set-d": {"set": "answer", "to": "enough"},
            "set-e": {"set": "answer", "to": "too few"}
        },
        "wires": {"start": "set-a", "set-a": "run-b", "run-b": "compare-c",
            "compare-c.yes": "set-d", "compare-c.no": "set-e"},
        "values": {"compare-c.compare": "run-b"}
    }"#;
    for (wanted, answer) in [("2", "enough"), ("4", "too few")] {
        let asks = asks.replace("\"wanted\": 2", &format!("\"wanted\": {wanted}"));
        let text = graph(&[ENOUGH, &asks]);
        let files = [(GRAPH, text.as_str())];
        assert_eq!(found(&files), [""; 0]);
        let mut game = play(&project(&files));
        stays(&mut game, 3);
        assert_eq!(game.mistakes(), [""; 0]);
        assert_eq!(kept(game, "answer"), Some(Kept::Text(answer.to_string())));
    }
    let script = "fn f(me, who) {
        set(\"levers\", 3);
        set(\"both\", run(\"enough\", 2) && !run(\"enough\", 4));
        run(\"scare\", object(\"Corridor lamp\"), object(\"Cellar door\"), 0.25);
    }";
    let text = graph(&[ENOUGH, SCARE]);
    let files = [(GRAPH, text.as_str()), (SCRIPT, script)];
    assert_eq!(found(&files), [""; 0]);
    let mut game = play(&project(&files));
    stays(&mut game, 20);
    assert_eq!(game.mistakes(), [""; 0]);
    assert_eq!(kept(game, "both"), Some(Kept::Flag(true)));
}

#[test]
fn a_box_can_wait_until_the_function_it_runs_is_done_and_a_load_changes_nothing() {
    let text = graph(&[SLOW, ASKS_THE_SLOW]);
    let files = [(GRAPH, text.as_str())];
    assert_eq!(found(&files), [""; 0]);
    let project = project(&files);
    let hashes = |with_loads: bool| {
        let mut game = play(&project);
        let mut hashes = Vec::new();
        for tick in 0..40 {
            stays(&mut game, 1);
            hashes.push(game.hash());
            if tick == 10 {
                let call = &game.objects.waiting()[0];
                assert_eq!(call.function, "f");
                assert_eq!(call.at.as_deref(), Some("run-a:slow/wait-b"));
                assert_eq!(call.box_that_waits(), Some(("slow", "wait-b")));
            }
            if with_loads {
                game.load(game.save()).unwrap();
            }
        }
        assert_eq!(game.mistakes(), [""; 0]);
        assert_eq!(kept(game, "got"), Some(Kept::Whole(7)));
        hashes
    };
    assert_eq!(hashes(false), hashes(true));

    let at_once = text.replace(", \"until\": \"done\"", "");
    let told = found(&[(GRAPH, &at_once)]);
    assert!(
        told.iter()
            .any(|it| it.contains("that function waits first")),
        "{told:#?}"
    );
    let told = mistake(&[(GRAPH, &at_once)], 3);
    assert!(told.contains("box set-d: "), "{told}");
    assert!(told.contains("has given nothing yet"), "{told}");

    let cancels = "fn stop(me, who) { cancel_all(\"f\"); }
        fn begin(me, who) { run(\"f\"); run(\"stop\"); }";
    let level = STARTED.replace("\"f\"", "\"begin\"");
    let level = level_with(&level, &[LAMP, DOOR]);
    let scripts = [
        (path(GRAPH), text.clone()),
        (path(SCRIPT), cancels.to_string()),
    ];
    let project = Project::new(Kinds::engine(), [(path(LEVEL), level)])
        .and_then(|project| project.with_scripts(scripts))
        .unwrap();
    let mut game = play(&project);
    stays(&mut game, 40);
    assert_eq!(game.mistakes(), [""; 0]);
    assert_eq!(kept(game, "got"), None);
}

#[test]
fn a_function_that_runs_itself_is_stopped_however_it_does_it() {
    for (until, wait) in [
        ("", ""),
        (", \"until\": \"done\"", ""),
        (", \"until\": \"done\"", "\"wait-a\": {\"wait\": 0},"),
    ] {
        let first = if wait.is_empty() { "run-b" } else { "wait-a" };
        let wires = if wait.is_empty() {
            ""
        } else {
            ", \"wait-a\": \"run-b\""
        };
        let again = format!(
            r#""f": {{
                "takes": [],
                "boxes": {{{wait} "run-b": {{"run": "f"{until}}}}},
                "wires": {{"start": "{first}"{wires}}}
            }}"#
        );
        let text = graph(&[&again]);
        let mut game = play(&project(&[(GRAPH, &text)]));
        stays(&mut game, 60);
        let mistakes = game.mistakes();
        assert_eq!(mistakes.len(), 1, "{mistakes:?}");
        assert!(
            mistakes[0].ends_with("functions inside functions"),
            "{mistakes:?}"
        );
        assert!(game.objects.waiting().is_empty());
    }
    let ring = r#""g": {
        "takes": [{"name": "much", "kind": "number"}],
        "boxes": {"add-a": {"set": "sum", "add": 1}, "add-b": {"set": "sum", "add": 1}},
        "wires": {"start": "add-a", "add-a": "add-b", "add-b": "add-a"},
        "values": {"add-a.add": "start.much"}
    }"#;
    let runs = r#""f": {"boxes": {"run-a": {"run": "g", "with": {"much": 2}}}, "wires": {"start": "run-a"}}"#;
    let told = mistake(&[(GRAPH, &graph(&[ring, runs]))], 2);
    assert!(
        told.ends_with("was stopped after 10000 operations"),
        "{told}"
    );
}

#[test]
fn a_mistake_in_kind_or_count_is_told_before_play_with_its_box() {
    let wrong = r#""f": {
        "takes": [{"name": "said", "kind": "text"}],
        "boxes": {
            "run-a": {"run": "scare", "with": {"lamp": "spot_light-zzzz", "door": 2, "colour": "red"}},
            "run-b": {"run": "scare"},
            "do-c": {"do": "shut", "object": "me"},
            "wait-d": {"wait": 1},
            "give-e": {"give": 2},
            "say-f": {"say": "x"}
        },
        "wires": {"start": "run-a", "run-a": "run-b", "run-b": "do-c", "do-c": "wait-d",
            "wait-d": "say-f", "say-f": "give-e"},
        "values": {"do-c.object": "start.said", "wait-d.wait": "start.gone",
            "say-f.say": "run-a", "say-f.colour": "start.said", "say-g.say": "start.said"}
    }"#;
    let open_end = r#""open_end": {
        "gives": "text",
        "boxes": {"ask-a": {"ask": "is_player", "object": "who"}, "give-b": {"give": 2}},
        "wires": {"start": "ask-a", "ask-a.yes": "give-b"}
    }"#;
    let text = graph(&[SCARE, wrong, open_end]);
    let script = "fn g(me, who) { run(\"scare\", 1); run(\"scare\", 1, 2, 3); run(\"g\", 1); }";
    let found = found(&[(GRAPH, &text), (SCRIPT, script)]);
    let place = "levels/cellar.graph.json, \"f\", box ";
    let open = "levels/cellar.graph.json, \"open_end\", box ";
    let line = "levels/cellar.rhai line 1: ";
    for wanted in [
        "the level runs \"f\", which takes said; an event gives a function no values".to_string(),
        format!("{place}run-a: no object has the id \"spot_light-zzzz\""),
        format!("{place}run-a: \"scare\" takes \"door\" as an object, and a number is given"),
        format!("{place}run-a: \"scare\" takes lamp, door and seconds, not \"colour\""),
        format!("{place}run-a: \"scare\" takes \"seconds\", and this box does not give it"),
        format!("{place}run-b: \"scare\" takes lamp, door and seconds, and this box gives nothing"),
        format!("{place}do-c: its \"object\" is an object, and \"said\" is a text"),
        format!("{place}wait-d: needs \"gone\", which this function does not take"),
        format!("{place}say-f: its \"say\" needs a value of \"scare\", which gives none"),
        format!("{place}say-f: no value can lead into its \"colour\"; one can lead into say"),
        format!("{place}give-e: gives a value, and this function does not say that it gives one"),
        "levels/cellar.graph.json: \"f\", value \"say-g.say\" leads to \"say-g\", which is not there"
            .to_string(),
        format!("{open}ask-a: its exit no leads nowhere, so no value is given"),
        format!("{open}give-b: gives a number, and this function gives a text"),
        format!("{line}\"scare\" takes lamp, door and seconds, found 1 value"),
        format!("{line}\"scare\" takes \"lamp\" as an object, and a number is given"),
        format!("{line}\"g\" is written as a script and takes no values"),
    ] {
        assert!(found.contains(&wanted), "{wanted}\n{found:#?}");
    }
}

#[test]
fn a_value_that_is_missing_or_of_another_kind_stops_the_function_while_playing() {
    let takes = SCARE.replace("\"scare\"", "\"f\"");
    let told = mistake(&[(GRAPH, &graph(&[&takes]))], 3);
    assert!(
        told.contains("takes lamp, door and seconds, and nothing was given to it"),
        "{told}"
    );
    let wrong = "fn f(me, who) { run(\"scare\", 1, 2, 3); }";
    let told = mistake(&[(GRAPH, &graph(&[SCARE])), (SCRIPT, wrong)], 3);
    assert!(
        told.contains("\"scare\" takes lamp as an object, and a number was given"),
        "{told}"
    );
    let short = RUNS_THE_SCARE.replace(", \"seconds\": 0.5", "");
    let told = mistake(&[(GRAPH, &graph(&[SCARE, &short]))], 3);
    assert!(told.contains("\"f\", box run-a: "), "{told}");
    assert!(told.contains("takes \"seconds\""), "{told}");
}

#[test]
fn boxes_made_into_a_function_do_the_same_at_the_same_ticks() {
    let whole = r#""f": {
        "boxes": {
            "do-a": {"do": "put_out", "object": "spot_light-a2b3"},
            "wait-b": {"wait": 0.5},
            "ask-c": {"ask": "is_lit", "object": "spot_light-a2b3"},
            "set-d": {"set": "was", "to": "lit"},
            "do-e": {"do": "shut", "object": "door-n7qe"},
            "wait-f": {"wait": 0.25},
            "set-g": {"set": "was", "to": "dark"}
        },
        "wires": {"start": "do-a", "do-a": "wait-b", "wait-b": "ask-c", "ask-c.yes": "set-d",
            "ask-c.no": "do-e", "do-e": "wait-f", "wait-f": "set-g"}
    }"#;
    let text = graph(&[whole]);
    let (before, _) = GraphFile::read(&text).unwrap();
    let played = |text: &str| {
        let files = [(GRAPH, text)];
        assert_eq!(found(&files), [""; 0], "{text}");
        let mut game = play(&project(&files));
        stays(&mut game, 90);
        assert_eq!(game.mistakes(), [""; 0], "{text}");
        let trace = game.objects.trace();
        let acts: Vec<(u64, String, String)> = trace
            .filter(|it| it.function.is_none())
            .map(|it| (it.tick, it.object.clone(), it.what.clone()))
            .collect();
        (acts, kept(game, "was"))
    };
    let wanted = played(&text);
    assert_eq!(wanted.1, Some(Kept::Text("dark".to_string())));
    let mut rng = Rng::from_seed(4);
    for chosen in [
        &["wait-b", "ask-c"][..],
        &["do-a", "wait-b"],
        &["do-e", "wait-f", "set-g"],
        &["ask-c"],
        &[
            "do-a", "wait-b", "ask-c", "set-d", "do-e", "wait-f", "set-g",
        ],
    ] {
        let chosen: BTreeSet<String> = chosen.iter().map(|id| id.to_string()).collect();
        let gives = |_: &str| None;
        let made = graph_functions::made_of(&before, "f", &chosen, "part", gives, &mut rng);
        let made = made.unwrap();
        let after = made.graph.write();
        assert!(matches!(
            made.graph.functions["f"].boxes[&made.run].step,
            Step::Run(_)
        ));
        assert!(
            chosen
                .iter()
                .all(|id| made.graph.functions["part"].boxes.contains_key(id))
        );
        assert_eq!(played(&after), wanted, "{chosen:?}");
    }
    let two_firsts: BTreeSet<String> = ["do-a", "ask-c"].map(str::to_string).into();
    let refused = graph_functions::made_of(&before, "f", &two_firsts, "part", |_| None, &mut rng);
    assert!(
        refused
            .unwrap_err()
            .contains("more than one of these boxes")
    );
}

#[test]
fn a_new_name_and_a_new_value_reach_every_caller_in_one_step() {
    let shared = graph(&[SCARE]);
    let own = graph(&[RUNS_THE_SCARE]);
    let script = "fn g(me, who) { after(1, \"scare\"); run(\"scare\", me, me, 1); }";
    let files = [
        (SHARED, shared.as_str()),
        (GRAPH, own.as_str()),
        (SCRIPT, script),
    ];
    let mut project = project(&files);
    let file = path(SHARED);
    let followed = graph_functions::renaming(&project, &file, "scare", "fright").unwrap();
    assert_eq!(followed.by_hand, [""; 0]);
    assert_eq!(followed.commands.len(), 3);
    project
        .run(Author::Person, "Rename", followed.commands)
        .unwrap();
    assert_eq!(
        project.script(&path(SCRIPT)),
        Some("fn g(me, who) { after(1, \"fright\"); run(\"fright\", me, me, 1); }")
    );
    let mut game = play(&project);
    stays(&mut game, 40);
    assert_eq!(game.mistakes(), [""; 0]);
    assert!(graph_functions::renaming(&project, &file, "fright", "g").is_err());

    let loud = Reshape::Take(Input {
        name: "loud".to_string(),
        sort: Sort::YesOrNo,
    });
    let followed = graph_functions::reshaped(&project, &file, "fright", &loud).unwrap();
    assert_eq!(followed.by_hand, [SCRIPT]);
    project
        .run(Author::Person, "Take", followed.commands)
        .unwrap();
    let text = project.script(&path(GRAPH)).unwrap();
    assert!(text.contains("\"loud\": false"), "{text}");
    let less = Reshape::TakeNoMore("loud".to_string());
    let followed = graph_functions::reshaped(&project, &file, "fright", &less).unwrap();
    project
        .run(Author::Person, "Take no more", followed.commands)
        .unwrap();
    let text = project.script(&path(GRAPH)).unwrap();
    assert!(!text.contains("loud"), "{text}");

    let own = path(GRAPH);
    let followed = graph_functions::renaming(&project, &own, "f", "begin").unwrap();
    project
        .run(Author::Person, "Rename", followed.commands)
        .unwrap();
    let level = project.level(&path(LEVEL)).unwrap();
    assert_eq!(level.on()[0].run(), "begin");
}
