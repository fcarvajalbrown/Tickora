use std::cell::Cell;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_physics::PhysicsWorld;
use tickora_physics::turn::sin_cos;
use tickora_play::mover::{approach, distance, heading};
use tickora_play::stalker::{Heard, Mode, Quarry, Senses, StalkerTuning, Temper};
use tickora_play::{Grid, Nodes, Place, Stalker, Tile};
use tickora_project::{Hundredths, Object};
use tickora_script::Thing;

use crate::door::{self, DoorState, Passage, Standing};
use crate::events::hash_text;
use crate::plan::{Body, Plan, Row};
use crate::points::{Points, Region, door_at, index_of_the_door};
use crate::stages::Objects;
use crate::volume::Volume;
use crate::waiting::{TICKS_PER_SECOND, ticks};
use crate::way::{Around, Person};

const STRIDE_CM: i32 = 105;
const TURN_PER_TICK: i32 = 500;
const TURN_TICKS: u32 = 50;
const WAIT_TICKS: u32 = 90;
const PROWL_PICKS: u32 = 2;
const FACING_TILES: i32 = 8;
const NODES_AHEAD: usize = 10;
const FULL_TURN: i32 = 36_000;
const TICKS_WITHOUT_THE_DOOR: u32 = 600;
const PARTS_OF_ONE: u16 = 10_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureState {
    pub at: Location,
    pub yaw: i32,
    pub steps: u32,
    pub asleep: bool,
    pub ticks_held_up: u32,
    pub gave_up_on: Option<GaveUp>,
    pub stalker: Stalker,
    pub rng: Rng,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GaveUp {
    pub door: String,
    pub ticks_left: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct CreaturePlan {
    at: Location,
    yaw: i32,
    tuning: StalkerTuning,
    hears_to: Fx,
    ending: String,
    alert_sound: String,
    breath_sound: String,
    caught_sound: String,
    step_sounds: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Creature<'a> {
    pub id: &'a str,
    pub at: Location,
    pub yaw: i32,
    pub steps: u32,
    pub is_awake: bool,
    pub is_hunting: bool,
    pub breath: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct Prey<'a> {
    pub feet: Location,
    pub is_lit: bool,
    pub noises: &'a [Noise],
}

struct Among<'a> {
    around: Around<'a>,
    region: &'a Region,
    points: &'a Points,
    plan: &'a Plan,
    held_up_by: Cell<Option<usize>>,
}

impl Component for CreatureState {
    const NAME: &'static str = "placed_creature";

    fn hash_into(&self, hasher: &mut StateHasher) {
        Component::hash_into(&self.at, hasher);
        hasher.write_i32(self.yaw);
        hasher.write_u32(self.steps);
        hasher.write_bool(self.asleep);
        hasher.write_u32(self.ticks_held_up);
        hasher.write_bool(self.gave_up_on.is_some());
        if let Some(gave_up) = &self.gave_up_on {
            hash_text(hasher, &gave_up.door);
            hasher.write_u32(gave_up.ticks_left);
        }
        self.stalker.hash_into(hasher);
        let (state, stream) = self.rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(stream);
    }

    fn fields(&self) -> Fields {
        let mut fields = self.at.fields();
        fields.extend([
            ("yaw", FieldValue::Int(self.yaw.into())),
            ("steps", FieldValue::Int(self.steps.into())),
            ("asleep", FieldValue::Bool(self.asleep)),
            ("ticks_held_up", FieldValue::Int(self.ticks_held_up.into())),
        ]);
        let door = self.gave_up_on.as_ref().map(|it| it.door.clone());
        fields.push(("gave_up_on", FieldValue::Text(door.unwrap_or_default())));
        fields.extend(self.stalker.fields());
        fields
    }
}

impl GaveUp {
    fn a_tick_later(self) -> Option<GaveUp> {
        let ticks_left = self.ticks_left.saturating_sub(1);
        (ticks_left > 0).then_some(GaveUp { ticks_left, ..self })
    }
}

impl CreatureState {
    pub(crate) fn answer(&self, reading: &str) -> bool {
        !self.asleep && (reading != "is_hunting" || self.stalker.mode == Mode::Hunt)
    }
}

fn per_tick(speed: Hundredths) -> Fx {
    speed.to_fx() / Fx::from_int(TICKS_PER_SECOND as i32)
}

fn whole(length: Hundredths) -> i32 {
    length.to_fx().floor_to_int() as i32
}

fn cosine_squared(degrees: Fx) -> (u16, u16) {
    let cosine = sin_cos(degrees / Fx::from_int(2)).1;
    let parts = cosine * cosine * Fx::from_int(PARTS_OF_ONE.into()) + Fx::from_ratio(1, 2);
    let parts = u16::try_from(parts.floor_to_int()).unwrap_or_default();
    (parts, PARTS_OF_ONE)
}

impl CreaturePlan {
    pub fn new(object: &Object, row: &Row) -> CreaturePlan {
        let temper = Temper {
            patrol_cm_per_tick: per_tick(row.number("prowl_speed")),
            wait_ticks: WAIT_TICKS,
            search_ticks: ticks(row.number("gives_up_after")),
        };
        let steps = ["step_sound", "step_sound_2", "step_sound_3"].map(|name| row.text(name));
        CreaturePlan {
            at: Volume::place_of(object),
            yaw: (object.turn[1].count() as i32).rem_euclid(FULL_TURN),
            tuning: StalkerTuning {
                shy: temper,
                bold: temper,
                investigate_cm_per_tick: per_tick(row.number("search_speed")),
                hunt_cm_per_tick: per_tick(row.number("hunt_speed")),
                stride_cm: STRIDE_CM,
                catch_cm: whole(row.number("catches_at")),
                sight_lit_cm: whole(row.number("sees_lit_to")),
                sight_dark_cm: whole(row.number("sees_dark_to")),
                sight_cosine_squared: cosine_squared(row.number("sees_wide").to_fx()),
                loud: Fx::ONE,
                turn_ticks: TURN_TICKS,
                prowl_picks: PROWL_PICKS,
                drone_picks: 0,
            },
            hears_to: row.number("hears_to").to_fx(),
            ending: row.text("ending"),
            alert_sound: row.text("alert_sound"),
            breath_sound: row.text("breath_sound"),
            caught_sound: row.text("caught_sound"),
            step_sounds: steps.into_iter().filter(|file| !file.is_empty()).collect(),
        }
    }

    pub fn start(&self) -> Location {
        self.at
    }

    pub fn at_start(&self, row: &Row) -> CreatureState {
        CreatureState {
            at: self.at,
            yaw: self.yaw,
            steps: 0,
            asleep: row.flag("asleep"),
            ticks_held_up: 0,
            gave_up_on: None,
            stalker: Stalker::at(Tile::new(0, 0)),
            rng: Rng::from_seed(0),
        }
    }

    fn step_sound(&self, row: &Row, steps: u32) -> &str {
        let mut hasher = StateHasher::new();
        hash_text(&mut hasher, &row.id);
        hasher.write_u32(steps);
        let count = self.step_sounds.len() as u32;
        if count == 0 {
            return "";
        }
        let pick = Rng::from_seed(hasher.finish()).below(count);
        &self.step_sounds[pick as usize]
    }
}

impl Among<'_> {
    fn is_covered(&self, door: usize, tile: Tile) -> bool {
        self.region.gates.closes(door).contains(&tile)
    }

    fn has_to_be_clear(&self, door: usize, tile: Tile) -> bool {
        let swings = self.points.passages[door] == Passage::Opens;
        self.is_covered(door, tile) || swings && self.region.swept[door].contains(&tile)
    }

    fn door_on(&self, tile: Tile) -> Option<usize> {
        let passages = self.points.passages.iter().enumerate();
        let mut in_the_way = passages
            .filter(|(_, passage)| matches!(passage, Passage::Opens | Passage::Breaks))
            .map(|(door, _)| door);
        in_the_way.find(|door| self.is_covered(*door, tile))
    }

    fn step_aside(&self, door: usize, from: Location, here: Tile, speed: Fx) -> Option<Location> {
        let side = self.around.nodes.without(self.region.gates.closes(door));
        let distances = side.grid().walking_distances(here);
        let clear = side.tiles_where(|_| true).into_iter();
        let nearest = clear
            .filter(|tile| !self.has_to_be_clear(door, *tile))
            .filter_map(|tile| Some((side.grid().distance_in(&distances, tile)?, tile)))
            .min()?
            .1;
        let around = Around {
            nodes: &side,
            ..self.around
        };
        Some(around.step_towards(from, nearest, speed))
    }

    fn step_to_the_door(
        &self,
        door: usize,
        from: Location,
        route: &[(Tile, Location)],
        speed: Fx,
    ) -> Location {
        let here = self.around.tile_of(from);
        let own = self.around.nodes.point(here);
        let clear = route
            .iter()
            .take_while(|(tile, _)| !self.has_to_be_clear(door, *tile));
        if self.has_to_be_clear(door, here) {
            let aside = self.step_aside(door, from, here, speed);
            if let Some(to) = aside.filter(|to| *to != from) {
                return to;
            }
        } else if let Some((last, _)) = clear.last() {
            return self.around.step_towards(from, *last, speed);
        } else if let Some(own) = own.filter(|own| distance(from, *own) > Fx::ZERO) {
            return approach(from, own, speed);
        }
        self.held_up_by.set(Some(door));
        from
    }

    fn goes_through_a_door(&self, from: Location, to: Location) -> bool {
        from != to
            && self.around.crosses(from, to, |entity| {
                self.plan
                    .rows
                    .iter()
                    .any(|row| row.entity == Some(entity) && matches!(row.body, Body::Door(_)))
            })
    }
}

impl Place for Among<'_> {
    fn grid(&self) -> &Grid {
        self.around.grid()
    }

    fn tile_of(&self, at: Location) -> Tile {
        self.around.tile_of(at)
    }

    fn centre(&self, tile: Tile) -> Location {
        self.around.centre(tile)
    }

    fn clear(&self, from: &Location, to: &Location) -> bool {
        self.around.clear(from, to)
    }

    fn within_arms(&self, from: &Location, to: &Location) -> bool {
        self.around.within_arms(from, to)
    }

    fn within_reach(&self, from: Location, to: Location) -> bool {
        self.around.within_reach(from, to)
    }

    fn step_towards(&self, from: Location, target: Tile, speed: Fx) -> Location {
        let here = self.around.tile_of(from);
        let route = self.around.nodes.steps(here, target, NODES_AHEAD);
        let door = route.iter().find_map(|(tile, _)| self.door_on(*tile));
        let to = match door {
            Some(door) => self.step_to_the_door(door, from, &route, speed),
            None => self.around.step_towards(from, target, speed),
        };
        if self.goes_through_a_door(from, to) {
            from
        } else {
            to
        }
    }

    fn ahead(&self, from: Location, to: Location) -> Tile {
        self.around.ahead(from, to)
    }
}

fn state(world: &World, row: &Row) -> Option<CreatureState> {
    world.get::<CreatureState>(row.entity?).cloned()
}

fn ahead_of(grid: &Grid, at: Location, yaw: i32) -> Tile {
    let here = grid.tile_at(at.x, at.y);
    let tiles = heading(yaw).map(|part| {
        let part = part * Fx::from_int(FACING_TILES) + Fx::from_ratio(1, 2);
        part.floor_to_int() as i32
    });
    Tile::new(here.row - tiles[0], here.column + tiles[1])
}

pub(crate) fn place(
    world: &mut World,
    row: &Row,
    stands_at: Location,
    nodes: Option<&Nodes>,
    person: &Person,
    seed: u64,
) {
    let state = row.entity.and_then(|it| world.get_mut::<CreatureState>(it));
    let Some(state) = state else {
        return;
    };
    let mut hasher = StateHasher::new();
    hash_text(&mut hasher, &row.id);
    hasher.write_u64(seed);
    state.rng = Rng::from_seed(hasher.finish());
    state.at = stands_at;
    if let Some(nodes) = nodes {
        let own = person.nearest(nodes, stands_at);
        let tile = own.unwrap_or_else(|| nodes.grid().tile_at(stands_at.x, stands_at.y));
        state.stalker = Stalker::at(tile);
        state.stalker.facing = ahead_of(nodes.grid(), stands_at, state.yaw);
    }
}

pub(crate) fn act(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    action: &str,
    who: Option<Thing>,
) -> bool {
    let state = row.entity.and_then(|it| world.get_mut::<CreatureState>(it));
    let sleeps = action == "sleep";
    let Some(state) = state.filter(|state| state.asleep != sleeps) else {
        return false;
    };
    state.asleep = sleeps;
    if !sleeps {
        objects.raise(row, "woke", who);
        return true;
    }
    let was_hunting = state.stalker.mode == Mode::Hunt;
    state.stalker.mode = Mode::Patrol;
    state.stalker.timer = WAIT_TICKS;
    state.stalker.sees_quarry = false;
    state.ticks_held_up = 0;
    state.gave_up_on = None;
    if was_hunting {
        objects.raise(row, "lost", Some(Thing::Player));
    }
    true
}

pub(crate) fn stands(world: &World, row: &Row, person: &Person) -> Option<Standing> {
    let state = state(world, row).filter(|_| row.is_on(world))?;
    Some(person.standing(state.at))
}

pub(crate) fn shown<'a>(
    world: &World,
    row: &'a Row,
    plan: &'a CreaturePlan,
) -> Option<Creature<'a>> {
    let state = state(world, row).filter(|_| row.is_on(world))?;
    Some(Creature {
        id: &row.id,
        at: state.at,
        yaw: state.yaw,
        steps: state.steps,
        is_awake: state.answer("is_awake"),
        is_hunting: state.answer("is_hunting"),
        breath: &plan.breath_sound,
    })
}

pub(crate) struct Ground<'a> {
    pub plan: &'a Plan,
    pub points: &'a Points,
    pub physics: &'a PhysicsWorld,
    pub person: Person,
}

pub(crate) fn step(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    creature: &CreaturePlan,
    ground: &Ground,
    prey: &Prey,
) {
    let (Some(region), Some(mut state)) = (ground.points.region(&row.id), state(world, row)) else {
        return;
    };
    if state.asleep {
        return;
    }
    let from = state.at;
    state.gave_up_on = state.gave_up_on.take().and_then(GaveUp::a_tick_later);
    let avoided = state.gave_up_on.as_ref();
    let avoided = avoided.and_then(|it| index_of_the_door(ground.plan, &it.door));
    let left = region.gates.left();
    let without_one = avoided.map(|door| left.without(region.gates.closes(door)));
    let among = Among {
        around: Around {
            physics: ground.physics,
            nodes: without_one.as_ref().unwrap_or(left),
            creature: from,
            player: prey.feet,
            person: ground.person,
        },
        region,
        points: ground.points,
        plan: ground.plan,
        held_up_by: Cell::new(None),
    };
    let of_nobody_like_it = objects.noises().iter().filter(|it| it.instigator.is_none());
    let noises = prey.noises.iter().chain(of_nobody_like_it);
    let senses = Senses {
        quarry: Quarry {
            at: prey.feet,
            lit: prey.is_lit,
        },
        heard: Heard::loudest(from, creature.hears_to, noises),
        shunned_light: None::<&BTreeSet<Tile>>,
        drone: None,
    };
    let stalker = &mut state.stalker;
    let report = stalker.step(&creature.tuning, &among, from, senses, &mut state.rng);
    state.at = among.around.on_the_floor(report.to);
    let door = among.held_up_by.get();
    let door = door.and_then(|index| Some((index, door_at(ground.plan, index)?)));
    if let Some((index, (door_row, door))) = door {
        let who = Thing::Object(row.id.clone());
        state.stalker.facing = among.ahead(state.at, door.middle());
        match ground.points.passages[index] {
            Passage::Breaks => door::strike(objects, world, door_row, door, who),
            _ => door::open_for(objects, world, door_row, door, who),
        }
        let door_state = door_row.entity.and_then(|it| world.get::<DoorState>(it));
        let is_stuck = door_state.is_some_and(|door| door.waits);
        state.ticks_held_up = if is_stuck { state.ticks_held_up + 1 } else { 0 };
        let patience = creature.tuning.bold.search_ticks.max(1);
        if state.ticks_held_up > patience {
            state.ticks_held_up = 0;
            state.gave_up_on = Some(GaveUp {
                door: door_row.id.clone(),
                ticks_left: TICKS_WITHOUT_THE_DOOR,
            });
            state.stalker.mode = Mode::Search;
            state.stalker.target = among.tile_of(state.at);
            state.stalker.timer = patience;
        }
    } else {
        state.ticks_held_up = 0;
    }
    let turn = among
        .around
        .turn(&state.stalker, state.at, state.yaw, TURN_PER_TICK);
    state.yaw = (state.yaw + turn).rem_euclid(FULL_TURN);
    state.steps = state.steps.wrapping_add(report.footfall.into());
    let after = state.stalker.mode;
    let step_sound = creature.step_sound(row, state.steps);
    if let Some(entity) = row.entity
        && let Some(kept) = world.get_mut::<CreatureState>(entity)
    {
        *kept = state;
    }
    let player = || Some(Thing::Player);
    if report.alerted {
        objects.raise(row, "noticed", player());
        objects.sound(&creature.alert_sound);
    }
    if after != Mode::Hunt && (report.before == Mode::Hunt || report.alerted) {
        objects.raise(row, "lost", player());
    }
    if report.footfall {
        objects.sound(step_sound);
    }
    if report.caught {
        objects.raise(row, "caught", player());
        objects.sound(&creature.caught_sound);
        objects.end(false, &creature.ending);
    }
}
