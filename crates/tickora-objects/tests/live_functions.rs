mod support;

use std::cell::RefCell;
use std::rc::Rc;

use support::{Game, at, level_with};
use tickora_core::debugging::{Debugger, Mark, Moment, Order, Spot, Watched};
use tickora_core::path::AssetPath;
use tickora_objects::Scripts;
use tickora_project::{Kinds, Project};

const LEVEL: &str = "levels/cellar.level.json";
const GRAPH: &str = "levels/cellar.graph.json";
const SHARED: &str = "graphs/counts.graph.json";
const STARTED: &str = r#", "on": [{"when": "started", "run": "outer"}]"#;
const OUTER: &str = r#"{"format": "tickora-graph 0", "functions": {"outer": {
    "boxes": {
        "set-a": {"set": "begun", "to": true},
        "run-b": {"run": "inner", "with": {"times": 2}},
        "set-c": {"set": "got", "to": 0}
    },
    "wires": {"start": "set-a", "set-a": "run-b", "run-b": "set-c"},
    "values": {"set-c.to": "run-b"}
}}}"#;
const INNER: &str = r#"{"format": "tickora-graph 0", "functions": {"inner": {
    "takes": [{"name": "times", "kind": "number"}],
    "gives": "number",
    "boxes": {"set-d": {"set": "seen", "to": 0}, "give-e": {"give": 0}},
    "wires": {"start": "set-d", "set-d": "give-e"},
    "values": {"set-d.to": "start.times", "give-e.give": "start.times"}
}}}"#;

fn game(outer: &str, inner: &str) -> Game<Scripts> {
    let path = |text: &str| AssetPath::new(text).unwrap();
    let level = level_with(STARTED, &[]);
    let files = [
        (path(GRAPH), outer.to_string()),
        (path(SHARED), inner.to_string()),
    ];
    let project = Project::new(Kinds::engine(), [(path(LEVEL), level.clone())])
        .and_then(|project| project.with_scripts(files))
        .unwrap();
    let scripts = Scripts::read(&project, &path(LEVEL));
    Game::new(level, scripts)
}

fn stands_at(mark: Mark, game: &mut Game<Scripts>) -> Watched {
    let mut debugger = Debugger::default();
    debugger.set_marks([mark]);
    let by: Watched = Rc::new(RefCell::new(debugger));
    for _ in 0..30 {
        game.objects.be_watched(Some(&by));
        game.functions.be_watched(Some(&by));
        by.borrow_mut().begin_tick();
        game.step(at(0, 0, 0), None);
        by.borrow_mut().end_tick();
        if by.borrow().stands() {
            return by;
        }
    }
    panic!("no mark was reached");
}

fn now(by: &Watched) -> Moment {
    by.borrow().now().unwrap().clone()
}

fn values(moment: &Moment) -> Vec<(&str, &str)> {
    let locals = moment.locals.iter();
    locals
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

fn spot(function: &str, id: &str) -> Spot {
    Spot::Box {
        function: function.to_string(),
        id: id.to_string(),
    }
}

#[test]
fn a_step_goes_into_a_function_with_its_values_and_out_with_what_it_gives() {
    let mut game = game(OUTER, INNER);
    let by = stands_at(Mark::of_a_box(GRAPH, "outer", "run-b"), &mut game);
    assert!(now(&by).locals.is_empty());
    assert!(now(&by).callers.is_empty());

    by.borrow_mut().follow(Order::NextLine);
    let inside = now(&by);
    assert_eq!(inside.mark, Mark::of_a_box(SHARED, "inner", "set-d"));
    assert_eq!(inside.function, "inner");
    assert_eq!(values(&inside), [("times", "2")]);
    assert_eq!(inside.callers.len(), 1);
    assert_eq!(inside.callers[0].file, GRAPH);
    assert_eq!(inside.callers[0].function, "outer");
    assert_eq!(inside.callers[0].spot, Some(spot("outer", "run-b")));

    by.borrow_mut().follow(Order::NextLine);
    assert_eq!(now(&by).mark.spot, spot("inner", "give-e"));
    by.borrow_mut().follow(Order::NextLine);
    let after = now(&by);
    assert_eq!(after.mark.spot, spot("outer", "set-c"));
    assert_eq!(values(&after), [("run-b gives", "2")]);
    assert!(after.callers.is_empty());
    assert_eq!(game.mistakes(), [""; 0]);
}

#[test]
fn a_step_over_passes_a_function_and_a_mark_in_it_still_stops() {
    let mut first = game(OUTER, INNER);
    let by = stands_at(Mark::of_a_box(GRAPH, "outer", "run-b"), &mut first);
    by.borrow_mut().follow(Order::StepOver);
    assert_eq!(now(&by).mark.spot, spot("outer", "set-c"));

    let mut second = game(OUTER, INNER);
    let by = stands_at(Mark::of_a_box(SHARED, "inner", "give-e"), &mut second);
    assert_eq!(now(&by).callers[0].spot, Some(spot("outer", "run-b")));
}

#[test]
fn after_a_wait_inside_a_function_it_is_still_told_who_called_and_with_what() {
    let outer = OUTER.replace(
        "\"run\": \"inner\"",
        "\"run\": \"inner\", \"until\": \"done\"",
    );
    let inner = INNER
        .replace("\"boxes\": {", "\"boxes\": {\"wait-f\": {\"wait\": 0.1}, ")
        .replace(
            "\"start\": \"set-d\"",
            "\"start\": \"wait-f\", \"wait-f\": \"set-d\"",
        );
    let mut game = game(&outer, &inner);
    let by = stands_at(Mark::of_a_box(SHARED, "inner", "set-d"), &mut game);
    let inside = now(&by);
    assert_eq!(values(&inside), [("times", "2")]);
    assert_eq!(inside.callers.len(), 1);
    assert_eq!(inside.callers[0].function, "outer");
    assert_eq!(inside.callers[0].spot, Some(spot("outer", "run-b")));
    by.borrow_mut().follow(Order::NextLine);
    by.borrow_mut().follow(Order::NextLine);
    let after = now(&by);
    assert_eq!(after.mark.spot, spot("outer", "set-c"));
    assert_eq!(values(&after), [("run-b gives", "2")]);
}
