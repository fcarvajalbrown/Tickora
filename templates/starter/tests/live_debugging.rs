mod talk;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use starter_game::command::Command;
use starter_game::game::Window;
use talk::{Agent, Copy, a_copy_of_the_game};
use tickora_app::session::{self, Summary};
use tickora_core::debugging::{Mark, Order, Spot};
use tickora_core::path::AssetPath;
use tickora_editor::egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use tickora_editor::fields::Target;
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::panel::Panel;
use tickora_editor::picture::Screenless;
use tickora_editor::play::SESSION;
use tickora_project::{Author, Command as Edited, Edit, ObjectId};
use tickora_render::{AdapterChoice, GraphicsDevice, Image};

const SIZE: (u32, u32) = (1600, 1500);
const SEED: u64 = 5;
const LEVEL: &str = "levels/knocks.level.json";
const SCRIPT: &str = "levels/knocks.rhai";
const GRAPH: &str = "levels/knocks.graph.json";
const FRAME_SECONDS: f64 = 0.025;
const TEXT: &str = r#"fn begin(me, who) {
    set("knocks", 0);
    after(0.5, "knock");
}

fn knock(me, who) {
    let count = get("knocks", 0) + 1;
    set("knocks", louder(count));
    object("Lamp").toggle();
    after(0.5, "knock");
}

fn louder(count) {
    count * 2
}
"#;
const DRAWN: &str = r#"{"format": "tickora-graph 0", "functions": {"drawn": {"boxes": {
    "set-aaaa": {"set": "drawn", "to": true},
    "wait-bbbb": {"wait": 0.5}
}, "wires": {"start": "set-aaaa", "set-aaaa": "wait-bbbb"}}}}"#;
const LEVEL_TEXT: &str = r#"{"format": "tickora-level 0",
    "on": [{"when": "started", "run": "begin"}, {"when": "started", "run": "drawn"}],
    "objects": [
    {"id": "mesh-a", "kind": "mesh", "at": [100, 100, 0], "set": {"mesh": "meshes/floor.glb"}},
    {"id": "start-a", "kind": "start", "at": [100, 100, 0]},
    {"id": "point_light-a", "kind": "point_light", "name": "Lamp", "at": [150, 150, 220]}]}"#;

struct Maker {
    editor: Screenless,
    game: Copy,
}

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn a_game_with_knocks(name: &str) -> Copy {
    let game = a_copy_of_the_game(name);
    for (file, text) in [(LEVEL, LEVEL_TEXT), (SCRIPT, TEXT), (GRAPH, DRAWN)] {
        std::fs::write(game.0.join(file), text).unwrap();
    }
    game
}

impl Maker {
    fn new(name: &str) -> Maker {
        let game = a_game_with_knocks(name);
        let editor = Maker::open(&game.0);
        Maker { editor, game }
    }

    fn open(folder: &Path) -> Screenless {
        let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut project = OpenProject::open(folder).unwrap();
        project.show_level(&path(LEVEL)).unwrap();
        let game = LinkedGame::new::<Window>(folder);
        let mut editor = Screenless::new(&graphics, LayoutFile::none(), None, SIZE)
            .unwrap()
            .remembering_the_levels_of(project)
            .with_game(Some(game));
        editor.set_frame_seconds(FRAME_SECONDS);
        editor.frame(Vec::new());
        editor
    }

    fn frames(&mut self, count: u32) {
        for _ in 0..count {
            self.editor.frame(Vec::new());
        }
    }

    fn play(&mut self) {
        self.editor.app_mut().play_from(SEED).unwrap();
        self.frames(1);
    }

    fn ticks(&self) -> u64 {
        self.editor.app().play().unwrap().ticks()
    }

    fn stands(&self) -> bool {
        self.editor.app().play().unwrap().stands()
    }

    fn line(&self) -> Option<usize> {
        let mark = self.editor.app().play().unwrap().stands_at()?;
        assert_eq!(mark.file, SCRIPT);
        match mark.spot {
            Spot::Line(line) => Some(line),
            Spot::Box { .. } => None,
        }
    }

    fn until_it_stands(&mut self) {
        for _ in 0..200 {
            self.frames(1);
            if self.stands() {
                self.frames(2);
                return;
            }
        }
        panic!("the game did not stop");
    }

    fn shows(&self, words: &str) -> bool {
        let mut texts = self.editor.texts().into_iter();
        texts.any(|text| text.text.contains(words))
    }

    fn place(&self, words: &str) -> Pos2 {
        let texts = self.editor.texts();
        let text = texts.iter().rev().find(|text| text.text == words);
        text.expect(words).place.center()
    }

    fn click(&mut self, at: Pos2) {
        self.editor.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.editor.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.frames(2);
    }

    fn press(&mut self, words: &str) {
        self.click(self.place(words));
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.editor.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
    }

    fn click_the_line(&mut self, line: usize) {
        self.editor.app_mut().open(Panel::Script);
        self.frames(2);
        let number = self.place(&line.to_string());
        self.click(number - vec2(8.0, 0.0));
    }

    fn marks(&self) -> Vec<Mark> {
        let marks = self.editor.app().stops().marks();
        marks.map(|(mark, _)| mark.clone()).collect()
    }

    fn keep(&self, name: &str) {
        let image: Image = self.editor.picture().unwrap();
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("debugger-pictures");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("{name}.png"));
        std::fs::write(file, image.to_png().unwrap()).unwrap();
    }

    fn stop(&mut self) -> Summary {
        let folder = self.editor.app().play().unwrap().folder().to_path_buf();
        self.press_stop();
        session::load::<Command>(&folder.join(SESSION)).unwrap().1
    }

    fn press_stop(&mut self) {
        self.key(Key::Escape);
        assert!(self.editor.app().play().is_none());
    }
}

#[test]
fn a_maker_clicks_a_line_and_the_game_stands_there_and_goes_on_as_he_says() {
    let mut maker = Maker::new("debug-lines");
    maker.click_the_line(7);
    assert_eq!(maker.marks(), [Mark::line(SCRIPT, 7)]);
    maker.play();
    maker.until_it_stands();
    assert_eq!(maker.line(), Some(7));
    let ticks = maker.ticks();
    maker.frames(30);
    assert_eq!(maker.ticks(), ticks);
    for words in [
        "Stands at levels/knocks.rhai, line 7",
        "a wait or another call",
        "knocks",
    ] {
        assert!(maker.shows(words), "{words}");
    }
    maker.keep("stands-at-a-line");
    maker.press("Next Line");
    assert_eq!(maker.line(), Some(8));
    maker.press("Next Line");
    assert_eq!(maker.line(), Some(14));
    assert!(maker.shows("called by") && maker.shows("knock: levels/knocks.rhai, line 8"));
    maker.keep("inside-another-function");
    maker.press("Line Before");
    assert_eq!(maker.line(), Some(8));
    maker.press("Next Tick");
    maker.until_it_stands();
    assert_eq!((maker.line(), maker.ticks()), (None, ticks + 1));
    maker.press("Go On");
    maker.until_it_stands();
    assert_eq!(maker.line(), Some(7));
    assert!(maker.ticks() >= ticks + 29);
    maker.click_the_line(7);
    assert_eq!(maker.marks(), []);
    maker.press("Go On");
    maker.frames(60);
    assert!(!maker.stands());
}

#[test]
fn a_maker_steps_over_a_function_that_a_line_calls() {
    let mut maker = Maker::new("debug-over");
    maker.click_the_line(8);
    maker.play();
    maker.until_it_stands();
    assert_eq!(maker.line(), Some(8));
    maker.press("Step Over");
    assert_eq!(maker.line(), Some(9));
    maker.press("Line Before");
    assert_eq!(maker.line(), Some(14));
    maker.press("Step Over");
    assert_eq!(maker.line(), Some(9));
}

#[test]
fn a_stopped_game_ends_with_play_with_another_level_and_with_the_editor() {
    let mut maker = Maker::new("debug-ends");
    maker.click_the_line(2);
    maker.play();
    maker.until_it_stands();
    maker.press_stop();

    maker.play();
    maker.until_it_stands();
    let mut app = maker.editor.app_mut().project_mut().unwrap();
    app.show_level(&path("levels/cellar.level.json")).unwrap();
    maker.frames(5);
    assert!(maker.stands());
    maker.press("Go On");
    maker.frames(5);
    assert!(!maker.stands());
    app = maker.editor.app_mut().project_mut().unwrap();
    app.show_level(&path(LEVEL)).unwrap();
    maker.press_stop();

    maker.play();
    maker.until_it_stands();
    let session = maker.editor.app().play().unwrap().folder().join(SESSION);
    maker.editor.ask_to_close();
    maker.frames(3);
    let Maker { editor, game } = maker;
    drop(editor);
    assert!(session::load::<Command>(&session).is_ok());

    let editor = Maker::open(&game.0);
    let maker = Maker { editor, game };
    assert_eq!(maker.marks(), [Mark::line(SCRIPT, 2)]);
}

#[test]
fn values_are_seen_and_changed_while_the_game_plays_by_the_recorded_road() {
    let mut maker = Maker::new("debug-values");
    maker.editor.app_mut().open(Panel::Debugger);
    let lamp = Target::Object(ObjectId::new("point_light-a").unwrap());
    maker.editor.app_mut().select(Some(lamp));
    maker.play();
    maker.frames(30);
    for words in ["What Ran", "knocks", "is_lit", "begin", "drawn", "Lamp"] {
        assert!(maker.shows(words), "{words}");
    }
    maker.keep("what-runs-and-values");
    let play = maker.editor.app_mut();
    let play = play.play_mut().unwrap();
    play.follow_order(Order::Stand);
    play.say("value knocks 100").unwrap();
    play.follow_order(Order::NextTick);
    maker.until_it_stands();
    let values = |maker: &mut Maker| {
        let play = maker.editor.app_mut().play_mut().unwrap();
        play.values(Some("point_light-a")).unwrap()
    };
    let known = values(&mut maker);
    assert!(
        known
            .kept
            .contains(&("knocks".to_string(), "100".to_string()))
    );
    assert!(known.readings.iter().any(|(name, _)| name == "is_lit"));
    assert!(maker.shows("knocks = 100"));
    let folder = maker.editor.app().play().unwrap().folder().to_path_buf();
    let saved = maker.stop();
    let (log, _) = session::load::<Command>(&folder.join(SESSION)).unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(saved.changed, None);
}

#[test]
fn a_game_that_stood_has_the_recorded_hashes_of_one_that_did_not() {
    let mut maker = Maker::new("debug-hashes");
    let mut ends = Vec::new();
    for marked in [false, true] {
        if marked {
            maker.click_the_line(8);
        }
        maker.play();
        while maker.ticks() < 100 {
            let at = maker.ticks();
            let play = maker.editor.app_mut().play_mut().unwrap();
            if play.stands() {
                play.follow_order(Order::GoOn);
            }
            if at >= 97 && !marked {
                break;
            }
            maker.frames(1);
        }
        let ticks = maker.ticks();
        let folder = maker.editor.app().play().unwrap().folder().to_path_buf();
        let saved = maker.stop();
        assert!(saved.ticks >= ticks);
        let (log, _) = session::load::<Command>(&folder.join(SESSION)).unwrap();
        let place = tickora_app::Place {
            project: Some(&folder),
            start: Some("knocks"),
        };
        let fresh = starter_game::cellar::Cellar::at(SEED, place).unwrap();
        let again = session::replay(fresh, &log, SEED, saved.ticks);
        assert_eq!(again.replay_hash().hash, saved.replay_hash);
        ends.push(saved.ticks);
    }
    assert!(ends.iter().all(|ticks| *ticks >= 97));
}

#[test]
fn marks_follow_their_lines_and_boxes_are_marked_by_name() {
    let mut maker = Maker::new("debug-moves");
    maker.click_the_line(9);
    let longer = format!("fn first(me, who) {{\n    say(\"a\");\n}}\n\n{TEXT}");
    let edit = vec![Edited::new(&path(SCRIPT), Edit::Script(Some(longer)))];
    let project = maker.editor.app_mut().project_mut().unwrap();
    project.run(Author::Person, "longer", edit).unwrap();
    maker.frames(2);
    assert_eq!(maker.marks(), [Mark::line(SCRIPT, 13)]);
    maker.click_the_line(13);
    maker.editor.app_mut().open(Panel::Debugger);
    maker.frames(2);
    for words in ["Mark a Box of a Graph", GRAPH, "drawn", "set-aaaa"] {
        maker.press(words);
    }
    assert_eq!(maker.marks(), [Mark::of_a_box(GRAPH, "drawn", "set-aaaa")]);
    maker.play();
    maker.until_it_stands();
    assert!(maker.shows("drawn, box set-aaaa"));
    maker.keep("stands-at-a-box");
    maker.press("Next Line");
    assert!(maker.shows("drawn, box wait-bbbb"));
}

#[test]
fn a_stop_at_a_box_opens_its_graph_and_shows_where_the_game_stands() {
    let mut maker = Maker::new("debug-graph");
    maker.editor.app_mut().open(Panel::Debugger);
    maker.frames(2);
    for words in ["Mark a Box of a Graph", GRAPH, "drawn", "set-aaaa"] {
        maker.press(words);
    }
    assert!(!maker.editor.app().is_open(Panel::Graph));
    maker.play();
    maker.until_it_stands();
    maker.frames(4);
    assert!(maker.editor.app().is_open(Panel::Graph));
    assert_eq!(maker.editor.app().graph().shown(), Some("drawn"));
    let here = |maker: &Maker| maker.place("The game stands here");
    let first = here(&maker);
    maker.keep("stands-at-a-box-of-the-graph");
    maker.press("Next Line");
    assert_ne!(here(&maker), first);
    maker.press_stop();
    maker.frames(2);
    assert!(!maker.shows("The game stands here"));
}

fn while_asked(maker: &mut Maker, agent: &mut Agent, arguments: Value) -> Value {
    std::thread::scope(|scope| {
        let asking = scope.spawn(|| agent.call("tickora_debug", arguments));
        while !asking.is_finished() {
            maker.frames(1);
        }
        asking.join().unwrap()
    })
}

#[test]
fn an_agent_marks_a_line_steps_reads_and_changes_values_through_its_tools() {
    let mut maker = Maker::new("debug-agent");
    maker.editor.app_mut().link_agents();
    maker.frames(2);
    let mut agent = Agent::start(&maker.game.0);
    std::thread::scope(|scope| {
        let opening = scope.spawn(|| agent.call("tickora_open_project", json!({})));
        while !opening.is_finished() {
            maker.editor.frame(Vec::new());
        }
        opening.join().unwrap();
    });
    let mark = json!({ "do": "mark", "file": SCRIPT, "line": 7 });
    let told = while_asked(&mut maker, &mut agent, mark);
    assert_eq!(told["playing"], false);
    assert_eq!(told["marks"][0]["line"], 7);
    maker.play();
    maker.until_it_stands();
    let told = while_asked(&mut maker, &mut agent, json!({ "object": "point_light-a" }));
    assert_eq!(
        (&told["stands"], &told["now"]["line"]),
        (&json!(true), &json!(7))
    );
    assert_eq!(told["now"]["function"], "knock");
    assert_eq!(told["values"]["readings"]["is_lit"], "no");
    let next = json!({ "do": "next_line" });
    while_asked(&mut maker, &mut agent, next.clone());
    let told = while_asked(&mut maker, &mut agent, next);
    assert_eq!(told["now"]["line"], 14);
    assert_eq!(told["now"]["locals"]["count"], "1");
    assert_eq!(told["now"]["called_by"][0]["line"], 8);
    let far = json!({ "do": "say", "say": "value knocks 40" });
    while_asked(&mut maker, &mut agent, far);
    let told = while_asked(&mut maker, &mut agent, json!({ "do": "next_tick" }));
    assert_eq!(told["stands"], true);
    assert_eq!(told["values"]["kept"]["knocks"], "40");
    let take = json!({ "do": "take_away", "file": SCRIPT, "line": 7 });
    while_asked(&mut maker, &mut agent, take);
    let told = while_asked(&mut maker, &mut agent, json!({ "do": "go_on" }));
    assert_eq!(
        (&told["stands"], &told["marks"]),
        (&json!(false), &json!([]))
    );
    let ran = told["ran"].as_array().unwrap();
    assert!(ran.iter().any(|row| row["function"] == "knock"));
}

struct Alone {
    agent: Agent,
    _game: Copy,
}

impl Alone {
    fn new(name: &str) -> Alone {
        let game = a_game_with_knocks(name);
        let agent = Agent::start(&game.0);
        let mut alone = Alone { agent, _game: game };
        alone.begins_again();
        alone
    }

    fn begins_again(&mut self) {
        let start = json!({ "seed": SEED, "start": "knocks" });
        self.agent.call("tickora_reset", start);
    }

    fn steps(&mut self, ticks: u64) -> Value {
        self.agent.call("tickora_step", json!({ "ticks": ticks }))
    }

    fn debug(&mut self, order: &str, mut more: Value) -> Value {
        more["game"] = json!("alone");
        more["do"] = json!(order);
        self.agent.call("tickora_debug", more)
    }

    fn goes(&mut self, order: &str) -> Value {
        self.debug(order, json!({}))["now"]["line"].clone()
    }
}

#[test]
fn a_mark_ends_the_steps_of_an_agent_that_plays_alone_and_changes_no_hash() {
    let mut alone = Alone::new("debug-alone");
    let unmarked = alone.steps(100);
    assert!(unmarked.get("stands_at").is_none(), "{unmarked}");

    alone.begins_again();
    let told = alone.debug("mark", json!({ "file": SCRIPT, "line": 6 }));
    assert_eq!(told["marks"][0]["line"], 7);
    let stopped = alone.steps(100);
    let first = stopped["tick"].as_u64().unwrap();
    assert!(first < 60, "{stopped}");
    assert_eq!(stopped["stands_at"]["line"], 7);
    assert_eq!(stopped["stands_at"]["function"], "knock");
    assert_eq!(alone.goes("next_line"), 8);
    assert_eq!(alone.goes("step_into"), 14);
    assert_eq!(alone.goes("line_before"), 8);
    assert_eq!(alone.goes("step_over"), 9);
    let told = alone.debug("look", json!({ "object": "point_light-a" }));
    assert_eq!(told["values"]["kept"]["knocks"], "2");
    assert_eq!(told["values"]["readings"]["is_lit"], "no");
    let told = alone.debug("look", json!({ "rows": 500 }));
    let ran = told["ran"].as_array().unwrap();
    assert!(ran.iter().any(|row| row["function"] == "knock"), "{told}");

    let take = json!({ "file": SCRIPT, "line": 7 });
    assert_eq!(alone.debug("take_away", take)["marks"], json!([]));
    assert_eq!(alone.goes("step_over"), 10);
    let told = alone.debug("step_over", json!({}));
    assert_eq!(
        (&told["stands"], &told["on_its_way"]),
        (&json!(false), &json!(true))
    );
    let again = alone.steps(100 - first);
    let second = again["tick"].as_u64().unwrap();
    assert!(first < second && second < 100, "{again}");
    assert_eq!(again["stands_at"]["line"], 7);
    let ended = alone.steps(100 - second);
    assert_eq!(ended, unmarked);
}

#[test]
fn an_agent_that_plays_alone_stops_at_a_box_and_again_after_a_reset() {
    let mut alone = Alone::new("debug-alone-box");
    let mark = json!({ "file": GRAPH, "function": "drawn", "box": "set-aaaa" });
    alone.debug("mark", mark);
    for _ in 0..2 {
        alone.begins_again();
        let stopped = alone.steps(30);
        assert_eq!(stopped["stands_at"]["box"], "set-aaaa", "{stopped}");
        let told = alone.debug("step_over", json!({}));
        assert_eq!(told["now"]["box"], "wait-bbbb");
    }
}
