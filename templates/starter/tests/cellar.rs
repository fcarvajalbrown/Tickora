use std::collections::BTreeMap;
use std::sync::Arc;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::{Plan, open};
use starter_game::look::{self, Eye, place};
use starter_game::parts::{Lamp, Outcome};
use tickora_app::Place;
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::Playable;
use tickora_objects::{Objects, OilState, Wanted};
use tickora_physics::{Channel, Placement, QueryParams, Shape};
use tickora_play::mover::distance;
use tickora_play::{Charge, Mover, Nodes};
use tickora_project::{Hundredths, Object, Value};
use tickora_render::{AdapterChoice, Display, Fog, Renderer, Scene3, ViewMode};

const SEED: u64 = 1;
const EYES_CM: f64 = 165.0;
const SIZE: (u32, u32) = (320, 180);
const BESIDE_THE_MIDDLE: [f64; 2] = [7.0, -11.0];
const BEHIND_THE_WALLS: [u8; 4] = [255, 0, 255, 255];
const FLOOR: &str = "meshes/floor.glb";
const HALF_A_FLOOR: i32 = 100;
const MOST_TICKS_OF_A_HUNT: u32 = 6_000;

fn cellar() -> Plan {
    open(Place::named("cellar")).unwrap()
}

fn of_kind<'a>(plan: &'a Plan, kind: &'a str) -> impl Iterator<Item = &'a Object> {
    plan.level()
        .objects()
        .filter(move |object| object.kind() == kind)
}

fn at(object: &Object) -> Location {
    let [x, y, z] = object.at.map(Hundredths::to_fx);
    Location::new(x, y, z)
}

fn the_only(plan: &Plan, kind: &str) -> Location {
    let mut found = of_kind(plan, kind).map(at);
    let first = found.next().unwrap_or_else(|| panic!("no {kind}"));
    assert!(found.next().is_none(), "more than one {kind}");
    first
}

fn floors(plan: &Plan) -> Vec<&Object> {
    let kinds = plan.project().kinds();
    let floor = Value::Text(FLOOR.to_string());
    let meshes = of_kind(plan, "mesh");
    let floors = meshes.filter(|object| object.get(kinds, "mesh") == Some(&floor));
    floors.collect()
}

fn ways(plan: &Plan) -> Nodes {
    let mut world = World::new();
    let mut objects = Objects::open(&plan.setup(), &mut world).unwrap();
    let solids = &plan.solids;
    let warnings = objects.place_creatures(&mut world, solids, SEED).unwrap();
    assert_eq!(warnings, []);
    let creature = of_kind(plan, "creature").next().unwrap().id().to_string();
    objects.points(&world, &creature).unwrap().clone()
}

fn with_the_doors_open(plan: &Plan) -> Plan {
    let mut level = plan.level().clone();
    let kinds = plan.project().kinds();
    for door in of_kind(plan, "door") {
        let mut open = door.clone();
        open.set(kinds, "starts_open", Value::Flag(true)).unwrap();
        level.remove(door.id());
        level.insert(kinds, open).unwrap();
    }
    Plan::of(level, kinds.clone(), None).unwrap()
}

fn floor_beside(nodes: &Nodes, thing: Location) -> Location {
    let floor = Location::new(thing.x, thing.y, Fx::ZERO);
    let close = nodes.points().filter(|point| point.z.abs() < Fx::ONE);
    *close.min_by_key(|point| distance(**point, floor)).unwrap()
}

fn joined(nodes: &Nodes, from: Location, to: Location) -> bool {
    let near = |at| nodes.nearest(at, 90, 60);
    let Some((from, to)) = near(from).zip(near(to)) else {
        return false;
    };
    nodes.steps_between(from, to).is_some()
}

#[test]
fn the_cellar_can_be_won_and_the_door_is_in_the_way() {
    let plan = cellar();
    let kinds = ["start", "creature", "exit", "key"];
    let [start, creature, exit, key] = kinds.map(|kind| the_only(&plan, kind));
    let exit = Location::new(exit.x, exit.y, Fx::ZERO);
    let shut = ways(&plan);
    assert!(joined(&shut, creature, start) != joined(&shut, creature, exit));
    let beside_the_key = floor_beside(&shut, key);
    assert!(joined(&shut, start, beside_the_key));
    assert!(!joined(&shut, exit, beside_the_key));
    let open = ways(&with_the_doors_open(&plan));
    assert!(joined(&open, creature, start) && joined(&open, creature, exit));
}

#[test]
fn the_creature_reaches_every_room_and_leaves_no_floor() {
    let plan = cellar();
    let nodes = ways(&with_the_doors_open(&plan));
    let floors = floors(&plan);
    let within = |floor: &Object, point: &Location| {
        let middle = at(floor);
        let half = Fx::from_int(HALF_A_FLOOR);
        (point.x - middle.x).abs() <= half && (point.y - middle.y).abs() <= half
    };
    for point in nodes.points() {
        assert!(floors.iter().any(|floor| within(floor, point)), "{point:?}");
    }
    let mut rooms: BTreeMap<&str, bool> = BTreeMap::new();
    for floor in &floors {
        let is_reached = nodes.points().any(|point| within(floor, point));
        *rooms.entry(floor.folder.as_str()).or_default() |= is_reached;
    }
    assert!(rooms.len() > 5);
    assert!(rooms.values().all(|is_reached| *is_reached), "{rooms:?}");
}

#[test]
fn nobody_falls_through_the_floor_where_two_pieces_meet() {
    let plan = cellar();
    let physics = plan.solids.physics();
    let on = QueryParams::on(Channel::Characters);
    let pebble = Shape::Sphere { radius: Fx::ONE };
    let mut holes = Vec::new();
    for floor in floors(&plan) {
        let middle = at(floor);
        for x in (-HALF_A_FLOOR..=HALF_A_FLOOR).step_by(10) {
            for y in (-HALF_A_FLOOR..=HALF_A_FLOOR).step_by(10) {
                let [x, y] = [middle.x + Fx::from_int(x), middle.y + Fx::from_int(y)];
                let [above, below] = [20, -20].map(|z| Location::new(x, y, Fx::from_int(z)));
                let above = Placement::at(above);
                let landed = physics.sweep(&pebble, above, below, &on).unwrap();
                if landed.is_none() {
                    holes.push((x.floor_to_int(), y.floor_to_int()));
                }
            }
        }
    }
    assert_eq!(holes, []);
}

fn without_light_and_air(cellar: &Cellar, eye: Eye) -> Scene3 {
    let mut scene = look::scene(cellar, 0, eye);
    scene.background = BEHIND_THE_WALLS;
    scene.fog = Fog::default();
    scene
}

#[test]
fn no_gap_between_two_pieces_shows_what_is_behind_them() {
    let cellar = Cellar::start(SEED);
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut seen_through = Vec::new();
    for floor in floors(cellar.plan()) {
        let [x, y, _] = place(&at(floor));
        for (turn, pitch) in (0..4).flat_map(|turn| [(turn, -35.0), (turn, 25.0)]) {
            let yaw = 52.0 + 90.0 * f64::from(turn);
            let eye = Eye {
                at: [x + BESIDE_THE_MIDDLE[0], y + BESIDE_THE_MIDDLE[1], EYES_CM],
                yaw,
                pitch,
                movement: 1.0,
            };
            let scene = without_light_and_air(&cellar, eye);
            let (display, unlit) = (Display::default(), ViewMode::Unlit);
            let drawn = renderer.render3(&scene, &scene.camera, unlit, &display, SIZE.0, SIZE.1);
            let image = drawn.unwrap().0;
            let is_open = |pixel: &&[u8]| pixel[0] > 200 && pixel[1] < 60 && pixel[2] > 200;
            let open = image.pixels.chunks(4).filter(is_open).count();
            if open > 0 {
                seen_through.push((x, y, yaw, pitch, open));
            }
        }
    }
    assert!(seen_through.is_empty(), "{seen_through:?}");
}

fn waits_behind_the_door(plan: &Plan) -> bool {
    let [start, creature] = ["start", "creature"].map(|kind| the_only(plan, kind));
    !joined(&ways(plan), creature, start)
}

fn before(door: Location) -> Location {
    Location::new(door.x + Fx::from_int(90), door.y, Fx::ZERO)
}

fn lock_of(door: Location) -> Location {
    Location::new(door.x, door.y, Fx::from_int(110))
}

struct Walker {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
    ways: Nodes,
    saves: Vec<Wanted>,
}

impl Walker {
    fn new() -> Walker {
        let cellar = Cellar::start(SEED);
        Walker {
            ways: ways(&with_the_doors_open(cellar.plan())),
            runner: Runner::new(cellar, SEED),
            log: InputLog::new(),
            saves: Vec::new(),
        }
    }

    fn says(&mut self, commands: &[Command]) {
        for command in commands {
            self.log.push(self.runner.tick(), *command);
        }
        self.runner.step(&self.log);
        self.saves.extend(self.runner.sim().wanted_saves());
    }

    fn waits(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.says(&[]);
        }
    }

    fn feet(&self) -> Location {
        *self.runner.sim().player()
    }

    fn turns_to(&self, to: Location, eyes: f64) -> Command {
        let (from, to) = (place(&self.feet()), place(&to));
        let away = [to[0] - from[0], to[1] - from[1]];
        let mover: &Mover = self.runner.sim().player();
        let yaw = (away[1].atan2(away[0]).to_degrees() * 100.0).round() as i32 - mover.yaw;
        let up = (to[2] - from[2] - eyes).atan2(away[0].hypot(away[1]));
        Command::Look {
            yaw: (yaw + 18_000).rem_euclid(36_000) - 18_000,
            pitch: (up.to_degrees() * 100.0).round() as i32 - mover.pitch,
        }
    }

    fn next_step(&self, goal: Location) -> Option<Location> {
        let goal = self.ways.nearest(goal, 200, 100).unwrap();
        let here = self.ways.nearest(self.feet(), 100, 60).unwrap();
        let route = self.ways.route(here, goal, 2);
        let next = route.last().filter(|_| here != goal)?;
        Some(Location::new(next.x, next.y, self.feet().z))
    }

    fn goes_to(&mut self, goal: Location) {
        for _ in 0..3_000 {
            let Some(next) = self.next_step(goal) else {
                self.says(&[Command::Move {
                    forward: 0,
                    right: 0,
                }]);
                return;
            };
            let ahead = Command::Move {
                forward: 1,
                right: 0,
            };
            self.says(&[self.turns_to(next, 0.0), ahead]);
        }
        panic!("he never comes to {goal:?}, only to {:?}", self.feet());
    }

    fn saved(&self) -> Save {
        let origin = Origin {
            game: "test",
            start: None,
            seed: SEED,
        };
        self.runner.save(origin, &self.log).unwrap()
    }

    fn loads(&mut self, save: &Save) {
        (self.runner, self.log) = Runner::load(Cellar::start(SEED), save).unwrap();
    }

    fn is_caught(&self) -> bool {
        self.runner.sim().outcome() == Outcome::Caught
    }

    fn is_caught_by_the_creature_he_runs_at(&mut self) {
        self.says(&[Command::Run(true)]);
        for _ in 0..MOST_TICKS_OF_A_HUNT {
            if self.is_caught() {
                return;
            }
            let world = self.runner.sim().what_there_is();
            let objects = self.runner.sim().things().objects();
            let creature = objects.creatures(world).next().unwrap().at;
            let ahead = Command::Move {
                forward: 1,
                right: 0,
            };
            let next = self.next_step(creature).unwrap_or(creature);
            self.says(&[self.turns_to(next, 0.0), ahead]);
        }
        panic!("the creature never catches him");
    }

    fn unlocks(&mut self, door: Location) {
        self.goes_to(before(door));
        self.uses(lock_of(door), "unlock the door");
        self.waits(60);
    }

    fn uses(&mut self, thing: Location, words: &str) {
        self.says(&[self.turns_to(thing, EYES_CM)]);
        let prompt = self.runner.sim().prompt();
        assert_eq!(
            prompt.map(|prompt| prompt.text.into_owned()).as_deref(),
            Some(words)
        );
        self.says(&[Command::Use]);
    }
}

#[test]
fn he_saves_at_the_lantern_and_comes_to_the_oil_past_the_checkpoint() {
    let plan = Arc::new(cellar());
    let mut walker = Walker::new();
    walker.says(&[Command::Lamp]);
    assert!(!walker.runner.sim().player::<Lamp>().on);
    let lantern = the_only(&plan, "save_place");
    walker.goes_to(lantern);
    walker.uses(lantern, "save the game");
    assert_eq!(walker.saves, [Wanted::ByHand]);
    let oil = the_only(&plan, "lamp_oil");
    walker.goes_to(oil);
    assert_eq!(walker.saves, [Wanted::ByHand, Wanted::Checkpoint]);
    let before = walker.runner.sim().player::<Charge>().left;
    walker.uses(oil, "fill the lamp");
    let sim = walker.runner.sim();
    let taken = sim.what_there_is().query::<OilState>();
    assert!(taken.iter().all(|(_, oil)| oil.taken));
    assert!(sim.player::<Charge>().left > before);
}

#[test]
fn who_is_caught_with_the_key_goes_back_to_the_checkpoint_and_still_wins() {
    let plan = Arc::new(cellar());
    let kinds = ["key", "door", "exit"];
    let [key, door, exit] = kinds.map(|kind| the_only(&plan, kind));
    if waits_behind_the_door(&plan) {
        return;
    }
    let mut walker = Walker::new();
    walker.says(&[Command::Lamp]);
    walker.goes_to(key);
    assert_eq!(walker.saves, [Wanted::Checkpoint]);
    let checkpoint = walker.saved();
    walker.uses(key, "take the door key");
    walker.is_caught_by_the_creature_he_runs_at();

    walker.loads(&checkpoint);
    assert!(!walker.is_caught());
    walker.uses(key, "take the door key");
    walker.unlocks(door);
    walker.goes_to(Location::new(exit.x, exit.y, Fx::ZERO));
    walker.uses(exit, "climb out");
    assert_eq!(walker.runner.sim().outcome(), Outcome::Escaped);
}

#[test]
fn the_door_stays_shut_without_its_key_and_the_note_says_where_it_lies() {
    let plan = Arc::new(cellar());
    let [note, door] = ["note", "door"].map(|kind| the_only(&plan, kind));
    let mut walker = Walker::new();
    walker.says(&[Command::Lamp]);
    walker.goes_to(note);
    walker.uses(note, "read the letter");
    let lines = plan.words_of("note-c8nt").unwrap().text.join(" ");
    assert!(lines.contains("under the lamp"), "{lines}");
    walker.says(&[Command::Use]);
    walker.goes_to(before(door));
    walker.uses(lock_of(door), "locked");
    let said = walker.runner.sim().message().map(|(said, _)| said);
    assert_eq!(said, Some("It is locked."));
}
