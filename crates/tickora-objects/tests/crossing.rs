mod support;

use std::cell::RefCell;
use std::rc::Rc;

use support::{Closures, Game, at, level_with};
use tickora_core::ecs::Entity;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::save::Parts;
use tickora_objects::{Arriving, Hands, OpenLevel, Pack, Shelf};

const CELLAR: &str = "levels/cellar.level.json";
const ATTIC: &str = "levels/attic.level.json";
const ON_VISITS: &str = r#", "on": [
    {"when": "started", "run": "started"},
    {"when": "entered", "run": "entered"},
    {"when": "left", "run": "left"}]"#;

type Told = Rc<RefCell<Vec<String>>>;

struct Walk {
    game: Game<Closures>,
    player: Entity,
    shelf: Shelf,
    here: &'static str,
    feet: Location,
    told: Told,
    exits: [String; 2],
}

fn exit(into: &str, more: &str) -> String {
    format!(
        r#"{{"id": "exit-a", "kind": "exit", "name": "Way", "at": [0, 0, 100],
            "set": {{"leads_to": "{into}", "arrives_at": "Mat"{more}}},
            "on": [{{"when": "used", "run": "used"}}]}}"#
    )
}

fn arrival(x: i32) -> String {
    format!(
        r#"{{"id": "arrival-a", "kind": "arrival", "name": "Mat", "at": [{x}, 0, 0],
            "turn": [0, 90, 0], "set": {{"sound": "mat.wav"}}}}"#
    )
}

fn open(here: &str, exits: &[String; 2], told: &Told) -> (Game<Closures>, Entity) {
    let mut functions = Closures::default().with("wins", |room, _, _| room.act_on_level("win"));
    for name in ["started", "entered", "left", "used"] {
        let told = Rc::clone(told);
        let place = if here == CELLAR { "cellar" } else { "attic" };
        functions = functions.with(name, move |_, _, _| {
            told.borrow_mut().push(format!("{place} {name}"));
            Ok(())
        });
    }
    functions = functions.with("falls", |room, _, _| {
        let way = room.object("Way")?;
        room.act(&way, "leave")
    });
    let exit = &exits[usize::from(here == ATTIC)];
    let mut game = Game::new(level_with(ON_VISITS, &[exit, &arrival(500)]), functions);
    game.world.register::<Pack>();
    let player = game.world.spawn();
    game.world.insert(player, Pack::default()).unwrap();
    (game, player)
}

trait ActOnLevel {
    fn act_on_level(&mut self, action: &str) -> Result<(), String>;
}

impl<T: Hands> ActOnLevel for T {
    fn act_on_level(&mut self, action: &str) -> Result<(), String> {
        self.act(&tickora_objects::Thing::Level, action)
    }
}

impl Walk {
    fn new(cellar: &str, attic: &str) -> Walk {
        let told = Told::default();
        let exits = [cellar.to_string(), attic.to_string()];
        let (game, player) = open(CELLAR, &exits, &told);
        Walk {
            game,
            player,
            shelf: Shelf::default(),
            here: CELLAR,
            feet: at(500, 0, 0),
            told,
            exits,
        }
    }

    fn step(&mut self, used: Option<&str>) {
        if self.game.objects.crossing().is_some() {
            self.cross();
        } else {
            self.game.step(self.feet, used);
        }
    }

    fn cross(&mut self) {
        let game = &mut self.game;
        game.objects.begin_tick(game.tick);
        game.objects.close_the_note(&game.world);
        game.objects
            .run_functions(&mut game.world, &mut game.rng, &mut game.functions);
        let Some(crossing) = game.objects.begin_crossing(&game.world) else {
            game.tick += 1;
            return;
        };
        let into = if crossing.into == ATTIC {
            ATTIC
        } else {
            CELLAR
        };
        let from = OpenLevel {
            world: &mut game.world,
            physics: &mut game.physics,
            objects: &mut game.objects,
        };
        let tick = game.tick;
        let carried = self.shelf.put_away(tick, self.here, self.player, from);
        let (mut next, player) = open(into, &self.exits, &self.told);
        let there = OpenLevel {
            world: &mut next.world,
            physics: &mut next.physics,
            objects: &mut next.objects,
        };
        let is_return = self
            .shelf
            .take_out(tick, into, player, carried.unwrap(), there)
            .unwrap();
        next.objects.goes_on_telling(&mut game.objects);
        let arrival = next.objects.arrival(&crossing.arrives_at).unwrap();
        self.feet = arrival.at;
        let arriving = Arriving {
            from: self.here,
            sound: &arrival.sound,
            is_return,
            saves: true,
        };
        next.objects.arrive(&mut next.world, arrival.at, &arriving);
        next.tick = tick + 1;
        self.game = next;
        self.player = player;
        self.here = into;
    }

    fn told(&self) -> Vec<String> {
        std::mem::take(&mut *self.told.borrow_mut())
    }

    fn shelf_hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        self.shelf.hash_into(&mut hasher);
        hasher.finish()
    }
}

fn there_and_back() -> Walk {
    Walk::new(&exit(ATTIC, ""), &exit(CELLAR, ""))
}

#[test]
fn what_runs_on_leaving_runs_in_the_level_that_is_left_and_started_runs_once() {
    let mut walk = there_and_back();
    walk.step(None);
    walk.step(None);
    assert_eq!(walk.told(), ["cellar started", "cellar entered"]);
    walk.step(Some("exit-a"));
    assert_eq!((walk.here, walk.told()), (CELLAR, vec![]));
    walk.step(None);
    assert_eq!(walk.here, ATTIC);
    assert_eq!(walk.told(), ["cellar used", "cellar left"]);
    assert_eq!(walk.game.heard(), ["mat.wav"]);
    walk.step(None);
    assert_eq!(walk.told(), ["attic started", "attic entered"]);
    for _ in 0..50 {
        for (from, to) in [("attic", "cellar"), ("cellar", "attic")] {
            walk.step(Some("exit-a"));
            walk.step(None);
            walk.step(None);
            let told = walk.told();
            assert_eq!(
                told,
                [
                    format!("{from} used"),
                    format!("{from} left"),
                    format!("{to} entered")
                ]
            );
        }
    }
    let crossed: Vec<_> = walk.shelf.crossed().collect();
    assert_eq!(crossed.len(), 101 + 100);
    let mut last: [Option<u64>; 2] = [None; 2];
    for one in crossed {
        let print = &mut last[usize::from(one.level == ATTIC)];
        if one.is_return {
            assert_eq!(*print, Some(one.print));
        }
        *print = Some(one.print);
    }
}

#[test]
fn two_exits_one_walks_through_do_not_send_him_to_and_fro() {
    let wide = r#", "leave_by": "walking_in", "size": [1200, 200, 200]"#;
    let mut walk = Walk::new(&exit(ATTIC, wide), &exit(CELLAR, wide));
    walk.feet = at(900, 0, 0);
    walk.step(None);
    walk.feet = at(0, 0, 0);
    walk.step(None);
    walk.step(None);
    assert_eq!((walk.here, walk.feet), (ATTIC, at(500, 0, 0)));
    for _ in 0..20 {
        walk.step(None);
    }
    assert_eq!(walk.here, ATTIC);
    walk.feet = at(700, 0, 0);
    walk.step(None);
    assert_eq!(walk.here, ATTIC);
    walk.feet = at(500, 0, 0);
    walk.step(None);
    walk.step(None);
    assert_eq!(walk.here, CELLAR);
}

#[test]
fn he_who_arrives_in_a_locked_exit_reads_nothing_until_he_steps_out_and_in() {
    let wide = r#", "leave_by": "walking_in", "size": [1200, 200, 200], "locked": true"#;
    let mut walk = Walk::new(&exit(ATTIC, ""), &exit(CELLAR, wide));
    walk.step(Some("exit-a"));
    walk.step(None);
    for _ in 0..5 {
        walk.step(None);
        assert_eq!(walk.game.objects.said(), None);
    }
    walk.feet = at(900, 0, 0);
    walk.step(None);
    walk.feet = at(500, 0, 0);
    walk.step(None);
    assert_eq!(walk.game.objects.said(), Some("It will not open."));
}

#[test]
fn a_function_that_ends_the_game_on_the_way_out_keeps_him_there() {
    let wins = exit(ATTIC, "").replace("\"run\": \"used\"", "\"run\": \"wins\"");
    let mut walk = Walk::new(&wins, &exit(CELLAR, ""));
    walk.step(Some("exit-a"));
    walk.step(None);
    assert_eq!(walk.here, CELLAR);
    assert!(walk.game.objects.ending().unwrap().won);
    assert!(walk.game.objects.crossing().is_none() && walk.shelf.is_empty());
}

#[test]
fn a_function_sends_him_through_from_afar_but_not_when_it_is_locked() {
    let trigger = |locked: &str| {
        let exit = exit(ATTIC, locked);
        let trigger = r#"{"id": "trigger-a", "kind": "trigger", "at": [900, 0, 0],
            "on": [{"when": "entered", "run": "falls"}]}"#;
        format!("{exit}, {trigger}")
    };
    for (more, ends_in) in [("", ATTIC), (r#", "locked": true"#, CELLAR)] {
        let mut walk = Walk::new(&trigger(more), &exit(CELLAR, ""));
        walk.feet = at(900, 0, 0);
        for _ in 0..4 {
            walk.step(None);
        }
        assert_eq!(walk.here, ends_in);
    }
}

#[test]
fn the_shelf_is_in_the_hash_and_in_a_save_only_when_a_level_is_on_it() {
    let mut walk = there_and_back();
    let nothing = StateHasher::new().finish();
    assert_eq!(walk.shelf_hash(), nothing);
    let mut parts = Parts::default();
    walk.shelf.save(&mut parts).unwrap();
    parts.finish().unwrap();
    walk.step(Some("exit-a"));
    let asked = walk.game.hash();
    let saved = walk.game.save();
    let mut loaded = there_and_back().game;
    let mut parts = saved;
    loaded.world.load(&mut parts).unwrap();
    loaded.objects.load(&mut parts, &loaded.world).unwrap();
    loaded.physics.load(&mut parts).unwrap();
    parts.finish().unwrap();
    loaded.rng = walk.game.rng.clone();
    assert_eq!(loaded.hash(), asked);
    assert_eq!(loaded.objects.crossing().unwrap().into, ATTIC);
    walk.step(None);
    assert_ne!(walk.shelf_hash(), nothing);
    let mut parts = Parts::default();
    walk.shelf.save(&mut parts).unwrap();
    let before = walk.shelf_hash();
    walk.shelf = Shelf::load(&mut parts).unwrap();
    parts.finish().unwrap();
    assert_eq!(
        (walk.shelf_hash(), walk.shelf.here()),
        (before, Some(ATTIC))
    );
    walk.step(Some("exit-a"));
    walk.step(None);
    assert_eq!(walk.here, CELLAR);
}
