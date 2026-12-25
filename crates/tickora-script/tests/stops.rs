use tickora_script::rhai::{Dynamic, Engine};
use tickora_script::{Language, Mistake, Reason, limits};

const SMALLEST_STACK: usize = 1024 * 1024;
const FILE: &str = "levels/cellar.rhai";

fn words(engine: &mut Engine) {
    engine.register_fn("nobody", || Dynamic::UNIT);
}

fn play(text: &str) -> (Result<Dynamic, Mistake>, u64) {
    let mut language = Language::new(words);
    if let Err(mistake) = language.read(FILE, text) {
        return (Err(mistake), 0);
    }
    let outcome = language.run("f", 1_i64.into(), Dynamic::UNIT);
    (outcome, language.spent())
}

fn body(body: &str) -> String {
    format!("fn f(me, who) {{\n{body}\n}}")
}

fn reason(text: &str) -> Reason {
    play(text).0.unwrap_err().reason
}

fn answer(text: &str) -> String {
    play(&body(text)).0.unwrap().to_string()
}

fn on_a_small_stack(work: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().stack_size(SMALLEST_STACK);
    thread.spawn(work).unwrap().join().unwrap();
}

#[test]
fn endless_loops_are_stopped_after_the_same_number_of_operations() {
    for text in [
        "loop {}",
        "while true {}",
        "let i = 0; while true { i += 1; }",
        "let i = 0; do { i += 1; } while true;",
        "for i in 0..9223372036854775807 {}",
        "for i in 0..9223372036854775807 { round(1.5); }",
        "loop { let a = 1; let b = a; }",
        "loop { let t = \"a\"; t += \"b\"; }",
    ] {
        let (outcome, spent) = play(&body(text));
        assert_eq!(outcome.unwrap_err().reason, Reason::TooManyOperations);
        assert_eq!(spent, limits::OPERATIONS + 1, "{text}");
    }
}

#[test]
fn functions_run_inside_a_function_share_its_operations() {
    let count = "let i = 0; while i < 500 { i += 1; }";
    let alone = play(&body(count));
    assert!(alone.0.is_ok() && alone.1 < limits::OPERATIONS / 2);
    let inside = format!(
        "fn g(me, who) {{ {count} }}\n{}",
        body("run(\"g\"); run(\"g\"); run(\"g\"); run(\"g\");")
    );
    assert_eq!(reason(&inside), Reason::TooManyOperations);
    let empty = format!("fn g(me, who) {{}}\n{}", body("loop { run(\"g\"); }"));
    assert_eq!(reason(&empty), Reason::TooManyOperations);
}

#[test]
fn a_tick_starts_no_function_past_its_operations() {
    let mut language = Language::new(words);
    language.read(FILE, &body("loop {}")).unwrap();
    let mut begun = 0;
    while language.has_room_in_tick() {
        language.run("f", Dynamic::UNIT, Dynamic::UNIT).unwrap_err();
        begun += 1;
    }
    assert_eq!(begun, limits::OPERATIONS_PER_TICK / limits::OPERATIONS);
    language.begin_tick();
    assert!(language.has_room_in_tick());
}

#[test]
fn endless_recursion_is_stopped_also_through_run() {
    on_a_small_stack(|| {
        for text in [
            body("f(me, who)"),
            body("run(\"f\")"),
            format!("fn h() {{ run(\"f\") }}\n{}", body("h()")),
            format!("fn h(n) {{ h(n + 1) + 1 }}\n{}", body("h(1)")),
        ] {
            assert_eq!(reason(&text), Reason::TooDeep, "{text}");
        }
    });
}

#[test]
fn functions_inside_functions_count_together_through_run() {
    let nested = |levels: usize| {
        let helper = "fn h(me, n) { if n <= 1 { 0 } else { h(me, n - 1) } }\n";
        let functions = format!("{helper}fn g(me, who) {{ h(me, {levels}) }}\n");
        play(&format!("{functions}{}", body("run(\"g\")"))).0
    };
    let taken = 3;
    assert!(nested(limits::DEPTH - taken).is_ok());
    let past = nested(limits::DEPTH - taken + 1);
    assert_eq!(past.unwrap_err().reason, Reason::TooDeep);
}

const SHAPES: [(&str, &str); 12] = [
    ("abs(", ")"),
    ("(", ")"),
    ("-(", ")"),
    ("if true { ", " } else { 0 }"),
    ("{ ", " }"),
    ("1 + (", ")"),
    ("true && (", ")"),
    ("`${", "}`"),
    ("switch 1 { 1 => ", ", _ => 0 }"),
    ("{ let a = ", "; a }"),
    ("for i in 0..1 { ", " }"),
    ("", " + 1"),
];

#[test]
fn the_deepest_function_a_file_may_hold_fits_the_smallest_stack() {
    for (open, close) in SHAPES {
        for (first, inner) in [("h", "h(me, who)"), ("f", "run(\"f\")")] {
            on_a_small_stack(move || {
                let text = |deep: usize| {
                    let (open, close) = (open.repeat(deep), close.repeat(deep));
                    let start = "fn f(me, who) { h(me, who) }\n";
                    let start = if first == "f" { "" } else { start };
                    format!("{start}fn {first}(me, who) {{ {open}{inner}{close} }}")
                };
                let read = |deep| Language::new(words).read(FILE, &text(deep)).is_ok();
                let deepest = (1..100).rev().find(|deep| read(*deep)).unwrap();
                assert!(deepest < 99);
                assert_eq!(reason(&text(deepest)), Reason::TooDeep);
            });
        }
    }
}

#[test]
fn text_nested_past_reason_is_refused_and_not_a_crash() {
    on_a_small_stack(|| {
        for (open, close) in SHAPES {
            let text = format!("{}1{}", open.repeat(20_000), close.repeat(20_000));
            let mistake = play(&body(&text)).0.unwrap_err();
            assert_eq!(mistake.line, Some(2), "{mistake}");
        }
        for chain in [
            "me.abs()",
            ".abs()",
            " else if true {}",
            "/*",
            "- ",
            "!",
            "[",
            "a = ",
        ] {
            assert!(play(&body(&chain.repeat(20_000))).0.is_err(), "{chain}");
        }
    });
}

#[test]
fn growing_text_is_stopped_before_it_fills_the_memory() {
    for text in [
        "let t = \"abcdefgh\"; loop { t += t; }",
        "let t = \"abcdefgh\"; loop { t = t + t; }",
        "let t = \"abcdefgh\"; loop { t = `${t}${t}`; }",
        "let t = \"\u{f1}\"; loop { t += t; }",
        "let t = 'a' + \"b\"; loop { t = t + t; }",
    ] {
        assert_eq!(reason(&body(text)), Reason::TextTooLong, "{text}");
    }
    let half = "a".repeat(limits::TEXT / 2);
    let fits = body(&format!("let t = \"{half}\"; t + t"));
    assert_eq!(play(&fits).0.unwrap().to_string().len(), limits::TEXT);
    let past = body(&format!("let t = \"{half}\"; t + t + \"a\""));
    assert_eq!(reason(&past), Reason::TextTooLong);
}

#[test]
fn variables_have_a_limit() {
    let many: String = (0..limits::VARIABLES)
        .map(|i| format!("let v{i} = 1;"))
        .collect();
    assert_eq!(reason(&body(&many)), Reason::TooManyVariables);
}

#[test]
fn a_file_holds_functions_only_and_not_too_many() {
    let mistake = play("let a = 1;\nfn f(me, who) {}").0.unwrap_err();
    assert_eq!(mistake.line, Some(1));
    let many =
        |count: usize| -> String { (0..count).map(|i| format!("fn g{i}() {{}}\n")).collect() };
    assert!(
        Language::new(words)
            .read(FILE, &many(limits::FUNCTIONS))
            .is_ok()
    );
    assert!(
        Language::new(words)
            .read(FILE, &many(limits::FUNCTIONS + 1))
            .is_err()
    );
}

#[test]
fn what_the_language_leaves_out_is_refused() {
    for text in [
        "sleep(1)",
        "timestamp()",
        "eval(\"1\")",
        "print(1)",
        "debug(1)",
        "exit()",
        "rand()",
        "type_of(1)",
        "[1, 2]",
        "#{a: 1}",
        "let a = \"abc\"; a[0]",
        "let g = |x| x; g",
        "let g = || 1; g",
        "Fn(\"f\")",
        "\"f\".call()",
        "curry(1)",
        "this",
        "import \"a\" as b;",
        "try { 1 / 0 } catch { }",
        "throw 1;",
        "2 ** 3",
        "2.5 ** 0.5",
        "2.0.sqrt()",
        "sin(1.0)",
        "to_float(1)",
        "parse_float(\"1.5\")",
        "me.tag = 1;",
        "\"abc\" - \"b\"",
        "let t = \"abc\"; t -= \"b\";",
        "for c in \"abc\" {}",
        "run(\"nothing\")",
        "unknown",
    ] {
        let (outcome, spent) = play(&body(text));
        let mistake = outcome.expect_err(text);
        assert_eq!(mistake.line, Some(2), "{text}: {mistake}");
        assert!(spent < 20);
    }
}

#[test]
fn numbers_are_whole_or_decimal_and_never_floats() {
    assert_eq!(answer("3 / 2"), "1");
    assert_eq!(answer("3.0 / 2"), "1.5");
    assert_eq!(answer("0.1 + 0.2 == 0.3"), "true");
    assert_eq!(answer("`${1.50}`"), "1.5");
    assert_eq!(answer("round(2.5)"), "3");
    assert_eq!(answer("round(-2.5)"), "-3");
    assert_eq!(answer("floor(-0.5)"), "-1");
    assert_eq!(answer("min(1, 0.5) + max(2.5, 1)"), "3.0");
    let value = play(&body("1.5")).0.unwrap();
    assert!(value.is_decimal());
}

#[test]
fn the_ends_of_the_whole_numbers_are_mistakes_and_not_wrong_answers() {
    let smallest = "let a = -9223372036854775807 - 1;";
    for text in [
        "-a", "a / -1", "a % -1", "a - 1", "abs(a)", "a * -1", "a / 0", "a % 0",
    ] {
        let mistake = play(&body(&format!("{smallest} {text}"))).0;
        assert!(
            matches!(mistake.unwrap_err().reason, Reason::Other(_)),
            "{text}"
        );
    }
    let shifts =
        "`${1 << 63} ${1 << 64} ${1 << -1} ${-8 >> 1} ${-8 >> 64} ${1 << 9223372036854775807}`";
    assert_eq!(answer(shifts), "-9223372036854775808 0 0 -4 -1 0");
}

#[test]
fn a_mistake_names_file_line_and_function() {
    let mut language = Language::new(words);
    let shared = "fn rattle(me, who) {\n    let a = 0;\n    1 / a\n}";
    language.read("scripts/doors.rhai", shared).unwrap();
    language.read(FILE, &body("run(\"rattle\")")).unwrap();
    let mistake = language.run("f", Dynamic::UNIT, Dynamic::UNIT).unwrap_err();
    assert_eq!(
        mistake.to_string(),
        "scripts/doors.rhai line 3, \"rattle\": Division by zero: 1 / 0"
    );
    let endless = play(&body("loop {}")).0.unwrap_err();
    assert_eq!(
        endless.to_string(),
        "levels/cellar.rhai, \"f\": was stopped after 10000 operations"
    );
}

#[test]
fn reading_a_file_again_replaces_its_functions() {
    let mut language = Language::new(words);
    language
        .read(FILE, "fn a(me, who) { 1 }\nfn b(me, who) { 2 }")
        .unwrap();
    assert!(language.read(FILE, "fn a(me, who) {").is_err());
    assert!(language.run("b", Dynamic::UNIT, Dynamic::UNIT).is_ok());
    assert_eq!(language.read(FILE, "fn a(me, who) { 3 }").unwrap(), ["a"]);
    let answer = language.run("a", Dynamic::UNIT, Dynamic::UNIT).unwrap();
    assert_eq!(answer.as_int(), Ok(3));
    assert!(language.run("b", Dynamic::UNIT, Dynamic::UNIT).is_err());
}
