use serde_json::{Value, json};
use starter_game::cellar::Cellar;
use starter_game::game::Window;
use starter_game::parts::Outcome;
use tickora_app::pictures::{Screen, Showing, tap};
use tickora_app::session::Summary;
use tickora_app::{Game, KeyCode, Options, Place, Running};
use tickora_core::input::InputLog;
use tickora_mcp::{GameHost, Host};

const AFTER_THE_END: u64 = 90;
const AFTER_THE_RESTART: u64 = 60;
const SMALLEST: (u32, u32) = (16, 16);

fn played(scenario: &str) -> (InputLog<starter_game::command::Command>, Summary) {
    let scenario: Value = serde_json::from_str(scenario).unwrap();
    let seed = scenario["seed"].as_u64().unwrap_or_default();
    let start = scenario["start"].as_str();
    let ticks = scenario["run_to"].as_u64().unwrap() + AFTER_THE_END;
    let mut host = GameHost::<Cellar>::new(seed);
    if let Some(start) = start {
        host.start_at(start).unwrap();
    }
    for tick in 0..ticks {
        let batches = scenario["inputs"].as_array().unwrap().iter();
        let now: Vec<Value> = batches
            .filter(|batch| batch["at"] == json!(tick))
            .flat_map(|batch| batch["inputs"].as_array().unwrap().clone())
            .collect();
        host.step(&now).unwrap();
    }
    let summary = Summary {
        seed,
        start: start.map(str::to_string),
        broke: None,
        changed: None,
        level: None,
        ticks,
        state_hash: host.state_hash(),
        replay_hash: host.replay_hash(),
    };
    (InputLog::from_bytes(&host.input_log()).unwrap(), summary)
}

#[test]
fn every_picture_of_a_won_and_a_lost_game_can_be_drawn_and_the_pause_and_the_restart_too() {
    let mut screen = Screen::open(Showing::default()).unwrap();
    let win = include_str!("../scenarios/win.json");
    let lose = include_str!("../scenarios/lose.json");
    let small_win = include_str!("../scenarios/small_room_win.json");
    let small_lose = include_str!("../scenarios/small_room_lose.json");
    let usual = Showing::default().size;
    for (scenario, ends, size) in [
        (win, Outcome::Escaped, usual),
        (lose, Outcome::Caught, usual),
        (small_win, Outcome::Escaped, usual),
        (small_lose, Outcome::Caught, usual),
        (small_win, Outcome::Escaped, SMALLEST),
        (small_lose, Outcome::Caught, SMALLEST),
    ] {
        let showing = Showing {
            size,
            ..Showing::default()
        };
        screen.show(showing).unwrap();
        let (log, summary) = played(scenario);
        let options = Options {
            start: summary.start.clone(),
            skip_menu: true,
            ..Options::default()
        };
        let mut running = Running::<Window>::start(summary.seed, &options).unwrap();
        running.focus(true);
        running.hold_mouse(true);
        let place = Place {
            start: summary.start.as_deref(),
            ..Place::default()
        };
        let sim = Cellar::at(summary.seed, place).unwrap();
        let stage = running.game_mut().stage_mut();
        stage.follow_recording(sim, log, &summary);
        let ticks = summary.ticks;
        let shown = screen
            .play(&mut running, ticks + AFTER_THE_RESTART, |running, tick| {
                if tick == ticks {
                    assert!(running.game_mut().stage_mut().play_on());
                    tap(running, KeyCode::KeyR);
                } else if tick == ticks + 20 || tick == ticks + 40 {
                    tap(running, KeyCode::Escape);
                }
                let stage = running.game().stage();
                (stage.sim().outcome(), stage.paused(), tick >= ticks)
            })
            .unwrap_or_else(|error| panic!("{error}"));
        println!("{shown:?}");
        assert!(shown.parts.contains(&format!("{:?}", (ends, false, false))));
        assert_eq!(running.game().stage().sim().outcome(), Outcome::Playing);
    }
}

#[test]
fn every_picture_of_a_walk_through_two_levels_can_be_drawn_and_loading_is_one_of_them() {
    const TWO_FADES: u64 = 60;
    let mut screen = Screen::open(Showing::default()).unwrap();
    let (log, summary) = played(include_str!("../scenarios/look_store_room.json"));
    let options = Options {
        start: summary.start.clone(),
        skip_menu: true,
        ..Options::default()
    };
    let mut running = Running::<Window>::start(summary.seed, &options).unwrap();
    running.focus(true);
    running.hold_mouse(true);
    let sim = Cellar::at(summary.seed, options.place()).unwrap();
    let stage = running.game_mut().stage_mut();
    stage.follow_recording(sim, log, &summary);
    let shown = screen
        .play(&mut running, summary.ticks + TWO_FADES, |running, _| {
            let game = running.game();
            let level = game.stage().sim().plan().level().name.clone();
            (level, game.is_loading())
        })
        .unwrap_or_else(|error| panic!("{error}"));
    let part = |level: &str, is_loading: bool| format!("{:?}", (level, is_loading));
    assert_eq!(
        shown.parts,
        [
            part("Small room", false),
            part("Small room", true),
            part("Store room", false),
            part("Store room", true),
            part("Small room", false),
        ]
    );
    let stage = running.game().stage();
    assert!(stage.recording_ended());
    assert_eq!(stage.state_hash(), summary.state_hash);
}
