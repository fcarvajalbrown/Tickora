use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{Axes, Hang, Joint, Placement, Rotation};
use tickora_play::Prompt;
use tickora_script::{Kept, Thing};

use crate::events::{hash_thing, name_of};
use crate::hand::Offer;
use crate::plan::{Plan, Row};
use crate::progress::{ObjectProgress, changed, share_of as share_between};
use crate::stages::Objects;
use crate::volume::Volume;

const TICKS_PER_SECOND: i32 = 60;
const AN_END_IS_WITHIN: Fx = Fx::from_int(5);
const A_CLICK: Fx = Fx::from_int(90);
const FULL_TURN: Fx = Fx::from_int(360);
const LEVER_MOVES_AT: Fx = Fx::from_int(200);
const WHEEL_MOVES_AT: Fx = Fx::from_int(180);
const TICKS_BETWEEN_LOCKED_SOUNDS: u32 = 30;
const MOST_MOVES: usize = 10;
const FEWEST_MOVES: usize = 4;
const NEARLY_STRAIGHT: Fx = Fx::from_raw(Fx::ONE.raw() / 4 * 3);
const NO_BEND: Fx = Fx::from_raw(Fx::ONE.raw() / 10_000);

pub(crate) type Move = [Fx; 2];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrankState {
    pub at: Fx,
    pub locked: bool,
    pub open: bool,
    pub end: Option<bool>,
    pub goal: Option<Fx>,
    pub clicked_at: Fx,
    pub ticks_until_locked_sound: u32,
    pub by: Option<Thing>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    Lever { springs_back: bool, sticks: bool },
    Wheel,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CrankPlan {
    sort: Sort,
    place: Placement,
    hang: Hang,
    half: Location,
    turns_to: Fx,
    starts_at: Fx,
    loudness: Fx,
    locked_text: String,
    open_sound: String,
    shut_sound: String,
    turn_sound: String,
    locked_sound: String,
    pub drives: String,
}

impl Component for CrankState {
    const NAME: &'static str = "crank";

    fn hash_into(&self, hasher: &mut StateHasher) {
        self.at.hash_into(hasher);
        hasher.write_bool(self.locked);
        hasher.write_bool(self.open);
        hasher.write_u8(match self.end {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        });
        hasher.write_bool(self.goal.is_some());
        self.goal.unwrap_or_default().hash_into(hasher);
        self.clicked_at.hash_into(hasher);
        hasher.write_u32(self.ticks_until_locked_sound);
        hash_thing(hasher, self.by.as_ref());
    }

    fn fields(&self) -> Fields {
        let end = match self.end {
            None => "",
            Some(false) => "shut",
            Some(true) => "open",
        };
        vec![
            ("at", FieldValue::Fx(self.at)),
            ("locked", FieldValue::Bool(self.locked)),
            ("open", FieldValue::Bool(self.open)),
            ("end", FieldValue::Text(end.to_string())),
            (
                "by",
                FieldValue::Text(self.by.as_ref().map(name_of).unwrap_or_default()),
            ),
        ]
    }
}

fn dot(a: Location, b: Location) -> Fx {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn cross(a: Location, b: Location) -> Location {
    Location::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

fn sum(parts: [(Location, Fx); 3]) -> Location {
    parts
        .into_iter()
        .fold(Location::default(), |sum, (way, share)| {
            Location::new(
                sum.x + way.x * share,
                sum.y + way.y * share,
                sum.z + way.z * share,
            )
        })
}

fn long([x, y]: Move) -> Fx {
    (x * x + y * y).sqrt()
}

fn plus(a: Move, b: Move) -> Move {
    [a[0] + b[0], a[1] + b[1]]
}

fn unit(it: Move) -> Move {
    let long = long(it);
    if long == Fx::ZERO {
        it
    } else {
        it.map(|part| part / long)
    }
}

fn way_round(moves: &[Move]) -> Fx {
    if moves.len() < FEWEST_MOVES {
        return Fx::ZERO;
    }
    let ways: Vec<Move> = moves.iter().copied().map(unit).collect();
    let mut middles = [[Fx::ZERO; 2]; 2];
    let mut bends = 0;
    for pair in ways.windows(2) {
        let [x, y] = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
        if long([x, y]) < NO_BEND {
            continue;
        }
        for (middle, beside) in middles.iter_mut().zip([[y, -x], [-y, x]]) {
            *middle = plus(*middle, plus(pair[0], unit(beside)));
        }
        bends += 1;
    }
    if bends == 0 {
        return Fx::ZERO;
    }
    let [right, left] = middles.map(|middle| long(middle) / Fx::from_int(bends));
    if right.min(left) > NEARLY_STRAIGHT {
        Fx::ZERO
    } else if right < left {
        -Fx::ONE
    } else {
        Fx::ONE
    }
}

impl CrankPlan {
    fn new(row: &Row, sort: Sort, turns_to: Fx, along: Location) -> CrankPlan {
        let [pitch, yaw, roll] = row.turn;
        let [x, y, z] = row.size().map(|side| side.to_fx() / Fx::from_int(2));
        CrankPlan {
            sort,
            place: Placement {
                at: row.at,
                turn: Rotation::from_degrees(pitch, yaw, roll),
            },
            hang: Hang {
                joint: Joint::Hinge,
                at: Location::default(),
                along,
                opens_to: turns_to,
                starts_at: Fx::ZERO,
            },
            half: Location::new(x, y, z),
            turns_to,
            starts_at: Fx::ZERO,
            loudness: row.share("loudness"),
            locked_text: row.text("locked_text"),
            open_sound: String::new(),
            shut_sound: String::new(),
            turn_sound: String::new(),
            locked_sound: row.text("locked_sound"),
            drives: String::new(),
        }
    }

    pub fn lever(row: &Row) -> CrankPlan {
        let sort = Sort::Lever {
            springs_back: row.flag("springs_back"),
            sticks: row.flag("sticks"),
        };
        let turns_to = row.number("turns_by").to_fx();
        let along = Location::new(Fx::ZERO, Fx::ONE, Fx::ZERO);
        CrankPlan {
            starts_at: if row.flag("starts_pulled") {
                turns_to
            } else {
                Fx::ZERO
            },
            open_sound: row.text("pull_sound"),
            shut_sound: row.text("back_sound"),
            ..CrankPlan::new(row, sort, turns_to, along)
        }
    }

    pub fn wheel(row: &Row) -> CrankPlan {
        let turns_to = row.number("turns").to_fx() * FULL_TURN;
        let along = Location::new(-Fx::ONE, Fx::ZERO, Fx::ZERO);
        CrankPlan {
            starts_at: turns_to * row.share("starts_at"),
            open_sound: row.text("end_sound"),
            shut_sound: row.text("end_sound"),
            turn_sound: row.text("turn_sound"),
            drives: row.text("drives"),
            ..CrankPlan::new(row, Sort::Wheel, turns_to, along)
        }
    }

    pub fn is_wheel(&self) -> bool {
        self.sort == Sort::Wheel
    }

    fn near(&self) -> Fx {
        AN_END_IS_WITHIN.min(self.turns_to / Fx::from_int(4))
    }

    fn end_at(&self, at: Fx) -> Option<bool> {
        if at <= self.near() {
            Some(false)
        } else if at >= self.turns_to - self.near() {
            Some(true)
        } else {
            None
        }
    }

    fn is_between(&self, at: Fx) -> bool {
        let away = self.near() * Fx::from_int(2);
        at > away && at < self.turns_to - away
    }

    pub fn at_start(&self, row: &Row) -> CrankState {
        let end = self.end_at(self.starts_at);
        CrankState {
            at: self.starts_at,
            locked: row.flag("locked"),
            open: end == Some(true),
            end,
            clicked_at: self.starts_at,
            ..CrankState::default()
        }
    }

    pub fn place(&self, state: &CrankState) -> Placement {
        let part = Fx::from_raw(state.at.raw().rem_euclid(FULL_TURN.raw()));
        self.hang.place_when_at(self.place, part)
    }

    pub fn middle(&self) -> Location {
        self.place.at
    }

    fn grip(&self, state: &CrankState) -> Volume {
        if self.is_wheel() {
            return Volume::around(self.place.at, self.place.turn.axes(), self.half);
        }
        let axes = self.place(state).turn.axes();
        let up = axes.turn(Location::new(Fx::ZERO, Fx::ZERO, self.half.z));
        let at = self.place.at;
        let middle = Location::new(at.x + up.x, at.y + up.y, at.z + up.z);
        Volume::around(middle, axes, self.half)
    }

    pub fn pull(&self, state: &CrankState, view: &Axes, [aside, up]: Move) -> Fx {
        let push = sum([(view.up, up), (view.forward, up), (view.right, aside)]);
        let arm = self.place(state).turn.axes().up;
        dot(
            cross(arm, push),
            self.place.turn.axes().turn(self.hang.along),
        )
    }

    pub fn turn(&self, moves: &mut Vec<Move>, view: &Axes, hand: Move) -> Fx {
        moves.push(hand);
        if moves.len() > MOST_MOVES {
            moves.remove(0);
        }
        let faces_it = dot(view.forward, self.place.turn.axes().forward) < Fx::ZERO;
        let way = way_round(moves) * long(hand);
        if faces_it { way } else { -way }
    }

    pub fn share(&self, state: &CrankState) -> Fx {
        match self.end_at(state.at) {
            Some(true) => Fx::ONE,
            Some(false) => Fx::ZERO,
            None => (state.at / self.turns_to).clamp(Fx::ZERO, Fx::ONE),
        }
    }

    fn rests_at(&self, state: &CrankState) -> Fx {
        match self.sort {
            Sort::Wheel => state.at,
            Sort::Lever { springs_back, .. } if springs_back && !state.locked => Fx::ZERO,
            Sort::Lever { .. } if state.at * Fx::from_int(2) >= self.turns_to => self.turns_to,
            Sort::Lever { .. } => Fx::ZERO,
        }
    }

    fn moves_at(&self) -> Fx {
        let a_second = if self.is_wheel() {
            WHEEL_MOVES_AT
        } else {
            LEVER_MOVES_AT
        };
        a_second / Fx::from_int(TICKS_PER_SECOND)
    }

    fn next(&self, state: &CrankState, pulls: Option<Fx>) -> Fx {
        let by = match pulls {
            Some(speed) => speed / Fx::from_int(TICKS_PER_SECOND),
            None => {
                let goal = state.goal.unwrap_or_else(|| self.rests_at(state));
                (goal - state.at).clamp(-self.moves_at(), self.moves_at())
            }
        };
        (state.at + by).clamp(Fx::ZERO, self.turns_to)
    }
}

fn state<'a>(world: &'a mut World, row: &Row) -> Option<&'a mut CrankState> {
    world.get_mut(row.entity?)
}

pub(crate) fn share_of(world: &World, plan: &Plan, wheel: &str) -> Option<Fx> {
    let row = plan.row(wheel)?;
    let crate::plan::Body::Crank(crank) = &row.body else {
        return None;
    };
    Some(crank.share(world.get::<CrankState>(row.entity?)?))
}

pub(crate) struct Turned {
    pub share: Fx,
    pub is_moved: bool,
    pub is_locked: bool,
    pub by: Option<Thing>,
}

fn crank_of<'a>(plan: &'a Plan, wheel: &str) -> Option<(&'a Row, &'a CrankPlan)> {
    let row = plan.row(wheel)?;
    match &row.body {
        crate::plan::Body::Crank(crank) => Some((row, crank)),
        _ => None,
    }
}

pub(crate) fn turned(objects: &Objects, world: &World, wheel: &str) -> Option<Turned> {
    let plan = objects.plan();
    let (row, crank) = crank_of(&plan, wheel)?;
    let state = world.get::<CrankState>(row.entity?)?;
    Some(Turned {
        share: crank.share(state),
        is_moved: state.goal.is_some() || objects.in_his_hand() == Some(wheel),
        is_locked: state.locked,
        by: state.by.clone(),
    })
}

pub(crate) fn turn_back(objects: &Objects, world: &mut World, wheel: &str, share: Fx) {
    let plan = objects.plan();
    if let Some((row, crank)) = crank_of(&plan, wheel)
        && let Some(state) = state(world, row)
    {
        state.at = crank.turns_to * share;
    }
}

pub(crate) fn offer(world: &World, row: &Row, plan: &CrankPlan) -> Option<Offer> {
    let state = world.get::<CrankState>(row.entity?)?;
    let prompt = if state.locked {
        Prompt::notice("it does not move")
    } else if plan.is_wheel() {
        Prompt::offer("turn")
    } else {
        Prompt::offer("pull")
    };
    Some(Offer {
        prompt,
        volumes: vec![plan.grip(state)],
    })
}

pub(crate) fn may_be_moved(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &CrankPlan,
) -> bool {
    let Some(state) = state(world, row) else {
        return false;
    };
    if !state.locked {
        return true;
    }
    objects.raise(row, "tried_locked", Some(Thing::Player));
    objects.say(&plan.locked_text);
    if state.ticks_until_locked_sound == 0 {
        state.ticks_until_locked_sound = TICKS_BETWEEN_LOCKED_SOUNDS;
        objects.sound(&plan.locked_sound, plan.middle());
    }
    false
}

pub(crate) fn act(
    world: &mut World,
    row: &Row,
    plan: &CrankPlan,
    action: &str,
    who: Option<Thing>,
) -> Result<bool, &'static str> {
    let Some(state) = state(world, row) else {
        return Ok(false);
    };
    let goal = match action {
        "lock" => return Ok(!std::mem::replace(&mut state.locked, true)),
        "unlock" => return Ok(std::mem::replace(&mut state.locked, false)),
        "pull" | "open" => plan.turns_to,
        _ => Fx::ZERO,
    };
    if state.goal.unwrap_or(state.at) == goal {
        return Ok(false);
    }
    if state.locked {
        return Err("it is locked");
    }
    (state.goal, state.by) = (Some(goal), who);
    Ok(true)
}

fn reaches(
    objects: &mut Objects,
    row: &Row,
    plan: &CrankPlan,
    state: &mut CrankState,
    is_open: bool,
) {
    let was_open = std::mem::replace(&mut state.open, is_open);
    let event = match plan.sort {
        Sort::Wheel if is_open => "fully_open",
        Sort::Wheel => "fully_shut",
        Sort::Lever { .. } if was_open == is_open => return,
        Sort::Lever { sticks, .. } if is_open => {
            state.locked |= sticks;
            "pulled"
        }
        Sort::Lever { .. } => "pushed_back",
    };
    let sound = if is_open {
        &plan.open_sound
    } else {
        &plan.shut_sound
    };
    objects.raise(row, event, state.by.clone());
    objects.noise_by(state.by.as_ref(), plan.middle(), plan.loudness);
    objects.sound(sound, plan.middle());
}

pub(crate) fn step(objects: &mut Objects, world: &mut World, row: &Row, plan: &CrankPlan) {
    let pulls = objects.pulls(row);
    let Some(state) = state(world, row) else {
        return;
    };
    state.ticks_until_locked_sound = state.ticks_until_locked_sound.saturating_sub(1);
    let pulls = pulls.filter(|_| !state.locked);
    if pulls.is_some() {
        (state.goal, state.by) = (None, Some(Thing::Player));
    }
    state.at = plan.next(state, pulls);
    if state.goal == Some(state.at) {
        state.goal = None;
    }
    if plan.is_wheel() && (state.at - state.clicked_at).abs() >= A_CLICK {
        state.clicked_at += if state.at > state.clicked_at {
            A_CLICK
        } else {
            -A_CLICK
        };
        objects.raise(row, "turned", state.by.clone());
        objects.noise_by(state.by.as_ref(), plan.middle(), plan.loudness);
        objects.sound(&plan.turn_sound, plan.middle());
    }
    let end = plan.end_at(state.at);
    if let Some(is_open) = end
        && state.end != end
    {
        state.end = end;
        reaches(objects, row, plan, state, is_open);
    } else if plan.is_between(state.at) {
        state.end = None;
    }
}

pub(crate) fn answer(plan: &CrankPlan, state: &CrankState, reading: &str) -> Kept {
    match reading {
        "is_locked" => Kept::Flag(state.locked),
        "is_pulled" => Kept::Flag(state.open),
        "is_open" => Kept::Flag(state.end == Some(true)),
        "is_shut" => Kept::Flag(state.end == Some(false)),
        _ => {
            let percent = plan.share(state) * Fx::from_int(100);
            Kept::Whole((percent + Fx::from_ratio(1, 2)).floor_to_int())
        }
    }
}

pub(crate) fn keep(world: &World, row: &Row, plan: &CrankPlan, done: &mut ObjectProgress) {
    let Some(state) = row.entity.and_then(|it| world.get::<CrankState>(it)) else {
        return;
    };
    let start = plan.at_start(row);
    done.locked = changed(state.locked, &start.locked);
    let place = |it: &CrankState| (it.at, it.open, it.end, it.goal);
    if place(state) != place(&start) {
        done.open = Some(state.open);
        done.end = state.end;
        done.share = share_between(state.at, plan.turns_to);
        done.goal = state.goal.map(|goal| share_between(goal, plan.turns_to));
        done.by.clone_from(&state.by);
    }
}

pub(crate) fn lay(world: &mut World, row: &Row, plan: &CrankPlan, done: &ObjectProgress) {
    let Some(state) = state(world, row) else {
        return;
    };
    state.locked = done.locked.unwrap_or(state.locked);
    if let Some(open) = done.open {
        state.at = plan.turns_to * done.share;
        state.clicked_at = state.at;
        state.open = open;
        state.end = done.end;
        state.goal = done.goal.map(|goal| plan.turns_to * goal);
        state.by.clone_from(&done.by);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle(step: i32, count: i32) -> Vec<Move> {
        (0..count)
            .map(|turn| {
                let axes = Axes::from_degrees(Fx::ZERO, Fx::from_int(turn * step), Fx::ZERO);
                [axes.forward.x, axes.forward.y]
            })
            .collect()
    }

    #[test]
    fn a_hand_that_goes_round_turns_and_one_that_goes_straight_does_not() {
        assert_eq!(way_round(&circle(20, 10)), Fx::ONE);
        assert_eq!(way_round(&circle(-20, 10)), -Fx::ONE);
        assert_eq!(way_round(&circle(20, 3)), Fx::ZERO);
        assert_eq!(way_round(&circle(0, 10)), Fx::ZERO);
    }
}
