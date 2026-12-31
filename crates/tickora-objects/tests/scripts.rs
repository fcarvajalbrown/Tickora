mod support;

use support::{Game, at, level_with};
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_objects::{Kept, LampState, Scripts};
use tickora_project::{Kinds, Project, Saving};
use tickora_script::check;

const LEVEL: &str = "levels/cellar.level.json";
const SCRIPT: &str = "levels/cellar.rhai";
const SHARED: &str = "scripts/doors.rhai";
const SAME_SCRIPTS: u64 = 5_628_985_400_554_085_594;
const DESIGN: &str = include_str!("../../../docs/design/objects.md");

const TRIGGER: &str = r#"{"id": "trigger-m4kd", "kind": "trigger", "name": "Half way", "at": [600, 200, 0],
    "on": [{"when": "entered", "run": "lights_out", "once": true}]}"#;
const LAMP: &str =
    r#"{"id": "spot_light-a2b3", "kind": "spot_light", "name": "Corridor lamp", "at": [0, 0, 0]}"#;
const DOOR: &str = r#"{"id": "door-n7qe", "kind": "door", "name": "Cellar door", "at": [0, 0, 0], "set": {"model": "a.glb"}}"#;

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn game(on: &str, objects: &[&str], files: &[(&str, &str)]) -> Game<Scripts> {
    let level = level_with(on, objects);
    let files = files
        .iter()
        .map(|(file, text)| (path(file), text.to_string()));
    let project = Project::new(Kinds::engine(), [(path(LEVEL), level.clone())])
        .and_then(|project| project.with_scripts(files))
        .unwrap();
    Game::new(level, Scripts::read(&project, &path(LEVEL)))
}

fn started(text: &str) -> Game<Scripts> {
    let on = r#", "on": [{"when": "started", "run": "f"}]"#;
    let text = format!("fn f(me, who) {{\n{text}\n}}");
    game(on, &[TRIGGER, LAMP, DOOR], &[(SCRIPT, &text)])
}

fn away() -> Location {
    at(0, 0, 0)
}

fn there() -> Location {
    at(600, 200, 0)
}

fn is_lit(game: &Game<Scripts>) -> bool {
    let lamps = game.world.query::<LampState>();
    lamps[0].1.lit
}

fn answer(text: &str) -> Result<Kept, String> {
    let mut game = started(&format!("set(\"a\", {text});"));
    game.step(away(), None);
    match game.mistakes().first() {
        Some(mistake) => Err(mistake.clone()),
        None => {
            let room = tickora_objects::Room::with(game.objects);
            Ok(tickora_objects::Hands::get(&room, "a").unwrap())
        }
    }
}

fn example() -> &'static str {
    let (_, rest) = DESIGN.split_once("### Example: a lamp and a door").unwrap();
    let (_, rest) = rest.split_once("```rust\n").unwrap();
    rest.split_once("```").unwrap().0
}

#[test]
fn the_lamp_goes_out_a_tick_after_the_step_and_the_door_slams_ninety_later() {
    let mut game = game("", &[TRIGGER, LAMP, DOOR], &[(SCRIPT, example())]);
    game.stay(away(), 100);
    game.step(there(), None);
    assert!(is_lit(&game));
    game.step(there(), None);
    assert!(!is_lit(&game));
    game.stay(there(), 200);
    let ran = [
        (101, "lights_out".to_string()),
        (191, "door_slams".to_string()),
    ];
    assert_eq!(game.ran(), ran);
    let shut = game
        .objects
        .trace()
        .find(|it| it.tick == 191 && it.object == "door-n7qe");
    assert!(shut.unwrap().what.starts_with("shut: "));
    assert_eq!(game.mistakes(), [""; 0]);
}

#[test]
fn once_is_used_up_and_stays_so_after_a_load() {
    let mut game = game("", &[TRIGGER, LAMP, DOOR], &[(SCRIPT, example())]);
    game.step(there(), None);
    game.stay(there(), 2);
    let again = |game: &mut Game<Scripts>| {
        let before = game.ran().iter().filter(|it| it.1 == "lights_out").count();
        game.step(away(), None);
        game.stay(there(), 2);
        let after = game.ran().iter().filter(|it| it.1 == "lights_out").count();
        let why = game
            .objects
            .trace()
            .any(|it| it.what.contains("already used"));
        (before, after, why)
    };
    let parts = game.save();
    assert_eq!(again(&mut game), (1, 1, true));
    game.load(parts).unwrap();
    assert_eq!(again(&mut game), (0, 0, true));
}

#[test]
fn a_function_that_never_ends_is_stopped_and_the_other_lines_go_on() {
    let on =
        r#", "on": [{"when": "started", "run": "endless"}, {"when": "started", "run": "fine"}]"#;
    let text = "fn endless(me, who) { set(\"a\", 1); loop {} }\nfn fine(me, who) { say(\"Hm.\"); }";
    let mut game = game(on, &[], &[(SCRIPT, text)]);
    game.step(away(), None);
    assert_eq!(game.objects.said(), Some("Hm."));
    assert_eq!(
        game.mistakes(),
        ["levels/cellar.rhai, \"endless\": was stopped after 10000 operations"]
    );
}

#[test]
fn a_full_tick_hands_the_rest_to_the_next_in_the_same_order() {
    let names: Vec<String> = (0..12).map(|at| format!("f{at}")).collect();
    let lines: Vec<String> = names
        .iter()
        .map(|name| format!(r#"{{"when": "started", "run": "{name}"}}"#))
        .collect();
    let on = format!(r#", "on": [{}]"#, lines.join(","));
    let text: String = names
        .iter()
        .map(|name| format!("fn {name}(me, who) {{ let i = 0; while i < 900 {{ i += 1; }} }}\n"))
        .collect();
    let mut game = game(&on, &[], &[(SCRIPT, &text)]);
    game.step(away(), None);
    let first = game.ran().len();
    assert!(first > 4 && first < names.len(), "{first}");
    let parts = game.save();
    game.stay(away(), 3);
    let ran: Vec<String> = game.ran().into_iter().map(|it| it.1).collect();
    assert_eq!(ran, names);
    assert_eq!(game.mistakes(), [""; 0]);
    game.load(parts).unwrap();
    game.stay(away(), 3);
    let ran: Vec<String> = game.ran().into_iter().map(|it| it.1).collect();
    assert_eq!(ran, names[first..]);
}

#[test]
fn the_words_answer_as_the_design_says() {
    let text = |it: &str| Ok(Kept::Text(it.to_string()));
    for (asked, wanted) in [
        ("object(\"Corridor lamp\").is_lit", Ok(Kept::Flag(true))),
        (
            "object(\"spot_light-a2b3\") == object(\"Corridor lamp\")",
            Ok(Kept::Flag(true)),
        ),
        ("me == level()", Ok(Kept::Flag(true))),
        ("who.is_player || who.is_creature", Ok(Kept::Flag(false))),
        (
            "object(\"Cellar door\").setting(\"swing_time\")",
            Ok(Kept::Hundredths(67)),
        ),
        (
            "object(\"Cellar door\").setting(\"locked\")",
            Ok(Kept::Flag(false)),
        ),
        ("object(\"Cellar door\").setting(\"model\")", text("a.glb")),
        ("get(\"nothing\", 4)", Ok(Kept::Whole(4))),
        ("1.005", Ok(Kept::Hundredths(101))),
        ("min(dice(1), 7)", Ok(Kept::Whole(1))),
        ("round(2.5)", Ok(Kept::Whole(3))),
        ("floor(-2.5) + abs(-4) + max(1, 2)", Ok(Kept::Whole(3))),
        ("object(\"Half way\").is_occupied", Ok(Kept::Flag(false))),
    ] {
        assert_eq!(answer(asked), wanted, "{asked}");
    }
    for (asked, reason) in [
        ("who.is_lit", "who is nobody here"),
        (
            "object(\"Corridor lamp\").is_open",
            "the spot_light \"Corridor lamp\" has no reading \"is_open\"",
        ),
        (
            "object(\"Corridor lamp\").setting(\"intensity\")",
            "is an ordinary float",
        ),
        ("20000000", "beyond 10,000,000"),
        ("9223372036854775807 + 1", "overflow"),
        ("dice(0)", "a die of 0 sides"),
        (
            "()",
            "only a number, yes or no, a text or an object can be kept",
        ),
        ("object(\"Lamp\")", "no object is called \"Lamp\""),
    ] {
        let said = answer(asked).unwrap_err();
        assert!(
            said.starts_with("levels/cellar.rhai line 2, \"f\": "),
            "{said}"
        );
        assert!(said.contains(reason), "{said}");
    }
}

#[test]
fn the_table_and_the_waiting_calls_have_an_end() {
    let said = |text: &str| {
        let mut game = started(text);
        game.step(away(), None);
        (game.mistakes().join("\n"), game.objects.waiting().len())
    };
    let (table, _) = said("for i in 0..300 { set(\"a\" + i.to_string(), i); }");
    assert!(
        table.contains("line 2, \"f\": ") && table.contains("holds 256 entries"),
        "{table}"
    );
    let (long, _) = said("let t = \"aaaaaaaaaa\"; for i in 0..5 { t += t; } set(\"a\", t);");
    assert!(long.contains("up to 200 letters"), "{long}");
    let (calls, count) = said("for i in 0..300 { after(i, \"f\"); }");
    assert!(calls.contains("256 calls are waiting already"), "{calls}");
    assert_eq!(count, 256);
    let (none, count) = said("after(3, \"g\"); after(1.5, \"h\"); cancel(\"g\");");
    assert_eq!((none.as_str(), count), ("", 1));
    let (past, _) = said("after(-1, \"g\");");
    assert!(past.contains("-1 is no length of time"), "{past}");
}

#[test]
fn a_function_nobody_wrote_or_two_people_wrote_does_not_run() {
    let on = r#", "on": [{"when": "started", "run": "a"}, {"when": "started", "run": "b"}, {"when": "started", "run": "c"}]"#;
    let mut game = game(
        on,
        &[LAMP],
        &[
            (SCRIPT, "fn a(me, who) {}\nfn c(me, who) { run(\"d\"); }"),
            (
                SHARED,
                "fn a(me, who) {}\nfn d(me, who) { object(\"Corridor lamp\").put_out(); }",
            ),
        ],
    );
    game.step(away(), None);
    let said = game.mistakes();
    assert_eq!(said.len(), 3, "{said:?}");
    assert_eq!(said[0], "\"a\" is in no script that it may use");
    assert_eq!(said[1], "\"b\" is in no script that it may use");
    assert!(
        said[2].starts_with("scripts/doors.rhai line 2, \"d\": "),
        "{}",
        said[2]
    );
    assert!(
        said[2].contains("a shared script cannot name an object"),
        "{}",
        said[2]
    );
}

#[test]
fn scripts_give_one_hash_everywhere_and_a_load_on_every_tick_changes_nothing() {
    let hall = r#"{"id": "trigger-hall", "kind": "trigger", "name": "Hall", "at": [0, 0, 0], "turn": [0, 30, 0], "set": {"who": "anyone"},
        "on": [{"when": "entered", "run": "come"}, {"when": "left", "run": "gone"}, {"when": "entered", "run": "first", "once": true}]}"#;
    let lamp = LAMP.replace(
        "\"at\"",
        r#""on": [{"when": "put_out", "run": "dark"}], "at""#,
    );
    let shared = "fn gone(me, who) {
        set(\"last\", who);
        if who.is_player { after(0.25, \"flip\"); }
        if get(\"visits\", 0) % 5 == 0 { cancel_all(\"flip\"); me.switch_off(); after(1, \"back\"); }
    }
    fn back(me, who) { me.switch_on(); set(\"wait\", get(\"wait\", 0.1) * 1.1 % 7); }";
    let own = "fn come(me, who) { set(\"visits\", get(\"visits\", 0) + 1); set(\"by\", who.is_creature); }
    fn first(me, who) { after(2, \"flip\"); say(\"Cold.\"); }
    fn flip(me, who) { object(\"Corridor lamp\").toggle(); set(\"rolled\", dice(6) + get(\"rolled\", 0)); }
    fn dark(me, who) { if get(\"rolled\", 0) > 20 { set(\"rolled\", 0); after(dice(3) / 2.0, \"flip\"); } }";
    let files = [(SCRIPT, own), (SHARED, shared)];
    let objects = [hall, lamp.as_str(), DOOR];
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
    assert_eq!(play(10_000, false), SAME_SCRIPTS);
}

#[test]
fn a_line_of_a_kind_runs_before_those_of_the_object_and_only_shared_functions() {
    let folder = std::env::temp_dir().join(format!("tickora-objects-{}", std::process::id()));
    let write = |file: &str, text: &str| {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "tickora.json",
        r#"{"format": "tickora-project 0", "name": "Mine"}"#,
    );
    write(
        "kinds/plate.kind.json",
        r#"{"format": "tickora-kind 0", "name": "plate", "from": "trigger", "set": {"size": [50, 50, 50]},
            "on": [{"when": "entered", "run": "click", "once": true}, {"when": "entered", "run": "own"}]}"#,
    );
    write(
        LEVEL,
        r#"{"format": "tickora-level 0", "objects": [{"id": "plate-a", "kind": "plate", "at": [0, 0, 0],
            "on": [{"when": "entered", "run": "last"}, {"when": "entered", "run": "click"}]}]}"#,
    );
    write(
        SCRIPT,
        "fn own(me, who) {}\nfn last(me, who) { set(\"a\", me); }",
    );
    write(SHARED, "fn click(me, who) {}");
    let (_, project) = tickora_project::ProjectFolder::open(&folder, Kinds::engine()).unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    let level = project.level(&path(LEVEL)).unwrap().clone();
    let scripts = Scripts::read(&project, &path(LEVEL));
    let mut game = Game::with_kinds(level, project.kinds().clone(), scripts);
    for place in [away(), there(), away(), there()] {
        game.step(place, None);
    }
    let ran = [(1, "click"), (1, "last"), (3, "last")];
    assert_eq!(game.ran(), ran.map(|(tick, name)| (tick, name.to_string())));
    assert_eq!(
        game.mistakes()[0],
        "\"own\" is in no script that it may use"
    );
    let found = check(&project, &path(LEVEL), Saving::Places).found;
    assert!(
        found
            .iter()
            .any(|it| it.reason.contains("a function of a kind goes in scripts/"))
    );
}

#[test]
fn calls_that_a_full_tick_put_off_count_as_waiting_calls() {
    let on = r#", "on": [{"when": "started", "run": "f"}]"#;
    let text = "fn f(me, who) {
        for turn in 0..3 { after(0, \"f\"); }
        let turns = 0;
        while turns < 1000 { turns += 1; }
    }";
    let mut game = game(on, &[], &[(SCRIPT, text)]);
    let mut most = 0;
    for _ in 0..200 {
        game.step(away(), None);
        most = most.max(game.objects.waiting().len() + game.objects.put_off().len());
    }
    assert_eq!(most, 256);
    let last = game.mistakes().pop().unwrap();
    assert!(last.contains("256 calls are waiting already"), "{last}");
}

#[test]
fn a_name_that_two_objects_share_is_refused_and_an_id_still_finds_each() {
    let twin = LAMP.replace("a2b3", "c4d5");
    let on = r#", "on": [{"when": "started", "run": "f"}]"#;
    let mistakes = |wanted: &str| {
        let text = format!("fn f(me, who) {{ object(\"{wanted}\").put_out(); }}");
        let mut game = game(on, &[LAMP, &twin], &[(SCRIPT, &text)]);
        game.step(away(), None);
        game.mistakes().join("\n")
    };
    let said = mistakes("Corridor lamp");
    assert!(
        said.contains("two objects are called \"Corridor lamp\""),
        "{said}"
    );
    assert_eq!(mistakes("spot_light-c4d5"), "");
}

#[test]
fn a_script_tells_the_code_of_the_game_and_the_code_starts_a_function() {
    let mut game = started("tell_game(\"weather\", 3); tell_game(\"weather\", \"rain\");");
    game.step(away(), None);
    let told = |what: Kept| ("weather".to_string(), what);
    let expected = [told(Kept::Whole(3)), told(Kept::Text("rain".to_string()))];
    assert_eq!(game.objects.told_to_the_game(), expected);
    game.step(away(), None);
    assert!(game.objects.told_to_the_game().is_empty());
    game.objects.run_next_tick("f");
    game.step(away(), None);
    assert_eq!(game.objects.told_to_the_game().len(), 2);
}

#[test]
fn a_script_gets_what_the_code_of_the_game_set() {
    let mut game = started("tell_game(\"heard\", get(\"hook\", 0));");
    let kept = game.objects.set_in_the_table("hook", Kept::Whole(48));
    assert_eq!(kept, Ok(()));
    game.step(away(), None);
    let heard = ("heard".to_string(), Kept::Whole(48));
    assert_eq!(game.objects.told_to_the_game(), [heard]);
}
