use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_physics::turn::sin_cos;
use tickora_physics::{Passerby, PhysicsWorld};
use tickora_play::mover::{approach, distance, footfall, heading};
use tickora_play::stalker::{Heard, Mode, Quarry, Senses, StalkerTuning, Temper};
use tickora_play::{
    Act, Branch, Brief, Burden, Fact, Grid, Hunter, HunterTuning, Mind, Nodes, Place, Report,
    Stalker, Tile, Tree, Trick, Tricks, read_tree,
};
use tickora_project::{Hundredths, Object};
use tickora_script::Thing;

use crate::door::{self, DoorState, Passage, Standing};
use crate::drawn::{Drawn, Posed};
use crate::events::hash_text;
use crate::hiding::{Moment, SeekerState, Sought};
use crate::plan::{Body, Plan, Row};
use crate::points::{Points, Region, door_at, index_of_the_door};
use crate::progress::{ObjectProgress, changed};
use crate::rounds::{Before, PathPlan, RoundState};
use crate::stages::{Objects, Setup};
use crate::volume::Volume;
use crate::waiting::{TICKS_PER_SECOND, ticks};
use crate::way::{Around, NODES_AHEAD, Person};

pub(crate) const STRIDE_CM: i32 = 105;
const TURN_PER_TICK: i32 = 500;
const TURN_TICKS: u32 = 50;
const WAIT_TICKS: u32 = 90;
const PROWL_PICKS: u32 = 2;
const FACING_TILES: i32 = 8;
const FULL_TURN: i32 = 36_000;
const TICKS_LEFT_ALONE: u32 = 600;
const HEADWAY_CM: i32 = 60;
const NODE_BY_NODE_CM: i32 = 400;
const MOST_TILES_LEFT_ALONE: usize = 64;
const PARTS_OF_ONE: u16 = 10_000;
const ANKLES_CM: i32 = 10;
const NOTICE_FADES: u32 = 2;
const SWEEP_SPOTS: u32 = 2;
const LURK_TICKS: u32 = 600;
const STAYS_WITHIN_CM: i32 = 900;
const LEAVES_TO_CM: i32 = 2_400;
const STEPS_IN_A_WALK: u32 = 2;
const TICKS_OF_A_MISSING_ANIMATION: u32 = TICKS_PER_SECOND as u32;
const STILL: usize = 0;
const PROWLS: usize = 1;
const SEARCHES: usize = 2;
const HUNTS: usize = 3;
const ANIMATIONS: [&str; 4] = [
    "still_animation",
    "prowl_animation",
    "search_animation",
    "hunt_animation",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatureState {
    pub at: Location,
    pub yaw: i32,
    pub steps: u32,
    pub asleep: bool,
    pub ticks_held_up: u32,
    pub gave_up_on: Option<GaveUp>,
    pub headway: Headway,
    pub stalker: Stalker,
    pub rng: Rng,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HunterState {
    pub hunter: Hunter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WhenLost {
    Combs,
    LooksAround,
    Leaves,
}

#[derive(Clone, Debug)]
struct HunterPlan {
    tree: Option<Branch<Fact, Act>>,
    mistake: Option<String>,
    notice_full: u32,
    notice_near_cm: i32,
    ear_hunts_cm: i32,
    when_lost: WhenLost,
    search_spots: u32,
    comb_cm: i32,
    listen_ticks: u32,
    stay_ticks: u32,
}

#[derive(Clone, Debug)]
struct Look {
    model: String,
    scale: Fx,
    animations: [(String, Fx); ANIMATIONS.len()],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Headway {
    pub since: Location,
    pub walked: Fx,
    pub node_by_node_for: Fx,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GaveUp {
    pub doors: BTreeSet<String>,
    pub tiles: BTreeSet<Tile>,
    pub ticks_left: u32,
}

#[derive(Clone, Debug)]
enum HeldUp {
    AtDoor { door: usize, has_room: bool },
    AtTile(Tile),
}

enum Aside {
    To(Location),
    NoRoom,
    Unknown,
}

#[derive(Clone, Debug)]
pub(crate) struct CreaturePlan {
    at: Location,
    yaw: i32,
    pub tuning: StalkerTuning,
    pub hears_to: Fx,
    pub comes_along: String,
    pub comes_after: u32,
    catch_ends: bool,
    ending: String,
    alert_sound: String,
    breath_sound: String,
    caught_sound: String,
    step_sounds: Vec<String>,
    hunter: Option<Box<HunterPlan>>,
    look: Option<Box<Look>>,
    pub path: Option<PathPlan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Creature<'a> {
    pub id: &'a str,
    pub at: Location,
    pub yaw: i32,
    pub steps: u32,
    pub into_the_next_step: Fx,
    pub is_awake: bool,
    pub is_hunting: bool,
    pub is_searching: bool,
    pub breath: &'a str,
    pub has_model: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Prey<'a> {
    pub feet: Location,
    pub eyes_cm: i32,
    pub is_lit: bool,
    pub noises: &'a [Noise],
}

struct Among<'a> {
    around: Around<'a>,
    region: &'a Region,
    points: &'a Points,
    plan: &'a Plan,
    nodes_ahead: usize,
    catch_cm: i32,
    is_leaving: bool,
    held_up_by: RefCell<Option<HeldUp>>,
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
            hasher.write_u32(gave_up.doors.len() as u32);
            for door in &gave_up.doors {
                hash_text(hasher, door);
            }
            hasher.write_u32(gave_up.tiles.len() as u32);
            for tile in &gave_up.tiles {
                tile.hash_into(hasher);
            }
            hasher.write_u32(gave_up.ticks_left);
        }
        Component::hash_into(&self.headway.since, hasher);
        self.headway.walked.hash_into(hasher);
        self.headway.node_by_node_for.hash_into(hasher);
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
        let gave_up = self.gave_up_on.clone().unwrap_or_default();
        let doors: Vec<String> = gave_up.doors.into_iter().collect();
        fields.push(("gave_up_on", FieldValue::Text(doors.join(", "))));
        let tiles = FieldValue::Int(gave_up.tiles.len() as i64);
        fields.push(("tiles_left_alone", tiles));
        fields.extend(self.stalker.fields());
        fields
    }
}

impl Component for HunterState {
    const NAME: &'static str = "placed_hunter";

    fn hash_into(&self, hasher: &mut StateHasher) {
        self.hunter.hash_into(hasher);
    }

    fn fields(&self) -> Fields {
        let hunter = &self.hunter;
        vec![
            ("act", FieldValue::Text(hunter.act.name().to_string())),
            ("notice", FieldValue::Int(hunter.notice.into())),
            ("places_to_comb", FieldValue::Int(hunter.spots.into())),
            ("stayed", FieldValue::Int(hunter.stayed.into())),
            ("leaving", FieldValue::Bool(hunter.leaving)),
        ]
    }
}

fn adopted(mut hunter: Hunter, stalker: &Stalker) -> Hunter {
    if hunter.mode() != stalker.mode {
        hunter.act = match stalker.mode {
            Mode::Patrol => Act::Prowl,
            Mode::Investigate => Act::Answer,
            Mode::Hunt => Act::Track,
            Mode::Search => Act::Comb,
        };
        hunter.spots = 0;
        hunter.notice = 0;
        hunter.leaving = false;
        hunter.lost_at = stalker.target;
    }
    hunter.target = stalker.target;
    hunter.facing = stalker.facing;
    hunter.timer = stalker.timer;
    hunter.stride = stalker.stride;
    hunter.sees_quarry = stalker.sees_quarry;
    hunter.drawn = stalker.drawn;
    hunter
}

fn mirrored(hunter: &Hunter) -> Stalker {
    Stalker {
        mode: hunter.mode(),
        target: hunter.target,
        facing: hunter.facing,
        timer: hunter.timer,
        stride: hunter.stride,
        sees_quarry: hunter.sees_quarry,
        drawn: hunter.drawn,
    }
}

impl HunterPlan {
    fn new(row: &Row, tree_text: &dyn Fn(&str) -> Option<String>) -> HunterPlan {
        let file = row.text("tree");
        let read = (!file.is_empty()).then(|| match tree_text(&file) {
            Some(text) => read_tree(&text).map_err(|mistake| mistake.to_string()),
            None => Err("is not there, or is not text".to_string()),
        });
        let (tree, mistake) = match read {
            Some(Ok(tree)) => (Some(tree), None),
            Some(Err(reason)) => (None, Some(reason)),
            None => (None, None),
        };
        let told = |reason: String| {
            format!("its tree {file}, {reason}; it uses the ready-made tree meanwhile")
        };
        HunterPlan {
            tree,
            mistake: mistake.map(told),
            notice_full: ticks(row.number("notices_after")),
            notice_near_cm: whole(row.number("notices_at_once_within")),
            ear_hunts_cm: whole(row.number("hunts_noise_within")),
            when_lost: match row.text("when_lost").as_str() {
                "looks_around" => WhenLost::LooksAround,
                "leaves" => WhenLost::Leaves,
                _ => WhenLost::Combs,
            },
            search_spots: row.count("combs_places"),
            comb_cm: whole(row.number("combs_within")),
            listen_ticks: ticks(row.number("listens_for")),
            stay_ticks: match ticks(row.number("moves_on_after")) {
                0 => u32::MAX,
                ticks => ticks,
            },
        }
    }

    fn tuning(&self, body: StalkerTuning, tile_cm: i32) -> HunterTuning {
        let tiles = |cm: i32| (cm / tile_cm.max(1)).max(1) as u32;
        HunterTuning {
            body,
            notice_full: self.notice_full,
            notice_near_cm: self.notice_near_cm,
            notice_fades: NOTICE_FADES,
            ear_hunts_cm: self.ear_hunts_cm,
            search_spots: self.search_spots,
            comb_tiles: tiles(self.comb_cm),
            listen_ticks: self.listen_ticks,
            sweep_spots: SWEEP_SPOTS,
            lurk_ticks: LURK_TICKS,
            stay_tiles: tiles(STAYS_WITHIN_CM),
            stay_ticks: self.stay_ticks,
            leave_tiles: tiles(LEAVES_TO_CM),
            clear_tiles: 0,
            burden: Burden::NONE,
        }
    }

    fn think(
        &self,
        body: &StalkerTuning,
        mind: &mut HunterState,
        state: &mut CreatureState,
        among: &Among,
        senses: Senses,
    ) -> Report {
        let tuning = self.tuning(*body, among.grid().tile_cm());
        let tricks = match self.when_lost {
            WhenLost::Combs => Tricks::NONE.with(Trick::Comb),
            WhenLost::LooksAround | WhenLost::Leaves => Tricks::NONE,
        };
        let brief = Brief {
            order: None,
            tricks,
            clear: &[],
        };
        let mind_now = Mind {
            tuning: &tuning,
            tree: self.tree.as_ref().map_or(Tree::ReadyMade, Tree::Read),
        };
        let mut hunter = adopted(mind.hunter, &state.stalker);
        let (from, rng) = (state.at, &mut state.rng);
        let (report, _) = hunter.step_as(mind_now, among, from, senses, brief, rng);
        let lost_it = report.before == Mode::Hunt && report.after != Mode::Hunt;
        if lost_it && self.when_lost == WhenLost::Leaves {
            hunter.leaving = true;
        }
        state.stalker = mirrored(&hunter);
        mind.hunter = hunter;
        report
    }
}

impl Look {
    fn new(model: String, row: &Row, setup: &Setup) -> Look {
        let animations = ANIMATIONS.map(|setting| {
            let name = row.text(setting);
            let length = (setup.animation_ticks)(&model, &name);
            let length = length.unwrap_or(TICKS_OF_A_MISSING_ANIMATION).max(1);
            let length = Fx::from_int(i32::try_from(length).unwrap_or(i32::MAX));
            (name, length)
        });
        Look {
            scale: row.number("scale").to_fx(),
            animations,
            model,
        }
    }

    fn poses(&self, state: &CreatureState, tick: u64) -> Vec<Posed> {
        let stalker = &state.stalker;
        let stands = stalker.timer > 0;
        let wanted = match stalker.mode {
            _ if stands => STILL,
            Mode::Patrol => PROWLS,
            Mode::Investigate | Mode::Search => SEARCHES,
            Mode::Hunt => HUNTS,
        };
        let has_a_name = |number: &usize| !self.animations[*number].0.is_empty();
        let Some(number) = [wanted, PROWLS, STILL].into_iter().find(has_a_name) else {
            return Vec::new();
        };
        let (name, length) = &self.animations[number];
        let ticks = if number == STILL {
            let length = length.floor_to_int().max(1) as u64;
            Fx::from_int((tick % length) as i32)
        } else {
            let step = Fx::from_int((state.steps % STEPS_IN_A_WALK) as i32);
            let into_the_next = stalker.stride / Fx::from_int(STRIDE_CM);
            let walked = (step + into_the_next) / Fx::from_int(STEPS_IN_A_WALK as i32);
            (walked * *length).min(*length)
        };
        vec![Posed {
            animation: name.clone(),
            ticks,
            share: Fx::ONE,
        }]
    }
}

impl Headway {
    fn nodes_ahead(&self) -> usize {
        if self.node_by_node_for > Fx::ZERO {
            1
        } else {
            NODES_AHEAD
        }
    }

    fn walks(&mut self, from: Location, to: Location) {
        let step = distance(from, to);
        self.walked += step;
        self.node_by_node_for = (self.node_by_node_for - step).max(Fx::ZERO);
        if distance(self.since, to) > Fx::from_int(HEADWAY_CM) {
            self.since = to;
            self.walked = Fx::ZERO;
        } else if self.walked > Fx::from_int(HEADWAY_CM * 3) {
            self.walked = Fx::ZERO;
            self.node_by_node_for = Fx::from_int(NODE_BY_NODE_CM);
        }
    }
}

impl GaveUp {
    fn a_tick_later(self, has_arrived: bool) -> Option<GaveUp> {
        let ticks_left = self.ticks_left.saturating_sub(1);
        (ticks_left > 0 || !has_arrived).then_some(GaveUp { ticks_left, ..self })
    }
}

impl CreatureState {
    pub(crate) fn answer(&self, reading: &str) -> bool {
        !self.asleep && (reading != "is_hunting" || self.stalker.mode == Mode::Hunt)
    }
}

fn waded(tuning: StalkerTuning, share: Fx) -> StalkerTuning {
    if share == Fx::ONE {
        return tuning;
    }
    let slower = |temper: Temper| Temper {
        patrol_cm_per_tick: temper.patrol_cm_per_tick * share,
        ..temper
    };
    StalkerTuning {
        shy: slower(tuning.shy),
        bold: slower(tuning.bold),
        investigate_cm_per_tick: tuning.investigate_cm_per_tick * share,
        hunt_cm_per_tick: tuning.hunt_cm_per_tick * share,
        ..tuning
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
    pub fn new(object: &Object, row: &Row, setup: &Setup) -> CreaturePlan {
        let is_hunter = row.text("mind") == "hunter";
        let hunter = is_hunter.then(|| Box::new(HunterPlan::new(row, setup.tree_text)));
        let model = row.text("model");
        let look = (!model.is_empty()).then(|| Box::new(Look::new(model, row, setup)));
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
            comes_along: row.text("comes_along"),
            comes_after: ticks(row.number("comes_after")),
            catch_ends: row.flag("catch_ends"),
            ending: row.text("ending"),
            alert_sound: row.text("alert_sound"),
            breath_sound: row.text("breath_sound"),
            caught_sound: row.text("caught_sound"),
            step_sounds: steps.into_iter().filter(|file| !file.is_empty()).collect(),
            hunter,
            look,
            path: PathPlan::new(row),
        }
    }

    pub fn start(&self) -> Location {
        self.at
    }

    pub fn hunter_at_start(&self) -> Option<HunterState> {
        let hunter = Hunter::at(Tile::new(0, 0));
        self.hunter.as_ref().map(|_| HunterState { hunter })
    }

    pub fn mistake_in_its_tree(&self) -> Option<&str> {
        self.hunter.as_ref()?.mistake.as_deref()
    }

    pub fn has_its_own_tree(&self) -> bool {
        let hunter = self.hunter.as_ref();
        hunter.is_some_and(|hunter| hunter.tree.is_some())
    }

    pub fn notices_after(&self) -> Option<u32> {
        self.hunter.as_ref().map(|hunter| hunter.notice_full)
    }

    pub fn at_start(&self, row: &Row) -> CreatureState {
        CreatureState {
            at: self.at,
            yaw: self.yaw,
            steps: 0,
            asleep: row.flag("asleep"),
            ticks_held_up: 0,
            gave_up_on: None,
            headway: Headway::default(),
            stalker: Stalker::at(Tile::new(0, 0)),
            rng: Rng::from_seed(0),
        }
    }

    pub fn step_sound(&self, row: &Row, steps: u32) -> &str {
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

impl<'a> Among<'a> {
    fn what_it_breaks(
        &self,
        (objects, world): (&Objects, &World),
        from: Location,
        next: Tile,
    ) -> Option<&'a Row> {
        let to = self.around.nodes.point(next)?;
        let half_way = approach(from, to, distance(from, to) / Fx::from_int(2));
        let met = [half_way, to].map(|feet| self.around.bodies_met_at(feet));
        let is_met = |entity: Entity| met.iter().flatten().any(|it| *it == entity);
        let plan: &'a Plan = self.plan;
        plan.rows.iter().find(|row| {
            let breaking = match &row.body {
                Body::Loose(loose) => loose.breaking.as_deref(),
                _ => None,
            };
            breaking.is_some_and(|breaking| breaking.creature_breaks)
                && row.entity.is_some_and(is_met)
                && row.is_on(world)
                && !objects.is_broken(&row.id)
        })
    }
}

impl Among<'_> {
    fn is_no_go(&self, tile: Tile) -> bool {
        !self.is_leaving && self.points.is_no_go(self.region, tile)
    }

    fn walks_out(&self, from: Location, speed: Fx) -> Location {
        let here = self.around.tile_of(from);
        let is_outside = |tile: Tile| !self.points.is_no_go(self.region, tile);
        let out = self.around.nodes.nearest_where(here, is_outside);
        out.map_or(from, |out| self.step_towards(from, out, speed))
    }

    fn is_covered(&self, door: usize, tile: Tile) -> bool {
        self.region.gates.closes(door).contains(&tile)
    }

    fn has_to_be_clear(&self, door: usize, tile: Tile) -> bool {
        self.is_covered(door, tile) || self.is_swept(door, tile)
    }

    fn is_swept(&self, door: usize, tile: Tile) -> bool {
        self.points.passages[door] == Passage::Opens && self.region.swept[door].contains(&tile)
    }

    fn door_on(&self, tile: Tile) -> Option<usize> {
        let passages = self.points.passages.iter().enumerate();
        let mut in_the_way = passages
            .filter(|(_, passage)| matches!(passage, Passage::Opens | Passage::Breaks))
            .map(|(door, _)| door);
        in_the_way.find(|door| self.is_covered(*door, tile))
    }

    fn door_ahead(&self, here: Tile, target: Tile) -> Option<(usize, Vec<(Tile, Location)>)> {
        let nodes = self.around.nodes;
        let first_door = |route: &[(Tile, Location)]| {
            let mut tiles = route.iter().map(|(tile, _)| *tile);
            tiles.find_map(|tile| self.door_on(tile))
        };
        let near = nodes.steps(here, target, NODES_AHEAD);
        if let Some(door) = first_door(&near) {
            return Some((door, near));
        }
        let tiles: Vec<Tile> = [here]
            .into_iter()
            .chain(near.iter().map(|(tile, _)| *tile))
            .collect();
        let sweeps_over_it = |door: usize| tiles.iter().any(|tile| self.is_swept(door, *tile));
        if !(0..self.points.passages.len()).any(sweeps_over_it) {
            return None;
        }
        let whole = nodes.steps(here, target, usize::MAX);
        let door = first_door(&whole).filter(|door| sweeps_over_it(*door))?;
        Some((door, whole))
    }

    fn step_aside(&self, door: usize, from: Location, here: Tile, speed: Fx) -> Aside {
        let closes = self.region.gates.closes(door);
        if closes.contains(&here) {
            let nodes = self.around.nodes;
            let near = nodes.near(
                from,
                self.around.person.node_cm * 2,
                self.around.person.arms_cm,
            );
            let beside = near
                .filter(|(tile, point)| {
                    !closes.contains(tile) && !self.goes_through_a_door(from, *point)
                })
                .min_by_key(|(tile, point)| (distance(from, *point), *tile));
            return beside.map_or(Aside::Unknown, |(_, point)| {
                Aside::To(approach(from, point, speed))
            });
        }
        let side = self.around.nodes.with_closed(closes);
        let is_clear = |tile: Tile| !self.has_to_be_clear(door, tile);
        let Some(nearest) = side.nearest_where(here, is_clear) else {
            return Aside::NoRoom;
        };
        let around = Around {
            nodes: &side,
            ..self.around
        };
        let is_no_go = |tile: Tile| self.is_no_go(tile);
        let walk = around.walk(from, nearest, speed, self.nodes_ahead, is_no_go);
        Aside::To(walk.to)
    }

    fn walk(
        &self,
        from: Location,
        target: Tile,
        speed: Fx,
        keeps_off: impl Fn(Tile) -> bool,
    ) -> Location {
        let keeps_off = |tile: Tile| keeps_off(tile) || self.is_no_go(tile);
        let walk = self
            .around
            .walk(from, target, speed, self.nodes_ahead, keeps_off);
        self.held_up_by.replace(walk.blocked_at.map(HeldUp::AtTile));
        walk.to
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
        let mut has_room = true;
        if self.has_to_be_clear(door, here) {
            match self.step_aside(door, from, here, speed) {
                Aside::To(to) if to != from => return to,
                Aside::NoRoom => has_room = false,
                _ => {}
            }
        } else if let Some((last, _)) = clear.last() {
            return self.walk(from, *last, speed, |tile| self.has_to_be_clear(door, tile));
        } else if let Some(own) = own.filter(|own| distance(from, *own) > Fx::ZERO) {
            return approach(from, own, speed);
        }
        self.held_up_by
            .replace(Some(HeldUp::AtDoor { door, has_room }));
        from
    }

    fn is_door(&self, entity: Entity) -> bool {
        let mut rows = self.plan.rows.iter();
        rows.any(|row| row.entity == Some(entity) && matches!(row.body, Body::Door(_)))
    }

    fn tiles_to_leave_alone(&self, first: Tile) -> BTreeSet<Tile> {
        let mut found = BTreeSet::from([first]);
        let mut reached = VecDeque::from([first]);
        while let Some(tile) = reached.pop_front() {
            for next in self.around.nodes.neighbours(tile) {
                let point = self.around.nodes.point(next);
                let is_blocked = point.is_some_and(|point| !self.around.fits(point));
                if found.len() < MOST_TILES_LEFT_ALONE
                    && is_blocked
                    && self.door_on(next).is_none()
                    && found.insert(next)
                {
                    reached.push_back(next);
                }
            }
        }
        found
    }

    fn tile_to_reach_over_a_door(&self) -> Option<Tile> {
        let Around {
            nodes,
            creature,
            player,
            person,
            ..
        } = self.around;
        let is_reached = self.around.reached_from(self.around.tile_of(creature));
        if is_reached(self.around.tile_of(player)) {
            return None;
        }
        let is_door = |entity: Entity| self.is_door(entity);
        let near = nodes.near(player, self.catch_cm + person.node_cm, person.arms_cm);
        let over_a_door = near.filter(|(tile, point)| {
            is_reached(*tile)
                && self.around.crosses_at(ANKLES_CM, *point, player, is_door)
                && self.around.clear(point, &player)
        });
        let nearest = over_a_door.min_by_key(|(tile, point)| (distance(*point, player), *tile));
        nearest.map(|(tile, _)| tile)
    }

    fn lean_over_the_door(&self, from: Location, speed: Fx) -> Location {
        let nearer = [speed, speed.min(Fx::ONE)].map(|by| approach(from, self.around.player, by));
        let mut free = nearer.into_iter().filter(|to| self.around.fits(*to));
        free.next().unwrap_or(from)
    }

    fn goes_through_a_door(&self, from: Location, to: Location) -> bool {
        from != to && self.around.crosses(from, to, |entity| self.is_door(entity))
    }
}

impl Place for Among<'_> {
    fn grid(&self) -> &Grid {
        self.around.grid()
    }

    fn tile_of(&self, at: Location) -> Tile {
        let over_a_door = (at == self.around.player)
            .then(|| self.tile_to_reach_over_a_door())
            .flatten();
        over_a_door.unwrap_or_else(|| self.around.tile_of(at))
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
        let is_no_go = |tile: Tile| self.is_no_go(tile);
        self.around.within_reach(from, to)
            && !(self.points.has_no_go_areas() && self.around.runs_over(from, to, is_no_go))
    }

    fn step_towards(&self, from: Location, target: Tile, speed: Fx) -> Location {
        let is_door = |entity: Entity| self.is_door(entity);
        let stands_in = self.around.bodies_it_stands_in(from, is_door);
        if !stands_in.is_empty() {
            let all = Around {
                nodes: self.region.gates.all(),
                ..self.around
            };
            if let Some(out) = all.way_out(from, &stands_in, is_door) {
                return approach(from, out, speed);
            }
        }
        let here = self.around.tile_of(from);
        if here == target && self.tile_to_reach_over_a_door() == Some(target) {
            return self.lean_over_the_door(from, speed);
        }
        let to = match self.door_ahead(here, target) {
            Some((door, route)) => self.step_to_the_door(door, from, &route, speed),
            None => self.walk(from, target, speed, |_| false),
        };
        if self.goes_through_a_door(from, to) {
            let beside = self.around.way_out(from, &[], is_door);
            beside.map_or(from, |beside| approach(from, beside, speed))
        } else {
            to
        }
    }

    fn ahead(&self, from: Location, to: Location) -> Tile {
        self.around.ahead(from, to)
    }

    fn reached_from(&self, here: Tile) -> impl Fn(Tile) -> bool {
        self.around.reached_from(here)
    }

    fn steps_to(&self, goal: Tile) -> impl Fn(Tile) -> Option<u32> {
        self.around.steps_to(goal)
    }

    fn tiles_reached_from(&self, here: Tile) -> Vec<Tile> {
        self.around.tiles_reached_from(here)
    }

    fn is_dead_end(&self, tile: Tile) -> bool {
        self.around.is_dead_end(tile)
    }

    fn away(&self, from: Location, to: Location) -> Fx {
        self.around.away(from, to)
    }

    fn tiles_apart(&self, here: Tile, there: Tile) -> u32 {
        self.around.tiles_apart(here, there)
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
        let tile = own.unwrap_or_else(|| nodes.tile_under(stands_at));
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

impl Objects {
    pub(crate) fn creatures_standing(&self, world: &World) -> Vec<(String, Passerby)> {
        let Some(person) = self.points_now().person else {
            return Vec::new();
        };
        let plan = self.plan();
        let here = plan
            .rows
            .iter()
            .filter(|row| matches!(row.body, Body::Creature(_)) && self.is_here(world, row));
        let standing = here.filter_map(|row| {
            let it = stands(world, row, &person)?;
            let who = Passerby {
                feet: it.feet,
                radius: it.radius,
                height: it.height,
            };
            Some((row.id.clone(), who))
        });
        standing.collect()
    }
}

pub(crate) fn stands(world: &World, row: &Row, person: &Person) -> Option<Standing> {
    let state = state(world, row).filter(|_| row.is_on(world))?;
    Some(person.standing(state.at))
}

fn searches(mode: Mode) -> bool {
    matches!(mode, Mode::Investigate | Mode::Search)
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
        into_the_next_step: state.stalker.stride / Fx::from_int(STRIDE_CM),
        is_awake: state.answer("is_awake"),
        is_hunting: state.answer("is_hunting"),
        is_searching: !state.asleep && searches(state.stalker.mode),
        breath: &plan.breath_sound,
        has_model: plan.look.is_some(),
    })
}

pub(crate) fn drawn(world: &World, row: &Row, plan: &CreaturePlan, tick: u64) -> Option<Drawn> {
    let look = plan.look.as_ref()?;
    let state = state(world, row).filter(|_| row.is_on(world))?;
    Some(Drawn {
        id: row.id.clone(),
        file: look.model.clone(),
        at: state.at,
        turn: [Fx::ZERO, Fx::from_ratio(state.yaw.into(), 100), Fx::ZERO],
        glow: None,
        scale: look.scale,
        poses: look.poses(&state, tick),
    })
}

pub(crate) struct Ground<'a> {
    pub plan: &'a Plan,
    pub points: &'a Points,
    pub physics: &'a PhysicsWorld,
    pub person: Person,
}

fn walks_out(tuning: &StalkerTuning, state: &mut CreatureState, among: &Among) -> Report {
    let mode = state.stalker.mode;
    let speed = if mode == Mode::Hunt {
        tuning.hunt_cm_per_tick
    } else {
        tuning.bold.patrol_cm_per_tick
    };
    let from = state.at;
    let to = among.walks_out(from, speed);
    if to != from {
        state.stalker.facing = among.around.ahead(from, to);
    }
    let walked = distance(from, to);
    Report {
        to,
        before: mode,
        after: mode,
        alerted: false,
        footfall: footfall(&mut state.stalker.stride, walked, STRIDE_CM),
        caught: false,
    }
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
    let seeker = row.entity.and_then(|it| world.get::<SeekerState>(it));
    let mut seeker = seeker.cloned();
    let quarry = Quarry {
        at: prey.feet,
        lit: prey.is_lit,
    };
    let wade = objects.wades(ground.plan, world, from, &ground.person);
    let tuning = waded(creature.tuning, wade);
    let sought = Sought::new(
        objects,
        ground.plan,
        seeker.as_ref(),
        tuning,
        quarry,
        prey.noises,
    );
    let is_leaving = ground.points.is_in_a_no_go_area(ground.plan, from);
    let on_the_way_out = is_leaving.then(|| ground.points.with_doors_alone(region));
    let left = on_the_way_out.as_deref().unwrap_or(region.gates.left());
    let has_arrived = left
        .point(state.stalker.target)
        .is_none_or(|target| left.away(from, target) == Fx::ZERO);
    let gave_up = state.gave_up_on.take();
    state.gave_up_on = gave_up.and_then(|it| it.a_tick_later(has_arrived));
    let without_some = state.gave_up_on.as_ref().map(|gave_up| {
        let doors = gave_up.doors.iter();
        let doors = doors.filter_map(|door| index_of_the_door(ground.plan, door));
        let behind = doors.flat_map(|door| region.gates.closes(door));
        left.with_closed(&behind.chain(&gave_up.tiles).copied().collect())
    });
    let among = Among {
        around: Around {
            physics: ground.physics,
            nodes: without_some.as_deref().unwrap_or(left),
            creature: from,
            player: sought.quarry.at,
            player_eyes_cm: if objects.is_out_of_sight() {
                ground.person.eyes_cm
            } else {
                prey.eyes_cm
            },
            person: ground.person,
        },
        region,
        points: ground.points,
        plan: ground.plan,
        nodes_ahead: state.headway.nodes_ahead(),
        catch_cm: sought.tuning.catch_cm,
        is_leaving,
        held_up_by: RefCell::new(None),
    };
    let of_nobody_like_it = objects.noises().iter().filter(|it| it.instigator.is_none());
    let noises = sought.noises.iter().chain(of_nobody_like_it);
    let heard = Heard::loudest(from, creature.hears_to, noises);
    let heard = match &mut seeker {
        Some(seeker) => sought.what_calls_it(seeker, &state, &among.around, heard),
        None => heard,
    };
    let senses = Senses {
        quarry: sought.quarry,
        heard,
        shunned_light: None::<&BTreeSet<Tile>>,
        drone: None,
    };
    let before = Before {
        mode: state.stalker.mode,
        target: state.stalker.target,
        timer: state.stalker.timer,
    };
    let kept = row.entity.and_then(|it| world.get::<HunterState>(it));
    let mut mind = creature.hunter.as_deref().zip(kept.copied());
    let mut report = match &mut mind {
        _ if is_leaving => walks_out(&tuning, &mut state, &among),
        Some((plan, mind)) => plan.think(&sought.tuning, mind, &mut state, &among, senses),
        None => {
            let stalker = &mut state.stalker;
            stalker.step(&sought.tuning, &among, from, senses, &mut state.rng)
        }
    };
    if !is_leaving && ground.points.is_in_a_no_go_area(ground.plan, report.to) {
        report.to = from;
    }
    state.at = among.around.on_the_floor(report.to);
    let act = mind.as_ref().map(|(_, mind)| mind.hunter.act);
    let walks_around = act.is_none_or(|act| act == Act::Prowl);
    let round = row.entity.and_then(|it| world.get::<RoundState>(it));
    let mut round = creature.path.as_ref().zip(round.cloned());
    if let Some((path, round)) = &mut round
        && walks_around
        && !is_leaving
        && state.stalker.mode == Mode::Patrol
    {
        let walker = (&mut state, round);
        path.walk(ground.plan, world, &among.around, before, walker);
    }
    if let Some(seeker) = seeker.as_mut().filter(|_| !is_leaving) {
        let moment = Moment {
            row,
            before: report.before,
            creature: &mut state,
        };
        let here = (ground.plan, &*world);
        report.caught |= sought.looks(objects, here, seeker, &among.around, moment);
    }
    state.headway.walks(from, state.at);
    let patience = creature.tuning.bold.search_ticks.max(1);
    let held_up = among.held_up_by.take();
    let is_held_up = match &held_up {
        Some(HeldUp::AtDoor { door, has_room }) => {
            let door_at = door_at(ground.plan, *door);
            door_at.is_some_and(|(door_row, door_plan)| {
                let who = Thing::Object(row.id.clone());
                state.stalker.facing = among.ahead(state.at, door_plan.middle());
                if ground.points.passages[*door] == Passage::Breaks || !has_room {
                    door::strike(objects, world, door_row, door_plan, who);
                    return false;
                }
                door::open_for(objects, world, door_row, door_plan, who);
                let door_state = door_row.entity.and_then(|it| world.get::<DoorState>(it));
                door_state.is_some_and(|door| door.waits)
            })
        }
        Some(HeldUp::AtTile(tile)) => {
            let thing = among.what_it_breaks((&*objects, &*world), state.at, *tile);
            if let Some(thing) = thing {
                state.stalker.facing = among.ahead(state.at, among.centre(*tile));
                objects.strike(world, thing, Thing::Object(row.id.clone()));
            }
            thing.is_none()
        }
        None => false,
    };
    state.ticks_held_up = if is_held_up {
        state.ticks_held_up + 1
    } else {
        0
    };
    if state.ticks_held_up > patience {
        let mut gave_up = state.gave_up_on.take().unwrap_or_default();
        match held_up {
            Some(HeldUp::AtDoor { door, .. }) => {
                let door = door_at(ground.plan, door);
                gave_up.doors.extend(door.map(|(row, _)| row.id.clone()));
            }
            Some(HeldUp::AtTile(tile)) => gave_up.tiles.extend(among.tiles_to_leave_alone(tile)),
            None => {}
        }
        gave_up.ticks_left = TICKS_LEFT_ALONE.max(patience * 2);
        state.gave_up_on = Some(gave_up);
        state.ticks_held_up = 0;
        state.stalker.mode = Mode::Search;
        state.stalker.target = among.tile_of(state.at);
        state.stalker.timer = patience;
    }
    let turn = among
        .around
        .turn(&state.stalker, state.at, state.yaw, TURN_PER_TICK);
    state.yaw = (state.yaw + turn).rem_euclid(FULL_TURN);
    state.steps = state.steps.wrapping_add(report.footfall.into());
    let after = state.stalker.mode;
    let now_at = state.at;
    let step_sound = creature.step_sound(row, state.steps);
    if let Some(entity) = row.entity
        && let Some(kept) = world.get_mut::<CreatureState>(entity)
    {
        *kept = state;
    }
    if let Some(((_, mind), entity)) = mind.zip(row.entity)
        && let Some(kept) = world.get_mut::<HunterState>(entity)
    {
        *kept = mind;
    }
    if let Some((seeker, entity)) = seeker.zip(row.entity)
        && let Some(kept) = world.get_mut::<SeekerState>(entity)
    {
        *kept = seeker;
    }
    if let Some(((_, round), entity)) = round.zip(row.entity)
        && let Some(kept) = world.get_mut::<RoundState>(entity)
    {
        *kept = round;
    }
    let player = || Some(Thing::Player);
    if report.alerted {
        objects.raise(row, "noticed", player());
        objects.sound(&creature.alert_sound, now_at);
    }
    if after != Mode::Hunt && (report.before == Mode::Hunt || report.alerted) {
        objects.raise(row, "lost", player());
    }
    if report.footfall {
        let wet = objects.step_sound_in_water(world, now_at);
        objects.sound(wet.as_deref().unwrap_or(step_sound), now_at);
    }
    if report.caught {
        objects.raise(row, "caught", player());
        objects.sound(&creature.caught_sound, now_at);
        if creature.catch_ends {
            objects.end(false, &creature.ending);
        }
    }
}

pub(crate) fn keep(world: &World, row: &Row, plan: &CreaturePlan, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<CreatureState>(it));
    done.asleep = state.and_then(|state| changed(state.asleep, &plan.at_start(row).asleep));
}

pub(crate) fn lay(world: &mut World, row: &Row, done: &ObjectProgress) {
    let state = row.entity.and_then(|it| world.get_mut::<CreatureState>(it));
    if let (Some(state), Some(asleep)) = (state, done.asleep) {
        state.asleep = asleep;
    }
}
