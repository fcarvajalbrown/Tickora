mod support;

use support::{Closures, Game, at, read, solids};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_objects::{Hands, Kept, LampState, Seen, Thing, WaterState};
use tickora_physics::{
    Axes, Body, CharacterInput, CharacterMovement, CharacterTuning, Passenger, Size,
};

const SURFACE: i32 = -20;

fn water(set: &str) -> String {
    format!(
        r#"{{"id": "water-a", "kind": "water", "name": "Pool", "at": [300, 0, -160],
        "set": {{"size": [1000, 2000, 280], "step_sound": "wade.wav", "splash_sound": "splash.wav"{set}}}}}"#
    )
}

fn hall() -> Vec<(Location, Location)> {
    let mut blocks = vec![
        (at(0, 0, -310), at(1_200, 1_000, 10)),
        (at(-400, 0, -150), at(200, 1_000, 150)),
    ];
    blocks.extend((1..=12).map(|step| {
        let half = 25 * step / 2;
        (at(400 + 30 * step, 0, -300 + half), at(15, 1_000, half))
    }));
    blocks.push((at(1_000, 0, -150), at(225, 1_000, 150)));
    blocks
}

fn body() -> CharacterTuning {
    CharacterTuning::default()
}

struct Man {
    game: Game<Closures>,
    movement: CharacterMovement,
    feet: Location,
    input: CharacterInput,
    heard: Vec<String>,
    told: Vec<String>,
}

fn man(objects: &[&str], feet: Location) -> Man {
    Man {
        game: Game::new(read(objects), Closures::default()).among(solids(&hall())),
        movement: CharacterMovement::standing(&body(), feet),
        feet,
        input: CharacterInput::default(),
        heard: Vec::new(),
        told: Vec::new(),
    }
}

impl Man {
    fn eye(&self) -> Location {
        self.movement.eye(self.feet)
    }

    fn tick(&mut self) {
        let body = body();
        let game = &mut self.game;
        let (world, physics) = (&mut game.world, &mut game.physics);
        let objects = &mut game.objects;
        objects.run_functions(world, &mut game.rng, &mut game.functions);
        objects.move_things(world, physics, &[]).unwrap();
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
        objects.move_the_player(world, physics, &body, him, &self.input);
        objects
            .after_physics(world, physics, &body, self.feet)
            .unwrap();
        let seen = Seen {
            feet: self.feet,
            eye: self.movement.eye(self.feet),
            gaze: Axes::from_degrees(Fx::ZERO, Fx::ZERO, Fx::ZERO).forward,
            creatures: &[],
            is_clear: &|_, _| true,
        };
        objects.look_around(world, &seen);
        let sounds = objects.sounds().iter();
        self.heard.extend(sounds.map(|it| it.file.clone()));
        let new = objects.trace().filter(|it| it.tick == game.tick);
        let new = new.filter(|it| it.what == "happened");
        self.told.extend(new.filter_map(|it| it.event.clone()));
        game.tick += 1;
        objects.begin_tick(game.tick);
    }

    fn goes(&mut self, input: CharacterInput, ticks: u32) {
        self.input = input;
        (0..ticks).for_each(|_| self.tick());
    }

    fn goes_until(&mut self, input: CharacterInput, is_there: impl Fn(&Man) -> bool) {
        self.input = input;
        for _ in 0..1_200 {
            if is_there(self) {
                return;
            }
            self.tick();
        }
        panic!("he got no further than {:?}", self.feet);
    }

    fn acts(&mut self, id: &str, action: &str) {
        let mut room = tickora_objects::Room::with(std::mem::take(&mut self.game.objects));
        room.world = std::mem::take(&mut self.game.world);
        room.act(&Thing::Object(id.to_string()), action).unwrap();
        self.game.objects = room.objects;
        self.game.world = room.world;
    }

    fn reads(&mut self, reading: &str) -> Kept {
        let mut room = tickora_objects::Room::with(std::mem::take(&mut self.game.objects));
        room.world = std::mem::take(&mut self.game.world);
        let pool = Thing::Object("water-a".to_string());
        let answer = room.read(&pool, reading).unwrap();
        self.game.objects = room.objects;
        self.game.world = room.world;
        answer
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
}

fn ahead(yaw: i32, pitch: i32) -> CharacterInput {
    CharacterInput {
        forward: 1,
        yaw: Fx::from_int(yaw),
        pitch: Fx::from_int(pitch),
        ..CharacterInput::default()
    }
}

const REST: CharacterInput = CharacterInput {
    forward: 0,
    right: 0,
    lean: None,
    yaw: Fx::ZERO,
    pitch: Fx::ZERO,
    running: false,
    crouching: false,
    jumping: false,
};

#[test]
fn he_falls_in_swims_dives_and_climbs_out_over_the_edge() {
    let pool = water("");
    let mut man = man(&[&pool], at(-260, 0, 0));
    man.goes(ahead(0, 0), 120);
    assert_eq!(man.told[0], "entered");
    assert_eq!(man.heard, ["splash.wav"]);
    man.goes(REST, 240);
    let above = man.eye().z - Fx::from_int(SURFACE);
    assert!(above > Fx::from_int(8) && above < Fx::from_int(14));
    man.told.clear();
    man.goes(ahead(0, -60), 60);
    assert_eq!(man.reads("is_under"), Kept::Flag(true));
    assert_eq!(man.told, ["went_under"]);
    man.goes(REST, 400);
    assert_eq!(man.told, ["went_under", "came_up"]);
    man.goes_until(ahead(180, 0), |man| man.feet.x < Fx::from_int(-250));
    assert_eq!(man.told, ["went_under", "came_up", "left"]);
    assert!(man.feet.z.abs() < Fx::from_ratio(1, 10));
    assert!(man.feet.x < Fx::from_int(-200));
    assert_eq!(man.movement.size, Size::Standing);
    assert!(!man.game.objects.is_climbing());
}

#[test]
fn he_walks_out_over_stairs_that_lie_under_the_water() {
    let pool = water("");
    let mut man = man(&[&pool], at(200, 0, -190));
    man.goes_until(ahead(0, 0), |man| man.feet.x > Fx::from_int(800));
    assert!(man.feet.z.abs() < Fx::from_ratio(1, 10));
    assert!(man.feet.x > Fx::from_int(780));
    assert_eq!(man.reads("is_occupied"), Kept::Flag(false));
}

#[test]
fn wading_slows_him_by_depth_and_his_steps_grow_louder() {
    let went = |level: i32| {
        let pool = water(&format!(r#", "level": {level}"#));
        let mut man = man(&[&pool], at(-100, 0, -300));
        man.goes(ahead(0, 0), 60);
        let him = (man.feet, man.eye());
        let world = &man.game.world;
        let step = man.game.objects.wet_step(world, &body(), him, Fx::ONE);
        (man.feet.x, step.map(|it| it.loudness))
    };
    let (dry, unheard) = went(0);
    let (ankles, soft) = went(10);
    let (waist, loud) = went(40);
    assert_eq!(unheard, None);
    assert!(dry > ankles && ankles > waist);
    assert!(soft.unwrap() > Fx::ONE && loud.unwrap() > soft.unwrap());
}

#[test]
fn water_rises_and_sinks_and_a_save_in_between_goes_on_the_same() {
    let pool = water(r#", "level": 25, "low_level": 25, "moves_at": 60"#);
    let raft = r#"{"id": "loose_thing-a", "kind": "loose_thing", "at": [100, 300, -300],
        "set": {"model": "crate.glb", "size": [60, 60, 60], "weight": 40}}"#;
    let mut man = man(&[&pool, raft], at(-260, 0, 0));
    man.goes(REST, 60);
    assert_eq!(man.reads("percent_full"), Kept::Hundredths(2_500));
    man.acts("water-a", "rise");
    man.goes(REST, 90);
    assert_eq!(man.reads("is_rising"), Kept::Flag(true));
    let saved = man.game.save();
    let mut again = self::man(&[&pool, raft], at(-260, 0, 0));
    again.game.load(saved).unwrap();
    again.game.tick = man.game.tick;
    (again.movement, again.feet) = (man.movement, man.feet);
    assert_eq!(again.hash(), man.hash());
    man.goes(REST, 400);
    again.goes(REST, 400);
    assert_eq!(again.hash(), man.hash());
    assert!(man.told.contains(&"full".to_string()));
    let raft_at = |man: &Man| man.game.world.query::<Body>()[0].1.place.at.z;
    assert!(
        raft_at(&man) > Fx::from_int(-70),
        "{}",
        raft_at(&man).to_f64()
    );
    man.acts("water-a", "sink");
    man.goes(REST, 30);
    man.acts("water-a", "stop");
    let held = man.reads("percent_full");
    man.goes(REST, 30);
    assert_eq!(man.reads("percent_full"), held);
    man.acts("water-a", "sink");
    man.goes(REST, 500);
    assert!(man.told.contains(&"low".to_string()));
    assert!(raft_at(&man) < Fx::from_int(-225));
}

#[test]
fn a_lamp_goes_out_as_the_water_reaches_it_and_is_not_lit_there() {
    let pool = water(r#", "level": 10, "moves_at": 100"#);
    let lamp = |id: &str, marked: bool| {
        format!(
            r#"{{"id": "point_light-{id}", "kind": "point_light", "at": [100, 0, -150], "set": {{"goes_out_in_water": {marked}, "out_sound": "hiss.wav"}}}}"#
        )
    };
    let (marked, plain) = (lamp("a", true), lamp("b", false));
    let mut man = man(&[&marked, &plain, &pool], at(-260, 0, 0));
    man.goes(REST, 10);
    let lit = |man: &Man| -> Vec<bool> {
        let lamps = man.game.world.query::<LampState>().into_iter();
        lamps.map(|(_, it)| it.lit).collect()
    };
    assert_eq!(lit(&man), [true, true]);
    man.acts("water-a", "rise");
    man.goes(REST, 300);
    assert_eq!(lit(&man), [false, true]);
    assert_eq!(man.heard, ["hiss.wav"]);
    man.acts("point_light-a", "light");
    assert_eq!(lit(&man), [false, true]);
}

#[test]
fn a_wheel_and_a_lift_raise_the_water_as_far_as_they_go() {
    let wheel = r#"{"id": "wheel-a", "kind": "wheel", "at": [-300, 300, 120],
        "set": {"model": "wheel.glb", "drives": "water-a"}}"#;
    let lift = r#"{"id": "lift-a", "kind": "lift", "at": [-400, 500, 0],
        "set": {"model": "lift.glb", "moves": [0, 0, 200]}}"#;
    let turned = water(r#", "level": 20, "low_level": 20, "moves_at": 200"#);
    let carried = water(r#", "level": 20, "low_level": 20, "moves_at": 200, "follows": "lift-a""#);
    for (mover, pool, up, down) in [
        (wheel, &turned, "open", "shut"),
        (lift, &carried, "go_up", "go_down"),
    ] {
        let id = if mover == wheel { "wheel-a" } else { "lift-a" };
        let mut man = man(&[mover, pool], at(-260, 0, 0));
        man.goes(REST, 60);
        assert_eq!(man.reads("percent_full"), Kept::Hundredths(2_000));
        man.acts(id, up);
        man.goes(REST, 600);
        assert_eq!(man.reads("percent_full"), Kept::Hundredths(10_000), "{id}");
        man.acts("water-a", "sink");
        man.acts(id, down);
        man.goes(REST, 600);
        assert_eq!(man.reads("percent_full"), Kept::Hundredths(2_000), "{id}");
    }
}

fn hunted(level: i32) -> Game<Closures> {
    let pool = water(&format!(r#", "level": {level}"#));
    let beast = r#"{"id": "creature-a", "kind": "creature", "at": [-300, 0, 0],
        "set": {"hears_to": 5000, "step_sound": "claw.wav"}}"#;
    let mut game = Game::new(read(&[beast, &pool]), Closures::default()).among(solids(&hall()));
    for tick in 0..900 {
        if tick % 60 == 0 {
            game.noises.push(Noise::new(at(1_000, 0, 0), Fx::ONE));
        }
        game.step(at(1_000, 0, 0), None);
    }
    game
}

#[test]
fn a_creature_stays_out_of_deep_water() {
    let game = hunted(100);
    let surface = Fx::from_int(SURFACE);
    let depth = surface - game.creature().at.z;
    assert!(depth < Fx::from_int(125), "{}", depth.to_f64());
}

#[test]
fn a_level_keeps_no_state_of_water_it_does_not_have() {
    let game = Game::new(read(&[]), Closures::default());
    assert!(game.world.query::<WaterState>().is_empty());
}
