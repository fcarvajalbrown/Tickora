mod support;

use std::collections::BTreeSet;

use support::{Closures, Game, at, read, solids};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::save::Parts;
use tickora_objects::{
    DoorState, HungState, Prompt, Seen, Setup, Standing, Walk, taken_while_playing,
};
use tickora_physics::{Axes, Body, CharacterTuning, Eye};
use tickora_project::{Items, Kinds, Saving, WhileReading};

const CRATE: &str = r#"{"id": "crate-a", "kind": "loose_thing", "name": "Crate", "at": [100, 0, 1],
    "set": {"model": "crate.glb", "weight": 8, "physical_material": "wood", "hit_sound": "knock.wav", "hard_hit_sound": "crash.wav"}}"#;
const HEAVY: &str = r#"{"id": "crate-b", "kind": "loose_thing", "name": "Chest", "at": [100, 0, 1],
    "set": {"model": "crate.glb", "size": [60, 60, 60], "weight": 60}}"#;
const DRAWER: &str = r#"{"id": "drawer-a", "kind": "drawer", "name": "Drawer", "at": [120, 0, 80], "turn": [0, 180, 0],
    "set": {"model": "drawer.glb", "open_sound": "slide.wav", "shut_sound": "shut.wav"}}"#;
const LID: &str = r#"{"id": "lid-a", "kind": "lid", "name": "Lid", "at": [130, 0, 50], "turn": [0, 180, 0],
    "set": {"model": "lid.glb", "shut_sound": "slam.wav"}}"#;
const DOOR: &str = r#"{"id": "door-a", "kind": "door", "name": "Gate", "at": [80, 0, 0], "turn": [0, 180, 0],
    "set": {"model": "door.glb", "opens_by": "drag", "open_sound": "open.wav", "shut_sound": "shut.wav"}}"#;

struct Hand {
    game: Game<Closures>,
    feet: Location,
    yaw: i32,
    pitch: i32,
    walks: i32,
    heard: Vec<String>,
}

fn among(objects: &[&str]) -> Hand {
    let ground = solids(&[(at(0, 0, -10), at(1_000, 1_000, 10))]);
    Hand {
        game: Game::new(read(objects), Closures::default()).among(ground),
        feet: at(0, 0, 0),
        yaw: 0,
        pitch: 0,
        walks: 0,
        heard: Vec::new(),
    }
}

impl Hand {
    fn eye(&self) -> Eye {
        Eye {
            at: Location::new(self.feet.x, self.feet.y, self.feet.z + Fx::from_int(165)),
            pitch: Fx::from_int(self.pitch),
            yaw: Fx::from_int(self.yaw),
        }
    }

    fn seen<T>(&mut self, then: impl FnOnce(&mut Game<Closures>, &Seen, &Eye) -> T) -> T {
        let eye = self.eye();
        let seen = Seen {
            feet: self.feet,
            eye: eye.at,
            gaze: Axes::from_degrees(eye.pitch, eye.yaw, Fx::ZERO).forward,
            creatures: &[],
            is_clear: &|_, _| true,
        };
        then(&mut self.game, &seen, &eye)
    }

    fn prompt(&mut self) -> Option<Prompt> {
        self.seen(|game, seen, _| Some(game.objects.in_hand(&game.world, seen)?.1))
    }

    fn grab(&mut self) -> bool {
        let (feet, eye) = (self.feet, self.eye());
        let looked_at = self.seen(|game, seen, _| game.objects.in_hand(&game.world, seen));
        let Some((id, _)) = looked_at else {
            return false;
        };
        let game = &mut self.game;
        let (world, physics) = (&mut game.world, &mut game.physics);
        game.objects.grab(world, physics, &id, &eye, (feet, None))
    }

    fn let_go(&mut self) {
        let game = &mut self.game;
        game.objects.let_go(&mut game.world, &mut game.physics);
    }

    fn throw(&mut self) {
        let eye = self.eye();
        let game = &mut self.game;
        let (world, physics) = (&mut game.world, &mut game.physics);
        game.objects.throw(world, physics, &eye);
    }

    fn stay(&mut self, ticks: u32) {
        for _ in 0..ticks {
            let eye = self.eye();
            let body = CharacterTuning::default();
            let game = &mut self.game;
            let standing = Standing {
                feet: self.feet,
                radius: body.radius,
                height: body.standing_height,
            };
            let (world, physics) = (&mut game.world, &mut game.physics);
            game.objects
                .move_things(world, physics, &[standing])
                .unwrap();
            let wanted = at(self.walks * 240, 0, 0);
            let walk = Walk {
                feet: self.feet,
                forward: Fx::from_int(self.walks),
                right: Fx::ZERO,
                wanted,
            };
            game.objects.hold_on(world, physics, &eye, &walk);
            physics.step();
            let slowed = game.objects.slowed(physics, body, wanted);
            self.feet.x += Fx::from_int(self.walks) * slowed.walk_speed / Fx::from_int(60);
            game.objects
                .after_physics(world, physics, &body, self.feet)
                .unwrap();
            let sounds = game.objects.sounds().iter();
            self.heard.extend(sounds.map(|it| it.file.clone()));
            game.tick += 1;
            game.objects.begin_tick(game.tick);
        }
    }

    fn pull(&mut self, pitch: i32, ticks: u32) {
        for _ in 0..ticks {
            self.game.objects.move_hand(0, pitch);
            self.stay(1);
        }
    }

    fn place(&self) -> Location {
        self.game.world.query::<Body>()[0].1.place.at
    }

    fn hung(&self) -> HungState {
        self.game.world.query::<HungState>()[0].1.clone()
    }

    fn save(&self) -> Parts {
        self.game.save()
    }

    fn hash(&self) -> (u64, u64) {
        (self.game.hash(), self.game.physics.state_hash())
    }
}

#[test]
fn a_crate_is_picked_up_carried_and_thrown_and_its_blow_is_heard() {
    let mut hand = among(&[CRATE]);
    hand.stay(30);
    assert!(hand.heard.is_empty(), "{:?}", hand.heard);
    hand.pitch = -55;
    assert_eq!(hand.prompt(), Some(Prompt::offer("pick up")));
    assert!(hand.grab());
    assert_eq!(hand.game.objects.in_his_hand(), Some("crate-a"));
    assert_eq!(hand.prompt(), None);
    hand.pitch = 0;
    hand.stay(90);
    assert!(hand.place().z > Fx::from_int(120), "{:?}", hand.place());
    hand.throw();
    assert_eq!(hand.game.objects.in_his_hand(), None);
    let mut loudest = Fx::ZERO;
    for _ in 0..120 {
        hand.stay_and_hear(&mut loudest);
    }
    assert!(hand.place().x > Fx::from_int(250), "{:?}", hand.place());
    assert!(loudest > Fx::from_ratio(1, 2), "{loudest:?}");
    assert_eq!(hand.heard[0], "crash.wav");
    let events: Vec<String> = hand.game.happened().into_iter().map(|it| it.2).collect();
    assert_eq!(&events[..3], ["grabbed", "thrown", "hit_hard"]);
}

impl Hand {
    fn stay_and_hear(&mut self, loudest: &mut Fx) {
        let eye = self.eye();
        let walk = Walk {
            feet: self.feet,
            ..Walk::default()
        };
        let body = CharacterTuning::default();
        let game = &mut self.game;
        let (world, physics) = (&mut game.world, &mut game.physics);
        game.objects.move_things(world, physics, &[]).unwrap();
        game.objects.hold_on(world, physics, &eye, &walk);
        physics.step();
        game.objects
            .after_physics(world, physics, &body, self.feet)
            .unwrap();
        for noise in game.objects.noises() {
            *loudest = (*loudest).max(noise.loudness);
        }
        let sounds = game.objects.sounds().iter();
        self.heard.extend(sounds.map(|it| it.file.clone()));
        game.tick += 1;
        game.objects.begin_tick(game.tick);
    }
}

#[test]
fn a_crate_that_was_set_down_makes_no_noise() {
    let mut hand = among(&[CRATE]);
    hand.stay(10);
    hand.pitch = -55;
    assert!(hand.grab());
    hand.stay(20);
    hand.let_go();
    let mut loudest = Fx::ZERO;
    for _ in 0..60 {
        hand.stay_and_hear(&mut loudest);
    }
    assert!(loudest < Fx::from_ratio(3, 10), "{loudest:?}");
}

#[test]
fn a_heavy_chest_is_dragged_and_slows_the_player() {
    let mut hand = among(&[HEAVY]);
    hand.stay(30);
    hand.pitch = -55;
    assert_eq!(hand.prompt(), Some(Prompt::offer("drag")));
    assert!(hand.grab());
    hand.walks = -1;
    hand.stay(120);
    assert!(hand.place().x < Fx::from_int(40), "{:?}", hand.place());
    let walked = -hand.feet.x;
    assert!(
        walked > Fx::from_int(60) && walked < Fx::from_int(260),
        "{walked:?}"
    );
    assert_eq!(hand.game.objects.in_his_hand(), Some("crate-b"));
}

#[test]
fn a_drawer_follows_the_hand_stops_at_its_end_and_shuts_again() {
    let mut hand = among(&[DRAWER]);
    hand.stay(5);
    hand.pitch = -35;
    assert_eq!(hand.prompt(), Some(Prompt::offer("pull")));
    assert!(hand.grab());
    assert!(hand.game.objects.is_handling());
    hand.pull(-150, 60);
    assert!(hand.hung().open);
    let out = hand.hung().at;
    assert!((out - Fx::from_int(35)).abs() < Fx::ONE, "{out:?}");
    hand.let_go();
    hand.stay(30);
    assert!((hand.hung().at - out).abs() < Fx::ONE);
    assert!(hand.grab());
    hand.pull(150, 60);
    hand.let_go();
    hand.stay(30);
    assert!(!hand.hung().open && hand.hung().at < Fx::ONE);
    assert_eq!(hand.heard, ["slide.wav", "shut.wav"]);
}

#[test]
fn a_lid_let_go_half_way_falls_shut_and_past_its_top_it_stays() {
    let mut hand = among(&[LID]);
    hand.stay(5);
    hand.pitch = -45;
    assert_eq!(hand.prompt(), Some(Prompt::offer("lift")));
    assert!(hand.grab());
    while hand.hung().at < Fx::from_int(50) {
        hand.pull(60, 1);
    }
    hand.let_go();
    hand.stay(150);
    assert!(!hand.hung().open, "{:?}", hand.hung());
    assert_eq!(hand.heard, ["slam.wav"]);
    assert!(hand.grab());
    hand.pull(150, 90);
    hand.let_go();
    hand.stay(90);
    assert!(hand.hung().at > Fx::from_int(95), "{:?}", hand.hung());
}

#[test]
fn a_door_is_pulled_open_by_hand_and_clicks_shut_when_nearly_shut() {
    let mut hand = among(&[DOOR]);
    hand.stay(5);
    assert_eq!(hand.prompt(), Some(Prompt::offer("open the door")));
    assert!(hand.grab());
    hand.pull(120, 40);
    let door = hand.game.world.query::<DoorState>()[0].1.clone();
    let hung = hand.hung();
    assert!(door.is_open(), "{door:?} {hung:?}");
    for _ in 0..120 {
        hand.game.objects.move_hand(120, -60);
        hand.stay(1);
    }
    hand.let_go();
    hand.stay(60);
    let door = hand.game.world.query::<DoorState>()[0].1.clone();
    assert!(!door.is_open(), "{door:?} {:?}", hand.hung());
    assert_eq!(hand.heard, ["open.wav", "shut.wav"]);
}

#[test]
fn saved_while_something_is_held_it_loads_the_same() {
    for (thing, pitch) in [(CRATE, -55), (DRAWER, -35), (HEAVY, -55), (LID, -45)] {
        let make = || among(&[thing]);
        let mut hand = make();
        hand.stay(20);
        hand.pitch = pitch;
        assert!(hand.grab());
        hand.pull(-40, 12);
        let mut again = make();
        again.game.load(hand.save()).unwrap();
        (again.feet, again.pitch, again.game.tick) = (hand.feet, pitch, hand.game.tick);
        assert_eq!(
            again.game.objects.in_his_hand(),
            hand.game.objects.in_his_hand()
        );
        for tick in 0..90 {
            assert_eq!(hand.hash(), again.hash(), "{thing} tick {tick}");
            for one in [&mut hand, &mut again] {
                one.pull(-30, 1);
                if tick == 60 {
                    one.throw();
                }
            }
        }
    }
}

fn changed(hand: &mut Hand, was: &str, wanted: &str) -> Vec<String> {
    let kinds = Kinds::engine();
    let (level, waits) = taken_while_playing(&read(&[was]), &read(&[wanted]), &kinds);
    hand.game.objects.change(&Setup {
        level: &level,
        kinds: &kinds,
        reading: WhileReading::default(),
        saving: Saving::default(),
        sound_ticks: &|_| None,
        animation_ticks: &|_, _| None,
        tree_text: &|_| None,
        machines: &Default::default(),
        nowhere: &BTreeSet::new(),
        file: "",
        items: &Items::default(),
    });
    waits.into_iter().flat_map(|it| it.what).collect()
}

fn with(object: &str, setting: &str) -> String {
    object.replacen("\"set\": {", &format!("\"set\": {{{setting}, "), 1)
}

#[test]
fn a_thing_in_the_hand_is_let_go_when_a_change_forbids_holding_it() {
    let mut hand = among(&[CRATE]);
    hand.stay(10);
    hand.pitch = -55;
    assert!(hand.grab());
    hand.stay(5);
    let before = hand.hash();
    let quieter = with(CRATE, "\"loudness\": 10");
    assert!(changed(&mut hand, CRATE, &quieter).is_empty());
    assert_eq!(hand.hash(), before);
    hand.stay(1);
    assert_eq!(hand.game.objects.in_his_hand(), Some("crate-a"));
    let fixed = with(CRATE, "\"can_be_held\": false");
    assert!(changed(&mut hand, CRATE, &fixed).is_empty());
    hand.stay(1);
    assert_eq!(hand.game.objects.in_his_hand(), None);
    assert_eq!(hand.prompt(), None);
    hand.stay(120);
    assert!(hand.place().z < Fx::from_int(20), "{:?}", hand.place());
}

#[test]
fn what_makes_the_body_of_a_thing_waits_and_the_game_goes_on_unharmed() {
    for (thing, setting, name) in [
        (HEAVY, "\"shape\": \"ball\"", "shape"),
        (DRAWER, "\"weight\": 9", "weight"),
        (DRAWER, "\"opens_to\": 20", "opens_to"),
        (LID, "\"starts_open\": true", "starts_open"),
        (DOOR, "\"opens_to\": 40", "opens_to"),
    ] {
        let mut hand = among(&[thing]);
        let mut unchanged = among(&[thing]);
        hand.stay(5);
        unchanged.stay(5);
        let wanted = with(thing, setting);
        assert_eq!(changed(&mut hand, thing, &wanted), [name], "{thing}");
        hand.stay(30);
        unchanged.stay(30);
        assert_eq!(hand.hash(), unchanged.hash(), "{thing}");
    }
}

#[test]
fn a_door_becomes_one_to_drag_or_stops_being_one_at_the_next_play_only() {
    let pressed = DOOR.replace("\"opens_by\": \"drag\"", "\"opens_by\": \"hand\"");
    let by_events = DOOR.replace("\"opens_by\": \"drag\"", "\"opens_by\": \"events\"");
    for (was, wanted, waits) in [
        (DOOR, pressed.as_str(), true),
        (pressed.as_str(), DOOR, true),
        (pressed.as_str(), by_events.as_str(), false),
    ] {
        let mut hand = among(&[was]);
        hand.stay(5);
        let found = changed(&mut hand, was, wanted);
        assert_eq!(found, vec!["opens_by"; usize::from(waits)]);
        hand.stay(30);
        assert_eq!(hand.prompt().is_some(), waits);
    }
}

#[test]
fn a_door_that_is_pulled_takes_changes_and_stays_in_the_hand() {
    let mut hand = among(&[DOOR]);
    hand.stay(5);
    assert!(hand.grab());
    hand.pull(120, 20);
    let at = hand.hung().at;
    let quieter = with(DOOR, "\"loudness\": 5, \"locked_text\": \"Stuck.\"");
    assert!(changed(&mut hand, DOOR, &quieter).is_empty());
    assert_eq!(hand.hung().at, at);
    hand.pull(120, 20);
    assert!(hand.game.objects.is_handling() && hand.hung().at >= at);
}
