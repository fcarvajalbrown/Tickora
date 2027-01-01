use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, EcsError, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::limits::{SURE_LOOSE_SIDE_CM, THINNEST_LOOSE_PART_CM};
use tickora_core::noise::Location;
use tickora_core::save::SaveError;
use tickora_physics::PhysicsWorld;
use tickora_project::{
    ANIMATED_MESH, CART, HIDING_SPOT, Hundredths, Kind, Line, NO_GO_AREA, Object, ObjectId,
    PARTICLES, PATH_NODE, RAIL, ROPE, STICK_AREA, TROLLEY, Type, Value, WATER, ZOOM_AREA,
};
use tickora_script::{Kept, Thing};

use crate::animation::{AnimatedPlan, AnimationState};
use crate::cart::{CartPlan, CartState};
use crate::changing::{acts_at_once, came_later, moves_at_once};
use crate::climb::ClimbPlan;
use crate::crank::{CrankPlan, CrankState};
use crate::creature::{CreaturePlan, CreatureState, HunterState};
use crate::door::{DoorPlan, DoorState};
use crate::events::hash_text;
use crate::exit::{ExitPlan, ExitState};
use crate::hiding::{SeekerState, SpotPlan, has_spots};
use crate::hung::{HungPlan, HungState};
use crate::item::{ItemPlan, ItemState};
use crate::key::{KeyPlan, KeyState};
use crate::lamp::{LampPlan, LampState};
use crate::lift::{LiftPlan, LiftState};
use crate::loose::{LoosePlan, LooseState};
use crate::no_go::NoGoPlan;
use crate::note::{NotePlan, NoteState};
use crate::oil::{OilPlan, OilState};
use crate::rail::{RailState, Track};
use crate::rope::{RopePlan, RopeState};
use crate::rounds::{NodePlan, RoundState, has_nodes};
use crate::saving::{CheckpointPlan, CheckpointState, SavePlacePlan, SavePlaceState};
use crate::sound::{SoundPlan, SoundState};
use crate::stages::Setup;
use crate::stick::{StickPlan, StickState};
use crate::trigger::{TriggerPlan, TriggerState};
use crate::volume::Volume;
use crate::water::{WaterPlan, WaterState};
use crate::zoom::{ZoomPlan, ZoomState};

pub const MOST_WORKING_OBJECTS: usize = 1_000;
const PLACED: &str = "component placed";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub id: String,
    pub kind: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switched {
    pub on: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Run {
    pub when: String,
    pub run: String,
    pub once: bool,
    pub is_of_the_kind: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum Body {
    Trigger(TriggerPlan),
    Exit(ExitPlan),
    Door(DoorPlan),
    Key(KeyPlan),
    Lamp(LampPlan),
    Sound(SoundPlan),
    Animated(AnimatedPlan),
    Note(NotePlan),
    Oil(OilPlan),
    Item(ItemPlan),
    Creature(CreaturePlan),
    SavePlace(SavePlacePlan),
    Checkpoint(CheckpointPlan),
    Loose(LoosePlan),
    Hung(Box<HungPlan>),
    Climb(ClimbPlan),
    Crank(Box<CrankPlan>),
    Lift(Box<LiftPlan>),
    Spot(Box<SpotPlan>),
    NoGo(NoGoPlan),
    Node(NodePlan),
    Water(Box<WaterPlan>),
    Rope(Box<RopePlan>),
    Cart(Box<CartPlan>),
    Stick(Box<StickPlan>),
    Zoom(Box<ZoomPlan>),
    Rail,
    Particles,
    Other,
}

#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub id: String,
    pub name: String,
    pub kind: Rc<Kind>,
    pub entity: Option<Entity>,
    pub body: Body,
    pub at: Location,
    pub turn: [Fx; 3],
    lines: Vec<Run>,
    settings: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    pub rows: Vec<Row>,
    named: BTreeMap<String, Vec<usize>>,
    level: Option<(Rc<Kind>, BTreeMap<String, Value>)>,
    level_lines: Vec<Run>,
    print: OnceCell<u64>,
    pub track: Track,
}

impl Component for Placed {
    const NAME: &'static str = "placed";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.id.as_bytes());
        hasher.write_len_prefixed(self.kind.as_bytes());
    }

    fn fields(&self) -> Fields {
        vec![
            ("id", FieldValue::Text(self.id.clone())),
            ("kind", FieldValue::Text(self.kind.clone())),
        ]
    }
}

impl Component for Switched {
    const NAME: &'static str = "switched";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.on);
    }

    fn fields(&self) -> Fields {
        vec![("on", FieldValue::Bool(self.on))]
    }
}

fn run(line: &Line, is_of_the_kind: bool) -> Run {
    Run {
        when: line.when().to_string(),
        run: line.run().to_string(),
        once: line.once(),
        is_of_the_kind,
    }
}

fn by_name(rows: &[Row]) -> BTreeMap<String, Vec<usize>> {
    let mut named: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        named.entry(row.name.clone()).or_default().push(index);
    }
    named
}

fn read(settings: &BTreeMap<String, Value>, kind: &Kind, name: &str) -> Result<Kept, String> {
    let is_float = kind
        .setting(name)
        .is_some_and(|it| matches!(it.takes, Type::Real { .. } | Type::Color));
    match settings.get(name) {
        Some(Value::Flag(flag)) => Ok(Kept::Flag(*flag)),
        Some(Value::Whole(whole)) => Ok(Kept::Whole(*whole)),
        Some(Value::Fixed(number)) => Ok(Kept::Hundredths(number.count())),
        Some(Value::Text(text)) => Ok(Kept::Text(text.clone())),
        Some(_) if is_float => Err(format!(
            "the setting {name:?} is an ordinary float, which a script cannot read"
        )),
        Some(_) => Err(format!("a script cannot read the setting {name:?}")),
        None => Err(format!("a {} has no setting {name:?}", kind.name())),
    }
}

impl Row {
    fn new(object: &Object, kind: &Rc<Kind>, setup: &Setup) -> Row {
        let kinds = setup.kinds;
        let settings: BTreeMap<String, Value> = kind
            .settings()
            .filter_map(|it| Some((it.name.clone(), object.get(kinds, &it.name)?.clone())))
            .collect();
        let mut row = Row {
            id: object.id().to_string(),
            name: object.name.clone(),
            kind: Rc::clone(kind),
            entity: None,
            body: Body::Other,
            at: Volume::place_of(object),
            turn: object.turn.map(Hundredths::to_fx),
            lines: object
                .lines(kinds)
                .map(|line| run(line, kind.on().contains(line)))
                .collect(),
            settings,
        };
        row.body = match kind.base() {
            "trigger" => Body::Trigger(TriggerPlan::new(object, &row)),
            "exit" => Body::Exit(ExitPlan::new(
                object,
                &row,
                setup.nowhere.contains(object.id()),
            )),
            "door" => Body::Door(DoorPlan::new(object, &row)),
            "key" => Body::Key(KeyPlan::new(object, &row)),
            "point_light" | "spot_light" => Body::Lamp(LampPlan::new(object, &row)),
            "sound" => Body::Sound(SoundPlan::new(object, &row, setup.sound_ticks)),
            ANIMATED_MESH => Body::Animated(AnimatedPlan::new(&row, setup.animation_ticks)),
            "note" => Body::Note(NotePlan::new(object, &row)),
            "lamp_oil" => Body::Oil(OilPlan::new(object, &row)),
            "item" => Body::Item(ItemPlan::new(object, &row)),
            "creature" => Body::Creature(CreaturePlan::new(object, &row, setup)),
            "save_place" => Body::SavePlace(SavePlacePlan::new(object, &row, setup.saving)),
            "checkpoint" => Body::Checkpoint(CheckpointPlan::new(object, &row)),
            "loose_thing" => Body::Loose(LoosePlan::new(&row)),
            "drawer" => Body::Hung(Box::new(HungPlan::drawer(&row))),
            "lid" => Body::Hung(Box::new(HungPlan::lid(&row))),
            "ladder" => Body::Climb(ClimbPlan::ladder(&row)),
            "ledge" => Body::Climb(ClimbPlan::ledge(&row)),
            "lever" => Body::Crank(Box::new(CrankPlan::lever(&row))),
            "wheel" => Body::Crank(Box::new(CrankPlan::wheel(&row))),
            "lift" => Body::Lift(Box::new(LiftPlan::new(&row))),
            HIDING_SPOT => Body::Spot(Box::new(SpotPlan::new(object, &row))),
            NO_GO_AREA => Body::NoGo(NoGoPlan::new(object, &row)),
            PATH_NODE => Body::Node(NodePlan::new(&row)),
            PARTICLES => Body::Particles,
            WATER => Body::Water(Box::new(WaterPlan::new(&row))),
            ROPE => Body::Rope(Box::new(RopePlan::new(&row))),
            CART => Body::Cart(Box::new(CartPlan::new(&row))),
            TROLLEY => Body::Loose(LoosePlan::trolley(&row)),
            RAIL => Body::Rail,
            STICK_AREA => Body::Stick(Box::new(StickPlan::new(object, &row))),
            ZOOM_AREA => Body::Zoom(Box::new(ZoomPlan::new(object, &row))),
            _ => Body::Other,
        };
        row
    }

    fn spawn(
        &mut self,
        world: &mut World,
        track: &Track,
        rope: Option<RopeState>,
    ) -> Result<(), EcsError> {
        let entity = world.spawn();
        let kind = self.kind.base().to_string();
        let id = self.id.clone();
        world.insert(entity, Placed { id, kind })?;
        let on = self.flag("enabled");
        world.insert(entity, Switched { on })?;
        match &self.body {
            Body::Trigger(_) => drop(world.insert(entity, TriggerState::default())?),
            Body::Exit(_) => drop(world.insert(entity, ExitState::new(self.flag("locked")))?),
            Body::Door(door) => {
                world.insert(entity, door.at_start(self))?;
                if let Some(hung) = &door.hung {
                    world.insert(entity, hung.at_start())?;
                }
            }
            Body::Hung(hung) => drop(world.insert(entity, hung.at_start())?),
            Body::Crank(crank) => drop(world.insert(entity, crank.at_start(self))?),
            Body::Water(water) => drop(world.insert(entity, water.at_start())?),
            Body::Rope(_) => {
                if let Some(rope) = rope {
                    world.insert(entity, rope)?;
                }
            }
            Body::Rail => {
                let is_aside = self.flag("starts_aside");
                world.insert(entity, RailState { is_aside })?;
            }
            Body::Cart(cart) => {
                world.insert(entity, cart.at_start())?;
                world.insert(entity, cart.pose_at_start(track, self))?;
            }
            Body::Lift(lift) => {
                world.insert(entity, lift.at_start())?;
                world.insert(entity, LiftState::default())?;
                world.insert(entity, lift.pose_at_start())?;
            }
            Body::Loose(loose) => {
                world.insert(entity, LooseState::default())?;
                world.insert(entity, loose.pose_at_start())?;
            }
            Body::Key(_) => drop(world.insert(entity, KeyState::default())?),
            Body::Lamp(lamp) => drop(world.insert(entity, lamp.at_start(self))?),
            Body::Sound(_) => drop(world.insert(entity, SoundState::at_start(self))?),
            Body::Animated(plan) => drop(world.insert(entity, plan.at_start())?),
            Body::Note(_) => drop(world.insert(entity, NoteState::default())?),
            Body::Oil(_) => drop(world.insert(entity, OilState::default())?),
            Body::Item(item) => drop(world.insert(entity, item.at_start(self))?),
            Body::Creature(it) => {
                world.insert(entity, it.at_start(self))?;
                if let Some(hunter) = it.hunter_at_start() {
                    world.insert(entity, hunter)?;
                }
            }
            Body::SavePlace(_) => drop(world.insert(entity, SavePlaceState::default())?),
            Body::Checkpoint(_) => drop(world.insert(entity, CheckpointState::default())?),
            Body::Stick(_) => drop(world.insert(entity, StickState::default())?),
            Body::Zoom(_) => drop(world.insert(entity, ZoomState::default())?),
            Body::Climb(_)
            | Body::Spot(_)
            | Body::NoGo(_)
            | Body::Node(_)
            | Body::Particles
            | Body::Other => {}
        }
        self.entity = Some(entity);
        Ok(())
    }

    fn hash_what_waits_for_a_new_game(&self, hasher: &mut StateHasher) {
        let base = self.kind.base();
        hash_text(hasher, &self.id);
        hash_text(hasher, base);
        if !moves_at_once(base) {
            Component::hash_into(&self.at, hasher);
            for part in self.turn {
                part.hash_into(hasher);
            }
        }
        hasher.write_bool(self.text("opens_by") == "drag");
        for (name, value) in &self.settings {
            let usual = self.kind.setting(name).and_then(|it| it.default.as_ref());
            let is_as_before = came_later(base, name) && usual == Some(value);
            if !acts_at_once(base, name) && !is_as_before {
                hash_text(hasher, name);
                hash_text(hasher, &format!("{value:?}"));
            }
        }
    }

    pub fn flag(&self, name: &str) -> bool {
        self.settings.get(name) == Some(&Value::Flag(true))
    }

    pub fn text(&self, name: &str) -> String {
        match self.settings.get(name) {
            Some(Value::Text(text)) => text.clone(),
            _ => String::new(),
        }
    }

    pub fn texts(&self, name: &str) -> Vec<String> {
        match self.settings.get(name) {
            Some(Value::Lines(lines)) => lines.clone(),
            _ => Vec::new(),
        }
    }

    pub fn number(&self, name: &str) -> Hundredths {
        match self.settings.get(name) {
            Some(Value::Fixed(number)) => *number,
            _ => Hundredths::ZERO,
        }
    }

    pub fn count(&self, name: &str) -> u32 {
        match self.settings.get(name) {
            Some(Value::Whole(count)) => u32::try_from(*count).unwrap_or_default(),
            _ => 0,
        }
    }

    pub fn real(&self, name: &str) -> f64 {
        match self.settings.get(name) {
            Some(Value::Real(number)) => *number,
            _ => 0.0,
        }
    }

    pub fn color(&self, name: &str) -> [f64; 3] {
        match self.settings.get(name) {
            Some(Value::Color(parts)) => *parts,
            _ => [0.0; 3],
        }
    }

    pub fn is_above_zero(&self, name: &str) -> bool {
        matches!(self.settings.get(name), Some(Value::Real(number)) if *number > 0.0)
    }

    pub fn share(&self, name: &str) -> Fx {
        self.number(name).to_fx() / Fx::from_int(100)
    }

    pub fn size(&self) -> [Hundredths; 3] {
        self.vector("size")
    }

    pub fn vector(&self, name: &str) -> [Hundredths; 3] {
        match self.settings.get(name) {
            Some(Value::Vector(size)) => *size,
            _ => [Hundredths::ZERO; 3],
        }
    }

    pub fn is_on(&self, world: &World) -> bool {
        let switched = self.entity.and_then(|it| world.get::<Switched>(it));
        switched.is_some_and(|it| it.on)
    }

    pub fn shown(&self) -> String {
        let name = if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        };
        format!("the {} {name:?}", self.kind.name())
    }
}

fn try_the_loose_things(rows: &[Row]) -> Result<(), String> {
    let mut scratch = None;
    for (index, row) in (0..).zip(rows) {
        let Body::Loose(loose) = &row.body else {
            continue;
        };
        let scratch = scratch.get_or_insert_with(PhysicsWorld::new);
        if !loose.can_be_built(scratch, Entity::new(index, 0)) {
            return Err(format!(
                "{}: \"size\" makes a {} the physics cannot build, it is too large or too long and thin; sides from {THINNEST_LOOSE_PART_CM} to {SURE_LOOSE_SIDE_CM} cm always build",
                row.id,
                row.text("shape"),
            ));
        }
    }
    Ok(())
}

fn join_the_wheels(rows: &mut [Row]) {
    let driven = rows.iter().filter_map(|row| match &row.body {
        Body::Crank(crank) if !crank.drives.is_empty() => {
            Some((crank.drives.clone(), row.id.clone()))
        }
        _ => None,
    });
    let driven: Vec<(String, String)> = driven.collect();
    for (driven, wheel) in driven {
        let row = rows.iter_mut().find(|row| row.id == driven);
        match row.map(|row| &mut row.body) {
            Some(Body::Door(door)) => door.follow(wheel),
            Some(Body::Lift(lift)) => lift.driven_by = Some(wheel),
            Some(Body::Water(water)) => water.driven_by = Some(wheel),
            Some(Body::Rope(rope)) => {
                if let Some(winch) = &mut rope.winch {
                    winch.driven_by = Some(wheel);
                }
            }
            _ => {}
        }
    }
}

fn lay_the_track(rows: &mut [Row]) -> Track {
    let track = Track::of_rows(rows);
    for row in rows.iter_mut() {
        if let Body::Cart(cart) = &mut row.body {
            cart.stand_on(&track, (row.at, row.turn));
        }
    }
    track
}

fn tell_the_creatures_apart(rows: &[Row], world: &mut World) -> Result<(), EcsError> {
    let (spots, nodes) = (has_spots(rows), has_nodes(rows));
    if spots {
        world.register::<SeekerState>();
    }
    if nodes {
        world.register::<RoundState>();
    }
    let creatures = rows.iter();
    let creatures = creatures.filter(|row| matches!(row.body, Body::Creature(_)));
    for entity in creatures.filter_map(|row| row.entity) {
        if spots {
            world.insert(entity, SeekerState::default())?;
        }
        if nodes {
            world.insert(entity, RoundState::default())?;
        }
    }
    Ok(())
}

impl Plan {
    pub fn open(setup: &Setup, world: &mut World) -> Result<Plan, String> {
        let (level, kinds) = (setup.level, setup.kinds);
        world.register::<Placed>();
        world.register::<Switched>();
        world.register::<TriggerState>();
        world.register::<ExitState>();
        world.register::<LampState>();
        world.register::<DoorState>();
        world.register::<KeyState>();
        world.register::<SoundState>();
        world.register::<NoteState>();
        world.register::<OilState>();
        let mut known: BTreeMap<&str, Rc<Kind>> = BTreeMap::new();
        let mut rows = Vec::with_capacity(level.objects().len());
        for object in level.objects() {
            let Some(kind) = kinds.get(object.kind()) else {
                continue;
            };
            let kind = known
                .entry(object.kind())
                .or_insert_with(|| Rc::new(kind.clone()));
            rows.push(Row::new(object, kind, setup));
        }
        join_the_wheels(&mut rows);
        let track = lay_the_track(&mut rows);
        try_the_loose_things(&rows)?;
        if rows.iter().any(|row| matches!(row.body, Body::Creature(_))) {
            world.register::<CreatureState>();
        }
        let has_a_hunter = |row: &Row| match &row.body {
            Body::Creature(creature) => creature.hunter_at_start().is_some(),
            _ => false,
        };
        if rows.iter().any(has_a_hunter) {
            world.register::<HunterState>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Animated(_))) {
            world.register::<AnimationState>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Item(_))) {
            world.register::<ItemState>();
        }
        if rows
            .iter()
            .any(|row| matches!(row.body, Body::SavePlace(_)))
        {
            world.register::<SavePlaceState>();
        }
        if rows
            .iter()
            .any(|row| matches!(row.body, Body::Checkpoint(_)))
        {
            world.register::<CheckpointState>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Loose(_))) {
            world.register::<LooseState>();
            world.register::<tickora_physics::Body>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Crank(_))) {
            world.register::<CrankState>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Lift(_))) {
            world.register::<tickora_physics::Lift>();
            world.register::<LiftState>();
            world.register::<tickora_physics::Body>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Stick(_))) {
            world.register::<StickState>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Zoom(_))) {
            world.register::<ZoomState>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Water(_))) {
            world.register::<WaterState>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Rope(_))) {
            world.register::<RopeState>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Rail)) {
            world.register::<RailState>();
        }
        if rows.iter().any(|row| matches!(row.body, Body::Cart(_))) {
            world.register::<CartState>();
            world.register::<tickora_physics::Body>();
        }
        let hangs = |row: &Row| match &row.body {
            Body::Door(door) => door.hung.is_some(),
            body => matches!(body, Body::Hung(_)),
        };
        if rows.iter().any(hangs) {
            world.register::<HungState>();
        }
        let working = rows.iter().filter(|row| row.kind.is_working()).count();
        if working > MOST_WORKING_OBJECTS {
            return Err(format!(
                "the level holds {working} working objects; it plays with up to {MOST_WORKING_OBJECTS}"
            ));
        }
        let ropes = rows.iter().map(|row| match &row.body {
            Body::Rope(rope) => Some(rope.at_start(&rows)),
            _ => None,
        });
        let ropes: Vec<Option<RopeState>> = ropes.collect();
        let working = rows.iter_mut().zip(ropes);
        for (row, rope) in working.filter(|(row, _)| row.kind.is_working()) {
            row.spawn(world, &track, rope)
                .map_err(|error| error.to_string())?;
        }
        tell_the_creatures_apart(&rows, world).map_err(|error| error.to_string())?;
        let world_kind = kinds.world();
        let settings = world_kind.settings().filter_map(|it| {
            let value = level.world().get(world_kind, &it.name)?;
            Some((it.name.clone(), value.clone()))
        });
        Ok(Plan {
            named: by_name(&rows),
            rows,
            level: Some((Rc::new(world_kind.clone()), settings.collect())),
            level_lines: level.on().iter().map(|line| run(line, false)).collect(),
            print: OnceCell::new(),
            track,
        })
    }

    pub fn changed(&self, setup: &Setup) -> Plan {
        let new = |row: &Row| {
            let id = ObjectId::new(&row.id).ok()?;
            let object = setup.level.object(&id)?;
            (object.kind() == row.kind.name()).then(|| Row {
                entity: row.entity,
                ..Row::new(object, &row.kind, setup)
            })
        };
        let rows = self.rows.iter();
        let rows = rows.map(|row| new(row).unwrap_or_else(|| row.clone()));
        let mut rows: Vec<Row> = rows.collect();
        join_the_wheels(&mut rows);
        let track = lay_the_track(&mut rows);
        Plan {
            named: by_name(&rows),
            rows,
            level: self.level.clone(),
            level_lines: setup.level.on().iter().map(|it| run(it, false)).collect(),
            print: OnceCell::new(),
            track,
        }
    }

    pub fn print(&self) -> u64 {
        *self.print.get_or_init(|| {
            let mut hasher = StateHasher::new();
            for row in self.rows.iter().filter(|row| row.kind.is_working()) {
                row.hash_what_waits_for_a_new_game(&mut hasher);
            }
            hasher.finish()
        })
    }

    pub fn row(&self, id: &str) -> Option<&Row> {
        let at = self.rows.binary_search_by(|row| row.id.as_str().cmp(id));
        at.ok().map(|at| &self.rows[at])
    }

    pub fn find(&self, wanted: &str) -> Result<&Row, String> {
        if let Some(row) = self.row(wanted) {
            return Ok(row);
        }
        match self.named.get(wanted).map(Vec::as_slice) {
            Some([only]) => Ok(&self.rows[*only]),
            None => Err(format!("no object is called {wanted:?}")),
            Some(_) => Err(format!("two objects are called {wanted:?}")),
        }
    }

    pub fn lines<'a>(&'a self, of: &Thing, when: &'a str) -> impl Iterator<Item = &'a Run> {
        let lines = match of {
            Thing::Level => self.level_lines.as_slice(),
            Thing::Object(id) => self.row(id).map_or(&[][..], |row| &row.lines),
            Thing::Player => &[],
        };
        lines.iter().filter(move |line| line.when == when)
    }

    pub fn setting(&self, of: &Thing, name: &str) -> Result<Kept, String> {
        match of {
            Thing::Player => Err("the player has no settings".to_string()),
            Thing::Level => self
                .level
                .as_ref()
                .ok_or_else(|| "no level is open".to_string())
                .and_then(|(kind, settings)| read(settings, kind, name)),
            Thing::Object(id) => {
                let row = self.find(id)?;
                read(&row.settings, &row.kind, name)
            }
        }
    }

    pub fn check(&self, world: &World) -> Result<(), SaveError> {
        let working = || self.rows.iter().filter(|row| row.entity.is_some());
        for (entity, placed) in world.query::<Placed>() {
            match self.row(&placed.id).filter(|row| row.entity.is_some()) {
                None => {
                    let reason = format!("{} is not in this level any more", placed.id);
                    return Err(SaveError::misfit(PLACED, reason));
                }
                Some(row) if row.kind.base() != placed.kind => {
                    let reason = format!(
                        "{} was a {} and is a {} now",
                        placed.id,
                        placed.kind,
                        row.kind.base()
                    );
                    return Err(SaveError::misfit(PLACED, reason));
                }
                Some(row) if row.entity != Some(entity) => {
                    let missing = working().find(|row| {
                        let there = row.entity.and_then(|it| world.get::<Placed>(it));
                        there.is_none_or(|it| it.id != row.id)
                    });
                    let id = missing.map_or(&placed.id, |row| &row.id);
                    let reason = format!("{id} is new in this level");
                    return Err(SaveError::misfit(PLACED, reason));
                }
                Some(_) => {}
            }
        }
        for row in working() {
            let there = row.entity.and_then(|it| world.get::<Placed>(it));
            if there.is_none() {
                let reason = format!("{} is new in this level", row.id);
                return Err(SaveError::misfit(PLACED, reason));
            }
        }
        Ok(())
    }
}
