use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use tickora_script::rhai::{Dynamic, Engine};
use tickora_script::{Language, limits};

const RUNS: usize = 301;
const EVENT: &str = "fn f(me, who) {
    object(\"Corridor lamp\").put_out();
    object(\"Cellar door\").shut();
    if !object(\"Corridor lamp\").is_lit { set(\"levers\", get(\"levers\", 0) + 1); }
    after(1.5, \"door_slams\");
}";
const ACTIONS: &str = "fn f(me, who) {
    object(\"Corridor lamp\").put_out();
    object(\"Cellar door\").shut();
    after(1.5, \"door_slams\");
}";
const LOOPS: [(&str, &str); 9] = [
    ("empty", "loop {}"),
    ("counting", "let i = 0; while true { i += 1; }"),
    (
        "sums",
        "let a = 1; let b = 2; loop { a = (a * 3 + b) % 1000; b = b + a - 5; if a > b && a != 7 { b += 1; } }",
    ),
    (
        "long decimals",
        "let a = 7922816251426433759354.3950335; let b = 1.0000000000000000000000000007; let c = 0; loop { c = a / b; }",
    ),
    ("words with a number", "loop { round(1.5); }"),
    ("running another", "loop { run(\"g\"); }"),
    (
        "joining long texts",
        "let t = LONG; let u = \"\"; loop { u = t + \"b\"; }",
    ),
    (
        "filling in long texts",
        "let t = LONG; let u = \"\"; loop { u = `${t}b`; }",
    ),
    (
        "comparing long texts",
        "let t = LONG + \"b\"; let u = LONG + \"b\"; loop { t == u; }",
    ),
];

#[derive(Clone)]
struct Thing;

fn words(engine: &mut Engine) {
    let done = Rc::new(Cell::new(0_u64));
    let count = move || {
        let done = Rc::clone(&done);
        move || done.set(done.get() + 1)
    };
    let (put_out, shut, after, set) = (count(), count(), count(), count());
    engine
        .register_type_with_name::<Thing>("thing")
        .register_fn("object", |_: &str| Thing)
        .register_get("is_lit", |_: &mut Thing| false)
        .register_fn("put_out", move |_: &mut Thing| put_out())
        .register_fn("shut", move |_: &mut Thing| shut())
        .register_fn("get", |_: &str, missing: Dynamic| missing)
        .register_fn("set", move |_: &str, _: Dynamic| set())
        .register_fn("after", move |_: Dynamic, _: &str| after());
}

fn microseconds(work: impl FnOnce()) -> f64 {
    let start = Instant::now();
    work();
    start.elapsed().as_secs_f64() * 1e6
}

fn tell(name: &str, note: &str, mut taken: Vec<f64>) {
    taken.sort_by(f64::total_cmp);
    let middle = taken[taken.len() / 2];
    let slow = taken[taken.len() * 99 / 100];
    println!("{name:<44} {middle:>9.2} us, slowest 1% {slow:>9.2} us {note}");
}

fn time_runs(name: &str, text: &str, times: usize) {
    let mut language = Language::new(words);
    language.read("a.rhai", text).unwrap();
    let run = || {
        for _ in 0..times {
            let _ = language.run("f", Dynamic::UNIT, Dynamic::UNIT);
        }
    };
    let taken = (0..RUNS).map(|_| microseconds(run) / times as f64);
    let taken = taken.collect();
    tell(name, &format!("{} operations", language.spent()), taken);
}

fn main() {
    time_runs("a function with three actions", ACTIONS, 100);
    time_runs("the same with an if and the table", EVENT, 100);
    for (name, body) in LOOPS {
        let long = format!("\"{}\"", "a".repeat(limits::TEXT - 10));
        let body = body.replace("LONG", &long);
        let text = format!("fn g(me, who) {{}}\nfn f(me, who) {{ {body} }}");
        time_runs(&format!("endless loop, {name}"), &text, 1);
    }
    let mut language = Language::new(words);
    language
        .read("a.rhai", "fn f(me, who) { let i = 0; loop { i += 1; } }")
        .unwrap();
    let tick = || {
        language.begin_tick();
        while language.has_room_in_tick() {
            let _ = language.run("f", Dynamic::UNIT, Dynamic::UNIT);
        }
    };
    let taken = (0..RUNS).map(|_| microseconds(tick)).collect();
    tell("a tick up to its limit, counting", "", taken);
    let build = || drop(Language::new(words));
    let taken = (0..RUNS).map(|_| microseconds(build)).collect();
    tell("making the language", "", taken);
    let many: String = (0..limits::FUNCTIONS)
        .map(|i| EVENT.replace("fn f(", &format!("fn f{i}(")) + "\n")
        .collect();
    let mut language = Language::new(words);
    let mut read = || drop(language.read("a.rhai", &many).unwrap());
    let mut taken = Vec::new();
    for _ in 0..RUNS {
        taken.push(microseconds(&mut read));
    }
    tell("reading a file of 500 functions", "", taken);
}
