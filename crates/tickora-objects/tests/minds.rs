mod support;

use support::{Closures, Game, at, four_rooms, read};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_objects::{CreatureMind, Hidden, How, Maker, Prey, Watcher};
use tickora_play::mover::distance;

const START: [i32; 2] = [-200, 0];
const HUNTER: &str = r#", "mind": "hunter", "notices_after": 0.5"#;

fn game(set: &str) -> Game<Closures> {
    let [x, y] = START;
    let creature = format!(
        r#"{{"id": "creature-a", "kind": "creature", "name": "It", "at": [{x}, {y}, 0], "set": {{"ending": "It has you."{set}}}}}"#
    );
    Game::new(read(&[&creature]), Closures::default()).among(four_rooms())
}

fn mind(game: &Game<Closures>, prey: &Prey) -> CreatureMind {
    let lights = ["a torch".to_string()];
    let lights = if prey.is_lit { &lights[..] } else { &[] };
    let mut minds = game.objects.minds(&game.world, &game.physics, prey, lights);
    assert_eq!(minds.len(), 1);
    minds.remove(0)
}

fn prey(feet: Location, is_lit: bool, noises: &[Noise]) -> Prey<'_> {
    Prey {
        feet,
        eyes_cm: 165,
        is_lit,
        noises,
    }
}

fn hash(game: &Game<Closures>) -> u64 {
    let mut hasher = StateHasher::new();
    game.world.hash_into(&mut hasher);
    game.physics.hash_into(&mut hasher);
    game.objects.hash_into(&mut hasher);
    hasher.finish()
}

#[test]
fn a_hunter_tells_whom_it_hunts_where_it_goes_and_by_which_way() {
    let mut game = game(HUNTER);
    game.is_lit = true;
    let player = at(250, 0, 0);
    game.stay(player, 40);
    let it = mind(&game, &prey(player, true, &[]));
    assert_eq!(
        (it.does.as_str(), it.why.as_str()),
        ("hunts the player", "it sees him")
    );
    assert_eq!(it.sight.hidden, None);
    assert_eq!(it.sight.notices_percent, 100);
    assert_eq!(it.sight.lights, ["a torch"]);
    let goes_to = it.goes_to.unwrap();
    assert!(distance(goes_to, player) < Fx::from_int(40), "{goes_to:?}");
    assert_eq!(it.way.last(), Some(&goes_to));
    assert!(!it.is_cut_off);
    assert!(it.way_cm() >= distance(it.at, goes_to));
}

#[test]
fn it_begins_to_see_him_before_it_hunts() {
    let mut game = game(r#", "mind": "hunter", "notices_after": 2, "notices_at_once_within": 0"#);
    game.is_lit = true;
    let player = at(250, 0, 0);
    game.stay(player, 60);
    let it = mind(&game, &prey(player, true, &[]));
    assert_eq!(it.does, "stands and stares at the player");
    assert_eq!(it.sight.notices_percent, 50);
}

#[test]
fn it_says_why_it_does_not_see_him() {
    let game = game("");
    for (player, is_lit, hidden) in [
        ([250, 0], true, None),
        ([250, 0], false, Some(Hidden::TooFar)),
        ([200, 300], true, Some(Hidden::BehindSomething)),
        ([-350, 0], true, Some(Hidden::NotAhead)),
    ] {
        let it = mind(&game, &prey(at(player[0], player[1], 0), is_lit, &[]));
        assert_eq!(it.sight.hidden, hidden, "{player:?}");
    }
    let asleep = self::game(r#", "asleep": true"#);
    let it = mind(&asleep, &prey(at(250, 0, 0), true, &[]));
    assert_eq!(it.sight.hidden, Some(Hidden::Asleep));
    assert_eq!(
        (it.does.as_str(), it.goes_to, it.way.len()),
        ("sleeps", None, 0)
    );
}

#[test]
fn a_noise_is_told_with_its_maker_its_loudness_and_how_far_it_carries() {
    let mut game = game("");
    let player = at(1_000, 0, 0);
    let noises = [
        Noise::new(at(900, 0, 0), Fx::from_ratio(1, 4)),
        Noise::new(player, Fx::from_ratio(3, 4)),
    ];
    game.noises = noises.to_vec();
    game.step(player, None);
    let heard = prey(player, false, &noises);
    let glance = game.objects.glance(&game.world, &heard);
    assert_eq!(glance.noises.len(), 2);
    let sensed = &glance.creatures[0];
    assert_eq!(sensed.sees_him_at, None);
    let noise = sensed.hears.unwrap();
    assert_eq!((noise.at, noise.by), (player, Maker::Player));
    assert_eq!(noise.carries_cm, Fx::from_int(1_350));
    let mut watcher = Watcher::default();
    watcher.look(glance);
    let known = watcher.last_known("creature-a").unwrap();
    assert_eq!((known.at, known.how), (player, How::Heard));
    let it = mind(&game, &heard);
    assert_eq!(it.does, "goes to a noise");
    assert!(distance(it.goes_to.unwrap(), player) < Fx::from_int(40));
    let told = watcher.tells(&it);
    let last = told.iter().find(|(what, _)| *what == "Heard last").unwrap();
    assert_eq!(
        last.1,
        "a noise of the player at 1000, 0, 0, 75% loud, heard up to 13.5 m, now"
    );
}

#[test]
fn a_game_that_is_watched_goes_on_as_one_that_is_not() {
    for set in ["", HUNTER] {
        let (mut alone, mut watched) = (game(set), game(set));
        let mut watcher = Watcher::default();
        for tick in 0..1_200 {
            let player = at(600 + (tick / 4) % 500, 0, 0);
            let noises = if tick % 90 == 0 {
                vec![Noise::new(player, Fx::from_ratio(1, 2))]
            } else {
                Vec::new()
            };
            for game in [&mut alone, &mut watched] {
                game.noises.clone_from(&noises);
                game.is_lit = tick % 400 > 300;
                game.step(player, None);
            }
            let seen = prey(player, watched.is_lit, &noises);
            watcher.look(watched.objects.glance(&watched.world, &seen));
            mind(&watched, &seen);
            assert_eq!(hash(&alone), hash(&watched), "{set} {tick}");
        }
    }
}
