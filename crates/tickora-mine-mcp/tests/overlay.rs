use coal_mine::play::Play;
use serde_json::{Value, json};
use tickora_app::{Game, KeyCode, KeyInput};
use tickora_core::input::InputLog;
use tickora_mcp::Host;
use tickora_mine::{Command, DREAM_AFTER_TICKS, Start};
use tickora_mine_mcp::{MineHost, to_json};
use tickora_render::PixelRect;

const SIZE: (u32, u32) = (1280, 720);

fn press(play: &mut Play, code: KeyCode, pressed: bool) {
    play.key(KeyInput {
        code,
        pressed,
        repeat: false,
        synthetic: false,
    });
}

fn inputs(log: &InputLog<Command>, tick: u64) -> Vec<Value> {
    let events = log.at(tick).iter();
    events.map(|event| to_json(event.input)).collect()
}

fn window_text(play: &Play) -> Vec<PixelRect> {
    play.draw(SIZE.0, SIZE.1).overlay
}

#[test]
fn the_tools_show_the_text_of_the_game_window() {
    let mut play = Play::new(3, 1.0);
    play.begin_at(Start::Underground);
    play.never_pause();
    play.resume();
    let mut host = MineHost::starting(3, Start::Underground);
    let mut hints = 0;
    for tick in 0..1_500 {
        match tick {
            5 => press(&mut play, KeyCode::KeyW, true),
            200 => press(&mut play, KeyCode::KeyR, true),
            260 => press(&mut play, KeyCode::KeyR, false),
            300 => press(&mut play, KeyCode::KeyW, false),
            _ => {}
        }
        play.tick();
        host.step(&inputs(play.game().log(), tick)).unwrap();
        assert_eq!(host.state_hash(), play.game().state_hash());
        if tick % 20 == 0 {
            let seen = host.overlay(SIZE);
            hints += usize::from(!seen.is_empty());
            assert!(
                seen == window_text(&play),
                "the text differs at tick {tick}"
            );
        }
    }
    assert!(hints > 10);
}

fn run_scenario(host: &mut MineHost, scenario: &str, ticks: u64) {
    let scenario: Value = serde_json::from_str(scenario).unwrap();
    let batches = scenario["inputs"].as_array().unwrap();
    while host.tick() < ticks {
        let tick = host.tick();
        let now = batches.iter().filter(|batch| batch["at"] == json!(tick));
        let now: Vec<Value> = now
            .flat_map(|batch| batch["inputs"].as_array().unwrap().clone())
            .collect();
        host.step(&now).unwrap();
    }
}

#[test]
fn the_tools_show_the_text_of_the_game_window_in_the_dream() {
    let mut play = Play::new(3, 1.0);
    play.begin_at(Start::Dream);
    play.never_pause();
    play.resume();
    let mut host = MineHost::starting(3, Start::Dream);
    for tick in 0..900 {
        if tick == 500 {
            press(&mut play, KeyCode::KeyW, true);
        }
        play.tick();
        host.step(&inputs(play.game().log(), tick)).unwrap();
        assert_eq!(host.state_hash(), play.game().state_hash());
        if tick % 20 == 0 {
            assert!(
                host.overlay(SIZE) == window_text(&play),
                "the text differs at tick {tick}"
            );
        }
    }
}

#[test]
fn falling_asleep_darkens_the_picture_also_in_a_loaded_game() {
    let scenario = include_str!("../../../scenarios/mine-win.json");
    let parsed: Value = serde_json::from_str(scenario).unwrap();
    let mut host = MineHost::starting(parsed["seed"].as_u64().unwrap(), Start::Underground);
    let won = parsed["run_to"].as_u64().unwrap();
    run_scenario(&mut host, scenario, won + DREAM_AFTER_TICKS / 2);
    assert!(host.mine().dream().is_none());
    let veil = |host: &MineHost| {
        let rects = host.overlay(SIZE);
        let whole =
            |rect: &&PixelRect| (rect.x0, rect.y0, rect.x1, rect.y1) == (0, 0, SIZE.0, SIZE.1);
        rects.iter().find(whole).map(|rect| rect.color)
    };
    let dark = veil(&host).expect("the picture goes dark");
    assert!((100..160).contains(&dark[3]), "{dark:?}");
    let save = host.save("mine").unwrap();
    let mut loaded = MineHost::starting(1, Start::Underground);
    loaded.load(&save).unwrap();
    assert_eq!(veil(&loaded), Some(dark));
    run_scenario(&mut host, scenario, won + DREAM_AFTER_TICKS + 10);
    assert!(host.mine().dream().is_some());
    assert_eq!(veil(&host), None);
}

#[test]
fn an_ending_is_seen_and_a_loaded_game_keeps_it() {
    let scenario: Value =
        serde_json::from_str(include_str!("../../../scenarios/mine-lose.json")).unwrap();
    let mut host = MineHost::starting(scenario["seed"].as_u64().unwrap(), Start::Underground);
    let batches = scenario["inputs"].as_array().unwrap();
    while host.mine().outcome() == tickora_mine::Outcome::Playing {
        let tick = host.tick();
        assert!(tick < 60_000, "nobody was caught");
        let now = batches.iter().filter(|batch| batch["at"] == json!(tick));
        let now: Vec<Value> = now
            .flat_map(|batch| batch["inputs"].as_array().unwrap().clone())
            .collect();
        host.step(&now).unwrap();
    }
    for _ in 0..400 {
        host.step(&[]).unwrap();
    }
    assert!(!host.overlay(SIZE).is_empty());
    let save = host.save("mine").unwrap();
    let mut loaded = MineHost::starting(1, Start::Underground);
    loaded.load(&save).unwrap();
    assert!(!loaded.overlay(SIZE).is_empty());
}
