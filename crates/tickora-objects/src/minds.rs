use std::cmp::Reverse;
use std::sync::Arc;

use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::{self, Hearing, Location, Noise};
use tickora_physics::PhysicsWorld;
use tickora_play::minds::{CreatureMind, Glance, Hidden, Maker, NoiseMade, Sensed, Sight};
use tickora_play::mover::distance;
use tickora_play::stalker::{Mode, Quarry, sees};
use tickora_play::{Act, Nodes, Place, Tile};

use crate::creature::{CreaturePlan, CreatureState, HunterState, Prey};
use crate::hiding::{SeekerState, Sought};
use crate::lamp;
use crate::plan::{Body, Plan, Row};
use crate::points::index_of_the_door;
use crate::stages::{Objects, Seen};
use crate::way::Around;

const HUNDRED: u32 = 100;

fn act_of(state: &CreatureState, hunter: Option<&HunterState>) -> Act {
    let as_the_simple_one = match state.stalker.mode {
        Mode::Patrol => Act::Prowl,
        Mode::Investigate => Act::Answer,
        Mode::Hunt if state.stalker.sees_quarry => Act::Chase,
        Mode::Hunt => Act::Track,
        Mode::Search => Act::Comb,
    };
    let act = hunter.map(|it| it.hunter.act);
    act.filter(|act| act.mode() == state.stalker.mode)
        .unwrap_or(as_the_simple_one)
}

fn does(state: &CreatureState, act: Act, stares: bool) -> &'static str {
    let stands = state.stalker.timer > 0;
    match act {
        _ if state.asleep => "sleeps",
        _ if state.ticks_held_up > 0 => "waits: something is in its way",
        _ if stares => "stands and stares at the player",
        Act::Prowl if stands => "stands and looks around on its rounds",
        Act::Prowl => "walks its rounds",
        Act::Sweep => "searches where it was sent",
        Act::Lurk => "lies in wait",
        Act::Withdraw => "walks off",
        Act::Leave => "moves on to a far place",
        Act::Answer => "goes to a noise",
        Act::Comb if stands => "stands and looks around for the player",
        Act::Comb => "searches the places near where it lost the player",
        Act::Track => "goes where it last knew the player",
        Act::Chase => "hunts the player",
        Act::Pinned => "is pinned down",
        Act::BackOut => "backs out",
    }
}

fn why(state: &CreatureState, act: Act, stares: bool) -> &'static str {
    match act {
        _ if state.asleep => "nothing has woken it",
        _ if stares => "it begins to see him and is not sure",
        Act::Prowl => "it neither sees nor hears anybody",
        Act::Sweep | Act::Lurk => "it was sent there",
        Act::Withdraw => "it was called off",
        Act::Leave => "it stayed long enough here, or gave up",
        Act::Answer => "it heard something there",
        Act::Comb => "it came to the end of the trail and found nobody",
        Act::Track => "it lost him on the way, and that is the last it knows",
        Act::Chase if state.stalker.sees_quarry => "it sees him",
        Act::Chase => "it heard a noise near enough to hunt",
        Act::Pinned | Act::BackOut => "something fell on it",
    }
}

fn without_what_it_left_alone(
    nodes: &Nodes,
    objects: &Objects,
    (plan, row): (&Plan, &Row),
    state: &CreatureState,
) -> Option<Arc<Nodes>> {
    let gave_up = state.gave_up_on.as_ref()?;
    let region = objects.points_now().region(&row.id)?;
    let doors = gave_up.doors.iter();
    let doors = doors.filter_map(|door| index_of_the_door(plan, door));
    let behind = doors.flat_map(|door| region.gates.closes(door));
    Some(nodes.with_closed(&behind.chain(&gave_up.tiles).copied().collect()))
}

impl Objects {
    fn creatures_here<'a>(
        &self,
        world: &'a World,
        plan: &'a Plan,
    ) -> Vec<(&'a Row, &'a CreaturePlan, &'a CreatureState)> {
        let rows = plan.rows.iter().filter(|row| self.is_here(world, row));
        let creatures = rows.filter_map(|row| match &row.body {
            Body::Creature(creature) => {
                let state = world.get::<CreatureState>(row.entity?)?;
                Some((row, creature, state))
            }
            _ => None,
        });
        creatures.collect()
    }

    fn noises_made(&self, plan: &Plan, prey: &Prey) -> Vec<(Noise, Maker)> {
        let of_the_player = self.noises_of_the_player(plan, prey.noises);
        let of_the_player = of_the_player.iter().map(|noise| (*noise, Maker::Player));
        let of_things = self.noises().iter().map(|noise| {
            let by = match noise.instigator {
                Some(_) => Maker::Creature,
                None => Maker::Thing,
            };
            (*noise, by)
        });
        of_the_player.chain(of_things).collect()
    }

    pub fn glance(&self, world: &World, prey: &Prey) -> Glance {
        let plan = self.plan();
        let creatures = self.creatures_here(world, &plan);
        let made = self.noises_made(&plan, prey);
        let carried = |(noise, by): &(Noise, Maker), hears_to: Fx| NoiseMade {
            at: noise.location,
            loudness: noise.loudness,
            carries_cm: hears_to * noise.loudness,
            by: *by,
        };
        let ears = creatures.iter().map(|(_, creature, _)| creature.hears_to);
        let best_ears = ears.max().unwrap_or(Fx::ZERO);
        let sensed = creatures.iter().map(|(row, creature, state)| {
            let hearing = Hearing {
                range: creature.hears_to,
            };
            let heard = made.iter().filter(|(noise, by)| {
                *by != Maker::Creature && noise::hears(&state.at, &hearing, noise)
            });
            let loudest = heard.min_by_key(|(noise, _)| Reverse(noise.loudness));
            let loudest = loudest.filter(|_| !state.asleep);
            Sensed {
                creature: row.id.clone(),
                sees_him_at: (state.stalker.sees_quarry && !state.asleep).then_some(prey.feet),
                hears: loudest.map(|made| carried(made, creature.hears_to)),
            }
        });
        Glance {
            level: self.file(),
            tick: self.tick_now(),
            noises: made.iter().map(|made| carried(made, best_ears)).collect(),
            creatures: sensed.collect(),
        }
    }

    pub fn minds(
        &self,
        world: &World,
        physics: &PhysicsWorld,
        prey: &Prey,
        lights: &[String],
    ) -> Vec<CreatureMind> {
        let plan = self.plan();
        let creatures = self.creatures_here(world, &plan).into_iter();
        let minds = creatures.filter_map(|(row, creature, state)| {
            let points = self.points_now();
            let nodes = points.nodes_now(&plan, world, &row.id)?;
            let left = without_what_it_left_alone(&nodes, self, (&plan, row), state);
            let person = points.person?;
            let entity = row.entity?;
            let quarry = Quarry {
                at: prey.feet,
                lit: prey.is_lit,
            };
            let seeker = world.get::<SeekerState>(entity);
            let sought = Sought::new(self, &plan, seeker, creature.tuning, quarry, prey.noises);
            let around = Around {
                physics,
                nodes: left.as_deref().unwrap_or(&nodes),
                creature: state.at,
                player: sought.quarry.at,
                player_eyes_cm: if sought.is_hidden() {
                    person.eyes_cm
                } else {
                    prey.eyes_cm
                },
                person,
            };
            let hunter = world.get::<HunterState>(entity);
            let mut mind = mind(row, creature, (state, hunter), &around, &sought, lights);
            if sought.is_hidden() && seeker.is_some_and(|it| it.knows_where_he_hides) {
                mind.why = "it knows where he hides".to_string();
            }
            Some(mind)
        });
        minds.collect()
    }

    pub fn lamps_on_the_player(&self, world: &World, seen: &Seen) -> Vec<String> {
        let plan = self.plan();
        let lamps = plan.rows.iter().filter(|row| match &row.body {
            Body::Lamp(plan) => lamp::lights(world, row, plan, seen),
            _ => false,
        });
        lamps.map(Row::shown).collect()
    }
}

fn mind(
    row: &Row,
    creature: &CreaturePlan,
    (state, hunter): (&CreatureState, Option<&HunterState>),
    around: &Around,
    sought: &Sought,
    lights: &[String],
) -> CreatureMind {
    let stalker = &state.stalker;
    let sight = sight(creature, state, hunter, around, sought, lights);
    let act = act_of(state, hunter);
    let stares = hunter.is_some()
        && sight.hidden.is_none()
        && !stalker.sees_quarry
        && stalker.mode != Mode::Hunt;
    let mut why = why(state, act, stares).to_string();
    if creature.has_its_own_tree() && !state.asleep {
        why += &format!("; its own tree chose {}", act.name());
    }
    let (here, target) = (around.tile_of(state.at), stalker.target);
    let is_cut_off = here != target && !around.reached_from(here)(target);
    let way = if state.asleep {
        Vec::new()
    } else {
        around.nodes.route(here, target, usize::MAX)
    };
    let gave_up = state.gave_up_on.iter();
    CreatureMind {
        id: row.id.clone(),
        name: row.name.clone(),
        at: state.at,
        is_asleep: state.asleep,
        does: does(state, act, stares).to_string(),
        why,
        goes_to: (!state.asleep).then(|| floor_of(around, target)),
        way,
        is_cut_off,
        sight,
        hears_to_cm: creature.hears_to,
        leaves_alone: gave_up.flat_map(|it| it.doors.iter().cloned()).collect(),
    }
}

fn floor_of(around: &Around, tile: Tile) -> Location {
    let point = around.nodes.point(tile);
    point.unwrap_or_else(|| around.centre(tile))
}

fn sight(
    creature: &CreaturePlan,
    state: &CreatureState,
    hunter: Option<&HunterState>,
    around: &Around,
    sought: &Sought,
    lights: &[String],
) -> Sight {
    let (tuning, facing) = (&sought.tuning, state.stalker.facing);
    let quarry = sought.quarry;
    let reach_cm = if quarry.lit {
        tuning.sight_lit_cm
    } else {
        tuning.sight_dark_cm
    };
    let away_cm = distance(state.at, quarry.at);
    let hidden = if state.asleep {
        Some(Hidden::Asleep)
    } else if sees(around, tuning, facing, state.at, quarry) {
        None
    } else if sought.is_hidden() && !quarry.lit {
        Some(Hidden::InAHidingSpot)
    } else if away_cm > Fx::from_int(reach_cm) {
        Some(Hidden::TooFar)
    } else if !around.clear(&state.at, &quarry.at) {
        Some(Hidden::BehindSomething)
    } else {
        Some(Hidden::NotAhead)
    };
    let here = around.grid().tile_at(state.at.x, state.at.y);
    let whole = if hidden.is_none() { HUNDRED } else { 0 };
    let notices_percent = match (hunter, creature.notices_after()) {
        (Some(it), Some(after)) if after > 0 => (it.hunter.notice * HUNDRED / after).min(HUNDRED),
        _ => whole,
    };
    Sight {
        ahead: [here.row - facing.row, facing.column - here.column],
        cosine_squared: tuning.sight_cosine_squared,
        reach_cm,
        is_lit: quarry.lit,
        lights: lights.to_vec(),
        player: quarry.at,
        away_cm,
        hidden,
        notices_percent,
    }
}
