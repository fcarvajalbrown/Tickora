#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_objects::way::{Person, Solids};
use tickora_objects::{
    Creature, Functions, Machine, Objects, Prey, Prompt, Room, Seen, Setup, Standing, Thing,
};
use tickora_physics::{
    CollisionLevel, CollisionProfile, Form, LevelPart, PhysicalMaterial, PhysicsWorld, Placement,
    Shape,
};
use tickora_project::{Items, Kinds, Level, Saving, WhileReading};

pub type Function = Box<dyn FnMut(&mut Room, &Thing, Option<&Thing>) -> Result<(), String>>;

#[derive(Default)]
pub struct Closures(pub BTreeMap<String, Function>);

impl Closures {
    pub fn with(
        mut self,
        name: &str,
        function: impl FnMut(&mut Room, &Thing, Option<&Thing>) -> Result<(), String> + 'static,
    ) -> Closures {
        self.0.insert(name.to_string(), Box::new(function));
        self
    }
}

impl Functions for Closures {
    fn knows(&self, name: &str, _: bool) -> bool {
        self.0.contains_key(name)
    }

    fn run(
        &mut self,
        name: &str,
        room: &mut Room,
        me: &Thing,
        who: Option<&Thing>,
    ) -> Result<(), String> {
        self.0.get_mut(name).unwrap()(room, me, who)
    }
}

pub struct Game<F> {
    level: Level,
    kinds: Kinds,
    reading: WhileReading,
    saving: Saving,
    pub machines: BTreeMap<String, Machine>,
    pub world: World,
    pub objects: Objects,
    pub physics: PhysicsWorld,
    pub rng: Rng,
    pub functions: F,
    pub tick: u64,
    pub creatures: Vec<(String, Location)>,
    pub gaze: Location,
    pub is_dark: bool,
    pub wall: Option<i32>,
    pub solids: Option<Solids>,
    pub is_lit: bool,
    pub noises: Vec<Noise>,
}

pub fn sound_ticks(file: &str) -> Option<u32> {
    let ticks = file.strip_suffix("_ticks.wav")?;
    ticks.parse().ok()
}

pub fn animation_ticks(_: &str, animation: &str) -> Option<u32> {
    let ticks = animation.strip_suffix("_ticks")?;
    ticks.parse().ok()
}

const COMBS: &str = "  ask has_lost_it\n    do comb\n";

pub fn tree_text(file: &str) -> Option<String> {
    let ready_made = tickora_play::HUNTER_TREE_TEXT;
    match file {
        "trees/copy.tree" => Some(ready_made.to_string()),
        "trees/never_combs.tree" => Some(ready_made.replace(COMBS, "")),
        "trees/mistaken.tree" => Some(ready_made.replace("do comb", "do search")),
        _ => None,
    }
}

pub fn at(x: i32, y: i32, z: i32) -> Location {
    Location::new(Fx::from_int(x), Fx::from_int(y), Fx::from_int(z))
}

pub fn read(objects: &[&str]) -> Level {
    level_with("", objects)
}

pub fn level_with(more: &str, objects: &[&str]) -> Level {
    let objects = objects.join(",");
    let text = format!(r#"{{"format": "tickora-level 0"{more}, "objects": [{objects}]}}"#);
    Level::read(&Kinds::engine(), text.as_bytes()).unwrap()
}

pub fn stands(feet: Location) -> Standing {
    Standing {
        feet,
        radius: Fx::from_int(35),
        height: Fx::from_int(190),
    }
}

pub fn solids(blocks: &[(Location, Location)]) -> Solids {
    let parts = blocks.iter().map(|(middle, half)| LevelPart {
        name: "block".to_string(),
        form: Form::Solid(Shape::Box { half: *half }, Placement::at(*middle)),
        material: PhysicalMaterial::default(),
        profile: CollisionProfile::BLOCK_ALL,
    });
    let built = CollisionLevel::build(&parts.collect::<Vec<_>>());
    assert_eq!(built.faults, []);
    Solids::new(built.level, Person::default())
}

fn wall(x: i32) -> [(Location, Location); 2] {
    [-232, 232].map(|y| (at(x, y, 150), at(5, 167, 150)))
}

pub fn four_rooms() -> Solids {
    let mut blocks = vec![(at(600, 0, -10), at(1_000, 400, 10))];
    for x in [0, 400, 800] {
        blocks.extend(wall(x));
    }
    blocks.extend([-405, 405].map(|y| (at(600, y, 150), at(1_000, 5, 150))));
    blocks.extend([-405, 1_605].map(|x| (at(x, 0, 150), at(5, 400, 150))));
    solids(&blocks)
}

fn look<T>(
    feet: Location,
    gaze: Location,
    creatures: &[(String, Location)],
    (is_dark, wall): (bool, Option<i32>),
    then: impl FnOnce(&Seen) -> T,
) -> T {
    let is_clear = |from: Location, to: Location| {
        let is_before = |at: Location| wall.is_none_or(|x| at.x < Fx::from_int(x));
        !is_dark && is_before(from) == is_before(to)
    };
    then(&Seen {
        feet,
        eye: Location::new(feet.x, feet.y, feet.z + Fx::from_int(170)),
        gaze,
        creatures,
        is_clear: &is_clear,
    })
}

impl<F: Functions> Game<F> {
    pub fn new(level: Level, functions: F) -> Game<F> {
        Game::with_kinds(level, Kinds::engine(), functions)
    }

    pub fn with_kinds(level: Level, kinds: Kinds, functions: F) -> Game<F> {
        Game::open(
            level,
            kinds,
            WhileReading::default(),
            Saving::default(),
            functions,
        )
    }

    pub fn reading(level: Level, reading: WhileReading, functions: F) -> Game<F> {
        Game::open(
            level,
            Kinds::engine(),
            reading,
            Saving::default(),
            functions,
        )
    }

    pub fn saving(level: Level, saving: Saving, functions: F) -> Game<F> {
        let reading = WhileReading::default();
        Game::open(level, Kinds::engine(), reading, saving, functions)
    }

    fn open(
        level: Level,
        kinds: Kinds,
        reading: WhileReading,
        saving: Saving,
        functions: F,
    ) -> Game<F> {
        Game::acting(level, kinds, (reading, saving), BTreeMap::new(), functions)
    }

    pub fn acting(
        level: Level,
        kinds: Kinds,
        (reading, saving): (WhileReading, Saving),
        machines: BTreeMap<String, Machine>,
        functions: F,
    ) -> Game<F> {
        let mut world = World::new();
        let setup = Setup {
            level: &level,
            kinds: &kinds,
            reading,
            saving,
            sound_ticks: &sound_ticks,
            animation_ticks: &animation_ticks,
            tree_text: &tree_text,
            machines: &machines,
            nowhere: &BTreeSet::new(),
            file: "",
            items: &Items::default(),
        };
        let objects = Objects::open(&setup, &mut world).unwrap();
        let mut physics = PhysicsWorld::new();
        objects.place_solids(&world, &mut physics).unwrap();
        Game {
            level,
            kinds,
            reading,
            saving,
            machines,
            world,
            objects,
            physics,
            rng: Rng::from_seed(7),
            functions,
            tick: 0,
            creatures: Vec::new(),
            gaze: at(1, 0, 0),
            is_dark: false,
            wall: None,
            solids: None,
            is_lit: false,
            noises: Vec::new(),
        }
    }

    pub fn among(mut self, solids: Solids) -> Game<F> {
        self.solids = Some(solids);
        self.place_among_solids();
        self
    }

    fn place_among_solids(&mut self) {
        let Some(solids) = &self.solids else {
            return;
        };
        self.physics = solids.physics();
        let placed = self
            .objects
            .place_creatures(&mut self.world, solids, 7)
            .unwrap();
        assert_eq!(placed, []);
        self.objects
            .place_solids(&self.world, &mut self.physics)
            .unwrap();
    }

    pub fn creature(&self) -> Creature<'_> {
        self.objects.creatures(&self.world).next().unwrap()
    }

    pub fn step(&mut self, feet: Location, used: Option<&str>) {
        self.begin(used);
        self.go_on(feet);
    }

    pub fn press(&mut self, feet: Location) -> Option<String> {
        self.begin(None);
        let sight = (self.is_dark, self.wall);
        let used = look(feet, self.gaze, &self.creatures, sight, |seen| {
            self.objects.use_looked_at(&mut self.world, seen)
        });
        self.go_on(feet);
        used
    }

    pub fn is_player_lit(&self, feet: Location) -> bool {
        let sight = (self.is_dark, self.wall);
        look(feet, self.gaze, &self.creatures, sight, |seen| {
            self.objects.lights_the_player(&self.world, seen)
        })
    }

    pub fn prompt(&self, feet: Location) -> Option<(String, Prompt)> {
        let sight = (self.is_dark, self.wall);
        look(feet, self.gaze, &self.creatures, sight, |seen| {
            self.objects.in_hand(&self.world, seen)
        })
    }

    fn begin(&mut self, used: Option<&str>) {
        self.objects.begin_tick(self.tick);
        if let Some(id) = used {
            self.objects.use_object(&mut self.world, id);
        }
    }

    fn go_on(&mut self, feet: Location) {
        self.objects
            .run_functions(&mut self.world, &mut self.rng, &mut self.functions);
        let others = self.creatures.iter().map(|(_, at)| *at);
        let standing: Vec<Standing> = [feet].into_iter().chain(others).map(stands).collect();
        self.objects
            .move_things(&mut self.world, &mut self.physics, &standing)
            .unwrap();
        if self.solids.is_some() {
            let prey = Prey {
                feet,
                eyes_cm: 165,
                is_lit: self.is_lit,
                noises: &self.noises,
            };
            self.objects
                .move_creatures(&mut self.world, &self.physics, &prey);
            self.noises.clear();
            let creatures = self.objects.creatures(&self.world);
            self.creatures = creatures.map(|it| (it.id.to_string(), it.at)).collect();
        }
        let sight = (self.is_dark, self.wall);
        look(feet, self.gaze, &self.creatures, sight, |seen| {
            self.objects.look_around(&mut self.world, seen);
        });
        self.tick += 1;
    }

    pub fn stay(&mut self, feet: Location, ticks: u32) {
        for _ in 0..ticks {
            self.step(feet, None);
        }
    }

    pub fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        self.world.hash_into(&mut hasher);
        self.objects.hash_into(&mut hasher);
        let (state, stream) = self.rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(stream);
        hasher.finish()
    }

    pub fn save(&self) -> Parts {
        let mut parts = Parts::default();
        self.world.save(&mut parts).unwrap();
        self.objects.save(&mut parts).unwrap();
        self.physics.save(&mut parts).unwrap();
        parts
    }

    pub fn load(&mut self, mut parts: Parts) -> Result<(), SaveError> {
        self.world = World::new();
        let setup = Setup {
            level: &self.level,
            kinds: &self.kinds,
            reading: self.reading,
            saving: self.saving,
            sound_ticks: &sound_ticks,
            animation_ticks: &animation_ticks,
            tree_text: &tree_text,
            machines: &self.machines,
            nowhere: &BTreeSet::new(),
            file: "",
            items: &Items::default(),
        };
        self.objects = Objects::open(&setup, &mut self.world).unwrap();
        self.physics = PhysicsWorld::new();
        self.place_among_solids();
        self.world.load(&mut parts)?;
        self.objects.load(&mut parts, &self.world)?;
        self.physics.load(&mut parts)?;
        self.objects
            .place_solids(&self.world, &mut self.physics)
            .unwrap();
        parts.finish()
    }

    pub fn heard(&self) -> Vec<&str> {
        let heard = self.objects.sounds().iter();
        heard.map(|sound| sound.file.as_str()).collect()
    }

    pub fn mistakes(&self) -> Vec<String> {
        let entries = self.objects.trace().filter(|entry| entry.is_mistake);
        entries.map(|entry| entry.what.clone()).collect()
    }

    pub fn happened(&self) -> Vec<(u64, String, String)> {
        let entries = self.objects.trace().filter(|it| it.what == "happened");
        let shown = entries.map(|it| {
            let event = it.event.clone().unwrap_or_default();
            (it.tick, it.object.clone(), event)
        });
        shown.collect()
    }

    pub fn ran(&self) -> Vec<(u64, String)> {
        let entries = self.objects.trace().filter(|it| it.what == "runs");
        let shown = entries.map(|it| (it.tick, it.function.clone().unwrap()));
        shown.collect()
    }
}
