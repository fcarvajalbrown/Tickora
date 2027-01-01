mod support;

use support::{Closures, Game, at, read, solids};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::save::Parts;
use tickora_objects::{
    CartState, Hands, Kept, LooseState, RailState, Room, RopeState, Seen, Thing, Walk,
};
use tickora_physics::{
    Axes, Body, CharacterInput, CharacterMovement, CharacterTuning, Eye, Passenger,
};

const TRACK: [&str; 5] = [
    r#"{"id": "rail-a", "kind": "rail", "name": "A", "at": [-400, 0, 0], "set": {"next": "rail-b"}}"#,
    r#"{"id": "rail-b", "kind": "rail", "name": "B", "at": [0, 0, 0], "set": {"next": "rail-c", "other_way": "rail-d", "switch_sound": "clack.wav"}}"#,
    r#"{"id": "rail-c", "kind": "rail", "name": "C", "at": [600, 0, 0], "set": {"next": "rail-e"}}"#,
    r#"{"id": "rail-d", "kind": "rail", "name": "D", "at": [500, 300, 0], "set": {"next": "rail-e"}}"#,
    r#"{"id": "rail-e", "kind": "rail", "name": "E", "at": [1000, 0, 0]}"#,
];
const SLOPE: [&str; 3] = [
    r#"{"id": "rail-a", "kind": "rail", "name": "Top", "at": [-400, 0, 200], "set": {"next": "rail-b"}}"#,
    r#"{"id": "rail-b", "kind": "rail", "name": "Foot", "at": [200, 0, 0], "set": {"next": "rail-c"}}"#,
    r#"{"id": "rail-c", "kind": "rail", "name": "End", "at": [900, 0, 0]}"#,
];
const CART: &str = r#"{"id": "cart-a", "kind": "cart", "name": "Cart", "at": [-250, 0, 0],
    "set": {"start_sound": "sets_off.wav", "moving_sound": "rolls.wav", "stop_sound": "stops.wav", "bump_sound": "bump.wav"}}"#;
const FLAT: &str = r#"{"id": "cart-a", "kind": "cart", "name": "Cart", "at": [-250, 0, 0],
    "set": {"shape": "flat", "size": [150, 90, 24]}}"#;
const PARKED: &str = r#"{"id": "cart-a", "kind": "cart", "name": "Cart", "at": [-250, 0, 150],
    "set": {"starts_braked": true}}"#;

struct Man {
    game: Game<Closures>,
    movement: CharacterMovement,
    feet: Location,
    view: [i32; 2],
    walks: i8,
    told: Vec<String>,
    heard: Vec<String>,
}

fn body() -> CharacterTuning {
    CharacterTuning::default().among_loose_things()
}

fn level(track: &[&str], others: &[&str], feet: Location) -> Man {
    let objects: Vec<&str> = track.iter().chain(others).copied().collect();
    let ground = (at(0, 0, -10), at(2_000, 1_000, 10));
    Man {
        game: Game::new(read(&objects), Closures::default()).among(solids(&[ground])),
        movement: CharacterMovement::standing(&body(), feet),
        feet,
        view: [0, 0],
        walks: 0,
        told: Vec::new(),
        heard: Vec::new(),
    }
}

impl Man {
    fn eye(&self) -> Eye {
        let [pitch, yaw] = self.view.map(Fx::from_int);
        let at = self.movement.eye(self.feet);
        Eye { at, pitch, yaw }
    }

    fn takes_hold(&mut self) -> Option<String> {
        let eye = self.eye();
        let seen = Seen {
            feet: self.feet,
            eye: eye.at,
            gaze: Axes::from_degrees(eye.pitch, eye.yaw, Fx::ZERO).forward,
            creatures: &[],
            is_clear: &|_, _| true,
        };
        let game = &mut self.game;
        let (id, _) = game.objects.in_hand(&game.world, &seen)?;
        let (world, physics) = (&mut game.world, &mut game.physics);
        let took = game
            .objects
            .grab(world, physics, &id, &eye, (self.feet, None));
        took.then_some(id)
    }

    fn lets_go(&mut self) {
        let game = &mut self.game;
        game.objects.let_go(&mut game.world, &mut game.physics);
    }

    fn stays(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.tick();
        }
    }

    fn tick(&mut self) {
        let (eye, body) = (self.eye(), body());
        let game = &mut self.game;
        let (world, physics) = (&mut game.world, &mut game.physics);
        let objects = &mut game.objects;
        objects.run_functions(world, &mut game.rng, &mut game.functions);
        objects.move_things(world, physics, &[]).unwrap();
        let input = CharacterInput {
            forward: self.walks,
            yaw: eye.yaw,
            ..CharacterInput::default()
        };
        let speed = body.speed(self.movement.size, false);
        let way = input.direction();
        let walk = Walk {
            feet: self.feet,
            forward: Fx::from_int(self.walks.into()),
            wanted: Location::new(way.x * speed, way.y * speed, Fx::ZERO),
            ..Walk::default()
        };
        objects.hold_on(world, physics, &eye, &walk);
        let passenger = Passenger {
            tuning: &body,
            movement: &self.movement,
            feet: self.feet,
        };
        objects
            .drive_lifts(world, physics, Some(passenger))
            .unwrap();
        physics.step();
        let him = (&mut self.movement, &mut self.feet);
        objects.move_the_player(world, physics, &body, him, &input);
        objects
            .after_physics(world, physics, &body, self.feet)
            .unwrap();
        self.heard
            .extend(objects.sounds().iter().map(|it| it.file.clone()));
        let new = objects.trace().filter(|it| it.tick == game.tick);
        let new = new.filter(|it| it.what == "happened");
        self.told.extend(new.filter_map(|it| it.event.clone()));
        game.tick += 1;
        objects.begin_tick(game.tick);
    }

    fn in_the_room<T>(&mut self, does: impl FnOnce(&mut Room) -> T) -> T {
        let mut room = Room::with(std::mem::take(&mut self.game.objects));
        room.world = std::mem::take(&mut self.game.world);
        let answer = does(&mut room);
        self.game.objects = room.objects;
        self.game.world = room.world;
        answer
    }

    fn acts(&mut self, id: &str, action: &str) {
        let id = Thing::Object(id.to_string());
        self.in_the_room(|room| room.act(&id, action)).unwrap();
    }

    fn says(&mut self, id: &str, reading: &str) -> bool {
        let id = Thing::Object(id.to_string());
        self.in_the_room(|room| room.read(&id, reading)).unwrap() == Kept::Flag(true)
    }

    fn cart(&self) -> Location {
        let carts = self.game.world.query::<CartState>();
        let entity = carts[0].0;
        self.game.world.get::<Body>(entity).unwrap().place.at
    }

    fn speed(&self) -> Fx {
        self.game.world.query::<CartState>()[0].1.speed
    }

    fn rope(&self) -> &RopeState {
        self.game.world.query::<RopeState>()[0].1
    }

    fn end(&self) -> Location {
        self.rope().rope.points().last().unwrap()
    }

    fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        hasher.write_u64(self.game.hash());
        self.game.physics.hash_into(&mut hasher);
        hasher.finish()
    }

    fn took_back(&mut self, parts: Parts, tick: u64) {
        self.game.load(parts).unwrap();
        self.game.tick = tick;
    }

    fn count(&self, event: &str) -> usize {
        self.told.iter().filter(|it| *it == event).count()
    }
}

fn near(one: Location, other: Location, within: i32) -> bool {
    let within = Fx::from_int(within);
    [one.x - other.x, one.y - other.y, one.z - other.z]
        .iter()
        .all(|part| part.abs() <= within)
}

#[test]
fn a_shoved_cart_rolls_past_the_points_and_comes_to_rest() {
    let mut man = level(&TRACK, &[CART], at(-900, 0, 0));
    man.stays(30);
    assert!(near(man.cart(), at(-250, 0, 6), 1), "{:?}", man.cart());
    assert!(man.told.is_empty(), "{:?}", man.told);
    man.acts("cart-a", "shove_ahead");
    man.stays(900);
    assert!(man.cart().x > Fx::from_int(300), "{:?}", man.cart());
    assert_eq!(man.speed(), Fx::ZERO);
    assert_eq!(man.told, ["started", "passed", "stopped"]);
    assert_eq!(man.heard, ["sets_off.wav", "stops.wav"]);
    assert!(!man.says("cart-a", "is_moving"));
}

#[test]
fn a_switch_sends_the_cart_the_other_way_and_waits_while_a_cart_stands_on_it() {
    let mut man = level(&TRACK, &[CART], at(-900, 0, 0));
    man.acts("rail-b", "set_aside");
    assert!(man.says("rail-b", "is_aside"));
    man.acts("cart-a", "shove_ahead");
    let mut was_locked = false;
    for _ in 0..900 {
        man.tick();
        if man.cart().x.abs() < Fx::from_int(5) {
            man.acts("rail-b", "set_straight");
            was_locked |= man.says("rail-b", "is_aside");
        }
    }
    assert!(was_locked);
    assert!(man.cart().y > Fx::from_int(100), "{:?}", man.cart());
    man.acts("rail-b", "set_straight");
    man.stays(5);
    assert!(!man.says("rail-b", "is_aside"));
    man.acts("cart-a", "shove_back");
    man.stays(900);
    assert!(
        man.says("rail-b", "is_aside"),
        "a cart coming back moves it"
    );
    assert!(man.cart().x < Fx::from_int(-60), "{:?}", man.cart());
    assert!(man.cart().y.abs() < Fx::ONE);
}

#[test]
fn a_cart_rolls_down_when_its_brake_is_off_and_the_brake_stops_it() {
    let mut man = level(&SLOPE, &[PARKED], at(-900, 0, 0));
    man.stays(120);
    let parked = man.cart();
    assert!(man.told.is_empty());
    man.acts("cart-a", "release");
    man.stays(90);
    assert!(man.speed() > Fx::from_int(150), "{:?}", man.speed());
    assert!(man.cart().z < parked.z);
    man.acts("cart-a", "brake");
    man.stays(120);
    assert_eq!(man.speed(), Fx::ZERO);
    let held = man.cart();
    man.stays(60);
    assert_eq!(man.cart(), held);
    man.acts("cart-a", "release");
    man.stays(300);
    man.acts("cart-a", "shove_ahead");
    man.stays(900);
    assert!(
        man.told.contains(&"reached_end".to_string()),
        "{:?}",
        man.told
    );
    assert!(man.cart().x < Fx::from_int(900));
}

#[test]
fn a_cart_stops_before_him_and_pushes_a_crate_by_its_weight() {
    let mut man = level(&TRACK, &[CART], at(100, 0, 0));
    man.acts("cart-a", "shove_ahead");
    man.stays(600);
    assert_eq!(man.speed(), Fx::ZERO);
    assert!(man.cart().x < Fx::from_int(6), "{:?}", man.cart());
    assert!(near(man.feet, at(100, 0, 0), 1), "{:?}", man.feet);
    assert_eq!(man.count("bumped"), 1);

    let light = r#"{"id": "loose_thing-a", "kind": "loose_thing", "name": "Crate", "at": [0, 0, 0], "set": {"model": "crate.glb", "size": [40, 40, 40], "weight": 10}}"#;
    let heavy = light.replace("\"weight\": 10", "\"weight\": 900");
    let pushed = |thing: &str| {
        let mut man = level(&TRACK, &[CART, thing], at(-900, 0, 0));
        man.acts("cart-a", "shove_ahead");
        man.stays(600);
        man.cart().x
    };
    let (light, heavy) = (pushed(light), pushed(&heavy));
    assert!(light > Fx::from_int(0), "{light:?}");
    assert!(heavy < Fx::from_int(-60), "{heavy:?}");
}

#[test]
fn he_pushes_a_cart_by_walking_and_pulls_it_by_hand() {
    let mut man = level(&TRACK, &[CART], at(-390, 0, 0));
    man.walks = 1;
    man.stays(240);
    let pushed = man.cart().x;
    assert!(pushed > Fx::from_int(-50), "{pushed:?}");
    man.walks = 0;
    man.stays(600);
    man.view = [-20, 0];
    man.walks = 1;
    man.stays(1);
    man.walks = 0;
    man.feet = Location::new(man.cart().x - Fx::from_int(110), Fx::ZERO, Fx::ZERO);
    assert_eq!(man.takes_hold().as_deref(), Some("cart-a"));
    let before = man.cart().x;
    man.walks = -1;
    man.stays(180);
    assert!(
        before - man.cart().x > Fx::from_int(150),
        "{:?}",
        man.cart()
    );
    assert!(man.says("cart-a", "is_held"));
    man.walks = 0;
    man.stays(30);
    assert!(man.speed().abs() < Fx::ONE, "{:?}", man.speed());
    man.lets_go();
    man.stays(1);
    assert_eq!((man.count("grabbed"), man.count("let_go")), (1, 1));
}

#[test]
fn a_flat_cart_takes_him_and_a_crate_along() {
    let load = r#"{"id": "loose_thing-a", "kind": "loose_thing", "name": "Crate", "at": [-210, 0, 31], "set": {"model": "crate.glb", "size": [40, 40, 40], "weight": 20}}"#;
    let mut man = level(&TRACK, &[FLAT, load], at(-290, 0, 31));
    man.stays(20);
    assert!(man.says("cart-a", "is_ridden"));
    man.acts("rail-b", "set_aside");
    man.acts("cart-a", "shove_ahead");
    man.stays(700);
    let cart = man.cart();
    assert!(cart.x > Fx::from_int(200), "{cart:?}");
    assert!(near(man.feet, cart, 75), "{:?} {cart:?}", man.feet);
    assert!(man.says("cart-a", "is_ridden"));
    let entity = man.game.world.query::<tickora_objects::LooseState>()[0].0;
    let load = man.game.world.get::<Body>(entity).unwrap().place.at;
    assert!(near(load, cart, 75), "{load:?} {cart:?}");
    assert!(load.z > Fx::from_int(28));
}

#[test]
fn a_rope_hangs_still_and_gives_way_when_he_walks_into_it() {
    let rope = r#"{"id": "rope-a", "kind": "rope", "name": "Rope", "at": [60, 0, 260], "set": {"length": 200}}"#;
    let mut man = level(&[], &[rope], at(0, 0, 0));
    man.stays(200);
    assert!(man.rope().rope.is_asleep());
    assert!(near(man.end(), at(60, 0, 60), 5), "{:?}", man.end());
    man.walks = 1;
    man.stays(10);
    assert!(man.end().x > Fx::from_int(64), "{:?}", man.end());
    assert!(!man.rope().rope.is_asleep());
    man.stays(40);
    man.walks = 0;
    man.stays(1_800);
    assert!(man.rope().rope.is_asleep());
}

#[test]
fn a_bell_rope_is_pulled_down_and_tells_it_once() {
    let rope = r#"{"id": "rope-a", "kind": "rope", "name": "Bell", "at": [80, 0, 330], "set": {"length": 200, "gives": 20, "pull_sound": "bell.wav"}}"#;
    let mut man = level(&[], &[rope], at(0, 0, 0));
    man.stays(100);
    assert_eq!(man.takes_hold().as_deref(), Some("rope-a"));
    man.stays(30);
    assert_eq!(man.count("pulled"), 0);
    for pitch in 0..40 {
        man.view = [-pitch, 0];
        man.tick();
    }
    assert_eq!(man.count("pulled"), 1, "{:?}", man.told);
    assert!(man.says("rope-a", "is_pulled"));
    assert_eq!(man.heard, ["bell.wav"]);
    man.lets_go();
    man.stays(200);
    assert!(!man.says("rope-a", "is_pulled"));
    assert_eq!(man.count("pulled"), 1);
}

#[test]
fn a_rope_carries_a_crate_until_it_is_cut_or_drops_it() {
    let rope = r#"{"id": "rope-a", "kind": "rope", "name": "Rope", "at": [0, 0, 400], "set": {"length": 200, "holds": "loose_thing-a", "look": "chain", "cut_sound": "snap.wav"}}"#;
    let load = r#"{"id": "loose_thing-a", "kind": "loose_thing", "name": "Crate", "at": [60, 0, 190], "set": {"model": "crate.glb", "size": [40, 40, 40], "weight": 60}}"#;
    for (action, event) in [("cut", "cut"), ("drop", "dropped")] {
        let mut man = level(&[], &[rope, load], at(-900, 0, 0));
        man.stays(2_400);
        assert!(man.says("rope-a", "is_loaded"));
        assert!(near(man.end(), at(0, 0, 200), 6), "{:?}", man.end());
        man.acts("rope-a", action);
        man.stays(300);
        assert!(!man.says("rope-a", "is_loaded"));
        let load = man.game.world.query::<Body>()[0].1;
        assert!(load.place.at.z < Fx::ONE, "{load:?}");
        assert_eq!(man.told.first().map(String::as_str), Some(event));
        assert_eq!(man.heard.first().map(String::as_str), Some("snap.wav"));
    }
}

#[test]
fn a_trolley_follows_his_hand() {
    let trolley = r#"{"id": "trolley-a", "kind": "trolley", "name": "Trolley", "at": [100, 0, 0]}"#;
    let mut man = level(&[], &[trolley], at(0, 0, 0));
    man.stays(30);
    man.view = [-35, 0];
    assert_eq!(man.takes_hold().as_deref(), Some("trolley-a"));
    man.walks = 1;
    man.stays(180);
    let trolley = man.game.world.query::<Body>()[0].1;
    assert!(trolley.place.at.x > Fx::from_int(300), "{trolley:?}");
    assert!(trolley.place.at.y.abs() < Fx::from_int(20), "{trolley:?}");
    assert!(man.says("trolley-a", "is_held"));
}

#[test]
fn a_saved_room_of_ropes_and_carts_goes_on_the_same() {
    let rope = r#"{"id": "rope-a", "kind": "rope", "name": "Rope", "at": [0, 300, 400], "set": {"length": 200, "holds": "loose_thing-a"}}"#;
    let load = r#"{"id": "loose_thing-a", "kind": "loose_thing", "name": "Crate", "at": [60, 300, 190], "set": {"model": "crate.glb", "weight": 60}}"#;
    let trolley =
        r#"{"id": "trolley-a", "kind": "trolley", "name": "Trolley", "at": [100, -300, 0]}"#;
    let things = [CART, rope, load, trolley];
    let mut man = level(&TRACK, &things, at(-390, 0, 0));
    man.acts("rail-b", "set_aside");
    man.walks = 1;
    man.stays(150);
    let (parts, tick) = (man.game.save(), man.game.tick);
    let mut other = level(&TRACK, &things, at(-390, 0, 0));
    other.took_back(parts, tick);
    (other.movement, other.feet, other.walks) = (man.movement, man.feet, 1);
    assert_eq!(other.hash(), man.hash());
    for _ in 0..200 {
        man.tick();
        other.tick();
    }
    assert_eq!(other.hash(), man.hash());
    assert!(man.game.world.query::<RailState>()[1].1.is_aside);
}

const LOAD: &str = r#"{"id": "loose_thing-a", "kind": "loose_thing", "name": "Load", "at": [200, 0, 0], "set": {"model": "crate.glb", "size": [60, 60, 60], "weight": 120}}"#;
const WINCH: &str = r#"{"id": "rope-a", "kind": "rope", "name": "Winch", "at": [200, 0, 360], "set": {"length": 300, "holds": "loose_thing-a", "winds_to": 100, "winds_at": 60, "wind_sound": "winds.wav"}}"#;
const WINCH_WHEEL: &str = r#"{"id": "wheel-a", "kind": "wheel", "name": "Wheel", "at": [60, 0, 150], "turn": [0, 180, 0], "set": {"model": "wheel.glb", "turns": 2, "drives": "rope-a"}}"#;
const RUNS_BACK: (&str, &str) = ("\"winds_to\"", "\"runs_back\": 200, \"winds_to\"");

impl Man {
    fn load(&self) -> Location {
        let plan = self.game.world.query::<LooseState>();
        self.game.world.get::<Body>(plan[0].0).unwrap().place.at
    }

    fn long(&self) -> Fx {
        self.rope().winch.as_ref().unwrap().long
    }

    fn reads(&mut self, id: &str, reading: &str) -> Kept {
        let id = Thing::Object(id.to_string());
        self.in_the_room(|room| room.read(&id, reading)).unwrap()
    }

    fn turns_the_wheel(&mut self, way: i32, ticks: u32) {
        let circle = |step: u32| {
            let turn = Fx::from_int(way * (step as i32 % 36) * 10);
            let axes = Axes::from_degrees(Fx::ZERO, turn, Fx::ZERO).forward;
            [axes.x, axes.y].map(|it| (it * Fx::from_int(150)).floor_to_int() as i32)
        };
        for step in 0..ticks {
            let [yaw, pitch] = circle(step);
            self.game.objects.move_hand(yaw, pitch);
            self.tick();
        }
    }
}

fn load_is_at(man: &Man, height: i32) {
    let load = man.load();
    assert!(near(load, at(200, 0, height), 4), "{load:?}, not {height}");
}

#[test]
fn a_winch_lifts_its_load_holds_it_and_lets_it_down() {
    let mut man = level(&[], &[LOAD, WINCH], at(-300, 0, 0));
    man.stays(60);
    load_is_at(&man, 0);
    assert!(man.told.is_empty(), "{:?}", man.told);
    man.acts("rope-a", "wind_up");
    man.stays(100);
    man.acts("rope-a", "stop");
    man.stays(5);
    load_is_at(&man, 100);
    let held = man.load();
    assert_eq!(man.reads("rope-a", "percent_wound"), Kept::Whole(50));
    man.stays(240);
    assert!(near(man.load(), held, 1), "{:?}", man.load());
    assert!(!man.says("rope-a", "is_fully_wound"));
    man.acts("rope-a", "wind_up");
    man.stays(150);
    load_is_at(&man, 200);
    assert!(man.says("rope-a", "is_fully_wound"));
    assert_eq!(man.count("fully_wound"), 1);
    man.acts("rope-a", "let_out");
    man.stays(240);
    load_is_at(&man, 0);
    assert_eq!((man.count("fully_wound"), man.count("fully_out")), (1, 1));
    assert_eq!(man.heard.iter().filter(|it| *it == "winds.wav").count(), 16);
}

#[test]
fn a_winch_whose_load_runs_back_drops_it_to_the_floor_after_stop() {
    let winch = WINCH.replace(RUNS_BACK.0, RUNS_BACK.1);
    let mut man = level(&[], &[LOAD, &winch], at(-300, 0, 0));
    man.acts("rope-a", "wind_up");
    man.stays(300);
    load_is_at(&man, 200);
    man.acts("rope-a", "stop");
    man.stays(20);
    assert!(man.load().z < Fx::from_int(199), "{:?}", man.load());
    assert!(man.load().z > Fx::from_int(150), "{:?}", man.load());
    man.stays(180);
    load_is_at(&man, 0);
    assert!(man.long() > Fx::from_int(290), "{:?}", man.long());
}

#[test]
fn a_wheel_winds_a_rope_which_holds_or_turns_the_wheel_back() {
    for runs_back in [false, true] {
        let winch = if runs_back {
            WINCH.replace(RUNS_BACK.0, RUNS_BACK.1)
        } else {
            WINCH.to_string()
        };
        let mut man = level(&[], &[LOAD, &winch, WINCH_WHEEL], Location::default());
        man.stays(20);
        man.view = [-5, 0];
        assert_eq!(man.takes_hold().as_deref(), Some("wheel-a"));
        man.turns_the_wheel(-1, 200);
        let way = if man.long() == Fx::from_int(300) {
            1
        } else {
            -1
        };
        man.turns_the_wheel(way, 300);
        let wound = man.load().z;
        assert!(wound > Fx::from_int(100), "{wound:?}, {runs_back}");
        man.lets_go();
        man.stays(240);
        let turned = man.reads("wheel-a", "percent_open");
        if runs_back {
            load_is_at(&man, 0);
            assert!(percent(&turned) < 8, "{turned:?}");
        } else {
            assert!(man.load().z >= wound - Fx::ONE, "{:?}", man.load());
            assert!(percent(&turned) > 50, "{turned:?}");
        }
        man.acts("rope-a", "wind_up");
        man.stays(30);
        assert!(runs_back == (man.load().z < Fx::from_int(5)));
    }
}

#[test]
fn a_winch_waits_while_its_load_is_caught_and_goes_on_when_it_is_cut() {
    let mut man = level(&[], &[LOAD, WINCH], at(-300, 0, 0));
    let roof = (at(200, 0, 170), at(100, 100, 10));
    let ground = (at(0, 0, -10), at(2_000, 1_000, 10));
    man.game = Game::new(read(&[LOAD, WINCH]), Closures::default()).among(solids(&[ground, roof]));
    man.acts("rope-a", "wind_up");
    man.stays(400);
    assert!(man.load().z < Fx::from_int(104), "{:?}", man.load());
    assert!(man.long() > Fx::from_int(195), "{:?}", man.long());
    assert_eq!(man.count("fully_wound"), 0);
    man.acts("rope-a", "cut");
    man.stays(200);
    load_is_at(&man, 0);
    assert_eq!(man.count("fully_wound"), 1);
}

#[test]
fn a_rope_without_a_winch_says_so_and_a_save_keeps_the_winding() {
    let plain = WINCH.replace("\"winds_to\": 100, ", "");
    let mut man = level(&[], &[LOAD, &plain], at(-300, 0, 0));
    assert_eq!(man.reads("rope-a", "percent_wound"), Kept::Whole(0));
    man.acts("rope-a", "wind_up");
    man.stays(60);
    load_is_at(&man, 0);

    let winch = WINCH.replace(RUNS_BACK.0, RUNS_BACK.1);
    for (action, ticks) in [("wind_up", 50), ("stop", 170)] {
        let mut man = level(&[], &[LOAD, &winch], at(-300, 0, 0));
        man.acts("rope-a", "wind_up");
        man.stays(150);
        man.acts("rope-a", action);
        man.stays(ticks / 5);
        let (parts, tick) = (man.game.save(), man.game.tick);
        let (movement, feet) = (man.movement, man.feet);
        man.stays(ticks);
        let after = man.hash();
        let mut again = level(&[], &[LOAD, &winch], at(-300, 0, 0));
        again.took_back(parts, tick);
        (again.movement, again.feet) = (movement, feet);
        again.stays(ticks);
        assert_eq!(again.hash(), after, "{action}");
    }
}

fn percent(kept: &Kept) -> i64 {
    match kept {
        Kept::Whole(whole) => *whole,
        _ => -1,
    }
}
