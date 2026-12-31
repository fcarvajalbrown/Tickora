use tickora_core::path::AssetPath;
use tickora_project::{Kinds, Level, Project, Saving};
use tickora_script::{Checked, check};

const LEVEL: &str = "levels/cellar.level.json";
const SCRIPT: &str = "levels/cellar.rhai";
const SHARED: &str = "scripts/doors.rhai";
const LAMP: &str = "fn lights_out(me, who) {
    object(\"Corridor lamp\").put_out();
    after(1.5, \"door_slams\");
}

fn door_slams(me, who) {
    object(\"Cellar door\").shut();
}
";
const TRY_DOOR: &str = "fn try_cellar_door(me, who) {
    if !object(\"Iron key\").is_taken {
        say(\"It is locked.\");
        return;
    }
    if !object(\"Corridor lamp\").is_lit {
        say(\"It is too dark to find the lock.\");
        return;
    }
    me.unlock();
    me.open();
    object(\"Creature\").wake();
}
";

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn cellar(trigger: &str, door: &str, more: &str) -> String {
    format!(
        r#"{{"format": "tickora-level 0", "name": "Cellar", "objects": [
        {{"id": "trigger-m4kd", "kind": "trigger", "name": "Half way", "at": [600, 200, 0], "on": [{trigger}]}},
        {{"id": "door-n7qe", "kind": "door", "name": "Cellar door", "at": [0, 0, 0], "set": {{"model": "a.glb", "locked": true}}, "on": [{door}]}},
        {{"id": "spot_light-a2b3", "kind": "spot_light", "name": "Corridor lamp", "at": [0, 0, 0]}},
        {{"id": "key-x7mp", "kind": "key", "name": "Iron key", "at": [0, 0, 0], "set": {{"model": "a.glb"}}}},
        {{"id": "creature-u8wn", "kind": "creature", "name": "Creature", "at": [0, 0, 0]}},
        {{"id": "mesh-p3xy", "kind": "mesh", "name": "Crate", "at": [0, 0, 0], "set": {{"mesh": "a.glb"}}}},
        {{"id": "exit-c5ty", "kind": "exit", "at": [900, 0, 0]}}{more}]}}"#
    )
}

fn checked(level: &str, scripts: &[(&str, &str)]) -> Checked {
    checked_with(level, scripts, Saving::Places)
}

fn checked_with(level: &str, scripts: &[(&str, &str)], saving: Saving) -> Checked {
    let kinds = Kinds::engine();
    let level = Level::read(&kinds, level.as_bytes()).unwrap();
    let scripts = scripts
        .iter()
        .map(|(file, text)| (path(file), text.to_string()));
    let project = Project::new(kinds, [(path(LEVEL), level)])
        .and_then(|project| project.with_scripts(scripts))
        .unwrap();
    check(&project, &path(LEVEL), saving)
}

fn messages(level: &str, scripts: &[(&str, &str)]) -> Vec<String> {
    let found = checked(level, scripts).found;
    let shown = found.iter().map(ToString::to_string);
    shown
        .filter(|text| !text.contains("no door uses this key"))
        .filter(|text| !text.contains("nobody can open it"))
        .collect()
}

fn of_a_script(text: &str) -> Vec<String> {
    let level = cellar(r#"{"when": "entered", "run": "f"}"#, "", "");
    let text = format!("fn f(me, who) {{\n{text}\n}}");
    messages(&level, &[(SCRIPT, &text)])
}

#[test]
fn the_two_examples_of_the_design_have_no_mistake() {
    let level = cellar(
        r#"{"when": "entered", "run": "lights_out", "once": true}"#,
        r#"{"when": "tried_locked", "run": "try_cellar_door"}"#,
        "",
    );
    let both = format!("{LAMP}\n{TRY_DOOR}");
    let checked = checked(&level, &[(SCRIPT, &both)]);
    let said: Vec<String> = checked.found.iter().map(ToString::to_string).collect();
    assert_eq!(said, ["\"Iron key\" (key-x7mp) no door uses this key"]);
    let run_by: Vec<(&str, Option<usize>, &[String])> = checked
        .functions
        .iter()
        .map(|it| (it.name.as_str(), it.line, it.run_by.as_slice()))
        .collect();
    let trigger = ["\"Half way\"".to_string()];
    assert_eq!(
        run_by,
        [
            ("lights_out", Some(1), trigger.as_slice()),
            ("door_slams", Some(6), trigger.as_slice()),
            (
                "try_cellar_door",
                Some(10),
                ["\"Cellar door\"".to_string()].as_slice()
            ),
        ]
    );
}

fn of_a_machine(boxes: &str, wires: &str, named: &str, trigger: &str) -> Vec<String> {
    let beast = format!(
        r#", {{"id": "creature-b", "kind": "creature", "name": "Beast", "at": [0, 0, 0], "set": {{"model": "a.glb", "state_machine": "{named}"}}}}"#
    );
    let graph = format!(
        r#"{{"format": "tickora-graph 0", "functions": {{"legs": {{"boxes": {{{boxes}}}, "wires": {{{wires}}}}}}}}}"#
    );
    let told = messages(
        &cellar(trigger, "", &beast),
        &[("levels/cellar.graph.json", &graph)],
    );
    let of_the_idle_trigger = |text: &String| text.contains("runs no function");
    told.into_iter()
        .filter(|text| !of_the_idle_trigger(text))
        .collect()
}

#[test]
fn a_state_machine_is_checked_before_play() {
    let walk = r#""play-a": {"play": "walk"}"#;
    let fast = r#""ask-b": {"ask": "speed", "object": "me", "is": "more", "to": 300}, "play-c": {"play": "run"}"#;
    let wires = r#""start": "play-a", "play-a": "ask-b", "ask-b.yes": "play-c""#;
    let right = format!("{walk}, {fast}");
    assert_eq!(
        of_a_machine(&right, wires, "legs", ""),
        Vec::<String>::new()
    );
    let start = r#""start": "play-a""#;
    assert_eq!(
        of_a_machine(walk, start, "leg", ""),
        [
            "\"Beast\" (creature-b) has the state machine \"leg\", which is in no graph; did you mean \"legs\"?"
        ]
    );
    let entered = r#"{"when": "entered", "run": "legs"}"#;
    let run = of_a_machine(walk, start, "legs", entered);
    assert_eq!(run.len(), 1, "{run:?}");
    assert!(run[0].contains("\"Half way\"") && run[0].contains("belongs in a state machine"));
    for (more, wanted) in [
        (r#"{"say": "Hello."}"#, "has no place in a state machine"),
        (r#"{"wait": 1}"#, "has no place in a state machine"),
        (
            r#"{"ask": "is_awake", "object": "who"}"#,
            "there is no \"who\"",
        ),
        (
            r#"{"ask": "speed", "object": "door-n7qe", "is": "more", "to": 1}"#,
            "known only of the object itself",
        ),
        (r#"{"ask": "speed", "object": "me"}"#, "say what to compare"),
        (
            r#"{"ask": "is_open", "object": "me"}"#,
            "has no reading \"is_open\"",
        ),
    ] {
        let boxes = format!(r#"{walk}, "one-b": {more}"#);
        let wires = r#""start": "play-a", "play-a": "one-b""#;
        let told = of_a_machine(&boxes, wires, "legs", "");
        assert!(
            told.iter()
                .any(|it| it.contains("box one-b") && it.contains(wanted)),
            "{more}: {told:?}"
        );
    }
    let no_state =
        r#""blend-a": {"blend": 1}, "ask-b": {"ask": "animation_ended", "object": "me"}"#;
    let wires = r#""start": "blend-a", "blend-a": "ask-b""#;
    let told = of_a_machine(no_state, wires, "legs", "");
    assert_eq!(told.len(), 3, "{told:?}");
    assert!(told.iter().any(|it| it.contains("plays no animation")));
}

#[test]
fn a_line_that_cannot_run_is_told_with_its_object() {
    let entered = |run: &str| cellar(&format!(r#"{{"when": "entered", "run": "{run}"}}"#), "", "");
    let opened = cellar(r#"{"when": "opened", "run": "lights_out"}"#, "", "");
    assert_eq!(
        messages(&opened, &[(SCRIPT, LAMP)]),
        [
            "\"Half way\" (trigger-m4kd) waits for \"opened\", which a trigger does not have; it has entered, left, looked_at and used"
        ]
    );
    assert_eq!(
        messages(&entered("light_out"), &[(SCRIPT, LAMP)]),
        [
            "\"Half way\" (trigger-m4kd) runs \"light_out\", which is in no script; did you mean \"lights_out\"?"
        ]
    );
    let one = "\n\n\nfn lights_out(me) {}";
    assert_eq!(
        messages(&entered("lights_out"), &[(SCRIPT, one)]),
        [
            "levels/cellar.rhai line 4: \"lights_out\" takes me; a function for an event takes me and who"
        ]
    );
}

#[test]
fn a_name_in_two_files_is_told_with_both_places() {
    let rattle = "fn rattle(me, who) {}";
    let level = cellar(r#"{"when": "entered", "run": "rattle"}"#, "", "");
    let own = format!("{}{rattle}", "\n".repeat(11));
    let shared = format!("\n\n{rattle}\nfn help(a) {{ a }}");
    let own = format!("{own}\nfn help(b) {{ b }}");
    assert_eq!(
        messages(&level, &[(SCRIPT, &own), (SHARED, &shared)]),
        ["\"rattle\" is in levels/cellar.rhai line 12 and in scripts/doors.rhai line 3"]
    );
}

#[test]
fn a_file_that_cannot_be_read_is_told_once_with_its_line() {
    let level = cellar(r#"{"when": "entered", "run": "f"}"#, "", "");
    let said = messages(&level, &[(SCRIPT, "fn f(me, who) {\n}\n\n\n\n\n}")]);
    assert_eq!(
        said,
        [
            "\"Half way\" (trigger-m4kd) runs \"f\", which is in no script that can be read",
            "levels/cellar.rhai line 7: Unexpected '}'. None of its functions run until this is mended"
        ]
    );
    assert_eq!(
        messages(
            &cellar("", r#"{"when": "opened", "run": "g"}"#, ""),
            &[
                (SCRIPT, "let a = 1;\nfn f(me, who) {}"),
                (SHARED, "fn g(me, who) {}")
            ]
        )[1..],
        [
            "levels/cellar.rhai line 1: only functions may stand here. None of its functions run until this is mended"
        ]
    );
}

#[test]
fn an_object_that_is_not_there_or_there_twice_is_told() {
    assert_eq!(
        of_a_script("object(\"Coridor lamp\").put_out();"),
        [
            "levels/cellar.rhai line 2: no object is called \"Coridor lamp\"; did you mean \"Corridor lamp\"?"
        ]
    );
    let lamps = r#",
        {"id": "spot_light-a2b4", "kind": "spot_light", "name": "Lamp", "at": [0, 0, 0]},
        {"id": "spot_light-x9ke", "kind": "spot_light", "name": "Lamp", "at": [0, 0, 0]}"#;
    let level = cellar(r#"{"when": "entered", "run": "f"}"#, "", lamps);
    let by_name =
        "fn f(me, who) {\nobject(\"Lamp\").put_out();\nobject(\"spot_light-x9ke\").light(); }";
    assert_eq!(
        messages(&level, &[(SCRIPT, by_name)]),
        [
            "levels/cellar.rhai line 2: two objects are called \"Lamp\": spot_light-a2b4 and spot_light-x9ke. Rename one or write its id"
        ]
    );
    assert_eq!(
        messages(&level, &[(SHARED, by_name)]),
        [2, 3].map(|line| format!(
            "scripts/doors.rhai line {line}: a shared script cannot name an object of a level; use me or who"
        ))
    );
}

#[test]
fn a_word_that_an_object_does_not_have_is_told() {
    for (text, said) in [
        (
            "object(\"Corridor lamp\").open();",
            "the spot_light \"Corridor lamp\" cannot \"open\"; it can light, put_out, toggle, switch_on and switch_off",
        ),
        (
            "let lamp = object(\"Corridor lamp\"); lamp.open();",
            "the spot_light \"Corridor lamp\" cannot \"open\"; it can light, put_out, toggle, switch_on and switch_off",
        ),
        (
            "if object(\"Corridor lamp\").is_open { say(\"a\"); }",
            "the spot_light \"Corridor lamp\" has no reading \"is_open\"; it has is_lit and is_on",
        ),
        (
            "object(\"Crate\").open();",
            "the mesh \"Crate\" cannot \"open\"; it can do nothing",
        ),
        (
            "level().open();",
            "the level cannot \"open\"; it can win and lose",
        ),
        (
            "me.open();",
            "\"f\" is run by \"Half way\", a trigger, which cannot \"open\"",
        ),
        (
            "if me.is_lit { }",
            "\"f\" is run by \"Half way\", a trigger, which has no reading \"is_lit\"",
        ),
        (
            "who.open();",
            "who is the player, a creature or nobody, and none of them can \"open\"",
        ),
        (
            "let x = get(\"a\", me); x.opne();",
            "no object can \"opne\"; did you mean \"open\"?",
        ),
        ("1.is_lit;", "only an object has \"is_lit\""),
        (
            "me.setting(\"sise\");",
            "a trigger has no setting \"sise\"; did you mean \"size\"?",
        ),
        (
            "object(\"Corridor lamp\").setting(\"intensity\");",
            "a spot_light has the setting \"intensity\", but a script cannot read it: it is an ordinary float",
        ),
        (
            "let n = \"Crate\"; object(n);",
            "object takes a name written out, so that it can be checked",
        ),
        (
            "me.is_on = false;",
            "a reading cannot be changed; use an action",
        ),
        ("me.switch_off(3);", "\"switch_off\" takes no value"),
        (
            "sya(\"a\");",
            "there is no function \"sya\"; did you mean \"say\"?",
        ),
        ("after(\"f\");", "\"after\" takes 2 values, found 1"),
        (
            "after(1, \"g\");",
            "\"f\" runs \"g\", which is in no script; did you mean \"f\"?",
        ),
    ] {
        assert_eq!(
            of_a_script(text),
            [format!("levels/cellar.rhai line 2: {said}")],
            "{text}"
        );
    }
    for good in [
        "who.is_player && who.is_creature;",
        "let width = object(\"Cellar door\").setting(\"width\"); width + 1.5;",
        "for i in 0..dice(6) { set(\"a\", get(\"a\", 0) + i); }",
        "say(\"it is \" + round(1.5).to_string());",
        "cancel(\"f\"); run(\"f\");",
        "let lamp = object(\"Corridor lamp\"); lamp = object(\"Cellar door\"); lamp.open();",
    ] {
        assert_eq!(of_a_script(good), [""; 0], "{good}");
    }
}

#[test]
fn an_action_on_me_has_to_suit_everybody_who_runs_the_function() {
    let level = cellar(
        r#"{"when": "entered", "run": "start"}"#,
        r#"{"when": "opened", "run": "lights_out"}"#,
        "",
    );
    let text = "fn start(me, who) {\n    after(1, \"lights_out\");\n}\n\n\n\n\nfn lights_out(me, who) {\n    me.open();\n}";
    let said = [
        "levels/cellar.rhai line 9: \"lights_out\" is also run by \"Half way\", a trigger, which cannot \"open\"",
    ];
    assert_eq!(messages(&level, &[(SCRIPT, text)]), said);
    let direct = text.replace("after(1, \"lights_out\")", "lights_out(me, who)");
    assert_eq!(messages(&level, &[(SCRIPT, &direct)]), said);
    let other = text.replace(
        "after(1, \"lights_out\")",
        "lights_out(object(\"Cellar door\"), who)",
    );
    assert_eq!(messages(&level, &[(SCRIPT, &other)]), [""; 0]);
}

#[test]
fn a_level_nobody_can_win_and_a_door_nobody_can_open_are_told() {
    let ending = "This level cannot be won. Place an exit.";
    let door = "\"Cellar door\" (door-n7qe) is locked, but it has no key and no function unlocks it, so nobody can open it";
    let full = cellar(r#"{"when": "entered", "run": "f"}"#, "", "");
    let start = full.find(",\n        {\"id\": \"exit").unwrap();
    let without = format!("{}]}}", &full[..start]);
    let told = |text: &str| -> Vec<String> {
        let text = format!(
            "fn f(me, who) {{ {text} }} fn nobody(me, who) {{ level().win(); object(\"Cellar door\").unlock(); }}"
        );
        let found = checked(&without, &[(SCRIPT, &text)]).found;
        let said = found.iter().map(ToString::to_string);
        said.filter(|it| it == ending || it == door).collect()
    };
    assert_eq!(told(""), [ending, door]);
    assert_eq!(told("level().win();"), [door]);
    assert_eq!(told("object(\"Cellar door\").unlock();"), [ending]);
    assert_eq!(told("run(\"nobody\");"), [""; 0]);
    let lamps = r#"{"format": "tickora-level 0", "objects": [
        {"id": "spot_light-a2b3", "kind": "spot_light", "at": [0, 0, 0]},
        {"id": "save_place-a2b3", "kind": "save_place", "at": [0, 0, 0]}]}"#;
    assert_eq!(checked(lamps, &[]).found, []);
}

#[test]
fn a_save_place_that_the_project_does_not_use_is_told() {
    let level = r#"{"format": "tickora-level 0", "objects": [
        {"id": "checkpoint-a2b3", "kind": "checkpoint", "at": [0, 0, 0]},
        {"id": "save_place-a2b3", "kind": "save_place", "name": "Lantern", "at": [0, 0, 0]}]}"#;
    for (saving, expected) in [
        (Saving::Places, None),
        (Saving::Menu, Some("this project saves from the menu")),
        (Saving::Automatic, Some("this project saves only by itself")),
    ] {
        let found = checked_with(level, &[], saving).found;
        let said: Vec<String> = found.iter().map(ToString::to_string).collect();
        let expected =
            expected.map(|why| format!("\"Lantern\" (save_place-a2b3) does nothing: {why}"));
        assert_eq!(said, Vec::from_iter(expected));
    }
}

fn without_an_exit() -> String {
    let full = cellar(r#"{"when": "entered", "run": "f"}"#, "", "");
    let start = full.find(",\n        {\"id\": \"exit").unwrap();
    format!("{}]}}", &full[..start])
}

fn never(text: &str) -> Vec<&'static str> {
    let found = checked(&without_an_exit(), &[(SCRIPT, text)]).found;
    let said: Vec<String> = found.iter().map(ToString::to_string).collect();
    ["cannot be won", "nobody can open it"]
        .into_iter()
        .filter(|part| said.iter().any(|it| it.contains(part)))
        .collect()
}

#[test]
fn a_helper_that_a_running_function_calls_wins_and_unlocks() {
    let neither = ["cannot be won", "nobody can open it"];
    let helpers = "fn finish() { level().win(); }
        fn open_up() { object(\"Cellar door\").unlock(); }
        fn both(a, b, c) { finish(); open_up(); }";
    for (calls, wanted) in [
        ("", &neither[..]),
        ("finish();", &neither[1..]),
        ("open_up();", &neither[..1]),
        ("both(1, 2, 3);", &[]),
    ] {
        let text = format!("fn f(me, who) {{ {calls} }}\n{helpers}");
        assert_eq!(never(&text), wanted, "{calls}");
    }
    let idle = format!("fn f(me, who) {{}} fn g(me, who) {{ both(1, 2, 3); }}\n{helpers}");
    assert_eq!(never(&idle), neither);
    let through =
        format!("fn f(me, who) {{ run(\"g\"); }} fn g(me, who) {{ finish(); }}\n{helpers}");
    assert_eq!(never(&through), neither[1..]);
    let idle_with_a_door = "fn f(me, who) {}
        fn g(me, who) { h(object(\"Cellar door\"), who); }
        fn h(me, who) { me.unlock(); level().win(); }";
    assert_eq!(never(idle_with_a_door), neither);
}

#[test]
fn an_object_given_to_a_helper_may_be_what_it_unlocks() {
    let win = "level().win();";
    for helper in [
        "link(me, object(\"Cellar door\")); } fn link(from, to) { to.unlock(); }",
        "link(me, object(\"Cellar door\")); } fn link(from, to) { on(1, to); } fn on(a, b) { b.unlock(); }",
        "let door = get(\"door\", 0); link(door, who); } fn link(door, by) { door.unlock(); }",
        "let door = get(\"door\", 0); link(door); } fn link(door) { door.unlock(); }",
    ] {
        let text = format!("fn f(me, who) {{ {win} {helper}");
        assert_eq!(never(&text), [""; 0], "{helper}");
    }
}

#[test]
fn the_second_value_of_a_helper_is_what_its_callers_give() {
    let level = cellar(r#"{"when": "entered", "run": "f"}"#, "", "");
    let said = |text: &str| messages(&level, &[(SCRIPT, text)]);
    let link = "fn f(me, who) { link(me, object(\"Cellar door\")); }\nfn link(from, to) { ";
    let good = format!("{link}to.shut(); if to.is_open {{}} }}");
    assert_eq!(said(&good), [""; 0]);
    let further = format!("{link}deeper(from, to); }}\nfn deeper(from, to) {{ to.shut(); }}");
    assert_eq!(said(&further), [""; 0]);
    let wrong = format!("{link}to.shutt(); }}");
    assert_eq!(
        said(&wrong),
        ["levels/cellar.rhai line 2: no object can \"shutt\"; did you mean \"shut\"?"]
    );
    let strict = "fn f(me, who) { link(me, who); run(\"g\"); }\nfn link(from, to) { to.shut(); }\nfn g(me, who) { who.open(); }";
    assert_eq!(
        said(strict),
        [(2, "shut"), (3, "open")].map(|(line, word)| format!(
            "levels/cellar.rhai line {line}: who is the player, a creature or nobody, and none of them can {word:?}"
        ))
    );
}

#[test]
fn functions_keep_their_lines_after_a_text_with_a_value_inside() {
    let level = cellar(r#"{"when": "entered", "run": "lights_out"}"#, "", "");
    for first in [
        r#"say(`Levers: ${get("levers", 0)}`);"#,
        r#"say(`${1}${2} and ${if me.is_on { `a ${3} b` } else { "}" }} left`);"#,
        r#"say(`no value`);"#,
    ] {
        let text = format!("fn count(me, who) {{ {first} }}\n\n\n\nfn lights_out(me) {{}}\n");
        assert_eq!(
            messages(&level, &[(SCRIPT, &text)]),
            [
                "levels/cellar.rhai line 5: \"lights_out\" takes me; a function for an event takes me and who"
            ],
            "{first}"
        );
        let known = checked(&level, &[(SCRIPT, &text)]).functions;
        let lines: Vec<Option<usize>> = known.iter().map(|it| it.line).collect();
        assert_eq!(lines, [Some(1), Some(5)], "{first}");
    }
}

#[test]
fn a_kind_runs_functions_of_the_shared_scripts_only() {
    let folder = std::env::temp_dir().join(format!("tickora-check-{}", std::process::id()));
    let write = |file: &str, text: &str| {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let objects = r#"{"id": "door-a", "kind": "iron_door", "name": "Gate", "at": [0, 0, 0]},
        {"id": "exit-a", "kind": "exit", "at": [0, 0, 0]}"#;
    write(
        "tickora.json",
        r#"{"format": "tickora-project 0", "name": "Mine"}"#,
    );
    write(
        LEVEL,
        &format!(r#"{{"format": "tickora-level 0", "objects": [{objects}]}}"#),
    );
    write(
        "kinds/iron_door.kind.json",
        r#"{"format": "tickora-kind 0", "name": "iron_door", "from": "door", "set": {"model": "a.glb"},
            "on": [{"when": "opened", "run": "rattle"}, {"when": "shut", "run": "creak"}]}"#,
    );
    write(SCRIPT, "fn creak(me, who) {}");
    let messages = |shared: &str| -> Vec<String> {
        write(SHARED, shared);
        let kinds = Kinds::engine();
        let (_, project) = tickora_project::ProjectFolder::open(&folder, kinds).unwrap();
        let found = check(&project, &path(LEVEL), Saving::Places).found;
        found.iter().map(ToString::to_string).collect()
    };
    let creak = "kinds/iron_door.kind.json: runs \"creak\", which is in levels/cellar.rhai; a function of a kind goes in scripts/";
    assert_eq!(
        messages(""),
        [
            creak,
            "kinds/iron_door.kind.json: runs \"rattle\", which is in no script"
        ]
    );
    assert_eq!(messages("fn rattle(me, who) { me.shut(); }"), [creak]);
    assert_eq!(
        messages("fn rattle(me, who) { me.light(); }")[1..],
        [
            "scripts/doors.rhai line 1: \"rattle\" is run by \"Gate\", an iron_door, which cannot \"light\""
        ]
    );
    let _ = std::fs::remove_dir_all(&folder);
}
