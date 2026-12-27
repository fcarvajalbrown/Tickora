use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use starter_game::added;
use starter_game::game::Window;
use starter_game::level::home;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::path::AssetPath;
use tickora_editor::egui::{Event, Modifiers, PointerButton};
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_physics::{Channel, Placement, QueryParams, Shape};
use tickora_render::{AdapterChoice, GraphicsDevice};

const SERVER: &str = env!("CARGO_BIN_EXE_starter-game-mcp");
const SIZE: (u32, u32) = (960, 540);
const EDITOR: &str = env!("CARGO_BIN_EXE_starter-game-editor");
const NEVER_DONE: u64 = 1_000_000;
const PATIENCE: Duration = Duration::from_secs(120);
const NOT_COPIED: [&str; 3] = ["target", "work", ".git"];
const EMPTY_ROOM: &str = "levels/empty_room.level.json";
const COAL_STORE: &str = "levels/coal_store.level.json";
const CELLAR: &str = "levels/cellar.level.json";
const EVERY_OBJECT: u32 = 1_000;
const FUSE: &str = "items/spare_fuse.item.json";
const ROOM: &str = "levels/small_room.level.json";
const FEAR: &str = "meters/dread.meter.json";

struct Copy(PathBuf);

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_all(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let (name, path) = (entry.file_name(), entry.path());
        if NOT_COPIED.iter().any(|skipped| name == *skipped) {
            continue;
        }
        if path.is_dir() {
            copy_all(&path, &to.join(name));
        } else {
            fs::copy(&path, to.join(name)).unwrap();
        }
    }
}

struct Agent {
    server: Child,
    asks: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl Agent {
    fn start(folder: &Path) -> Agent {
        let mut server = Command::new(SERVER)
            .current_dir(folder)
            .env("CARGO_MANIFEST_DIR", folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let asks = server.stdin.take().unwrap();
        let answers = BufReader::new(server.stdout.take().unwrap());
        Agent {
            server,
            asks,
            answers,
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let meta = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let params = json!({ "name": tool, "arguments": arguments, "_meta": meta });
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params });
        writeln!(self.asks, "{line}").unwrap();
        self.asks.flush().unwrap();
        let mut answer = String::new();
        self.answers.read_line(&mut answer).unwrap();
        let answer: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["result"]["isError"], false, "{tool}: {answer}");
        answer["result"]["structuredContent"].clone()
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

struct Both {
    editor: Screenless,
    agent: Agent,
}

impl Both {
    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let (editor, agent) = (&mut self.editor, &mut self.agent);
        std::thread::scope(|scope| {
            let asking = scope.spawn(|| agent.call(tool, arguments));
            let began = Instant::now();
            while !asking.is_finished() {
                assert!(began.elapsed() < PATIENCE, "{tool} hangs");
                editor.frame(Vec::new());
                std::thread::sleep(Duration::from_millis(1));
            }
            asking.join().unwrap()
        })
    }

    fn person_presses(&mut self, words: &str) {
        for _ in 0..3 {
            self.editor.frame(Vec::new());
        }
        let texts = self.editor.texts();
        let button = texts.iter().rev().find(|text| text.text == words);
        let at = button.unwrap().place.center();
        self.editor.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.editor.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
}

#[test]
fn an_agent_adds_an_item_and_a_meter_and_plays_them_in_the_editor() {
    let game = a_copy_of_the_game("agent");
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut project = OpenProject::open(&game.0).unwrap();
    project.show_level(&AssetPath::new(ROOM).unwrap()).unwrap();
    let linked = LinkedGame::new::<Window>(&game.0).adding(added::to_the_level);
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), SIZE)
        .unwrap()
        .with_game(Some(linked));
    editor.frame(Vec::new());
    editor.app_mut().link_agents();
    let agent = Agent::start(&game.0);
    let mut both = Both { editor, agent };

    let opened = both.call("tickora_open_project", json!({}));
    assert_eq!(opened["editor"]["linked"], true, "{opened}");
    let fuse = json!({ "label": "spare fuse", "model": "meshes/flask.glb" });
    let set = json!({ "name": "spare_fuse", "set": fuse });
    let made = both.call("tickora_set_item", set);
    assert_eq!(made["warnings"], json!([]));
    let dread = json!({ "label": "Dread", "moves": [{ "while": "always", "by": 1 }] });
    let set = json!({ "name": "dread", "set": dread });
    both.call("tickora_set_meter", set);
    let place = json!({
        "level": ROOM, "kind": "item", "at": [150, 400, 5], "set": { "item": "spare_fuse" },
    });
    let placed = both.call("tickora_place_object", place);
    let id = placed["object"]["id"].as_str().unwrap().to_string();

    let playing = both.call("tickora_play", json!({ "do": "start" }));
    assert_eq!(playing["playing"], true);
    for _ in 0..30 {
        both.editor.frame(Vec::new());
    }
    let ended = both.call("tickora_play", json!({ "do": "stop" }));
    assert!(ended["ticks"].as_u64().unwrap() > 0, "{ended}");
    assert_eq!(ended["broke"], Value::Null);
    let kept = game.0.join(ended["kept"].as_str().unwrap());
    assert!(kept.join(FUSE).is_file() && kept.join(FEAR).is_file());
    assert_eq!(ended["level"], ROOM);
    assert!(fs::read_to_string(kept.join(ROOM)).unwrap().contains(&id));
    assert!(!game.0.join(FUSE).exists(), "nothing was saved yet");

    both.call("tickora_save_project", json!({}));
    assert!(game.0.join(FUSE).is_file());
    let mut delete = json!({ "file": FUSE, "wait_seconds": 0 });
    let asked = both.call("tickora_delete_file", delete.clone());
    assert_eq!(asked["answer"], "waiting");
    both.person_presses("Delete");
    delete["question"] = asked["question"].clone();
    let told = both.call("tickora_delete_file", delete);
    assert_eq!(told["answer"], "yes");
    both.call("tickora_save_project", json!({}));
    assert!(!game.0.join(FUSE).exists());
}

fn a_copy_of_the_game(name: &str) -> Copy {
    let name = format!("starter-game-{name}-{}", std::process::id());
    let game = Copy(std::env::temp_dir().join(name));
    copy_all(&home(), &game.0);
    game
}

fn makes_a_second_level_and_joins_it(call: &mut dyn FnMut(&str, Value) -> Value) {
    call("tickora_open_project", json!({}));
    let made = call("tickora_new_level", json!({ "name": "Coal store" }));
    assert_eq!(made["level"], COAL_STORE);
    let room = call(
        "tickora_list_objects",
        json!({ "level": EMPTY_ROOM, "limit": 1_000 }),
    );
    let ids: Vec<&Value> = room["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|object| object["kind"] != "start")
        .map(|object| &object["id"])
        .collect();
    let copied = call(
        "tickora_copy_objects",
        json!({ "level": EMPTY_ROOM, "ids": ids, "to": COAL_STORE }),
    );
    assert_eq!(copied["objects"].as_array().unwrap().len(), ids.len());
    for place in [
        json!({ "level": COAL_STORE, "kind": "start", "at": [650, 650, 0] }),
        json!({ "level": COAL_STORE, "kind": "arrival", "name": "By the coal", "at": [600, 300, 0] }),
        json!({
            "level": EMPTY_ROOM, "kind": "exit", "at": [350, 400, 100],
            "set": { "leave_by": "walking_in", "leads_to": COAL_STORE, "arrives_at": "By the coal" },
        }),
    ] {
        call("tickora_place_object", place);
    }
    let flask = json!({
        "level": COAL_STORE, "kind": "mesh", "at": [400, 200, 90],
        "set": { "mesh": "meshes/flask.glb" },
    });
    let flask = call("tickora_place_object", flask)["object"]["id"].clone();
    let drop = json!({ "level": COAL_STORE, "id": flask, "drop_to_floor": true });
    let dropped = call("tickora_set_object", drop);
    let height = dropped["object"]["at"][2].as_f64().unwrap();
    assert!((-1.0..=20.0).contains(&height), "{dropped}");
    for level in [EMPTY_ROOM, COAL_STORE] {
        let listed = call(
            "tickora_list_objects",
            json!({ "level": level, "kind": "exit" }),
        );
        assert_eq!(listed["warnings"], json!([]));
        let checked = call("tickora_check", json!({ "level": level }));
        assert_eq!(checked["mistakes"], json!([]));
    }
    let saved = call("tickora_save_project", json!({}));
    assert_eq!(saved["written"], json!([COAL_STORE, EMPTY_ROOM]));
}

fn walks_from_one_level_to_the_other(call: &mut dyn FnMut(&str, Value) -> Value) {
    let place = |call: &mut dyn FnMut(&str, Value) -> Value| {
        let player = call("tickora_get_entity", json!({ "index": 0, "generation": 0 }));
        let parts = player["components"].as_array().unwrap().iter();
        let mut parts = parts.filter(|part| part["name"] == "location");
        let fields = parts.next().unwrap()["fields"].clone();
        ["x", "y"].map(|axis| fields[axis].as_f64().unwrap().round())
    };
    let exits = |call: &mut dyn FnMut(&str, Value) -> Value| {
        let found = call("tickora_query", json!({ "components": ["exit"] }));
        found["total"].as_u64().unwrap()
    };
    call("tickora_reset", json!({ "seed": 1, "start": "empty_room" }));
    assert_eq!((place(call), exits(call)), ([150.0, 400.0], 1));
    let walk = json!([{ "type": "move", "forward": 1, "right": 0 }]);
    call("tickora_step", json!({ "ticks": 20, "inputs": walk }));
    assert_eq!(exits(call), 1);
    let stand = json!([{ "type": "move", "forward": 0, "right": 0 }]);
    call("tickora_step", json!({ "ticks": 40 }));
    call("tickora_step", json!({ "ticks": 1, "inputs": stand }));
    assert_eq!(exits(call), 0, "still in the first level");
    let [x, y] = place(call);
    assert!(x >= 600.0 && y == 300.0, "{x} {y}");
}

fn takes_a_level_back_after_the_walk(call: &mut dyn FnMut(&str, Value) -> Value, game: &Path) {
    let made = call(
        "tickora_new_level",
        json!({ "name": "Trial", "copy_of": COAL_STORE }),
    );
    let trial = made["level"].as_str().unwrap();
    call("tickora_save_project", json!({}));
    let start = json!({ "seed": 1, "start": "trial" });
    call("tickora_reset", start);
    let walk = json!([{ "type": "move", "forward": 1, "right": 0 }]);
    call("tickora_step", json!({ "ticks": 20, "inputs": walk }));
    call("tickora_undo", json!({}));
    call(
        "tickora_set_level",
        json!({ "level": COAL_STORE, "name": "Coal cellar" }),
    );
    let saved = call("tickora_save_project", json!({}));
    assert_eq!(saved["written"], json!([COAL_STORE, trial]));
    assert!(!game.join(trial).exists() && game.join(COAL_STORE).exists());
    call("tickora_reset", json!({ "seed": 1, "start": "coal_store" }));
}

#[test]
fn an_agent_alone_makes_a_second_level_and_walks_into_it() {
    let game = a_copy_of_the_game("two-levels");
    let mut agent = Agent::start(&game.0);
    let mut call = |tool: &str, arguments: Value| agent.call(tool, arguments);
    makes_a_second_level_and_joins_it(&mut call);
    walks_from_one_level_to_the_other(&mut call);
    takes_a_level_back_after_the_walk(&mut call, &game.0);
}

#[test]
fn with_the_editor_open_the_second_level_is_joined_walked_and_played_in_a_window() {
    let game = a_copy_of_the_game("two-levels-linked");
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let project = OpenProject::open(&game.0).unwrap();
    let shown = project.file().to_string();
    let linked = LinkedGame::new::<Window>(&game.0)
        .adding(added::to_the_level)
        .with_program(Path::new(EDITOR));
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), SIZE)
        .unwrap()
        .with_game(Some(linked))
        .with_play_apart(NEVER_DONE);
    editor.frame(Vec::new());
    editor.app_mut().link_agents();
    let agent = Agent::start(&game.0);
    let mut both = Both { editor, agent };
    let mut call = |tool: &str, arguments: Value| both.call(tool, arguments);
    makes_a_second_level_and_joins_it(&mut call);
    walks_from_one_level_to_the_other(&mut call);
    takes_a_level_back_after_the_walk(&mut call, &game.0);

    let mut play = json!({ "do": "start", "in": "window", "level": COAL_STORE, "wait_seconds": 0 });
    let asked = both.call("tickora_play", play.clone());
    assert_eq!(
        (&asked["answer"], &asked["playing"]),
        (&json!("waiting"), &json!(false))
    );
    both.person_presses("Play");
    play["question"] = asked["question"].clone();
    let playing = both.call("tickora_play", play);
    assert_eq!(
        (&playing["answer"], &playing["in"]),
        (&json!("yes"), &json!("window"))
    );
    assert_eq!(playing["level"], COAL_STORE);
    let still = both.editor.app_mut().project_mut().unwrap();
    assert_eq!(still.file().as_str(), shown);
    let ended = both.call("tickora_play", json!({ "do": "stop" }));
    assert_eq!(
        (&ended["playing"], &ended["broke"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(ended["level"], COAL_STORE);
}

fn standing(call: &mut dyn FnMut(&str, Value) -> Value, place: &str, y: f64) -> Vec<Value> {
    let asked = json!({ "level": CELLAR, "folder": place, "limit": EVERY_OBJECT });
    let listed = call("tickora_list_objects", asked);
    let objects = listed["objects"].as_array().unwrap().iter();
    let row = objects.filter(|object| object["kind"] == "mesh" && object["at"][1] == y);
    row.map(|object| object["id"].clone()).collect()
}

fn widens_the_oil_room_and_gives_its_passage_a_door(
    call: &mut dyn FnMut(&str, Value) -> Value,
) -> Vec<Value> {
    call("tickora_open_project", json!({}));
    let far_wall = standing(call, "Oil room/Walls", 3000.0);
    let row = [
        standing(call, "Oil room/Floor", 2900.0),
        standing(call, "Oil room/Walls", 2900.0),
        standing(call, "Ceilings/Oil room", 2900.0),
    ]
    .concat();
    let asked = json!({ "level": CELLAR, "folder": "Doorway" });
    let doorway = call("tickora_list_objects", asked);
    let doorway = doorway["objects"].as_array().unwrap().iter();
    let door: Vec<Value> = doorway
        .filter(|object| object["folder"] == "Doorway")
        .map(|object| object["id"].clone())
        .collect();
    assert_eq!(door.len(), 2);
    assert_eq!((far_wall.len(), row.len()), (4, 10));
    [
        (
            "tickora_set_object",
            json!({ "level": CELLAR, "ids": far_wall, "move_by": [0, 200, 0] }),
        ),
        (
            "tickora_copy_objects",
            json!({ "level": CELLAR, "ids": row, "move_by": [0, 200, 0] }),
        ),
        (
            "tickora_copy_objects",
            json!({
                "level": CELLAR, "ids": door, "move_by": [1000, 1800, 0], "folder": "Oil room",
            }),
        ),
    ]
    .map(|(tool, arguments)| call(tool, arguments))
    .to_vec()
}

#[test]
fn an_agent_widens_a_room_and_gives_it_a_door_in_three_changes() {
    let game = a_copy_of_the_game("wider-room");
    let before = fs::read_to_string(game.0.join(CELLAR)).unwrap();
    let mut agent = Agent::start(&game.0);
    let mut call = |tool: &str, arguments: Value| agent.call(tool, arguments);
    let steps = widens_the_oil_room_and_gives_its_passage_a_door(&mut call);
    let names: Vec<&Value> = steps.iter().map(|told| &told["step"]).collect();
    assert_eq!(
        names,
        ["Move 4 objects", "Copy 10 objects", "Copy 2 objects"]
    );
    assert_eq!(steps[2]["mistakes"], json!([]));
    call("tickora_save_project", json!({}));

    call("tickora_reset", json!({ "seed": 1, "start": "cellar" }));
    let doors = call("tickora_query", json!({ "components": ["placed_door"] }));
    assert_eq!(doors["total"], 2);
    let level = fs::read(game.0.join(CELLAR)).unwrap();
    let kinds = tickora_project::Kinds::engine();
    let level = tickora_project::Level::read(&kinds, &level).unwrap();
    let plan = starter_game::level::Plan::of(level, kinds, None).unwrap();
    let physics = plan.solids.as_ref().unwrap().physics();
    let looks = QueryParams::on(Channel::Characters);
    let meets = |from: [i32; 3], to: [i32; 3]| {
        let [from, to] = [from, to]
            .map(|[x, y, z]| Location::new(Fx::from_int(x), Fx::from_int(y), Fx::from_int(z)));
        let ball = Shape::Sphere {
            radius: Fx::from_int(5),
        };
        let met = physics.sweep(&ball, Placement::at(from), to, &looks);
        met.unwrap().is_some()
    };
    for x in [1900, 2100, 2300, 2500] {
        assert!(meets([x, 3100, 100], [x, 3100, -50]), "no floor at {x}");
        assert!(!meets([x, 2950, 100], [x, 3150, 100]), "a wall at {x}");
        assert!(meets([x, 3150, 100], [x, 3250, 100]), "no wall at {x}");
    }

    for _ in 0..3 {
        call("tickora_undo", json!({}));
    }
    call("tickora_save_project", json!({}));
    assert_eq!(fs::read_to_string(game.0.join(CELLAR)).unwrap(), before);
}
