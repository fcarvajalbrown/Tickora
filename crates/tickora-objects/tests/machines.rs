mod support;

use support::{Closures, Game, at, level_with, read, solids};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::save::Parts;
use tickora_objects::{
    CrankState, DoorState, Hands, Kept, LiftState, Prompt, Seen, Standing, Thing, Walk,
    taken_while_playing,
};
use tickora_physics::{
    Axes, Body, Channel, CharacterInput, CharacterMovement, CharacterTuning, Eye, Passenger,
    QueryParams,
};
use tickora_project::{Hundredths, Kinds, ObjectId, Value};

const LADDER: &str = r#"{"id": "ladder-a", "kind": "ladder", "name": "Ladder", "at": [100, 0, 0],
    "set": {"sound": "hold.wav", "rung_sound": "rung.wav"}}"#;
const LEDGE: &str = r#"{"id": "ledge-a", "kind": "ledge", "name": "Ledge", "at": [100, 0, 0],
    "set": {"height": 250, "sound": "hold.wav"}}"#;
const LIFT: &str = r#"{"id": "lift-a", "kind": "lift", "name": "Lift", "at": [0, 0, 0],
    "set": {"model": "lift.glb", "moves": [0, 0, 200], "start_sound": "sets_off.wav", "moving_sound": "hums.wav", "stop_sound": "stops.wav"}}"#;
const LEVER: &str = r#"{"id": "lever-a", "kind": "lever", "name": "Lever", "at": [80, 0, 110], "turn": [0, 180, 0],
    "set": {"model": "lever.glb", "pull_sound": "clack.wav", "back_sound": "click.wav", "locked_sound": "rattle.wav"}}"#;
const WHEEL: &str = r#"{"id": "wheel-a", "kind": "wheel", "name": "Valve", "at": [80, 0, 120], "turn": [0, 180, 0],
    "set": {"model": "wheel.glb", "turns": 2, "turn_sound": "creak.wav", "end_sound": "thud.wav"}}"#;
const DOOR: &str = r#"{"id": "door-a", "kind": "door", "name": "Gate", "at": [500, 500, 0],
    "set": {"model": "door.glb", "opens_by": "drag", "open_sound": "open.wav", "shut_sound": "shut.wav"}}"#;

struct Man {
    game: Game<Closures>,
    movement: CharacterMovement,
    feet: Location,
    yaw: i32,
    pitch: i32,
    walks: i8,
    heard: Vec<String>,
    told: Vec<String>,
}

fn body() -> CharacterTuning {
    CharacterTuning::default().among_loose_things()
}

fn man(objects: &[&str], feet: Location, has_wall: bool) -> Man {
    let ground = (at(0, 0, -10), at(1_000, 1_000, 10));
    let wall = (at(200, 0, 125), at(100, 200, 125));
    let blocks = [ground, wall];
    let blocks = &blocks[..if has_wall { 2 } else { 1 }];
    Man {
        game: Game::new(read(objects), Closures::default()).among(solids(blocks)),
        movement: CharacterMovement::standing(&body(), feet),
        feet,
        yaw: 0,
        pitch: 0,
        walks: 0,
        heard: Vec::new(),
        told: Vec::new(),
    }
}

impl Man {
    fn eye(&self) -> Eye {
        Eye {
            at: self.movement.eye(self.feet),
            pitch: Fx::from_int(self.pitch),
            yaw: Fx::from_int(self.yaw),
        }
    }

    fn looks_at(&self) -> Option<(String, Prompt)> {
        let eye = self.eye();
        let seen = Seen {
            feet: self.feet,
            eye: eye.at,
            gaze: Axes::from_degrees(eye.pitch, eye.yaw, Fx::ZERO).forward,
            creatures: &[],
            is_clear: &|_, _| true,
        };
        self.game.objects.in_hand(&self.game.world, &seen)
    }

    fn uses(&mut self) -> Option<String> {
        let id = self.looks_at()?.0;
        let eye = self.eye();
        let game = &mut self.game;
        let (world, physics) = (&mut game.world, &mut game.physics);
        let objects = &mut game.objects;
        let climbs = objects.begin_climb(
            (&mut *world, &mut *physics),
            &id,
            &body(),
            &mut self.movement,
            self.feet,
        );
        if !climbs && !objects.grab(world, physics, &id, &eye, (self.feet, None)) {
            objects.use_object(world, &id);
        }
        Some(id)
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
        let standing = Standing {
            feet: self.feet,
            radius: body.radius,
            height: body.standing_height,
        };
        objects.run_functions(world, &mut game.rng, &mut game.functions);
        objects.move_things(world, physics, &[standing]).unwrap();
        let walk = Walk {
            feet: self.feet,
            forward: Fx::from_int(self.walks.into()),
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
        let input = CharacterInput {
            forward: self.walks,
            yaw: Fx::from_int(self.yaw),
            ..CharacterInput::default()
        };
        let him = (&mut self.movement, &mut self.feet);
        if !objects.climb(world, physics, &body, him, &input) {
            let on = QueryParams::on(Channel::Characters);
            let feet = &mut self.feet;
            let step = self.movement.step(physics, &body, feet, &input, &on);
            self.movement.press_down(physics, &body, self.feet, &step);
        }
        objects
            .after_physics(world, physics, &body, self.feet)
            .unwrap();
        let sounds = objects.sounds().iter();
        self.heard.extend(sounds.map(|it| it.file.clone()));
        let new = objects.trace().filter(|it| it.tick == game.tick);
        let new = new.filter(|it| it.what == "happened");
        self.told.extend(new.filter_map(|it| it.event.clone()));
        game.tick += 1;
        objects.begin_tick(game.tick);
    }

    fn moves_the_mouse(&mut self, yaw: i32, pitch: i32) {
        self.game.objects.move_hand(yaw, pitch);
        self.tick();
    }

    fn circles(&mut self, step: i32, ticks: i32) {
        for tick in 0..ticks {
            let way = Axes::from_degrees(Fx::ZERO, Fx::from_int(tick * step), Fx::ZERO).forward;
            let [yaw, pitch] = [way.x, way.y].map(|part| part * Fx::from_int(300));
            self.moves_the_mouse(yaw.floor_to_int() as i32, pitch.floor_to_int() as i32);
        }
    }

    fn acts(&mut self, id: &str, action: &str) {
        let action = action.to_string();
        let id = id.to_string();
        let mut room = tickora_objects::Room::with(std::mem::take(&mut self.game.objects));
        room.world = std::mem::take(&mut self.game.world);
        room.act(&Thing::Object(id), &action).unwrap();
        self.game.objects = room.objects;
        self.game.world = room.world;
    }

    fn reads(&mut self, id: &str, reading: &str) -> Kept {
        let mut room = tickora_objects::Room::with(std::mem::take(&mut self.game.objects));
        room.world = std::mem::take(&mut self.game.world);
        let answer = room.read(&Thing::Object(id.to_string()), reading).unwrap();
        self.game.objects = room.objects;
        self.game.world = room.world;
        answer
    }

    fn crank(&self) -> CrankState {
        self.game.world.query::<CrankState>()[0].1.clone()
    }

    fn lift(&self) -> Fx {
        self.game.world.query::<Body>()[0].1.place.at.z
    }

    fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        hasher.write_u64(self.game.hash());
        self.game.physics.hash_into(&mut hasher);
        for part in [self.feet.x, self.feet.y, self.feet.z] {
            part.hash_into(&mut hasher);
        }
        hasher.finish()
    }

    fn save(&self) -> Parts {
        self.game.save()
    }

    fn goes_on_from(&mut self, other: &Man) {
        self.game.load(other.save()).unwrap();
        self.game.tick = other.game.tick;
        self.movement = other.movement;
        self.feet = other.feet;
        (self.yaw, self.pitch, self.walks) = (other.yaw, other.pitch, other.walks);
    }
}

#[test]
fn he_climbs_a_ladder_to_the_top_and_every_rung_sounds() {
    let mut man = man(&[LADDER], at(40, 0, 0), true);
    man.stays(5);
    let offer = Prompt::offer("climb");
    assert_eq!(man.looks_at(), Some(("ladder-a".to_string(), offer)));
    man.uses();
    assert_eq!(man.looks_at(), None);
    man.walks = 1;
    man.stays(200);
    man.walks = 0;
    assert_eq!(man.told, ["taken", "reached_top"]);
    assert!(man.feet.z > Fx::from_int(248) && man.feet.x > Fx::from_int(80));
    assert_eq!(man.heard[0], "hold.wav");
    let rungs = man.heard.iter().filter(|it| *it == "rung.wav").count();
    assert!((5..=8).contains(&rungs), "{rungs}");
    assert!(!man.game.objects.is_climbing());
}

#[test]
fn he_lets_go_of_a_ladder_and_falls() {
    let mut man = man(&[LADDER], at(40, 0, 0), true);
    man.uses();
    man.walks = 1;
    man.stays(90);
    assert_eq!(man.reads("ladder-a", "is_climbed"), Kept::Flag(true));
    man.game.objects.let_go_of_the_climb();
    man.walks = 0;
    man.stays(90);
    assert_eq!(man.told, ["taken", "let_go"]);
    assert!(man.feet.z < Fx::ONE, "{:?}", man.feet);
    assert_eq!(man.reads("ladder-a", "is_climbed"), Kept::Flag(false));
}

#[test]
fn he_pulls_himself_up_to_a_marked_ledge() {
    let mut man = man(&[LEDGE], at(40, 0, 0), true);
    man.uses();
    man.stays(70);
    assert_eq!(man.told, ["taken", "reached_top"]);
    assert_eq!(man.heard, ["hold.wav"]);
    assert!(man.feet.x > Fx::from_int(140) && man.feet.z > Fx::from_int(248));
}

#[test]
fn a_lift_takes_him_up_when_he_starts_it_and_says_so() {
    let mut man = man(&[LIFT], at(0, 0, 10), false);
    man.pitch = -80;
    man.stays(10);
    let offer = Prompt::offer("start the lift");
    assert_eq!(man.looks_at(), Some(("lift-a".to_string(), offer)));
    man.uses();
    man.stays(20);
    let hums: Vec<_> = man.game.objects.playing(&man.game.world).collect();
    assert!(hums[0].file == "hums.wav" && hums[0].is_loop);
    assert_eq!(man.reads("lift-a", "is_moving"), Kept::Flag(true));
    man.stays(280);
    assert_eq!(man.told, ["sent", "arrived"]);
    assert_eq!(man.heard, ["sets_off.wav", "stops.wav"]);
    assert_eq!(man.lift(), Fx::from_int(200));
    assert!((man.feet.z - Fx::from_int(210)).abs() < Fx::from_int(2));
    assert_eq!(man.reads("lift-a", "is_up"), Kept::Flag(true));
    assert_eq!(man.game.objects.playing(&man.game.world).count(), 0);
}

#[test]
fn a_lift_that_comes_down_on_him_stops_until_he_is_away() {
    let up = LIFT.replace(r#""moves""#, r#""starts_up": true, "moves""#);
    let up = up.replace("[0, 0, 200]", "[0, 0, 260]");
    let mut man = man(&[&up], at(0, 0, 0), false);
    man.stays(5);
    man.acts("lift-a", "go_down");
    man.stays(200);
    assert_eq!(man.told, ["sent", "blocked"]);
    assert_eq!(man.reads("lift-a", "is_blocked"), Kept::Flag(true));
    man.walks = 1;
    man.stays(80);
    man.walks = 0;
    man.stays(300);
    assert_eq!(man.told, ["sent", "blocked", "arrived"]);
    assert!(man.lift().abs() < Fx::from_ratio(1, 10));
}

#[test]
fn a_lever_is_pulled_by_hand_and_goes_to_the_nearer_end() {
    let mut man = man(&[LEVER], at(0, 0, 0), false);
    man.pitch = -15;
    man.stays(3);
    let offer = Prompt::offer("pull");
    assert_eq!(man.looks_at(), Some(("lever-a".to_string(), offer)));
    man.uses();
    man.moves_the_mouse(0, -100);
    man.moves_the_mouse(0, -100);
    man.lets_go();
    man.stays(60);
    assert_eq!(man.crank().at, Fx::ZERO);
    assert_eq!(man.told, ["grabbed", "let_go"]);
    man.uses();
    for _ in 0..40 {
        man.moves_the_mouse(0, -150);
    }
    man.lets_go();
    man.stays(30);
    assert_eq!(man.crank().at, Fx::from_int(80));
    assert_eq!(man.reads("lever-a", "is_pulled"), Kept::Flag(true));
    man.acts("lever-a", "push_back");
    man.stays(60);
    assert_eq!(
        man.told[2..],
        ["grabbed", "pulled", "let_go", "pushed_back"]
    );
    assert_eq!(man.heard, ["clack.wav", "click.wav"]);
}

#[test]
fn a_lever_springs_back_or_sticks_or_does_not_move() {
    for (setting, told) in [
        ("springs_back", vec!["pulled", "pushed_back"]),
        ("sticks", vec!["pulled"]),
        ("starts_pulled", vec![]),
    ] {
        let set = format!(r#""set": {{"{setting}": true, "#);
        let mut man = man(&[&LEVER.replace(r#""set": {"#, &set)], at(0, 0, 0), false);
        man.acts("lever-a", "pull");
        man.stays(120);
        assert_eq!(man.told, told, "{setting}");
        assert_eq!(man.crank().locked, setting == "sticks");
    }
    let locked = LEVER.replace(r#""set": {"#, r#""set": {"locked": true, "#);
    let mut man = man(&[&locked], at(0, 0, 0), false);
    man.pitch = -15;
    assert_eq!(
        man.looks_at().unwrap().1,
        Prompt::notice("it does not move")
    );
    man.uses();
    assert_eq!(man.game.objects.said(), Some("It will not move."));
    assert_eq!(man.game.objects.in_his_hand(), None);
    man.stays(2);
    assert_eq!(man.told, ["tried_locked"]);
    assert_eq!(man.heard, ["rattle.wav"]);
}

#[test]
fn a_valve_of_two_turns_opens_against_the_clock_and_stops_at_both_ends() {
    let mut man = man(&[WHEEL], at(0, 0, 0), false);
    man.pitch = -20;
    man.stays(3);
    let offer = Prompt::offer("turn");
    assert_eq!(man.looks_at(), Some(("wheel-a".to_string(), offer)));
    man.uses();
    man.circles(-12, 30);
    assert_eq!(man.crank().at, Fx::ZERO);
    for _ in 0..30 {
        man.moves_the_mouse(300, 0);
    }
    assert_eq!(man.crank().at, Fx::ZERO, "a straight hand turns nothing");
    man.circles(12, 200);
    assert_eq!(man.crank().at, Fx::from_int(720));
    assert_eq!(man.reads("wheel-a", "is_open"), Kept::Flag(true));
    assert_eq!(man.reads("wheel-a", "percent_open"), Kept::Whole(100));
    let turned = man.told.iter().filter(|it| *it == "turned").count();
    assert_eq!(turned, 8);
    assert!(man.told.contains(&"fully_open".to_string()));
    man.circles(-12, 200);
    man.lets_go();
    man.stays(1);
    assert_eq!(man.crank().at, Fx::ZERO);
    assert_eq!(man.reads("wheel-a", "is_shut"), Kept::Flag(true));
    assert_eq!(man.told.last().unwrap(), "let_go");
    assert!(man.told.contains(&"fully_shut".to_string()));
    assert!(man.heard.contains(&"creak.wav".to_string()));
    assert!(man.heard.contains(&"thud.wav".to_string()));
}

fn wheel_that_drives(id: &str) -> String {
    let drives = format!(r#""set": {{"drives": "{id}", "#);
    WHEEL.replace(r#""set": {"#, &drives)
}

#[test]
fn a_door_stands_as_far_open_as_its_wheel_is_turned() {
    let mut man = man(&[DOOR, &wheel_that_drives("door-a")], at(0, 0, 0), false);
    man.pitch = -20;
    let door = |man: &Man| man.game.world.query::<DoorState>()[0].1.clone();
    man.acts("wheel-a", "open");
    man.stays(120);
    let half = door(&man);
    let turned = man.crank().at;
    assert!(turned > Fx::from_int(350) && turned < Fx::from_int(370));
    assert!(half.swing > 15 && half.swing < 25, "{half:?}");
    man.stays(200);
    assert_eq!(door(&man).swing, 40);
    man.acts("wheel-a", "shut");
    man.stays(300);
    assert_eq!(door(&man).swing, 0);
    man.acts("door-a", "open");
    man.stays(5);
    assert_eq!(door(&man).swing, 0, "only its wheel moves it");
    man.acts("door-a", "lock");
    man.acts("wheel-a", "open");
    man.stays(300);
    assert_eq!(door(&man).swing, 0, "a locked door stays shut");
    man.acts("door-a", "unlock");
    man.stays(60);
    assert_eq!(door(&man).swing, 40);
    let doors = man
        .told
        .iter()
        .filter(|it| ["opened", "shut"].contains(&it.as_str()));
    assert_eq!(doors.collect::<Vec<_>>(), ["opened", "shut", "opened"]);
}

#[test]
fn a_lift_stands_as_high_as_its_wheel_is_turned() {
    let mut man = man(&[LIFT, &wheel_that_drives("lift-a")], at(500, 0, 0), false);
    let half = WHEEL.replace(r#""set": {"#, r#""set": {"starts_at": 50, "#);
    assert_ne!(half, WHEEL);
    man.acts("wheel-a", "open");
    man.stays(500);
    assert_eq!(man.lift(), Fx::from_int(200));
    man.acts("wheel-a", "shut");
    man.stays(500);
    assert_eq!(man.lift(), Fx::ZERO);
    let half = half.replace(r#""set": {"#, r#""set": {"drives": "lift-a", "#);
    let mut man = self::man(&[LIFT, &half], at(500, 0, 0), false);
    man.stays(300);
    assert!((man.lift() - Fx::from_int(100)).abs() < Fx::ONE);
}

#[test]
fn saved_halfway_each_of_them_goes_on_the_same() {
    let wheel = wheel_that_drives("door-a");
    for (objects, feet, pitch, walks) in [
        (vec![LADDER], at(40, 0, 0), 0, 1),
        (vec![LEDGE], at(40, 0, 0), 0, 0),
        (vec![LIFT], at(0, 0, 10), -80, 0),
        (vec![LEVER], at(0, 0, 0), -15, 0),
        (vec![DOOR, wheel.as_str()], at(0, 0, 0), -20, 0),
    ] {
        let mut one = man(&objects, feet, pitch == 0);
        one.pitch = pitch;
        one.stays(5);
        assert!(one.uses().is_some(), "{objects:?}");
        one.walks = walks;
        for tick in 0..40 {
            one.moves_the_mouse(((tick % 4) - 2) * 90, -100);
        }
        let mut other = man(&objects, feet, pitch == 0);
        other.goes_on_from(&one);
        for tick in 0..240 {
            assert_eq!(one.hash(), other.hash(), "{objects:?} tick {tick}");
            for man in [&mut one, &mut other] {
                man.moves_the_mouse(((tick % 4) - 2) * 90, -100);
            }
        }
    }
}

#[test]
fn what_makes_the_parts_waits_for_the_next_play_and_the_rest_acts_at_once() {
    let kinds = Kinds::engine();
    let level = level_with("", &[LADDER, LEVER, LIFT, WHEEL]);
    let mut wanted = level.clone();
    let whole = |value: i16| Value::Fixed(Hundredths::whole(value));
    let mut set = |id: &str, name: &str, value: Value| {
        let object = wanted.object_mut(&ObjectId::new(id).unwrap()).unwrap();
        object.set(&kinds, name, value).unwrap();
    };
    set("ladder-a", "height", whole(300));
    set("lever-a", "sticks", Value::Flag(true));
    set("lever-a", "turns_by", whole(60));
    set("lift-a", "speed", whole(120));
    set("lift-a", "starts_up", Value::Flag(true));
    set("wheel-a", "loudness", whole(0));
    set("wheel-a", "turns", whole(5));
    let (_, waits) = taken_while_playing(&level, &wanted, &kinds);
    let waits: Vec<_> = waits.into_iter().flat_map(|it| it.what).collect();
    assert_eq!(waits, ["turns_by", "starts_up", "turns"]);
}

#[test]
fn a_lift_that_is_off_stands_still() {
    let mut man = man(&[LIFT], at(500, 0, 0), false);
    man.acts("lift-a", "go_up");
    man.stays(60);
    man.acts("lift-a", "switch_off");
    man.stays(2);
    let there = man.lift();
    man.stays(30);
    assert_eq!(man.lift(), there);
    let state = man.game.world.query::<LiftState>()[0].1.clone();
    assert!(!state.moves);
    man.acts("lift-a", "switch_on");
    man.stays(200);
    assert_eq!(man.lift(), Fx::from_int(200));
}
