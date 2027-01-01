mod support;

use std::cell::RefCell;
use std::rc::Rc;

use support::{Game, at, level_with};
use tickora_core::debugging::{Debugger, Mark, Named, Order, Spot, Watched};
use tickora_core::hash::StateHasher;
use tickora_core::path::AssetPath;
use tickora_objects::Scripts;
use tickora_project::{Kinds, Project};
use tickora_script::{line_of, lines_that_run};

const LEVEL: &str = "levels/cellar.level.json";
const SCRIPT: &str = "levels/cellar.rhai";
const GRAPH: &str = "levels/cellar.graph.json";
const OBJECTS: [&str; 2] = [
    r#"{"id": "trigger-a", "kind": "trigger", "name": "Box", "at": [0, 0, 0], "set": {"size": [100, 100, 200], "who": "player"}, "on": [{"when": "entered", "run": "bang"}, {"when": "left", "run": "drawn"}]}"#,
    r#"{"id": "lamp-a", "kind": "point_light", "name": "Lamp", "at": [0, 0, 250]}"#,
];
const TEXT: &str = r#"fn bang(me, who) {
    let louder = 1;
    for i in 0..2 {
        louder += twice(i);
    }
    set("bangs", get("bangs", 0) + 1);

    object("Lamp")
        .toggle(); set("lamp", "turned");
    if louder > 2 { set("loud", true); }
    run("other");
}

fn twice(x) {
    x * 2
}

fn other(me, who) {
    let after_all = 1.5;
}
"#;
const DRAWN: &str = r#"{"format": "tickora-graph 0", "functions": {"drawn": {"boxes": {
    "set-aaaa": {"set": "drawn", "to": true},
    "run-bbbb": {"run": "other"}
}, "wires": {"start": "set-aaaa", "set-aaaa": "run-bbbb"}}}}"#;

fn game() -> Game<Scripts> {
    let path = |text: &str| AssetPath::new(text).unwrap();
    let level = level_with("", &OBJECTS);
    let project = Project::new(Kinds::engine(), [(path(LEVEL), level.clone())])
        .and_then(|project| {
            project.with_scripts([
                (path(SCRIPT), TEXT.to_string()),
                (path(GRAPH), DRAWN.to_string()),
            ])
        })
        .unwrap();
    let scripts = Scripts::read(&project, &path(LEVEL));
    Game::new(level, scripts)
}

fn watched(marks: &[Mark]) -> Watched {
    let mut debugger = Debugger::default();
    debugger.set_marks(marks.iter().cloned());
    Rc::new(RefCell::new(debugger))
}

fn step(game: &mut Game<Scripts>, by: Option<&Watched>, x: i32) {
    game.objects.be_watched(by);
    game.functions.be_watched(by);
    if let Some(by) = by {
        by.borrow_mut().begin_tick();
    }
    game.step(at(x, 0, 0), None);
    if let Some(by) = by {
        by.borrow_mut().end_tick();
    }
}

fn until_it_stands(game: &mut Game<Scripts>, by: &Watched, x: i32) {
    for _ in 0..10 {
        step(game, Some(by), x);
        if by.borrow().stands() {
            return;
        }
    }
    panic!("no mark was reached");
}

fn line(by: &Watched) -> usize {
    match &by.borrow().now().unwrap().mark.spot {
        Spot::Line(line) => *line,
        other => panic!("{other:?}"),
    }
}

fn value<'a>(named: &'a [Named], name: &str) -> Option<&'a str> {
    let mut named = named.iter();
    named
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.as_str())
}

#[test]
fn a_mark_shows_the_line_its_values_and_how_it_was_called() {
    let by = watched(&[Mark::line(SCRIPT, 15)]);
    let mut game = game();
    until_it_stands(&mut game, &by, 0);
    let now = by.borrow().now().unwrap().clone();
    assert_eq!(now.mark, Mark::line(SCRIPT, 15));
    assert_eq!(now.function, "twice");
    assert_eq!(now.cause.object, "trigger-a");
    assert_eq!(now.cause.event.as_deref(), Some("entered"));
    assert_eq!(now.cause.who.as_deref(), Some("player"));
    assert_eq!(value(&now.locals, "x"), Some("0"));
    assert_eq!(now.callers.len(), 1);
    assert_eq!(now.callers[0].function, "bang");
    assert_eq!(now.callers[0].file, SCRIPT);
    assert_eq!(now.callers[0].spot, Some(Spot::Line(4)));
    by.borrow_mut().follow(Order::GoOn);
    let second = by.borrow().now().unwrap().clone();
    assert_eq!(value(&second.locals, "x"), Some("1"));
}

#[test]
fn the_next_line_walks_every_line_once_a_pass_and_into_other_functions() {
    let by = watched(&[Mark::line(SCRIPT, 2)]);
    let mut game = game();
    until_it_stands(&mut game, &by, 0);
    let mut lines = vec![line(&by)];
    for _ in 0..12 {
        by.borrow_mut().follow(Order::NextLine);
        if by.borrow().now().is_none() {
            break;
        }
        lines.push(line(&by));
    }
    assert_eq!(lines, [2, 3, 4, 15, 4, 15, 6, 8, 9, 10, 11, 19]);
    let by = watched(&[Mark::line(SCRIPT, 19)]);
    until_it_stands(&mut self::game(), &by, 0);
    let now = by.borrow().now().unwrap().clone();
    assert_eq!(value(&now.kept, "bangs"), Some("1"));
    assert_eq!(value(&now.kept, "lamp"), Some("\"turned\""));
    assert_eq!(value(&now.locals, "me"), Some("trigger-a"));
    assert_eq!(now.callers[0].spot, Some(Spot::Line(11)));
}

#[test]
fn a_step_over_stays_out_of_the_functions_that_a_line_calls() {
    let by = watched(&[Mark::line(SCRIPT, 2)]);
    let mut game = game();
    until_it_stands(&mut game, &by, 0);
    let mut lines = vec![line(&by)];
    for _ in 0..12 {
        by.borrow_mut().follow(Order::StepOver);
        if by.borrow().now().is_none() {
            break;
        }
        lines.push(line(&by));
    }
    assert_eq!(lines, [2, 3, 4, 4, 6, 8, 9, 10, 11]);
}

#[test]
fn a_box_of_a_graph_is_marked_by_its_name_and_leads_into_a_script() {
    let by = watched(&[Mark::of_a_box(GRAPH, "drawn", "run-bbbb")]);
    let mut game = game();
    for _ in 0..5 {
        step(&mut game, Some(&by), 0);
    }
    until_it_stands(&mut game, &by, 900);
    let now = by.borrow().now().unwrap().clone();
    assert_eq!(now.function, "drawn");
    assert_eq!(value(&now.kept, "drawn"), Some("yes"));
    by.borrow_mut().follow(Order::NextLine);
    let now = by.borrow().now().unwrap().clone();
    assert_eq!(now.mark, Mark::line(SCRIPT, 19));
    assert_eq!(now.callers[0].file, GRAPH);
    let id = "run-bbbb".to_string();
    let function = "drawn".to_string();
    assert_eq!(now.callers[0].spot, Some(Spot::Box { function, id }));
}

#[test]
fn what_ran_is_listed_with_its_object_and_how_often() {
    let by = watched(&[]);
    let mut game = game();
    for tick in 0..40 {
        let x = if tick / 10 % 2 == 0 { 0 } else { 900 };
        step(&mut game, Some(&by), x);
    }
    let by = by.borrow();
    let row = |function: &str| {
        let mut rows = by.rows().iter();
        rows.find(|row| row.function.as_deref() == Some(function))
            .cloned()
            .unwrap()
    };
    assert_eq!(
        (row("bang").object.as_str(), row("bang").times),
        ("trigger-a", 2)
    );
    assert_eq!(row("bang").event.as_deref(), Some("entered"));
    assert!(row("other").times >= 3);
}

#[test]
fn a_game_has_the_same_hashes_watched_marked_and_alone() {
    let play = |by: Option<Watched>| {
        let mut game = game();
        let mut hasher = StateHasher::new();
        for tick in 0..400 {
            let x = if tick / 7 % 2 == 0 { 0 } else { 900 };
            step(&mut game, by.as_ref(), x);
            hasher.write_u64(game.hash());
        }
        assert_eq!(game.mistakes(), [""; 0]);
        hasher.finish()
    };
    let alone = play(None);
    assert_eq!(play(Some(watched(&[]))), alone);
    let marks = [
        Mark::line(SCRIPT, 2),
        Mark::of_a_box(GRAPH, "drawn", "set-aaaa"),
    ];
    assert_eq!(play(Some(watched(&marks))), alone);
}

#[test]
fn a_maker_can_mark_only_lines_that_run() {
    let lines = lines_that_run(TEXT).unwrap();
    let lines: Vec<usize> = lines.into_iter().collect();
    assert_eq!(lines, [2, 3, 4, 6, 8, 9, 10, 11, 15, 19]);
    assert_eq!(lines_that_run("fn ("), None);
    assert_eq!(line_of(TEXT, "twice"), Some(14));
    assert_eq!(line_of(TEXT, "twic"), None);
}
