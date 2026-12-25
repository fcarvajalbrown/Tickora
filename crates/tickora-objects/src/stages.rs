use std::collections::{BTreeSet, VecDeque};
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_physics::{PhysicsError, PhysicsWorld};
use tickora_project::{Hundredths, Kinds, Level};
use tickora_script::{Hands, Kept, Thing};

use crate::door::{DoorState, Standing};
use crate::events::{Event, hash_text};
use crate::exit::ExitState;
use crate::key::KeyState;
use crate::lamp::LampState;
use crate::plan::{Body, Plan, Row, Switched};
use crate::table::{self, Table};
use crate::trace::{Entry, Trace};
use crate::trigger::TriggerState;
use crate::waiting::{Call, CalledBy, MOST_WAITING, ticks};
use crate::{door, exit, key, lamp, trigger};

const CREATURE: &str = "creature";
const STARTED: &str = "started";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ending {
    pub won: bool,
    pub text: String,
}

pub struct Seen<'a> {
    pub feet: Location,
    pub eye: Location,
    pub gaze: Location,
    pub creatures: &'a [(String, Location)],
    pub is_clear: &'a dyn Fn(Location, Location) -> bool,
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
}

#[derive(Clone, Debug, Default)]
struct State {
    events: Vec<Event>,
    waiting: Vec<Call>,
    late: VecDeque<Call>,
    table: Table,
    used_once: BTreeSet<(String, String, String)>,
    ending: Option<Ending>,
}

#[derive(Clone, Debug, Default)]
struct Told {
    trace: Trace,
    said: Option<String>,
    sounds: Vec<String>,
    noises: Vec<Noise>,
}

#[derive(Clone, Debug, Default)]
pub struct Objects {
    plan: Rc<Plan>,
    state: State,
    told: Told,
    tick: u64,
    caller: Option<(Thing, Option<Thing>)>,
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

fn key(thing: &Thing) -> String {
    match thing {
        Thing::Level => "level".to_string(),
        Thing::Player => "the player".to_string(),
        Thing::Object(id) => id.clone(),
    }
}

impl Objects {
    pub fn open(level: &Level, kinds: &Kinds, world: &mut World) -> Result<Objects, String> {
        let plan = Plan::open(level, kinds, world)?;
        let mut objects = Objects {
            plan: Rc::new(plan),
            ..Objects::default()
        };
        objects.state.events.push(Event {
            object: Thing::Level,
            event: STARTED.to_string(),
            who: None,
        });
        Ok(objects)
    }

    pub fn begin_tick(&mut self, tick: u64) {
        self.tick = tick;
        self.told.said = None;
        self.told.sounds.clear();
        self.told.noises.clear();
    }

    pub fn use_object(&mut self, world: &mut World, id: &str) {
        let plan = Rc::clone(&self.plan);
        let Some(row) = plan.row(id) else {
            return;
        };
        if !row.is_on(world) {
            self.note(row, None, "is switched off, so it cannot be used");
            return;
        }
        match &row.body {
            Body::Trigger(plan) => trigger::act_used(self, row, plan),
            Body::Exit(plan) => exit::act_used(self, world, row, plan),
            Body::Door(plan) => door::act_used(self, world, row, plan),
            Body::Key(plan) => key::act_used(self, world, row, plan),
            Body::Lamp | Body::Other => self.note(row, None, "cannot be used"),
        }
    }

    pub(crate) fn plan(&self) -> Rc<Plan> {
        Rc::clone(&self.plan)
    }

    pub fn run_functions(
        &mut self,
        world: &mut World,
        rng: &mut Rng,
        functions: &mut dyn Functions,
    ) {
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
        let plan = Rc::clone(&self.plan);
        for row in &plan.rows {
            if let Body::Door(plan) = &row.body {
                if row.is_on(world) {
                    door::step(self, world, row, plan, physics, standing)?;
                }
            }
        }
        self.place_solids(world, physics)
    }

    pub fn place_solids(
        &self,
        world: &World,
        physics: &mut PhysicsWorld,
    ) -> Result<(), PhysicsError> {
        for row in &self.plan.rows {
            if let Body::Door(plan) = &row.body {
                door::stand(world, row, plan, physics)?;
            }
        }
        Ok(())
    }

    pub fn look_around(&mut self, world: &mut World, seen: &Seen) {
        let plan = Rc::clone(&self.plan);
        for row in &plan.rows {
            if !row.is_on(world) {
                continue;
            }
            match &row.body {
                Body::Trigger(plan) => trigger::look(self, world, row, plan, seen),
                Body::Exit(plan) => exit::look(self, world, row, plan, seen),
                Body::Door(_) | Body::Key(_) | Body::Lamp | Body::Other => {}
            }
        }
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

    pub fn sounds(&self) -> &[String] {
        &self.told.sounds
    }

    pub fn noises(&self) -> &[Noise] {
        &self.told.noises
    }

    pub fn trace(&self) -> impl Iterator<Item = &Entry> {
        self.told.trace.entries()
    }

    pub fn events(&self) -> &[Event] {
        &self.state.events
    }

    pub fn waiting(&self) -> &[Call] {
        &self.state.waiting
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
    }

    pub fn save(&self, parts: &mut Parts) -> Result<(), SaveError> {
        let state = &self.state;
        parts.put("events", &state.events)?;
        parts.put("waiting", &state.waiting)?;
        parts.put("late", &state.late)?;
        parts.put("table", &state.table)?;
        parts.put("used_once", &state.used_once)?;
        parts.put("ending", &state.ending)
    }

    pub fn load(&mut self, parts: &mut Parts, world: &World) -> Result<(), SaveError> {
        self.plan.check(world)?;
        self.state = State {
            events: parts.take("events")?,
            waiting: parts.take("waiting")?,
            late: parts.take("late")?,
            table: parts.take("table")?,
            used_once: parts.take("used_once")?,
            ending: parts.take("ending")?,
        };
        self.told = Told::default();
        Ok(())
    }

    fn enter(&mut self, object: String, event: Option<&str>, call: Option<&Call>, what: String) {
        self.told.trace.add(Entry {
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

    pub(crate) fn say(&mut self, text: &str) {
        if !text.is_empty() {
            self.told.said = Some(text.to_string());
        }
    }

    pub(crate) fn sound(&mut self, file: &str) {
        if !file.is_empty() {
            self.told.sounds.push(file.to_string());
        }
    }

    pub(crate) fn noise(&mut self, at: Location, loudness: Fx) {
        if loudness > Fx::ZERO {
            self.told.noises.push(Noise::new(at, loudness));
        }
    }

    pub(crate) fn end(&mut self, won: bool, text: &str) {
        if self.has_ended() {
            let what = "nothing changes: the game has ended already";
            self.enter(key(&Thing::Level), None, None, what.to_string());
            return;
        }
        self.state.ending = Some(Ending {
            won,
            text: text.to_string(),
        });
    }

    fn act(&mut self, world: &mut World, thing: &Thing, action: &str) -> Result<(), String> {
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
            self.note_action(row, action, changed);
            return Ok(());
        }
        if !row.is_on(world) {
            let what = format!("{action}: nothing happens, it is switched off");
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
            Body::Key(plan) => {
                let changed = key::take(self, world, row, plan, who);
                self.note_action(row, action, changed);
            }
            Body::Exit(_) => {
                let changed = exit::act(world, row, action);
                self.note_action(row, action, changed);
            }
            Body::Lamp => {
                let event = lamp::act(world, row, action);
                self.note_action(row, action, event.is_some());
                if let Some(event) = event {
                    self.raise(row, event, who);
                }
            }
            Body::Trigger(_) | Body::Other => {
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

    fn read(&self, world: &World, thing: &Thing, reading: &str) -> Result<Kept, String> {
        let Thing::Object(id) = thing else {
            return Err(format!("{} has no reading {reading:?}", key(thing)));
        };
        let row = self.plan.find(id)?;
        let lacks = || format!("{} has no reading {reading:?}", row.shown());
        let known = row.kind.readings().iter().any(|it| it.name == reading);
        let entity = row.entity.filter(|_| known).ok_or_else(lacks)?;
        let answer = match (reading, &row.body) {
            ("is_on", _) => Some(row.is_on(world)),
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
            ("is_lit", _) => world.get::<LampState>(entity).map(|it| it.lit),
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
        for Event { object, event, who } in std::mem::take(&mut state.events) {
            for line in self.objects.plan.lines(&object, &event) {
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
                });
            }
        }
    }

    fn run_functions(&mut self, functions: &mut dyn Functions) {
        functions.begin_tick();
        self.gather();
        while let Some(call) = self.objects.state.late.front().cloned() {
            if !functions.has_room_in_tick() {
                let what = "waits for the next tick: the functions of this one did all they may";
                self.objects
                    .enter(key(&call.me), None, Some(&call), what.to_string());
                break;
            }
            self.objects.state.late.pop_front();
            self.run(&call, functions);
        }
        self.objects.caller = None;
    }

    fn run(&mut self, call: &Call, functions: &mut dyn Functions) {
        let owner = key(&call.me);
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
            let what = "runs".to_string();
            self.objects.enter(owner.clone(), event, Some(call), what);
            functions.run(&call.function, self, &call.me, call.who.as_ref())
        } else {
            Err(format!(
                "{:?} is in no script that it may use",
                call.function
            ))
        };
        if let Err(what) = result {
            self.objects.told.trace.add(Entry {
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
        let Some((me, who)) = self.objects.caller.clone() else {
            return Err("nothing runs, so nothing can wait".to_string());
        };
        let waiting = &mut self.objects.state.waiting;
        if waiting.len() >= MOST_WAITING {
            return Err(format!("{MOST_WAITING} calls are waiting already"));
        }
        waiting.push(Call {
            ticks_left: ticks(seconds).max(1),
            function: function.to_string(),
            me,
            who,
            line: None,
        });
        Ok(())
    }

    fn cancel(&mut self, function: &str) {
        let state = &mut self.objects.state;
        state.waiting.retain(|call| call.function != function);
        state
            .late
            .retain(|call| call.line.is_some() || call.function != function);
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

    fn dice(&mut self, sides: u32) -> u32 {
        self.rng.below(sides) + 1
    }
}
