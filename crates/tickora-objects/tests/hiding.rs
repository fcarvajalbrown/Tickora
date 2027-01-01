mod support;

use support::{Closures, Game, at, four_rooms, read};
use tickora_core::fx::Fx;
use tickora_core::noise::{Location, Noise};
use tickora_objects::{
    CartState, CreatureMind, CreatureState, Hidden, Prey, RoundState, SeekerState, Switched,
};
use tickora_physics::{CharacterInput, CharacterMovement, CharacterTuning};

const CLOSET: &str = "hiding_spot-a";

fn creature(at: [i32; 2], set: &str) -> String {
    let [x, y] = at;
    format!(
        r#"{{"id": "creature-a", "kind": "creature", "at": [{x}, {y}, 0], "set": {{"gives_up_after": 1{set}}}}}"#
    )
}

fn no_go(set: &str) -> String {
    format!(
        r#"{{"id": "no_go_area-a", "kind": "no_go_area", "at": [200, 0, 100], "set": {{"size": [300, 700, 200]{set}}}}}"#
    )
}

fn closet(set: &str) -> String {
    format!(
        r#"{{"id": "{CLOSET}", "kind": "hiding_spot", "at": [250, 330, 100], "turn": [0, -90, 0], "set": {{{set}}}}}"#
    )
}

fn node(id: &str, at: [i32; 2], next: &str) -> String {
    let [x, y] = at;
    format!(
        r#"{{"id": "path_node-{id}", "kind": "path_node", "at": [{x}, {y}, 0], "set": {{"next": "path_node-{next}", "waits": 0.2}}}}"#
    )
}

fn open(objects: &[String]) -> Game<Closures> {
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    Game::new(read(&objects), Closures::default())
}

fn is_inside(at: Location) -> bool {
    let within = |at: Fx, low: i32, high: i32| at > Fx::from_int(low) && at < Fx::from_int(high);
    within(at.x, 50, 350) && within(at.y, -350, 350)
}

fn calls(game: &mut Game<Closures>, player: Location) {
    if game.tick.is_multiple_of(60) {
        game.noises.push(Noise::new(player, Fx::ONE));
    }
    game.step(player, None);
}

struct Man {
    feet: Location,
    movement: CharacterMovement,
}

impl Man {
    fn at(feet: Location) -> Man {
        Man {
            feet,
            movement: CharacterMovement::standing(&CharacterTuning::default(), feet),
        }
    }

    fn lives(&mut self, game: &mut Game<Closures>, used: Option<&str>) {
        let body = CharacterTuning::default();
        let him = (&mut self.movement, &mut self.feet);
        let still = CharacterInput::default();
        let physics = &mut game.physics;
        game.objects
            .move_the_player(&game.world, physics, &body, him, &still);
        game.step(self.feet, used);
    }
}

fn seeker(game: &Game<Closures>) -> SeekerState {
    game.world.query::<SeekerState>()[0].1.clone()
}

fn count(game: &Game<Closures>, event: &str) -> usize {
    let happened = game.happened();
    happened.iter().filter(|(_, _, it)| it == event).count()
}

#[test]
fn no_creature_enters_a_no_go_area_though_it_hunts_through_it() {
    for mind in ["", r#", "mind": "hunter""#] {
        let mut game = open(&[creature([-200, 0], mind), no_go("")]).among(four_rooms());
        game.is_lit = true;
        let mut hunted = false;
        for tick in 0..6_000_i32 {
            let inside = at(130 + tick / 240 % 3 * 60, tick % 240 - 120, 0);
            calls(&mut game, inside);
            let it = game.creature();
            hunted |= it.is_hunting;
            assert!(!is_inside(it.at), "{mind} tick {tick}: {:?}", it.at);
            assert!(!game.objects.has_ended());
        }
        assert!(hunted, "it never hunted {mind}");
    }
}

#[test]
fn a_creature_walks_round_a_cart_and_hears_it_roll() {
    let rail = |id: &str, y: i32, next: &str| {
        format!(
            r#"{{"id": "rail-{id}", "kind": "rail", "at": [200, {y}, 0], "set": {{"next": "{next}"}}}}"#
        )
    };
    let cart = r#"{"id": "cart-a", "kind": "cart", "at": [200, 0, 0], "turn": [0, 90, 0], "set": {"loudness": 100}}"#;
    let objects = [
        creature([-200, 0], ""),
        rail("a", -380, "rail-b"),
        rail("b", 380, ""),
        cart.to_string(),
    ];
    let mut game = open(&objects).among(four_rooms());
    game.is_lit = true;
    let mut came_near = false;
    for tick in 0..3_000 {
        calls(&mut game, at(330, 0, 0));
        let it = game.creature().at;
        let beside = [it.x - Fx::from_int(200), it.y].map(Fx::abs);
        assert!(
            beside[0] > Fx::from_int(60) || beside[1] > Fx::from_int(85),
            "tick {tick}: {it:?}"
        );
        came_near |= it.x > Fx::from_int(260);
    }
    assert!(came_near, "{:?}", game.creature().at);

    let mut game = open(&objects).among(four_rooms());
    game.is_dark = true;
    let player = at(1_300, 300, 0);
    let mut hears = |ticks: u32, speed: Fx| {
        for _ in 0..ticks {
            let carts = game.world.query::<CartState>();
            let entity = carts[0].0;
            if let Some(cart) = game.world.get_mut::<CartState>(entity) {
                cart.speed = speed;
            }
            game.objects.begin_tick(game.tick);
            game.objects
                .drive_lifts(&mut game.world, &mut game.physics, None)
                .unwrap();
            let heard: Vec<Noise> = game.objects.noises().to_vec();
            game.step(player, None);
            game.noises.extend(heard);
        }
        game.creature().at
    };
    let waits = hears(60, Fx::ZERO);
    let comes = hears(240, Fx::from_int(60));
    assert!(comes.x > waits.x + Fx::from_int(40), "{waits:?} {comes:?}");
}

#[test]
fn the_creature_that_is_let_in_and_any_when_it_is_off_walk_through() {
    for (set, is_off) in [(r#", "lets_in": "creature-a""#, false), ("", true)] {
        let mut game = open(&[creature([-200, 0], ""), no_go(set)]).among(four_rooms());
        if is_off {
            let area = game.world.query_mut::<Switched>().pop().unwrap();
            area.1.on = false;
        }
        let mut was_inside = false;
        for _ in 0..1_200 {
            if game.objects.has_ended() {
                break;
            }
            calls(&mut game, at(300, 0, 0));
            was_inside |= is_inside(game.creature().at);
        }
        assert!(was_inside, "{set}");
    }
}

#[test]
fn a_creature_that_stands_in_a_no_go_area_walks_out_and_stays_out() {
    let mut game = open(&[creature([200, 0], ""), no_go("")]).among(four_rooms());
    let nobody = at(20_000, 0, 0);
    let mut left_at = None;
    for tick in 0..2_400 {
        game.step(nobody, None);
        let is_in = is_inside(game.creature().at);
        match left_at {
            None if !is_in => left_at = Some(tick),
            Some(left_at) => assert!(!is_in, "left at {left_at}, back at {tick}"),
            None => {}
        }
    }
    assert!(left_at.is_some_and(|tick| tick < 600), "{left_at:?}");
}

#[test]
fn a_no_go_area_that_cuts_off_every_way_is_told() {
    let start = |x: i32| format!(r#"{{"id": "start-a", "kind": "start", "at": [{x}, 0, 0]}}"#);
    for (creature_at, start_at, words) in [
        (-200, 600, Some("cuts off every way")),
        (-200, -100, None),
        (-200, 200, None),
        (600, 1_200, None),
    ] {
        let level = [creature([creature_at, 0], ""), no_go(""), start(start_at)];
        let mut game = open(&level);
        let told = game
            .objects
            .place_creatures(&mut game.world, &four_rooms(), 7)
            .unwrap();
        let told: Vec<String> = told.iter().map(ToString::to_string).collect();
        match words {
            None => assert_eq!(told, [""; 0]),
            Some(words) => assert!(told.len() == 1 && told[0].contains(words), "{told:?}"),
        }
    }
}

#[test]
fn a_creature_does_not_find_a_player_it_did_not_see_hide() {
    for mind in ["", r#", "mind": "hunter""#] {
        let level = [
            creature([250, 0], mind),
            closet(r#""breath": 0, "looked_into": 0, "seen_within": 0"#),
        ];
        let mut game = open(&level).among(four_rooms());
        let mut man = Man::at(at(250, 200, 0));
        let sleeps = |game: &mut Game<Closures>, asleep: bool| {
            let mut creatures = game.world.query_mut::<CreatureState>();
            creatures[0].1.asleep = asleep;
        };
        sleeps(&mut game, true);
        man.lives(&mut game, Some(CLOSET));
        for _ in 0..30 {
            man.lives(&mut game, None);
        }
        assert!(game.objects.is_out_of_sight());
        sleeps(&mut game, false);
        for tick in 0..12_000 {
            man.lives(&mut game, None);
            assert!(!game.creature().is_hunting, "{mind} tick {tick}");
        }
        assert!(!game.objects.has_ended());
        assert_eq!(game.objects.hides_in(), Some(CLOSET));
        assert!(!seeker(&game).knows_where_he_hides);
    }
}

fn hides_from_a_hunt(set: &str, sees_him: bool) -> Game<Closures> {
    let level = [creature([250, -300], r#", "hunt_speed": 100"#), closet(set)];
    let mut game = open(&level).among(four_rooms());
    game.is_lit = true;
    let mut man = Man::at(at(250, 200, 0));
    let mut waited = 0;
    while !game.creature().is_hunting {
        game.noises.push(Noise::new(man.feet, Fx::ONE));
        man.lives(&mut game, None);
        waited += 1;
        assert!(waited < 600, "it never hunts");
    }
    game.is_lit = false;
    if !sees_him {
        for (_, creature) in game.world.query_mut::<CreatureState>() {
            creature.stalker.sees_quarry = false;
        }
    }
    man.lives(&mut game, Some(CLOSET));
    for _ in 0..1_800 {
        if game.objects.has_ended() {
            break;
        }
        man.lives(&mut game, None);
    }
    game
}

#[test]
fn a_creature_that_saw_him_hide_pulls_him_out() {
    let game = hides_from_a_hunt(r#""breath": 0, "looked_into": 0"#, true);
    assert!(game.objects.has_ended());
    assert_eq!(count(&game, "pulled_out"), 1);
    assert_eq!(count(&game, "caught"), 1);
    assert_eq!(game.objects.hides_in(), None);
}

#[test]
fn one_that_lost_him_looks_into_the_spot_as_often_as_it_says() {
    let set = |chance: u32| format!(r#""breath": 0, "looked_into": {chance}, "seen_within": 0"#);
    let never = hides_from_a_hunt(&set(0), false);
    assert!(!never.objects.has_ended());
    assert_eq!(count(&never, "looked_into"), 0);
    let always = hides_from_a_hunt(&set(100), false);
    assert!(always.objects.has_ended());
    assert_eq!(count(&always, "looked_into"), 1);
    assert_eq!(count(&always, "pulled_out"), 1);
}

#[test]
fn his_breath_and_his_lamp_give_him_away() {
    for (breath, is_lit, is_found) in [(0, false, false), (60, false, true), (0, true, true)] {
        let closet = closet(&format!(r#""looked_into": 0, "breath": {breath}"#));
        let level = [creature([250, -300], r#", "asleep": true"#), closet];
        let mut game = open(&level).among(four_rooms());
        let mut man = Man::at(at(250, 200, 0));
        man.lives(&mut game, Some(CLOSET));
        for _ in 0..30 {
            man.lives(&mut game, None);
        }
        for (_, creature) in game.world.query_mut::<CreatureState>() {
            creature.asleep = false;
        }
        game.is_lit = is_lit;
        for _ in 0..3_000 {
            if game.objects.has_ended() {
                break;
            }
            man.lives(&mut game, None);
        }
        assert_eq!(game.objects.has_ended(), is_found, "{breath} {is_lit}");
    }
}

#[test]
fn a_creature_walks_its_nodes_in_their_order_and_passes_over_one_that_is_off() {
    for off in [None, Some("path_node-b")] {
        let mut level = vec![
            creature([-300, 0], r#", "path": "path_node-a""#),
            node("a", [-300, 250], "b"),
            node("b", [200, 250], "c"),
            node("c", [200, -250], "a"),
        ];
        if let Some(off) = off {
            let named = format!(r#""id": "{off}""#);
            let node = level.iter_mut().find(|it| it.contains(&named)).unwrap();
            *node = node.replace(r#""set": {"#, r#""set": {"enabled": false, "#);
        }
        let mut game = open(&level).among(four_rooms());
        let mut goals: Vec<String> = Vec::new();
        for _ in 0..6_000 {
            game.step(at(20_000, 0, 0), None);
            let rounds = game.world.query::<RoundState>();
            let goal = rounds[0].1.goes_to.clone();
            if !goal.is_empty() && goals.last() != Some(&goal) {
                goals.push(goal);
            }
        }
        let wanted: &[&str] = match off {
            None => &["path_node-a", "path_node-b", "path_node-c"],
            Some(_) => &["path_node-a", "path_node-c"],
        };
        assert!(goals.len() > wanted.len() * 2, "{goals:?}");
        for (goal, wanted) in goals.iter().zip(wanted.iter().cycle()) {
            assert_eq!(goal, wanted, "{goals:?}");
        }
    }
}

fn mind(game: &Game<Closures>, feet: Location) -> CreatureMind {
    let prey = Prey {
        feet,
        eyes_cm: 165,
        is_lit: game.is_lit,
        noises: &[],
    };
    let mut minds = game.objects.minds(&game.world, &game.physics, &prey, &[]);
    minds.remove(0)
}

#[test]
fn a_creature_that_did_not_see_him_hide_is_told_not_to_see_him() {
    let level = [
        creature([250, 0], ""),
        closet(r#""breath": 0, "looked_into": 0, "seen_within": 0"#),
    ];
    let mut game = open(&level).among(four_rooms());
    let mut man = Man::at(at(250, 200, 0));
    game.world.query_mut::<CreatureState>()[0].1.asleep = true;
    man.lives(&mut game, Some(CLOSET));
    for _ in 0..30 {
        man.lives(&mut game, None);
    }
    assert!(game.objects.is_out_of_sight());
    game.world.query_mut::<CreatureState>()[0].1.asleep = false;
    let it = mind(&game, man.feet);
    assert_eq!(it.sight.hidden, Some(Hidden::InAHidingSpot));
    assert_ne!(it.why, "it knows where he hides");
}

#[test]
fn the_way_that_is_told_goes_around_a_no_go_area() {
    let mut game = open(&[creature([-200, 0], ""), no_go("")]).among(four_rooms());
    game.is_lit = true;
    for tick in 0..600 {
        let edge = at(70, tick % 240 - 120, 0);
        calls(&mut game, edge);
        let it = mind(&game, edge);
        let inside = it.way.iter().find(|point| is_inside(**point));
        assert_eq!(inside, None, "tick {tick}");
    }
}
