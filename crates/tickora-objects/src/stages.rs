use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use tickora_core::debugging::{Cause, Ran, Watched};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_physics::{PhysicsError, PhysicsWorld};
use tickora_project::{Hundredths, Items, Kinds, Level, ObjectId, Saving, Warning, WhileReading};
use tickora_script::{Handed, Hands, Kept, Thing};

use crate::airborne::{AIRBORNE, Airborne, BURST};
use crate::animation::AnimationState;
use crate::breaking::{BROKEN, Broken, STRUCK};
use crate::carry::OnScreen;
use crate::climb::Climbed;
use crate::console::{BENT, Bent};
use crate::crank::CrankState;
use crate::creature::{Creature, CreatureState, Ground, Prey};
use crate::crossing::{self, Arrival, Crossing};
use crate::door::{DoorState, Standing};
use crate::drawn::{self, Drawn};
use crate::dropped::{self, Dropped};
use crate::events::{Event, hash_text, name_of};
use crate::exit::ExitState;
use crate::hiding::{self, HIDES, Hidden};
use crate::holding::Held;
use crate::hung::HungState;
use crate::key::KeyState;
use crate::lamp::LampState;
use crate::note::{NoteState, Page};
use crate::oil::OilState;
use crate::plan::{Body, Plan, Row, Switched};
use crate::points::Points;
use crate::progress::LevelProgress;
use crate::saving::{CheckpointState, SavePlaceState, Wanted};
use crate::shine::{self, Shine};
use crate::sound::{Playing, SoundState};
use crate::table::{self, Table};
use crate::trace::{Entry, Trace};
use crate::trigger::TriggerState;
use crate::waiting::{Call, CalledBy, MOST_PUT_OFF, MOST_WAITING, ticks};
use crate::way::Solids;
use crate::zoom::{ZOOMED, Zoomed};
use crate::{
    animation, cart, crank, creature, door, exit, hung, item, key, lamp, lift, note, oil, rail,
    rope, saving, sound, stick, trigger, water, zoom,
};

const CREATURE: &str = "creature";
const STARTED: &str = "started";
const ENTERED: &str = "entered";
const LEFT: &str = "left";
const OPEN_NOTE: &str = "open_note";
const CROSSING: &str = "crossing";
const ON_SCREEN: &str = "on_screen";
const DROPPED: &str = "dropped";
const HELD: &str = "held";
const CLIMBS: &str = "climbs";
const SOUNDS_GOING_ON: &str = "sounds_going_on";
const BY_ANOTHER: &str = "runs, called by another function";
const MOST_BOXES_RUN: usize = 1_000;
const SAVES_ON_ARRIVAL: &str = "saves_on_arrival";
const LEVEL_PRINT: &str = "level_print";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ending {
    pub won: bool,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub file: String,
    pub at: Location,
    pub strength: Fx,
}

pub struct Arriving<'a> {
    pub from: &'a str,
    pub sound: &'a str,
    pub is_return: bool,
    pub saves: bool,
}

pub struct Seen<'a> {
    pub feet: Location,
    pub eye: Location,
    pub gaze: Location,
    pub creatures: &'a [(String, Location)],
    pub is_clear: &'a dyn Fn(Location, Location) -> bool,
}

pub struct Setup<'a> {
    pub level: &'a Level,
    pub kinds: &'a Kinds,
    pub reading: WhileReading,
    pub saving: Saving,
    pub sound_ticks: &'a dyn Fn(&str) -> Option<u32>,
    pub animation_ticks: &'a dyn Fn(&str, &str) -> Option<u32>,
    pub tree_text: &'a dyn Fn(&str) -> Option<String>,
    pub nowhere: &'a BTreeSet<ObjectId>,
    pub file: &'a str,
    pub items: &'a Items,
}

pub trait Functions {
    fn begin_tick(&mut self) {}

    fn has_room_in_tick(&self) -> bool {
        true
    }

    fn knows(&self, name: &str, for_a_kind: bool) -> bool;

    fn run(
        &mut self,
        name: &str,
        room: &mut Room,
        me: &Thing,
        who: Option<&Thing>,
    ) -> Result<(), String>;

    fn run_from(
        &mut self,
        name: &str,
        _at: Option<&str>,
        room: &mut Room,
        me: &Thing,
        who: Option<&Thing>,
    ) -> Result<(), String> {
        self.run(name, room, me, who)
    }

    fn go_on(&mut self, call: &Call, room: &mut Room) -> Result<(), String> {
        let (at, who) = (call.at.as_deref(), call.who.as_ref());
        self.run_from(&call.function, at, room, &call.me, who)
    }
}

#[derive(Clone, Debug, Default)]
struct State {
    events: Vec<Event>,
    waiting: Vec<Call>,
    late: VecDeque<Call>,
    table: Table,
    used_once: BTreeSet<(String, String, String)>,
    ending: Option<Ending>,
    open_note: Option<String>,
    noises: Vec<Noise>,
    crossing: Option<Crossing>,
    saves_on_arrival: bool,
    on_screen: Option<OnScreen>,
    dropped: Vec<Dropped>,
    held: Option<Held>,
    climbed: Option<Climbed>,
    hidden: Option<Hidden>,
    zoomed: Option<Zoomed>,
    sounds_going_on: Vec<u32>,
    airborne: Airborne,
    broken: Vec<Broken>,
    struck: BTreeMap<String, u32>,
    bent: Bent,
}

#[derive(Clone, Debug, Default)]
struct Told {
    trace: Trace,
    said: Option<String>,
    for_the_game: Vec<(String, Kept)>,
    sounds: Vec<Heard>,
    oil_ticks: u32,
    wanted: Vec<Wanted>,
    used_places: Vec<u16>,
    hand: [i32; 2],
    boxes_run: Vec<(String, String)>,
    answers: Vec<Result<String, String>>,
}

#[derive(Clone, Debug, Default)]
pub struct Objects {
    plan: Rc<Plan>,
    state: State,
    told: Told,
    tick: u64,
    caller: Option<(Thing, Option<Thing>)>,
    reading: WhileReading,
    events_of_the_last_tick: usize,
    calls_put_off: usize,
    file: String,
    items: Rc<Items>,
    pub(crate) absent: BTreeSet<String>,
    pub(crate) is_followed: bool,
    pub(crate) rides: Option<Entity>,
    points: Points,
    watched: Option<Watched>,
}

pub struct Room {
    pub objects: Objects,
    pub world: World,
    rng: Rng,
}

impl Default for Room {
    fn default() -> Room {
        Room {
            objects: Objects::default(),
            world: World::default(),
            rng: Rng::from_seed(0),
        }
    }
}

impl Objects {
    pub fn open(setup: &Setup, world: &mut World) -> Result<Objects, String> {
        let plan = Plan::open(setup, world)?;
        let mut objects = Objects {
            plan: Rc::new(plan),
            reading: setup.reading,
            file: setup.file.to_string(),
            items: Rc::new(setup.items.clone()),
            ..Objects::default()
        };
        objects.state.events.push(Event {
            object: Thing::Level,
            event: STARTED.to_string(),
            who: None,
        });
        objects.raise_in_the_level(ENTERED);
        Ok(objects)
    }

    pub fn begin_tick(&mut self, tick: u64) {
        self.tick = tick;
        self.told.said = None;
        self.told.for_the_game.clear();
        self.told.answers.clear();
        self.told.sounds.clear();
        if !self.stands_still() {
            self.state.noises.clear();
        }
        self.told.oil_ticks = 0;
        self.told.wanted.clear();
        self.told.used_places.clear();
        self.events_of_the_last_tick = self.state.events.len();
    }

    pub fn use_object(&mut self, world: &mut World, id: &str) {
        if note::close(self, world, Some(Thing::Player)) {
            return;
        }
        if !self.has_ended() && self.take_dropped(world, id) {
            return;
        }
        let plan = Rc::clone(&self.plan);
        let Some(row) = plan.row(id) else {
            return;
        };
        if self.has_ended() {
            self.note(row, None, "cannot be used: the game has ended");
            return;
        }
        if !row.is_on(world) {
            self.note(row, None, "is switched off, so it cannot be used");
            return;
        }
        match &row.body {
            Body::Trigger(plan) => trigger::act_used(self, row, plan),
            Body::Exit(plan) => exit::act_used(self, world, row, plan),
            Body::Door(plan) => door::act_used(self, world, row, plan),
            Body::Key(plan) => key::act_used(self, world, row, plan),
            Body::Lamp(plan) => lamp::act_used(self, world, row, plan),
            Body::Note(plan) => note::act_used(self, world, row, plan),
            Body::Item(plan) => item::act_used(self, world, row, plan),
            Body::Oil(plan) => oil::act_used(self, world, row, plan),
            Body::SavePlace(plan) => saving::act_used(self, world, row, plan),
            Body::Lift(plan) => lift::act_used(self, world, row, plan),
            Body::Spot(plan) => hiding::act_used(self, row, plan),
            Body::Zoom(plan) => zoom::act_used(self, row, plan),
            Body::Loose(_)
            | Body::Hung(_)
            | Body::Climb(_)
            | Body::Crank(_)
            | Body::Animated(_)
            | Body::Sound(_)
            | Body::Creature(_)
            | Body::Checkpoint(_)
            | Body::NoGo(_)
            | Body::Node(_)
            | Body::Water(_)
            | Body::Rope(_)
            | Body::Cart(_)
            | Body::Rail
            | Body::Stick(_)
            | Body::Particles
            | Body::Other => {
                self.note(row, None, "cannot be used");
            }
        }
    }

    pub fn place_creatures(
        &mut self,
        world: &mut World,
        solids: &Solids,
        seed: u64,
    ) -> Result<Vec<Warning>, String> {
        let (points, warnings) = Points::find(&self.plan, solids, world, seed)?;
        self.points = points;
        Ok(warnings
            .into_iter()
            .chain(self.plan.about_the_tracks())
            .collect())
    }

    pub(crate) fn points_mut(&mut self) -> &mut Points {
        &mut self.points
    }

    pub(crate) fn points_now(&self) -> &Points {
        &self.points
    }

    pub(crate) fn tick_now(&self) -> u64 {
        self.tick
    }

    pub(crate) fn items(&self) -> Rc<Items> {
        Rc::clone(&self.items)
    }

    pub(crate) fn file(&self) -> String {
        self.file.clone()
    }

    pub(crate) fn plan(&self) -> Rc<Plan> {
        Rc::clone(&self.plan)
    }

    pub(crate) fn take_plan(&mut self, plan: Rc<Plan>) {
        self.plan = plan;
    }

    pub fn run_functions(
        &mut self,
        world: &mut World,
        rng: &mut Rng,
        functions: &mut dyn Functions,
    ) {
        if self.stands_still() {
            return;
        }
        let mut room = Room {
            objects: std::mem::take(self),
            world: std::mem::take(world),
            rng: rng.clone(),
        };
        room.run_functions(functions);
        *self = room.objects;
        *world = room.world;
        *rng = room.rng;
    }

    pub fn move_things(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        standing: &[Standing],
    ) -> Result<(), PhysicsError> {
        if self.stands_still() {
            return Ok(());
        }
        self.let_the_air_move();
        self.lay_the_broken(world, physics);
        let plan = Rc::clone(&self.plan);
        let mut standing = standing.to_vec();
        if let Some(person) = &self.points.person {
            let creatures = plan.rows.iter();
            let creatures = creatures.filter(|row| matches!(row.body, Body::Creature(_)));
            let creatures = creatures.filter(|row| self.is_here(world, row));
            standing.extend(creatures.filter_map(|row| creature::stands(world, row, person)));
        }
        let standing = standing.as_slice();
        for row in &plan.rows {
            match &row.body {
                Body::Lamp(plan) => lamp::step(world, row, plan),
                Body::Door(plan) if plan.hung.is_some() => {
                    door::step_hung(self, world, row, plan, physics, standing);
                }
                Body::Hung(plan) => {
                    let moved = hung::Moved {
                        speed: self.pulls(row),
                        is_blocked: false,
                    };
                    hung::step(self, world, row, plan, physics, &moved);
                }
                _ if !row.is_on(world) => {}
                Body::Door(plan) => door::step(self, world, row, plan, physics, standing)?,
                Body::Sound(plan) => sound::step(self, world, row, plan),
                Body::Animated(plan) => animation::step(self, world, row, plan),
                Body::Crank(plan) => crank::step(self, world, row, plan),
                _ => {}
            }
        }
        self.place_solids(world, physics)?;
        self.move_the_waters(world, physics)
    }

    pub fn place_solids(
        &self,
        world: &World,
        physics: &mut PhysicsWorld,
    ) -> Result<(), PhysicsError> {
        for row in &self.plan.rows {
            match &row.body {
                Body::Door(plan) => door::stand(world, row, plan, physics)?,
                Body::Hung(plan) => plan.stand(row, physics)?,
                Body::Loose(_) if self.is_gone_to_pieces(&row.id) => {
                    if let Some(entity) = row.entity {
                        physics.remove_body(entity);
                    }
                }
                Body::Loose(_) if self.slides_into_its_place(world, &row.id) => {}
                Body::Loose(plan) => plan.stand(row, physics)?,
                Body::Lift(plan) => plan.stand(row, physics)?,
                Body::Cart(plan) => plan.stand(world, row, physics)?,
                _ => {}
            }
        }
        self.tie_the_ropes(world, physics)?;
        Ok(())
    }

    pub fn move_creatures(&mut self, world: &mut World, physics: &PhysicsWorld, prey: &Prey) {
        if self.state.bent.creatures_stand {
            return;
        }
        let Some(person) = self.points.person.filter(|_| !self.stands_still()) else {
            return;
        };
        let plan = Rc::clone(&self.plan);
        let mut points = std::mem::take(&mut self.points);
        for row in &plan.rows {
            let Body::Creature(creature) = &row.body else {
                continue;
            };
            if self.has_ended() {
                break;
            }
            if !self.is_here(world, row) {
                continue;
            }
            points.look_at_the_doors(&plan, world, &row.id);
            let ground = Ground {
                plan: &plan,
                points: &points,
                physics,
                person,
            };
            creature::step(self, world, row, creature, &ground, prey);
        }
        self.points = points;
    }

    pub(crate) fn is_here(&self, world: &World, row: &Row) -> bool {
        row.is_on(world) && !self.absent.contains(&row.id)
    }

    pub fn creatures<'a>(&'a self, world: &'a World) -> impl Iterator<Item = Creature<'a>> {
        let rows = self.plan.rows.iter();
        let here = rows.filter(|row| !self.absent.contains(&row.id));
        here.filter_map(|row| match &row.body {
            Body::Creature(creature) => creature::shown(world, row, creature),
            _ => None,
        })
    }

    pub fn look_around(&mut self, world: &mut World, seen: &Seen) {
        if !self.stands_still() {
            self.look_who_is_where(world, seen);
        }
        if self.state.crossing.is_some() {
            self.raise_in_the_level(LEFT);
        }
        saving::save_what_waits(self, world);
    }

    fn look_who_is_where(&mut self, world: &mut World, seen: &Seen) {
        let plan = Rc::clone(&self.plan);
        for row in &plan.rows {
            if !row.is_on(world) {
                if let Body::Exit(plan) = &row.body {
                    exit::step_out(world, row, plan, seen.feet);
                }
                continue;
            }
            match &row.body {
                Body::Trigger(plan) => trigger::look(self, world, row, plan, seen),
                Body::Exit(plan) => exit::look(self, world, row, plan, seen),
                Body::Water(plan) => water::look(self, world, row, plan, seen),
                Body::Zoom(plan) => zoom::look(self, world, row, plan, seen),
                Body::Checkpoint(plan) => saving::look(self, world, row, plan, seen),
                _ => {}
            }
        }
    }

    pub fn page(&self) -> Option<Page<'_>> {
        let row = self.plan.row(self.state.open_note.as_deref()?)?;
        match &row.body {
            Body::Note(note) => Some(note.page(row)),
            _ => None,
        }
    }

    pub fn is_reading(&self) -> bool {
        self.state.open_note.is_some() || self.state.on_screen.is_some()
    }

    pub fn stands_still(&self) -> bool {
        self.is_reading() && self.reading == WhileReading::Stops
    }

    pub fn lights_the_player(&self, world: &World, seen: &Seen) -> bool {
        self.plan.rows.iter().any(|row| match &row.body {
            Body::Lamp(plan) => lamp::lights(world, row, plan, seen),
            _ => false,
        })
    }

    pub fn light_at(
        &self,
        world: &World,
        at: Location,
        is_clear: &dyn Fn(Location, Location) -> bool,
    ) -> [Fx; 3] {
        let lamps = self.plan.rows.iter().filter_map(|row| match &row.body {
            Body::Lamp(plan) => Some(lamp::light_at(world, row, plan, at, is_clear)),
            _ => None,
        });
        lamps.fold(Shine::DARK, shine::add)
    }

    pub fn brightness(&self, world: &World, id: &str) -> Option<Fx> {
        let row = self.plan.row(id)?;
        match &row.body {
            Body::Lamp(plan) => lamp::brightness(world, row, plan, self.tick),
            _ => None,
        }
    }

    pub fn steady_brightness(&self, world: &World, id: &str) -> Option<Fx> {
        let row = self.plan.row(id)?;
        match &row.body {
            Body::Lamp(plan) => lamp::steady_brightness(world, row, plan),
            _ => None,
        }
    }

    pub fn drawn<'a>(&'a self, world: &'a World) -> impl Iterator<Item = Drawn> + 'a {
        let here = self.plan.rows.iter();
        let here = here.filter(|row| !self.absent.contains(&row.id));
        let creatures = here.filter_map(|row| match &row.body {
            Body::Creature(plan) => creature::drawn(world, row, plan, self.tick),
            _ => None,
        });
        let things = drawn::all(world, &self.plan.rows, self.tick);
        let pieces = self.drawn_pieces();
        things
            .chain(pieces)
            .chain(self.drawn_dropped())
            .chain(creatures)
    }

    pub fn playing<'a>(&'a self, world: &'a World) -> impl Iterator<Item = Playing<'a>> {
        self.plan.rows.iter().filter_map(|row| match &row.body {
            Body::Sound(plan) => sound::playing(world, row, plan),
            Body::Lift(plan) => lift::playing(world, row, plan),
            Body::Cart(plan) => cart::playing(world, row, plan),
            _ => None,
        })
    }

    pub fn wanted_saves(&self) -> &[Wanted] {
        &self.told.wanted
    }

    pub fn used_places(&self) -> &[u16] {
        &self.told.used_places
    }

    pub fn give_back_a_use(&mut self, world: &mut World, place: u16) {
        saving::give_back_a_use(self, world, place);
    }

    pub fn oil_ticks(&self) -> u32 {
        self.told.oil_ticks
    }

    pub fn ending(&self) -> Option<&Ending> {
        self.state.ending.as_ref()
    }

    pub fn has_ended(&self) -> bool {
        self.state.ending.is_some()
    }

    pub fn said(&self) -> Option<&str> {
        self.told.said.as_deref()
    }

    pub fn set_in_the_table(&mut self, name: &str, value: Kept) -> Result<(), String> {
        table::set(&mut self.state.table, name, value)
    }

    pub fn told_to_the_game(&self) -> &[(String, Kept)] {
        &self.told.for_the_game
    }

    pub fn sounds(&self) -> &[Heard] {
        &self.told.sounds
    }

    pub fn noises(&self) -> &[Noise] {
        &self.state.noises
    }

    pub fn trace(&self) -> impl Iterator<Item = &Entry> {
        self.told.trace.entries()
    }

    pub fn events(&self) -> &[Event] {
        &self.state.events
    }

    pub fn take_boxes_run(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.told.boxes_run)
    }

    pub fn waiting(&self) -> &[Call] {
        &self.state.waiting
    }

    pub fn put_off(&self) -> impl ExactSizeIterator<Item = &Call> {
        self.state.late.iter()
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        let state = &self.state;
        hasher.write_u64(state.events.len() as u64);
        for event in &state.events {
            event.hash_into(hasher);
        }
        hasher.write_u64(state.waiting.len() as u64);
        for call in &state.waiting {
            call.hash_into(hasher);
        }
        hasher.write_u64(state.late.len() as u64);
        for call in &state.late {
            call.hash_into(hasher);
        }
        table::hash_into(&state.table, hasher);
        hasher.write_u64(state.used_once.len() as u64);
        for (object, event, function) in &state.used_once {
            for text in [object, event, function] {
                hash_text(hasher, text);
            }
        }
        hasher.write_bool(state.ending.is_some());
        if let Some(ending) = &state.ending {
            hasher.write_bool(ending.won);
            hash_text(hasher, &ending.text);
        }
        hasher.write_bool(state.open_note.is_some());
        if let Some(note) = &state.open_note {
            hash_text(hasher, note);
        }
        for noise in self.noises_held_back() {
            noise.hash_into(hasher);
        }
        if let Some(crossing) = &state.crossing {
            hash_text(hasher, CROSSING);
            crossing.hash_into(hasher);
        }
        if state.saves_on_arrival {
            hash_text(hasher, SAVES_ON_ARRIVAL);
        }
        if let Some(on_screen) = state.on_screen {
            on_screen.hash_into(hasher);
        }
        dropped::hash_into(&state.dropped, hasher);
        self.hash_held(hasher);
        self.hash_climbed(hasher);
        if let Some(hidden) = &state.hidden {
            hidden.hash_into(hasher);
        }
        if let Some(zoomed) = &state.zoomed {
            zoomed.hash_into(hasher);
        }
        if !state.sounds_going_on.is_empty() {
            hash_text(hasher, SOUNDS_GOING_ON);
            for left in &state.sounds_going_on {
                hasher.write_u32(*left);
            }
        }
        self.hash_what_broke(hasher);
        state.bent.hash_into(hasher);
    }

    pub fn save(&self, parts: &mut Parts) -> Result<(), SaveError> {
        let state = &self.state;
        parts.put(LEVEL_PRINT, &self.plan.print())?;
        parts.put("events", &state.events)?;
        parts.put("waiting", &state.waiting)?;
        parts.put("late", &state.late)?;
        parts.put("table", &state.table)?;
        parts.put("used_once", &state.used_once)?;
        parts.put("ending", &state.ending)?;
        parts.put(OPEN_NOTE, &state.open_note)?;
        if let Some(crossing) = &state.crossing {
            parts.put(CROSSING, crossing)?;
        }
        if state.saves_on_arrival {
            parts.put(SAVES_ON_ARRIVAL, &true)?;
        }
        if let Some(on_screen) = &state.on_screen {
            parts.put(ON_SCREEN, on_screen)?;
        }
        if !state.dropped.is_empty() {
            parts.put(DROPPED, &state.dropped)?;
        }
        if let Some(held) = &state.held {
            parts.put(HELD, held)?;
        }
        if let Some(climbed) = &state.climbed {
            parts.put(CLIMBS, climbed)?;
        }
        if let Some(hidden) = &state.hidden {
            parts.put(HIDES, hidden)?;
        }
        if let Some(zoomed) = &state.zoomed {
            parts.put(ZOOMED, zoomed)?;
        }
        if !state.sounds_going_on.is_empty() {
            parts.put(SOUNDS_GOING_ON, &state.sounds_going_on)?;
        }
        if !state.airborne.is_unused() {
            parts.put(AIRBORNE, &state.airborne)?;
        }
        if !state.broken.is_empty() {
            parts.put(BROKEN, &state.broken)?;
        }
        if !state.struck.is_empty() {
            parts.put(STRUCK, &state.struck)?;
        }
        if state.bent != Bent::default() {
            parts.put(BENT, &state.bent)?;
        }
        parts.put("noises", &self.noises_held_back())
    }

    pub fn load(&mut self, parts: &mut Parts, world: &World) -> Result<(), SaveError> {
        self.plan.check(world)?;
        let print = parts.take_if_there::<u64>(LEVEL_PRINT)?;
        if print.is_some_and(|print| print != self.plan.print()) {
            let changed = "the things of the level have changed since";
            return Err(SaveError::misfit("the level", changed));
        }
        self.state = State {
            events: parts.take("events")?,
            waiting: parts.take("waiting")?,
            late: parts.take("late")?,
            table: parts.take("table")?,
            used_once: parts.take("used_once")?,
            ending: parts.take("ending")?,
            open_note: parts.take(OPEN_NOTE)?,
            noises: parts.take("noises")?,
            crossing: parts.take_if_there(CROSSING)?,
            saves_on_arrival: parts.take_if_there(SAVES_ON_ARRIVAL)?.unwrap_or(false),
            on_screen: parts.take_if_there(ON_SCREEN)?,
            dropped: parts.take_if_there(DROPPED)?.unwrap_or_default(),
            held: parts.take_if_there(HELD)?,
            climbed: parts.take_if_there(CLIMBS)?,
            hidden: parts.take_if_there(HIDES)?,
            zoomed: parts.take_if_there(ZOOMED)?,
            sounds_going_on: parts.take_if_there(SOUNDS_GOING_ON)?.unwrap_or_default(),
            airborne: parts.take_if_there(AIRBORNE)?.unwrap_or_default(),
            broken: parts.take_if_there(BROKEN)?.unwrap_or_default(),
            struck: parts.take_if_there(STRUCK)?.unwrap_or_default(),
            bent: parts.take_if_there(BENT)?.unwrap_or_default(),
        };
        let mut broken = self.state.broken.iter();
        if let Some(gone) = broken.find(|it| !it.is_a_loose_thing(&self.plan)) {
            let reason = format!("{} is no loose thing of this level", gone.id());
            return Err(SaveError::misfit(BROKEN, reason));
        }
        for one in &self.state.dropped {
            self.known_item(&one.item)
                .map_err(|reason| SaveError::misfit(DROPPED, reason))?;
        }
        if let Some(id) = &self.state.open_note
            && self.page().is_none()
        {
            let reason = format!("{id} is no note of this level");
            return Err(SaveError::misfit(OPEN_NOTE, reason));
        }
        let hidden = self.state.hidden.as_ref();
        if hidden.is_some_and(|hidden| !hiding::is_a_spot(&self.plan, hidden)) {
            let gone = "the place the player hides in is gone";
            return Err(SaveError::misfit(HIDES, gone));
        }
        let zoomed = self.state.zoomed.as_ref();
        if zoomed.is_some_and(|zoomed| !zoom::is_an_area(&self.plan, zoomed)) {
            let gone = "the area the view is near to is gone";
            return Err(SaveError::misfit(ZOOMED, gone));
        }
        self.told = Told::default();
        Ok(())
    }

    pub(crate) fn keep_the_story(&self, progress: &mut LevelProgress) {
        let state = &self.state;
        let leaves = state.crossing.is_some();
        let is_leaving =
            |event: &Event| leaves && event.object == Thing::Level && event.event == LEFT;
        let events = state.events.iter().filter(|event| !is_leaving(event));
        progress.events = events.cloned().collect();
        progress.late = state.late.iter().cloned().collect();
        let timers = state.waiting.iter().map(|call| call.function.clone());
        progress.timers = timers.collect();
        progress.table.clone_from(&state.table);
        progress.used_once.clone_from(&state.used_once);
        progress.dropped.clone_from(&state.dropped);
        progress.broken = state.broken.iter().map(Broken::lying_still).collect();
        progress.struck.clone_from(&state.struck);
        progress.ending.clone_from(&state.ending);
        progress.open_note.clone_from(&state.open_note);
    }

    pub(crate) fn tell_the_story_on(&mut self, progress: &LevelProgress, is_here: bool) {
        let plan = Rc::clone(&self.plan);
        let is_known = |thing: &Thing| match thing {
            Thing::Object(id) => plan.row(id).is_some(),
            Thing::Level | Thing::Player => true,
        };
        let events = progress.events.iter();
        let events = events.filter(|event| is_known(&event.object));
        let late = progress.late.iter().filter(|call| is_known(&call.me));
        let broken = progress.broken.iter().filter(|it| it.fits(&plan));
        let struck = progress.struck.iter();
        let struck = struck.filter(|(id, _)| plan.row(id).is_some());
        self.state = State {
            events: events.cloned().collect(),
            late: late.cloned().collect(),
            table: progress.table.clone(),
            used_once: progress.used_once.clone(),
            ending: progress.ending.clone().filter(|_| is_here),
            broken: broken.cloned().collect(),
            struck: struck.map(|(id, ticks)| (id.clone(), *ticks)).collect(),
            ..State::default()
        };
        let open_note = progress.open_note.as_deref();
        if let Some(row) = open_note.and_then(|id| plan.row(id)) {
            self.raise(row, "closed", Some(Thing::Player));
        }
    }

    pub fn hear_later(&mut self, noises: &[Noise]) {
        if self.stands_still() {
            self.state.noises.extend(noises.iter().map(|noise| Noise {
                instigator: None,
                ..*noise
            }));
        }
    }

    fn noises_held_back(&self) -> &[Noise] {
        if self.stands_still() {
            &self.state.noises
        } else {
            &[]
        }
    }

    pub fn be_watched(&mut self, by: Option<&Watched>) {
        self.watched = by.cloned();
    }

    fn tell_the_watcher(&self, ran: Ran) {
        if let Some(watched) = &self.watched {
            watched.borrow_mut().note(ran);
        }
    }

    fn tell(&mut self, entry: Entry) {
        if self.watched.is_some() {
            self.tell_the_watcher(Ran {
                object: entry.object.clone(),
                event: entry.event.clone(),
                function: entry.function.clone(),
                what: entry.what.clone(),
                is_mistake: entry.is_mistake,
                tick: entry.tick,
                times: 1,
            });
        }
        self.told.trace.add(entry);
    }

    fn enter(&mut self, object: String, event: Option<&str>, call: Option<&Call>, what: String) {
        self.tell(Entry {
            tick: self.tick,
            object,
            event: event.map(str::to_string),
            function: call.map(|call| call.function.clone()),
            what,
            is_mistake: false,
        });
    }

    pub(crate) fn note(&mut self, row: &Row, event: Option<&str>, what: &str) {
        self.enter(row.id.clone(), event, None, what.to_string());
    }

    pub(crate) fn raise(&mut self, row: &Row, event: &str, who: Option<Thing>) {
        self.note(row, Some(event), "happened");
        self.state.events.push(Event {
            object: Thing::Object(row.id.clone()),
            event: event.to_string(),
            who,
        });
    }

    pub(crate) fn about_an_item(&mut self, item: &str, what: &str) {
        self.enter(item.to_string(), None, None, what.to_string());
    }

    pub(crate) fn shown(&self) -> Option<OnScreen> {
        self.state.on_screen
    }

    pub(crate) fn show(&mut self, wanted: Option<OnScreen>) {
        self.state.on_screen = wanted;
    }

    pub fn dropped(&self) -> &[Dropped] {
        &self.state.dropped
    }

    pub(crate) fn held(&self) -> Option<&Held> {
        self.state.held.as_ref()
    }

    pub(crate) fn held_mut(&mut self) -> &mut Option<Held> {
        &mut self.state.held
    }

    pub(crate) fn climbed(&self) -> Option<&Climbed> {
        self.state.climbed.as_ref()
    }

    pub(crate) fn climbed_mut(&mut self) -> &mut Option<Climbed> {
        &mut self.state.climbed
    }

    pub(crate) fn zoomed(&self) -> Option<&Zoomed> {
        self.state.zoomed.as_ref()
    }

    pub(crate) fn zoomed_mut(&mut self) -> &mut Option<Zoomed> {
        &mut self.state.zoomed
    }

    pub(crate) fn hidden(&self) -> Option<&Hidden> {
        self.state.hidden.as_ref()
    }

    pub(crate) fn hidden_mut(&mut self) -> &mut Option<Hidden> {
        &mut self.state.hidden
    }

    pub(crate) fn hand_mut(&mut self) -> &mut [i32; 2] {
        &mut self.told.hand
    }

    pub(crate) fn airborne(&self) -> &Airborne {
        &self.state.airborne
    }

    pub(crate) fn airborne_mut(&mut self) -> &mut Airborne {
        &mut self.state.airborne
    }

    pub(crate) fn sounds_going_on(&mut self) -> &mut Vec<u32> {
        &mut self.state.sounds_going_on
    }

    pub(crate) fn broken(&self) -> &[Broken] {
        &self.state.broken
    }

    pub(crate) fn broken_mut(&mut self) -> &mut Vec<Broken> {
        &mut self.state.broken
    }

    pub(crate) fn struck(&self) -> &BTreeMap<String, u32> {
        &self.state.struck
    }

    pub(crate) fn struck_mut(&mut self) -> &mut BTreeMap<String, u32> {
        &mut self.state.struck
    }

    pub(crate) fn dropped_mut(&mut self) -> &mut Vec<Dropped> {
        &mut self.state.dropped
    }

    pub(crate) fn mistake(&mut self, row: &Row, what: &str) {
        self.tell(Entry {
            tick: self.tick,
            object: row.id.clone(),
            event: None,
            function: None,
            what: what.to_string(),
            is_mistake: true,
        });
    }

    pub(crate) fn table(&self) -> &Table {
        &self.state.table
    }

    pub(crate) fn bent(&self) -> Bent {
        self.state.bent
    }

    pub(crate) fn bent_mut(&mut self) -> &mut Bent {
        &mut self.state.bent
    }

    pub(crate) fn answers(&self) -> &[Result<String, String>] {
        &self.told.answers
    }

    pub(crate) fn answers_mut(&mut self) -> &mut Vec<Result<String, String>> {
        &mut self.told.answers
    }

    fn raise_in_the_level(&mut self, event: &str) {
        if self.plan.lines(&Thing::Level, event).next().is_none() {
            return;
        }
        self.enter(
            name_of(&Thing::Level),
            Some(event),
            None,
            "happened".to_string(),
        );
        self.state.events.push(Event {
            object: Thing::Level,
            event: event.to_string(),
            who: Some(Thing::Player),
        });
    }

    pub fn run_next_tick(&mut self, function: &str) {
        self.run_next_tick_for(function, Thing::Level);
    }

    pub(crate) fn run_next_tick_for(&mut self, function: &str, me: Thing) {
        self.state.late.push_back(Call {
            ticks_left: 0,
            function: function.to_string(),
            me,
            who: Some(Thing::Player),
            line: None,
            at: None,
            values: Handed::new(),
        });
        self.calls_put_off += 1;
    }

    pub fn crossing(&self) -> Option<&Crossing> {
        self.state.crossing.as_ref()
    }

    pub(crate) fn leave(&mut self, crossing: Crossing) {
        if !self.has_ended() {
            self.state.crossing = Some(crossing);
        }
    }

    pub fn close_the_note(&mut self, world: &World) {
        self.state.on_screen = None;
        note::close(self, world, Some(Thing::Player));
    }

    pub fn begin_crossing(&mut self, world: &World) -> Option<Crossing> {
        let crossing = self.state.crossing.take()?;
        self.close_the_note(world);
        self.state.hidden = None;
        self.state.zoomed = None;
        self.state.saves_on_arrival = false;
        let what = format!("the player goes to {}", crossing.into);
        self.enter(name_of(&Thing::Level), None, None, what);
        Some(crossing)
    }

    pub fn arrival(&self, wanted: &str) -> Option<Arrival> {
        crossing::arrival(&self.plan, wanted)
    }

    pub fn stands_in_the_exits(&self, world: &mut World, feet: Location) {
        for row in &self.plan.rows {
            if let Body::Exit(plan) = &row.body {
                exit::arrive(world, row, plan, feet);
            }
        }
    }

    pub fn arrive(&mut self, world: &mut World, feet: Location, arrival: &Arriving) {
        self.stands_in_the_exits(world, feet);
        if arrival.is_return {
            self.raise_in_the_level(ENTERED);
        }
        self.state.saves_on_arrival = arrival.saves;
        let what = format!("the player comes from {}", arrival.from);
        self.enter(name_of(&Thing::Level), None, None, what);
        self.sound(arrival.sound, feet);
    }

    pub fn save_on_arrival(&mut self) -> bool {
        std::mem::take(&mut self.state.saves_on_arrival)
    }

    pub fn goes_on_telling(&mut self, before: &mut Objects) {
        let new = std::mem::take(&mut self.told.trace);
        self.told.trace = std::mem::take(&mut before.told.trace);
        for entry in new.entries() {
            self.told.trace.add(entry.clone());
        }
        self.tick = before.tick;
        self.told.said = before.told.said.take();
        self.told.for_the_game = std::mem::take(&mut before.told.for_the_game);
        self.told.answers = std::mem::take(&mut before.told.answers);
        self.state.bent = before.state.bent;
    }

    pub(crate) fn say(&mut self, text: &str) {
        if !text.is_empty() {
            self.told.said = Some(text.to_string());
        }
    }

    pub(crate) fn sound(&mut self, file: &str, at: Location) {
        self.sound_of_strength(file, at, Fx::ONE);
    }

    pub(crate) fn sound_of_strength(&mut self, file: &str, at: Location, strength: Fx) {
        if !file.is_empty() {
            let file = file.to_string();
            self.told.sounds.push(Heard { file, at, strength });
        }
    }

    pub(crate) fn noise(&mut self, at: Location, loudness: Fx) {
        if loudness > Fx::ZERO {
            self.state.noises.push(Noise::new(at, loudness));
        }
    }

    pub(crate) fn noise_by(&mut self, who: Option<&Thing>, at: Location, loudness: Fx) {
        let maker = match who {
            Some(Thing::Object(id)) => self.plan.row(id),
            _ => None,
        };
        let creature = maker.filter(|row| row.kind.base() == CREATURE);
        let instigator = creature.and_then(|row| row.entity);
        self.noise(at, loudness);
        if let Some(noise) = self.state.noises.last_mut().filter(|_| loudness > Fx::ZERO) {
            noise.instigator = instigator;
        }
    }

    pub(crate) fn pour(&mut self, ticks: u32) {
        self.told.oil_ticks = self.told.oil_ticks.saturating_add(ticks);
    }

    pub(crate) fn want(&mut self, save: Wanted) {
        self.told.wanted.push(save);
    }

    pub(crate) fn place_was_used(&mut self, row: &Row) {
        let place = self.plan.rows.iter().position(|it| it.id == row.id);
        let place = place.and_then(|place| u16::try_from(place).ok());
        self.told.used_places.extend(place);
    }

    pub(crate) fn open_note(&mut self, id: &str) {
        self.state.on_screen = None;
        self.state.open_note = Some(id.to_string());
    }

    pub(crate) fn close_note(&mut self) -> Option<String> {
        self.state.open_note.take()
    }

    pub(crate) fn has_open(&self, id: &str) -> bool {
        self.state.open_note.as_deref() == Some(id)
    }

    pub(crate) fn end(&mut self, won: bool, text: &str) {
        if self.has_ended() {
            let what = "nothing changes: the game has ended already";
            self.enter(name_of(&Thing::Level), None, None, what.to_string());
            return;
        }
        self.close_note();
        self.state.on_screen = None;
        self.state.crossing = None;
        self.state.zoomed = None;
        self.told.wanted.clear();
        self.state.ending = Some(Ending {
            won,
            text: text.to_string(),
        });
    }

    pub(crate) fn act(
        &mut self,
        world: &mut World,
        thing: &Thing,
        action: &str,
    ) -> Result<(), String> {
        let id = match thing {
            Thing::Player => return Err(format!("the player cannot {action:?}")),
            Thing::Level if ["win", "lose"].contains(&action) => {
                self.end(action == "win", "");
                return Ok(());
            }
            Thing::Level => return Err(format!("the level cannot {action:?}")),
            Thing::Object(id) => id,
        };
        let plan = Rc::clone(&self.plan);
        let row = plan.find(id)?;
        if !row.kind.actions().iter().any(|it| it.name == action) {
            return Err(format!("{} cannot {action:?}", row.shown()));
        }
        let wanted = match action {
            "switch_on" => Some(true),
            "switch_off" => Some(false),
            _ => None,
        };
        if let (Some(on), Some(entity)) = (wanted, row.entity) {
            let switched = world.get_mut::<Switched>(entity);
            let changed = switched.is_some_and(|it| std::mem::replace(&mut it.on, on) != on);
            if changed && matches!(row.body, Body::Particles) {
                self.state.airborne.switched(&row.id, on);
            }
            self.note_action(row, action, changed);
            return Ok(());
        }
        if matches!(row.body, Body::Particles) && action == BURST {
            self.state.airborne.burst(&row.id, row.is_on(world));
            self.note_action(row, action, true);
            return Ok(());
        }
        if !row.is_on(world) {
            let what = format!("{action}: nothing happens, it is switched off");
            self.note(row, None, &what);
            return Ok(());
        }
        if self.absent.contains(&row.id) {
            let what = format!("{action}: nothing happens, it is in another level");
            self.note(row, None, &what);
            return Ok(());
        }
        let who = self.caller.as_ref().and_then(|(_, who)| who.clone());
        match &row.body {
            Body::Door(plan) => match door::act(self, world, row, plan, action, who) {
                Ok(changed) => self.note_action(row, action, changed),
                Err(why) => {
                    let what = format!("{action}: nothing happens, {why}");
                    self.note(row, None, &what);
                }
            },
            Body::Hung(_) => {
                let changed = hung::go_to(world, row, action == "open", who);
                self.note_action(row, action, changed);
            }
            Body::Crank(plan) => match crank::act(world, row, plan, action, who) {
                Ok(changed) => self.note_action(row, action, changed),
                Err(why) => {
                    let what = format!("{action}: nothing happens, {why}");
                    self.note(row, None, &what);
                }
            },
            Body::Lift(plan) => match lift::act(world, row, plan, action, who) {
                Ok(changed) => self.note_action(row, action, changed),
                Err(why) => {
                    let what = format!("{action}: nothing happens, {why}");
                    self.note(row, None, &what);
                }
            },
            Body::Water(plan) => match water::act(world, row, plan, action, who) {
                Ok(changed) => self.note_action(row, action, changed),
                Err(why) => {
                    let what = format!("{action}: nothing happens, {why}");
                    self.note(row, None, &what);
                }
            },
            Body::Rope(plan) => match rope::act(self, world, row, plan, action, who) {
                Ok(changed) => self.note_action(row, action, changed),
                Err(why) => {
                    let what = format!("{action}: nothing happens, {why}");
                    self.note(row, None, &what);
                }
            },
            Body::Rail => match rail::act(self, world, row, action, who) {
                Ok(changed) => self.note_action(row, action, changed),
                Err(why) => {
                    let what = format!("{action}: nothing happens, {why}");
                    self.note(row, None, &what);
                }
            },
            Body::Cart(plan) => match cart::act(world, row, plan, action, who) {
                Ok(changed) => self.note_action(row, action, changed),
                Err(why) => {
                    let what = format!("{action}: nothing happens, {why}");
                    self.note(row, None, &what);
                }
            },
            Body::Key(plan) => {
                let changed = key::take(self, world, row, plan, who);
                self.note_action(row, action, changed);
            }
            Body::Item(plan) if action == "give" => {
                let given = self.give_carried(world, &plan.item, 1)?;
                self.note_action(row, action, given > 0);
            }
            Body::Item(plan) if action == "take_away" => {
                let gone = self.take_away_carried(world, &plan.item, 1);
                self.note_action(row, action, gone > 0);
            }
            Body::Item(plan) => {
                let changed = item::take(self, world, row, plan, who);
                self.note_action(row, action, changed);
            }
            Body::Exit(plan) if action == "leave" => {
                let what = match exit::leave(self, world, row, plan) {
                    Ok(()) => action.to_string(),
                    Err(why) => format!("{action}: nothing happens, {why}"),
                };
                self.note(row, None, &what);
            }
            Body::Exit(_) => {
                let changed = exit::act(world, row, action);
                self.note_action(row, action, changed);
            }
            Body::Lamp(plan) => {
                let changed = lamp::act(self, world, row, plan, action, who);
                self.note_action(row, action, changed);
            }
            Body::Sound(plan) => {
                let changed = sound::act(self, world, row, plan, action);
                self.note_action(row, action, changed);
            }
            Body::Animated(plan) => match animation::act(world, row, plan, action) {
                Ok(changed) => self.note_action(row, action, changed),
                Err(why) => {
                    let what = format!("{action}: nothing happens, {why}");
                    self.note(row, None, &what);
                }
            },
            Body::Note(_) if self.has_ended() => {
                let what = format!("{action}: nothing happens, the game has ended");
                self.note(row, None, &what);
            }
            Body::Note(plan) => {
                let changed = note::open(self, world, row, plan, who);
                self.note_action(row, action, changed);
            }
            Body::Creature(_) => {
                let changed = creature::act(self, world, row, action, who);
                self.note_action(row, action, changed);
            }
            Body::Checkpoint(_) => {
                let changed = saving::save_now(self, world, row);
                self.note_action(row, action, changed);
            }
            Body::Stick(_) => {
                let changed = stick::act(world, row);
                self.note_action(row, action, changed);
            }
            Body::Zoom(_) => {
                let changed = zoom::act(self, row, action);
                self.note_action(row, action, changed);
            }
            Body::Spot(_) => {
                let changed = hiding::act(self, row);
                self.note_action(row, action, changed);
            }
            Body::Loose(_) => match self.break_thing(world, row, who) {
                Ok(changed) => self.note_action(row, action, changed),
                Err(why) => {
                    let what = format!("{action}: nothing happens, {why}");
                    self.note(row, None, &what);
                }
            },
            Body::Trigger(_)
            | Body::Oil(_)
            | Body::SavePlace(_)
            | Body::Climb(_)
            | Body::NoGo(_)
            | Body::Node(_)
            | Body::Particles
            | Body::Other => {
                let what = format!(
                    "{action}: nothing happens, a {} cannot do that yet",
                    row.kind.name()
                );
                self.note(row, None, &what);
            }
        }
        Ok(())
    }

    fn note_action(&mut self, row: &Row, action: &str, changed: bool) {
        let what = if changed {
            action.to_string()
        } else {
            format!("{action}: nothing changes, it is so already")
        };
        self.note(row, None, &what);
    }

    pub(crate) fn read(&self, world: &World, thing: &Thing, reading: &str) -> Result<Kept, String> {
        let Thing::Object(id) = thing else {
            return Err(format!("{} has no reading {reading:?}", name_of(thing)));
        };
        let row = self.plan.find(id)?;
        let lacks = || format!("{} has no reading {reading:?}", row.shown());
        let known = row.kind.readings().iter().any(|it| it.name == reading);
        let entity = row.entity.filter(|_| known).ok_or_else(lacks)?;
        if reading == "times_used" {
            let state = world.get::<SavePlaceState>(entity).ok_or_else(lacks)?;
            return Ok(Kept::Whole(state.times_used.into()));
        }
        if let Body::Crank(plan) = &row.body
            && !["is_on", "is_held"].contains(&reading)
        {
            let state = world.get::<CrankState>(entity).ok_or_else(lacks)?;
            return Ok(crank::answer(plan, state, reading));
        }
        if matches!(row.body, Body::Water(_)) && reading != "is_on" {
            return water::answer(world, row, reading).ok_or_else(lacks);
        }
        let own = match &row.body {
            Body::Rope(plan) => rope::answer(world, row, plan, reading),
            Body::Cart(_) if reading == "is_ridden" => Some(Kept::Flag(self.rides == row.entity)),
            Body::Cart(plan) => cart::answer(world, row, plan, reading),
            Body::Rail if reading == "is_aside" => rail::answer(world, row),
            _ => None,
        };
        if let Some(answer) = own {
            return Ok(answer);
        }
        let answer = match (reading, &row.body) {
            ("is_on", _) => Some(row.is_on(world)),
            ("is_held", _) => Some(self.in_his_hand() == Some(row.id.as_str())),
            ("is_climbed", _) => Some(self.climbs() == Some(row.id.as_str())),
            (_, Body::Lift(_)) => lift::answer(world, row, reading),
            ("is_broken", Body::Loose(_)) => Some(self.is_broken(&row.id)),
            ("is_open", Body::Hung(_)) => world.get::<HungState>(entity).map(|it| it.open),
            ("is_full", _) => stick::is_full(world, row),
            ("is_near", _) => Some(self.zooms_in_on() == Some(row.id.as_str())),
            ("is_occupied", Body::Spot(_)) => Some(self.hides_in() == Some(row.id.as_str())),
            ("is_occupied", _) => world
                .get::<TriggerState>(entity)
                .map(TriggerState::is_occupied),
            ("is_locked", Body::Exit(_)) => world.get::<ExitState>(entity).map(|it| it.locked),
            ("is_open" | "is_locked" | "is_broken", Body::Door(_)) => {
                world.get::<DoorState>(entity).map(|it| it.answer(reading))
            }
            ("is_carried" | "is_taken", Body::Key(_)) => {
                world.get::<KeyState>(entity).map(|it| it.answer(reading))
            }
            ("is_taken", Body::Item(_)) => Some(!item::is_there(world, row)),
            ("is_taken", Body::Oil(_)) => world.get::<OilState>(entity).map(|it| it.taken),
            ("is_lit", _) => world.get::<LampState>(entity).map(|it| it.lit),
            (_, Body::Animated(_)) => world
                .get::<AnimationState>(entity)
                .map(|it| it.answer(reading)),
            ("is_playing", _) => world.get::<SoundState>(entity).map(|it| it.playing),
            ("is_awake" | "is_hunting", _) => world
                .get::<CreatureState>(entity)
                .map(|it| self.is_here(world, row) && it.answer(reading)),
            ("is_reached", _) => world.get::<CheckpointState>(entity).map(|it| it.reached),
            ("is_read", _) => world.get::<NoteState>(entity).map(|it| it.read),
            _ => None,
        };
        answer
            .map(Kept::Flag)
            .ok_or_else(|| format!("a {} cannot answer {reading:?} yet", row.kind.name()))
    }
}

impl Room {
    pub fn with(objects: Objects) -> Room {
        Room {
            objects,
            ..Room::default()
        }
    }

    fn gather(&mut self) {
        let state = &mut self.objects.state;
        for call in &mut state.waiting {
            call.ticks_left = call.ticks_left.saturating_sub(1);
        }
        let (due, waiting) = std::mem::take(&mut state.waiting)
            .into_iter()
            .partition(|call| call.ticks_left == 0);
        state.waiting = waiting;
        state.late.extend::<Vec<Call>>(due);
        let mut lines = state.late.iter().filter(|call| call.line.is_some()).count();
        self.objects.calls_put_off = state.late.len() - lines;
        let is_old = self.objects.events_of_the_last_tick.min(state.events.len());
        let new = state.events.split_off(is_old);
        let mut dropped = 0;
        let mut first_dropped = None;
        for Event { object, event, who } in std::mem::replace(&mut state.events, new) {
            for line in self.objects.plan.lines(&object, &event) {
                if lines == MOST_PUT_OFF {
                    dropped += 1;
                    first_dropped
                        .get_or_insert_with(|| (name_of(&object), event.clone(), line.run.clone()));
                    continue;
                }
                lines += 1;
                state.late.push_back(Call {
                    ticks_left: 0,
                    function: line.run.clone(),
                    me: object.clone(),
                    who: who.clone(),
                    line: Some(CalledBy {
                        event: event.clone(),
                        once: line.once,
                        is_of_the_kind: line.is_of_the_kind,
                    }),
                    at: None,
                    values: Handed::new(),
                });
            }
        }
        if let Some((object, event, function)) = first_dropped {
            self.objects.tell(Entry {
                tick: self.objects.tick,
                object,
                event: Some(event),
                function: Some(function),
                what: format!(
                    "is dropped and will not run, {dropped} in all: {MOST_PUT_OFF} functions of events wait already"
                ),
                is_mistake: true,
            });
        }
    }

    fn run_functions(&mut self, functions: &mut dyn Functions) {
        functions.begin_tick();
        self.gather();
        while let Some(call) = self.objects.state.late.front().cloned() {
            if self.objects.stands_still() {
                break;
            }
            if !functions.has_room_in_tick() {
                let what = "waits for the next tick: the functions of this one did all they may";
                self.objects
                    .enter(name_of(&call.me), None, Some(&call), what.to_string());
                break;
            }
            self.objects.state.late.pop_front();
            self.objects.calls_put_off -= usize::from(call.line.is_none());
            self.run(&call, functions);
        }
        self.objects.caller = None;
    }

    fn run(&mut self, call: &Call, functions: &mut dyn Functions) {
        let owner = name_of(&call.me);
        let event = call.line.as_ref().map(|line| line.event.as_str());
        let is_of_a_kind = call.line.as_ref().is_some_and(|line| line.is_of_the_kind);
        let result = if functions.knows(&call.function, is_of_a_kind) {
            if let Some(line) = call.line.as_ref().filter(|line| line.once) {
                let used = (owner.clone(), line.event.clone(), call.function.clone());
                if !self.objects.state.used_once.insert(used) {
                    let what = "does not run: already used".to_string();
                    self.objects.enter(owner, event, Some(call), what);
                    return;
                }
            }
            self.objects.caller = Some((call.me.clone(), call.who.clone()));
            if let Some(watched) = &self.objects.watched {
                let cause = Cause {
                    object: owner.clone(),
                    event: event.map(str::to_string),
                    who: call.who.as_ref().map(|who| who.shown().to_string()),
                };
                watched.borrow_mut().begins(self.objects.tick, cause);
            }
            let what = "runs".to_string();
            self.objects.enter(owner.clone(), event, Some(call), what);
            functions.go_on(call, self)
        } else {
            Err(format!(
                "{:?} is in no script that it may use",
                call.function
            ))
        };
        if let Err(what) = result {
            self.objects.tell(Entry {
                tick: self.objects.tick,
                object: owner,
                event: event.map(str::to_string),
                function: Some(call.function.clone()),
                what,
                is_mistake: true,
            });
        }
    }
}

impl Hands for Room {
    fn object(&mut self, name: &str) -> Result<Thing, String> {
        let row = self.objects.plan.find(name)?;
        Ok(Thing::Object(row.id.clone()))
    }

    fn is_creature(&self, thing: &Thing) -> bool {
        let Thing::Object(id) = thing else {
            return false;
        };
        let row = self.objects.plan.row(id);
        row.is_some_and(|row| row.kind.base() == CREATURE)
    }

    fn act(&mut self, thing: &Thing, action: &str) -> Result<(), String> {
        self.objects.act(&mut self.world, thing, action)
    }

    fn read(&self, thing: &Thing, reading: &str) -> Result<Kept, String> {
        self.objects.read(&self.world, thing, reading)
    }

    fn setting(&self, thing: &Thing, name: &str) -> Result<Kept, String> {
        self.objects.plan.setting(thing, name)
    }

    fn after(&mut self, seconds: Hundredths, function: &str) -> Result<(), String> {
        self.wait_for(seconds, function, None, Handed::new())
    }

    fn wait(
        &mut self,
        seconds: Hundredths,
        function: &str,
        at: &str,
        values: Handed,
    ) -> Result<(), String> {
        self.wait_for(seconds, function, Some(at), values)
    }

    fn ran(&mut self, function: &str, at: &str) {
        let run = &mut self.objects.told.boxes_run;
        let is_known = run.iter().any(|(of, id)| of == function && id == at);
        if run.len() < MOST_BOXES_RUN && !is_known {
            run.push((function.to_string(), at.to_string()));
        }
    }

    fn called(&mut self, function: &str) {
        let me = self.objects.caller.as_ref().map(|(me, _)| name_of(me));
        self.objects.tell_the_watcher(Ran {
            object: me.unwrap_or_default(),
            event: None,
            function: Some(function.to_string()),
            what: BY_ANOTHER.to_string(),
            is_mistake: false,
            tick: self.objects.tick,
            times: 1,
        });
    }

    fn all_kept(&self) -> Vec<(String, Kept)> {
        let table = self.objects.state.table.iter();
        table
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }

    fn object_by_id(&mut self, id: &str) -> Result<Thing, String> {
        match self.objects.plan.row(id) {
            Some(row) => Ok(Thing::Object(row.id.clone())),
            None => Err(format!("no object has the id {id:?}")),
        }
    }

    fn cancel(&mut self, function: &str) {
        if let Some((me, _)) = self.objects.caller.clone() {
            self.drop_calls(function, Some(&me));
        }
    }

    fn cancel_all(&mut self, function: &str) {
        self.drop_calls(function, None);
    }

    fn get(&self, name: &str) -> Option<Kept> {
        self.objects.state.table.get(name).cloned()
    }

    fn set(&mut self, name: &str, value: Kept) -> Result<(), String> {
        table::set(&mut self.objects.state.table, name, value)
    }

    fn say(&mut self, text: &str) {
        self.objects.say(text);
    }

    fn tell_game(&mut self, about: &str, value: Kept) {
        let told = &mut self.objects.told.for_the_game;
        told.push((about.to_string(), value));
    }

    fn count_of(&self, item: &str) -> Result<u32, String> {
        self.objects.count_carried(&self.world, item)
    }

    fn give(&mut self, item: &str, count: u32) -> Result<u32, String> {
        self.objects.give_carried(&mut self.world, item, count)
    }

    fn take_away(&mut self, item: &str, count: u32) -> Result<u32, String> {
        self.objects.known_item(item)?;
        Ok(self.objects.take_away_carried(&mut self.world, item, count))
    }

    fn dice(&mut self, sides: u32) -> u32 {
        self.rng.below(sides) + 1
    }
}

impl Room {
    fn drop_calls(&mut self, function: &str, owner: Option<&Thing>) {
        let is_dropped =
            |call: &Call| call.function == function && owner.is_none_or(|owner| call.me == *owner);
        let state = &mut self.objects.state;
        state.waiting.retain(|call| !is_dropped(call));
        state
            .late
            .retain(|call| call.line.is_some() || !is_dropped(call));
        let calls = state.late.iter().filter(|call| call.line.is_none());
        self.objects.calls_put_off = calls.count();
    }

    fn wait_for(
        &mut self,
        seconds: Hundredths,
        function: &str,
        at: Option<&str>,
        values: Handed,
    ) -> Result<(), String> {
        let Some((me, who)) = self.objects.caller.clone() else {
            return Err("nothing runs, so nothing can wait".to_string());
        };
        let waiting = &mut self.objects.state.waiting;
        if waiting.len() + self.objects.calls_put_off >= MOST_WAITING {
            return Err(format!("{MOST_WAITING} calls are waiting already"));
        }
        waiting.push(Call {
            ticks_left: ticks(seconds).max(1),
            function: function.to_string(),
            me,
            who,
            line: None,
            at: at.map(str::to_string),
            values,
        });
        Ok(())
    }
}
