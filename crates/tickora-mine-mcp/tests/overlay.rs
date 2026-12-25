use coal_mine::play::Play;
use serde_json::{Value, json};
use tickora_app::{Game, KeyCode, KeyInput};
use tickora_core::input::InputLog;
use tickora_mcp::Host;
use tickora_mine::{Command, Start};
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
