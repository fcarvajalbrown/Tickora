mod talk;

use std::fs;

use serde_json::{Value, json};
use talk::{Agent, a_copy_of_the_game};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{Channel, Placement, QueryParams, Shape};

const CELLAR: &str = "levels/cellar.level.json";
const EVERY_OBJECT: u32 = 1_000;

fn standing(call: &mut dyn FnMut(&str, Value) -> Value, place: &str, y: f64) -> Vec<Value> {
    let asked = json!({ "level": CELLAR, "folder": place, "limit": EVERY_OBJECT });
    let listed = call("tickora_list_objects", asked);
    let objects = listed["objects"].as_array().unwrap().iter();
    let row = objects.filter(|object| object["kind"] == "mesh" && object["at"][1] == y);
    row.map(|object| object["id"].clone()).collect()
}

fn widens_the_oil_room(call: &mut dyn FnMut(&str, Value) -> Value) -> Vec<Value> {
    call("tickora_open_project", json!({}));
    let far_wall = standing(call, "Oil room/Walls", 3000.0);
    let row = [
        standing(call, "Oil room/Floor", 2900.0),
        standing(call, "Oil room/Walls", 2900.0),
        standing(call, "Ceilings/Oil room", 2900.0),
    ]
    .concat();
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
    ]
    .map(|(tool, arguments)| call(tool, arguments))
    .to_vec()
}

fn gives_its_passage_a_door(call: &mut dyn FnMut(&str, Value) -> Value) -> Value {
    let asked = json!({ "level": CELLAR, "folder": "Doorway" });
    let doorway = call("tickora_list_objects", asked);
    let doorway = doorway["objects"].as_array().unwrap().iter();
    let door: Vec<Value> = doorway
        .filter(|object| object["folder"] == "Doorway")
        .map(|object| object["id"].clone())
        .collect();
    assert_eq!(door.len(), 2);
    let copies = json!({
        "level": CELLAR, "ids": door, "move_by": [1000, 1800, 0], "folder": "Oil room",
    });
    call("tickora_copy_objects", copies)
}

#[test]
fn the_oil_room_can_be_made_wider_and_the_recorded_games_still_end_as_they_did() {
    let game = a_copy_of_the_game("wider-and-won");
    let mut agent = Agent::start(&game.0);
    widens_the_oil_room(&mut |tool: &str, arguments: Value| agent.call(tool, arguments));
    agent.call("tickora_save_project", json!({}));
    let games = ["win", "lose", "look"].map(|name| format!("scenarios/{name}.json"));
    let recorded = std::process::Command::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(&game.0)
        .env("CARGO_MANIFEST_DIR", &game.0)
        .args(["scenario", "--record", "--new-hashes"])
        .args(&games)
        .output()
        .unwrap();
    let told = String::from_utf8_lossy(&recorded.stdout);
    assert!(recorded.status.success(), "{told}");
}

#[test]
fn an_agent_widens_a_room_and_gives_it_a_door_in_three_changes() {
    let game = a_copy_of_the_game("wider-room");
    let before = fs::read_to_string(game.0.join(CELLAR)).unwrap();
    let mut agent = Agent::start(&game.0);
    let mut call = |tool: &str, arguments: Value| agent.call(tool, arguments);
    let mut steps = widens_the_oil_room(&mut call);
    steps.push(gives_its_passage_a_door(&mut call));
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
