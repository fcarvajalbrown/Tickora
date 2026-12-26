mod support;

use support::{Closures, Game, at, four_rooms, level_with, read};
use tickora_audio::Mood;
use tickora_core::fx::Fx;
use tickora_core::noise::Noise;
use tickora_objects::Hands;

fn zone(id: &str, x: i32, set: &str) -> String {
    format!(r#"{{"id": "{id}", "kind": "echo_zone", "at": [{x}, 0, 100], "set": {{{set}}}}}"#)
}

fn rings(game: &Game<Closures>, x: i32) -> Option<u32> {
    let echo = game.objects.echo_at(&game.world, at(x, 0, 100));
    echo.map(|it| it.ring_ms)
}

#[test]
fn a_zone_gives_its_echo_to_whoever_stands_in_it() {
    let hall = zone(
        "echo_zone-a",
        0,
        r#""ring": 2.5, "dullness": 40, "amount": 50, "delay": 0.03, "fade": 0.5"#,
    );
    let game = Game::new(read(&[&hall]), Closures::default());
    let echo = game.objects.echo_at(&game.world, at(299, 0, 0)).unwrap();
    assert_eq!(
        (echo.ring_ms, echo.delay_ms, echo.fade_ms),
        (2_500, 30, 500)
    );
    assert_eq!(echo.dullness, Fx::from_int(40) / Fx::from_int(100));
    assert_eq!(echo.amount, Fx::from_int(50) / Fx::from_int(100));
    assert_eq!(rings(&game, 301), None);
}

#[test]
fn where_zones_overlap_the_higher_priority_counts_and_then_the_smaller_box() {
    let zones = [
        zone("echo_zone-a", 0, r#""ring": 1, "size": [2000, 2000, 400]"#),
        zone("echo_zone-b", 0, r#""ring": 2, "size": [200, 200, 400]"#),
        zone("echo_zone-c", 500, r#""ring": 3, "size": [200, 200, 400]"#),
        zone(
            "echo_zone-d",
            500,
            r#""ring": 4, "size": [400, 400, 400], "priority": 1"#,
        ),
        zone(
            "echo_zone-e",
            -500,
            r#""ring": 5, "size": [200, 200, 400], "enabled": false"#,
        ),
    ];
    let zones: Vec<&str> = zones.iter().map(String::as_str).collect();
    let game = Game::new(read(&zones), Closures::default());
    for (x, wanted) in [(0, 2_000), (250, 1_000), (500, 4_000), (-500, 1_000)] {
        assert_eq!(rings(&game, x), Some(wanted), "{x}");
    }
}

#[test]
fn an_event_switches_a_zone_off() {
    let functions = Closures::default().with("begin", |room, _, _| {
        let zone = room.object("Hall")?;
        room.act(&zone, "switch_off")
    });
    let started = r#", "on": [{"when": "started", "run": "begin"}]"#;
    let hall = r#"{"id": "echo_zone-a", "kind": "echo_zone", "name": "Hall", "at": [0, 0, 100]}"#;
    let mut game = Game::new(level_with(started, &[hall]), functions);
    assert_eq!(rings(&game, 0), Some(1_500));
    game.stay(at(0, 0, 0), 2);
    assert_eq!(rings(&game, 0), None);
    assert_eq!(game.mistakes(), [""; 0]);
}

#[test]
fn the_mood_follows_the_creature_and_the_level_names_its_music() {
    let it = r#"{"id": "creature-a", "kind": "creature", "at": [-300, 0, 0],
        "set": {"hunt_speed": 10, "search_speed": 10, "gives_up_after": 1}}"#;
    let music = r#", "world": {"music": "music/below.music.json"}"#;
    let mut game = Game::new(level_with(music, &[it]), Closures::default()).among(four_rooms());
    assert_eq!(
        game.objects.music().as_deref(),
        Some("music/below.music.json")
    );
    let player = at(300, 0, 0);
    let mood = |game: &Game<Closures>| game.objects.mood(&game.world);
    game.is_dark = true;
    game.step(player, None);
    assert_eq!(mood(&game), Mood::Calm);
    game.noises.push(Noise::new(player, Fx::ONE));
    game.step(player, None);
    game.step(player, None);
    assert_eq!(mood(&game), Mood::Searched);
    let quiet = Game::new(read(&[]), Closures::default());
    assert_eq!(quiet.objects.music(), None);
    assert_eq!(quiet.objects.mood(&quiet.world), Mood::Calm);
}
