use std::collections::BTreeSet;

use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;

use crate::director::{Lesson, Order, Trick, Tricks, near_any, pick, steps};
use crate::grid::{Grid, Tile};
use crate::mover::{approach, distance, footfall};
use crate::place::{Place, advance_through};
use crate::stalker::{Lure, Mode, Report, Senses, StalkerTuning, pick_near, sees, turned};
use crate::tree::{Branch, Mistake, Node, Words};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Burden {
    pub pinned_ticks: u32,
    pub reach_cm: i32,
    pub backs_cm_per_tick: Fx,
}

impl Burden {
    pub const NONE: Burden = Burden {
        pinned_ticks: 0,
        reach_cm: 0,
        backs_cm_per_tick: Fx::ZERO,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HunterTuning {
    pub body: StalkerTuning,
    pub notice_full: u32,
    pub notice_near_cm: i32,
    pub notice_fades: u32,
    pub ear_hunts_cm: i32,
    pub search_spots: u32,
    pub comb_tiles: u32,
    pub listen_ticks: u32,
    pub sweep_spots: u32,
    pub lurk_ticks: u32,
    pub stay_tiles: u32,
    pub stay_ticks: u32,
    pub leave_tiles: u32,
    pub clear_tiles: u32,
    pub burden: Burden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Act {
    #[default]
    Prowl,
    Sweep,
    Lurk,
    Withdraw,
    Leave,
    Answer,
    Comb,
    Track,
    Chase,
    Pinned,
    BackOut,
}

impl Act {
    pub fn name(self) -> &'static str {
        match self {
            Act::Prowl => "prowl",
            Act::Sweep => "sweep",
            Act::Lurk => "lurk",
            Act::Withdraw => "withdraw",
            Act::Leave => "leave",
            Act::Answer => "answer",
            Act::Comb => "comb",
            Act::Track => "track",
            Act::Chase => "chase",
            Act::Pinned => "pinned",
            Act::BackOut => "back_out",
        }
    }

    pub fn mode(self) -> Mode {
        match self {
            Act::Prowl | Act::Sweep | Act::Lurk | Act::Withdraw | Act::Leave => Mode::Patrol,
            Act::Answer => Mode::Investigate,
            Act::Comb | Act::Pinned | Act::BackOut => Mode::Search,
            Act::Track | Act::Chase => Mode::Hunt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Notices,
    HearsItNear,
    OnItsTrail,
    HasHeard,
    CalledOff,
    HasLostIt,
    StayedTooLong,
    Sent,
    LiesInWait,
}

pub const HUNTER_TREE: Node<Fact, Act> = Node::First(&[
    Node::When(Fact::Notices, &Node::Do(Act::Chase)),
    Node::When(Fact::HearsItNear, &Node::Do(Act::Chase)),
    Node::When(Fact::OnItsTrail, &Node::Do(Act::Track)),
    Node::When(Fact::HasHeard, &Node::Do(Act::Answer)),
    Node::When(Fact::StayedTooLong, &Node::Do(Act::Leave)),
    Node::When(Fact::CalledOff, &Node::Do(Act::Withdraw)),
    Node::When(Fact::HasLostIt, &Node::Do(Act::Comb)),
    Node::When(
        Fact::Sent,
        &Node::First(&[
            Node::When(Fact::LiesInWait, &Node::Do(Act::Lurk)),
            Node::Do(Act::Sweep),
        ]),
    ),
    Node::Do(Act::Prowl),
]);

pub const HUNTER_TREE_TEXT: &str = include_str!("hunter.tree");

pub const FACTS_OF_A_TREE: [(&str, Fact); 9] = [
    ("notices", Fact::Notices),
    ("hears_it_near", Fact::HearsItNear),
    ("on_its_trail", Fact::OnItsTrail),
    ("has_heard", Fact::HasHeard),
    ("stayed_too_long", Fact::StayedTooLong),
    ("called_off", Fact::CalledOff),
    ("has_lost_it", Fact::HasLostIt),
    ("sent", Fact::Sent),
    ("lies_in_wait", Fact::LiesInWait),
];

pub const ACTS_OF_A_TREE: [(&str, Act); 9] = [
    ("prowl", Act::Prowl),
    ("sweep", Act::Sweep),
    ("lurk", Act::Lurk),
    ("withdraw", Act::Withdraw),
    ("leave", Act::Leave),
    ("answer", Act::Answer),
    ("comb", Act::Comb),
    ("track", Act::Track),
    ("chase", Act::Chase),
];

pub const WORDS_OF_A_TREE: Words<Fact, Act> = Words {
    facts: &FACTS_OF_A_TREE,
    acts: &ACTS_OF_A_TREE,
};

pub fn read_tree(text: &str) -> Result<Branch<Fact, Act>, Mistake> {
    Branch::read(text, &WORDS_OF_A_TREE)
}

#[derive(Clone, Copy, Debug)]
pub enum Tree<'a> {
    ReadyMade,
    Read(&'a Branch<Fact, Act>),
}

impl Tree<'_> {
    fn choose(self, holds: &impl Fn(Fact) -> bool) -> Act {
        let chosen = match self {
            Tree::ReadyMade => HUNTER_TREE.choose(holds),
            Tree::Read(tree) => tree.choose(holds),
        };
        chosen.unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mind<'a> {
    pub tuning: &'a HunterTuning,
    pub tree: Tree<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct Brief<'a> {
    pub order: Option<Order>,
    pub tricks: Tricks,
    pub clear: &'a [Tile],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hunter {
    pub act: Act,
    pub target: Tile,
    pub facing: Tile,
    pub timer: u32,
    pub stride: Fx,
    pub sees_quarry: bool,
    pub drawn: bool,
    pub notice: u32,
    pub spots: u32,
    pub lost_at: Tile,
    pub post: Tile,
    pub stayed: u32,
    pub leaving: bool,
    pub waits: bool,
    pub sent: Option<Order>,
}

struct Ground<'a, P> {
    place: &'a P,
    grid: &'a Grid,
    here: Tile,
    steps: Box<dyn Fn(Tile) -> Option<u32> + 'a>,
    light: Option<&'a BTreeSet<Tile>>,
    lure: Option<Lure>,
    brief: Brief<'a>,
    clear_tiles: u32,
}

impl<P: Place> Ground<'_, P> {
    fn reaches(&self, tile: Tile) -> bool {
        self.steps_to(tile).is_some()
    }

    fn steps_to(&self, tile: Tile) -> Option<u32> {
        (self.steps)(tile)
    }

    fn dark(&self, tile: Tile) -> bool {
        !self.light.is_some_and(|light| light.contains(&tile))
    }

    fn choices(&self, wanted: impl Fn(Tile) -> bool) -> Vec<Tile> {
        let mut choices = self.place.tiles_reached_from(self.here);
        choices.retain(|tile| *tile != self.here && wanted(*tile));
        choices
    }

    fn is_clear(&self, tile: Tile) -> bool {
        !near_any(tile, self.brief.clear, self.clear_tiles)
    }

    fn hides(&self, tile: Tile) -> bool {
        self.place.is_dead_end(tile)
    }
}

impl Hunter {
    pub fn at(tile: Tile) -> Hunter {
        Hunter {
            act: Act::Prowl,
            target: tile,
            facing: Tile::new(tile.row + 1, tile.column),
            timer: 0,
            stride: Fx::ZERO,
            sees_quarry: false,
            drawn: false,
            notice: 0,
            spots: 0,
            lost_at: tile,
            post: tile,
            stayed: 0,
            leaving: false,
            waits: false,
            sent: None,
        }
    }

    pub fn mode(&self) -> Mode {
        self.act.mode()
    }

    pub fn is_burdened(&self) -> bool {
        matches!(self.act, Act::Pinned | Act::BackOut)
    }

    pub fn pin(&mut self, tuning: &HunterTuning, here: Tile) -> Lesson {
        if self.is_burdened() || tuning.burden.pinned_ticks == 0 {
            return Lesson::default();
        }
        let shaken_at = (self.mode() == Mode::Hunt).then_some(here);
        self.act = Act::Pinned;
        self.timer = tuning.burden.pinned_ticks;
        self.target = here;
        self.sees_quarry = false;
        self.notice = 0;
        self.spots = 0;
        self.leaving = false;
        Lesson {
            shaken_at,
            order_done: false,
        }
    }

    fn bear_the_roof(
        &mut self,
        tuning: &HunterTuning,
        place: &impl Place,
        from: Location,
        senses: Senses,
    ) -> Report {
        let quarry = senses.quarry.at;
        let here = place.tile_of(from);
        let before = self.mode();
        let mut to = from;
        if self.act == Act::Pinned {
            self.timer = self.timer.saturating_sub(1);
            if self.timer == 0 {
                self.act = Act::BackOut;
                self.target = way_out(place, here, quarry);
            }
        } else {
            to = place.step_towards(from, self.target, tuning.burden.backs_cm_per_tick);
            if to == from {
                self.look_about(tuning, here, senses.shunned_light.is_some());
            }
        }
        Report {
            to,
            before,
            after: self.mode(),
            alerted: false,
            footfall: footfall(&mut self.stride, distance(from, to), tuning.body.stride_cm),
            caught: distance(to, quarry) <= Fx::from_int(tuning.burden.reach_cm)
                && place.within_arms(&to, &quarry),
        }
    }

    fn look_about(&mut self, tuning: &HunterTuning, here: Tile, shy: bool) {
        let temper = if shy {
            tuning.body.shy
        } else {
            tuning.body.bold
        };
        self.act = Act::Comb;
        self.lost_at = here;
        self.target = here;
        self.timer = temper.search_ticks;
    }

    pub fn step(
        &mut self,
        tuning: &HunterTuning,
        place: &impl Place,
        from: Location,
        senses: Senses,
        brief: Brief,
        rng: &mut Rng,
    ) -> (Report, Lesson) {
        let tree = Tree::ReadyMade;
        self.step_as(Mind { tuning, tree }, place, from, senses, brief, rng)
    }

    pub fn step_as(
        &mut self,
        mind: Mind,
        place: &impl Place,
        from: Location,
        senses: Senses,
        brief: Brief,
        rng: &mut Rng,
    ) -> (Report, Lesson) {
        let tuning = mind.tuning;
        if self.is_burdened() {
            let report = self.bear_the_roof(tuning, place, from, senses);
            return (report, Lesson::default());
        }
        let body = &tuning.body;
        let quarry = senses.quarry;
        let grid = place.grid();
        let here = place.tile_of(from);
        let there = place.tile_of(quarry.at);
        let lure = senses
            .drone
            .filter(|_| body.drone_picks > 0)
            .map(|at| Lure {
                at,
                picks: body.drone_picks,
            });
        let ground = Ground {
            place,
            grid,
            here,
            steps: Box::new(place.steps_to(here)),
            light: senses.shunned_light,
            lure,
            brief,
            clear_tiles: tuning.clear_tiles,
        };
        let shy = senses.shunned_light.is_some();
        let temper = if shy { body.shy } else { body.bold };
        let before = self.act;
        let mut lesson = Lesson::default();

        let in_sight = sees(place, body, self.facing, from, quarry);
        self.notice = noticed(tuning, self.notice, in_sight, place.away(from, quarry.at));
        let notices = in_sight && self.notice >= tuning.notice_full && ground.reaches(there);
        self.sees_quarry = notices;

        let heard = senses
            .heard
            .filter(|noise| self.heeds(noise.loudness >= body.loud, shy, brief.order))
            .map(|noise| (place.tile_of(noise.at), noise.at))
            .filter(|(tile, _)| ground.reaches(*tile));
        let hears_it_near =
            heard.is_some_and(|(_, at)| place.away(from, at) < Fx::from_int(tuning.ear_hunts_cm));
        let heard = heard.map(|(tile, _)| tile);
        self.count_the_stay(tuning, here, place.tiles_apart(here, self.post), notices);
        self.take_the_order(brief, rng);

        let answered = heard.is_some() && !notices;
        if notices {
            self.target = there;
            self.leaving = false;
        } else if let Some(tile) = heard {
            self.target = tile;
        }
        let walks_on = self.target != here && ground.reaches(self.target);
        let mode = before.mode();
        let holds = |fact: Fact| match fact {
            Fact::Notices => notices,
            Fact::HearsItNear => hears_it_near,
            Fact::OnItsTrail => mode == Mode::Hunt && walks_on,
            Fact::HasHeard => answered || before == Act::Answer && walks_on,
            Fact::StayedTooLong => self.leaving,
            Fact::CalledOff => matches!(brief.order, Some(Order::Withdraw(_))),
            Fact::HasLostIt => {
                matches!(mode, Mode::Hunt | Mode::Investigate)
                    || before == Act::Comb && (self.timer > 0 || self.spots > 0 || walks_on)
            }
            Fact::Sent => matches!(brief.order, Some(Order::Sweep(_))),
            Fact::LiesInWait => self.waits,
        };
        let act = mind.tree.choose(&holds);
        if before.mode() == Mode::Hunt && act.mode() != Mode::Hunt {
            lesson.shaken_at = Some(here);
        }
        if act != before {
            self.begin(tuning, act, before, &ground, rng);
        } else if self.timer == 0 && !walks_on {
            lesson.order_done = self.carry_on(tuning, act, &ground, rng);
        }

        let stands = self.timer > 0;
        let kept_out = shy && self.act == Act::Prowl && !self.drawn;
        if kept_out && !ground.dark(here) && !stands {
            self.target = home(&ground, rng);
            self.drawn = true;
        }
        let kept_out = kept_out && !self.drawn;
        if kept_out && !stands && !within_the_dark(&ground, self.target) {
            self.target = skulk(&ground, rng);
        }
        let stares = in_sight && !notices && self.act.mode() != Mode::Hunt;
        let speed = match self.act {
            _ if stands || stares => Fx::ZERO,
            Act::Chase | Act::Track => body.hunt_cm_per_tick,
            Act::Answer | Act::Comb => body.investigate_cm_per_tick,
            _ => temper.patrol_cm_per_tick,
        };
        let knows = notices || answered && self.target == there;
        let to = if speed == Fx::ZERO {
            from
        } else if knows && place.within_reach(from, quarry.at) {
            approach(from, quarry.at, speed)
        } else if kept_out {
            advance_through(grid, from, self.target, speed, |tile| ground.dark(tile))
        } else {
            place.step_towards(from, self.target, speed)
        };
        if to != from {
            self.facing = place.ahead(from, to);
        }
        if stands && !stares {
            self.timer -= 1;
            if self.timer.is_multiple_of(body.turn_ticks) && self.act != Act::Lurk {
                self.facing = turned(grid.tile_at(from.x, from.y), self.facing);
            }
        }
        let report = Report {
            to,
            before: before.mode(),
            after: self.act.mode(),
            alerted: before != Act::Chase && self.act == Act::Chase && before != Act::Track,
            footfall: footfall(&mut self.stride, distance(from, to), body.stride_cm),
            caught: distance(to, quarry.at) <= Fx::from_int(body.catch_cm)
                && place.within_arms(&to, &quarry.at),
        };
        (report, lesson)
    }

    fn heeds(&self, loud: bool, shy: bool, order: Option<Order>) -> bool {
        let called_off = matches!(order, Some(Order::Withdraw(_)));
        loud || self.act.mode() == Mode::Hunt || !shy && !called_off
    }

    fn count_the_stay(&mut self, tuning: &HunterTuning, here: Tile, strayed: u32, notices: bool) {
        if strayed > tuning.stay_tiles || notices {
            self.post = here;
            self.stayed = 0;
        } else {
            self.stayed += 1;
        }
        if self.stayed >= tuning.stay_ticks {
            self.leaving = true;
        }
    }

    fn take_the_order(&mut self, brief: Brief, rng: &mut Rng) {
        if self.sent == brief.order {
            return;
        }
        self.sent = brief.order;
        self.waits = matches!(brief.order, Some(Order::Sweep(_)))
            && brief.tricks.has(Trick::Lurk)
            && rng.below(2) == 0;
    }

    fn begin(
        &mut self,
        tuning: &HunterTuning,
        act: Act,
        before: Act,
        ground: &Ground<impl Place>,
        rng: &mut Rng,
    ) {
        let shy = ground.light.is_some();
        let temper = if shy {
            tuning.body.shy
        } else {
            tuning.body.bold
        };
        self.act = act;
        self.timer = 0;
        self.drawn = shy;
        match act {
            Act::Chase | Act::Track | Act::Answer | Act::Pinned | Act::BackOut => self.spots = 0,
            Act::Comb => {
                self.lost_at = ground.here;
                self.target = ground.here;
                self.timer = temper.search_ticks;
                let combs = before.mode() == Mode::Hunt && ground.brief.tricks.has(Trick::Comb);
                self.spots = if combs { tuning.search_spots + 1 } else { 0 };
            }
            Act::Sweep => {
                self.spots = tuning.sweep_spots;
                self.target = self.spot_in_the_area(ground, rng);
            }
            Act::Lurk => {
                self.spots = 1;
                self.target = self.hiding_place(ground, rng);
            }
            Act::Withdraw => {
                self.target = match ground.brief.order {
                    Some(Order::Withdraw(tile)) if ground.reaches(tile) => tile,
                    _ => home(ground, rng),
                };
            }
            Act::Leave => self.target = far_from_the_post(tuning, ground, rng),
            Act::Prowl if shy && !ground.dark(ground.here) => {
                self.target = home(ground, rng);
            }
            Act::Prowl => self.target = next_prowl(ground, shy, rng),
        }
    }

    fn carry_on(
        &mut self,
        tuning: &HunterTuning,
        act: Act,
        ground: &Ground<impl Place>,
        rng: &mut Rng,
    ) -> bool {
        let shy = ground.light.is_some();
        let temper = if shy {
            tuning.body.shy
        } else {
            tuning.body.bold
        };
        let arrived = ground.here == self.target;
        match act {
            Act::Chase | Act::Track | Act::Answer | Act::Pinned | Act::BackOut => {}
            Act::Comb => {
                let begins = ground.here == self.lost_at;
                self.timer = if begins { 0 } else { tuning.listen_ticks };
                self.spots = self.spots.saturating_sub(1);
                if self.spots > 0 {
                    self.target = combed(tuning, ground, self.lost_at, rng);
                }
            }
            Act::Sweep | Act::Lurk if self.spots == 0 => return true,
            Act::Sweep => {
                self.spots -= 1;
                self.timer = tuning.listen_ticks;
                if self.spots > 0 {
                    self.target = self.spot_in_the_area(ground, rng);
                }
            }
            Act::Lurk => {
                self.spots = 0;
                self.timer = tuning.lurk_ticks;
            }
            Act::Withdraw => {
                self.timer = tuning.listen_ticks;
                if !arrived
                    || matches!(ground.brief.order, Some(Order::Withdraw(to)) if to != self.target)
                {
                    self.target = home(ground, rng);
                }
            }
            Act::Leave => {
                self.leaving = false;
                self.stayed = 0;
                self.post = ground.here;
            }
            Act::Prowl => {
                self.drawn = false;
                self.timer = if arrived { temper.wait_ticks } else { 0 };
                self.target = next_prowl(ground, shy, rng);
            }
        }
        false
    }

    fn spot_in_the_area(&self, ground: &Ground<impl Place>, rng: &mut Rng) -> Tile {
        let Some(Order::Sweep(area)) = self.sent else {
            return ground.here;
        };
        let inside = |tile: Tile| steps(tile, area.centre) <= area.tiles && ground.is_clear(tile);
        let dark = ground.choices(|tile| inside(tile) && ground.dark(tile));
        pick(&dark, rng)
            .or_else(|| pick(&ground.choices(inside), rng))
            .unwrap_or(ground.here)
    }

    fn hiding_place(&self, ground: &Ground<impl Place>, rng: &mut Rng) -> Tile {
        let Some(Order::Sweep(area)) = self.sent else {
            return ground.here;
        };
        let beside = |tile: Tile| {
            let near = steps(tile, area.centre) <= area.tiles * 2;
            near && ground.dark(tile) && ground.is_clear(tile)
        };
        pick(&ground.choices(|t| beside(t) && ground.hides(t)), rng)
            .or_else(|| pick(&ground.choices(beside), rng))
            .unwrap_or(ground.here)
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.act.name().as_bytes());
        for tile in [self.target, self.facing, self.lost_at, self.post] {
            tile.hash_into(hasher);
        }
        for count in [self.timer, self.notice, self.spots, self.stayed] {
            hasher.write_u32(count);
        }
        self.stride.hash_into(hasher);
        for flag in [self.sees_quarry, self.drawn, self.leaving, self.waits] {
            hasher.write_bool(flag);
        }
        hasher.write_len_prefixed(self.sent.map_or("none", Order::name).as_bytes());
    }
}

fn way_out(place: &impl Place, here: Tile, quarry: Location) -> Tile {
    here.neighbours()
        .into_iter()
        .filter(|tile| !place.grid().blocks_walking(*tile))
        .max_by_key(|tile| (distance(place.centre(*tile), quarry), *tile))
        .unwrap_or(here)
}

fn noticed(tuning: &HunterTuning, notice: u32, seen: bool, away: Fx) -> u32 {
    if !seen {
        return notice.saturating_sub(tuning.notice_fades);
    }
    if away <= Fx::from_int(tuning.notice_near_cm) {
        return tuning.notice_full;
    }
    (notice + 1).min(tuning.notice_full)
}

fn within_the_dark(ground: &Ground<impl Place>, target: Tile) -> bool {
    let through = ground
        .grid
        .walking_distances_through(ground.here, |tile| ground.dark(tile));
    ground.grid.distance_in(&through, target).is_some()
}

fn skulk(ground: &Ground<impl Place>, rng: &mut Rng) -> Tile {
    let through = ground
        .grid
        .walking_distances_through(ground.here, |tile| ground.dark(tile));
    let near = |tile: Tile| ground.grid.distance_in(&through, tile).is_some();
    let ends = ground.choices(|tile| near(tile) && ground.hides(tile));
    pick_near(ground.grid, &ends, ground.lure, rng)
        .or_else(|| pick_near(ground.grid, &ground.choices(near), ground.lure, rng))
        .unwrap_or(ground.here)
}

fn home(ground: &Ground<impl Place>, rng: &mut Rng) -> Tile {
    let ends = ground.choices(|tile| ground.dark(tile) && ground.hides(tile));
    pick_near(ground.grid, &ends, ground.lure, rng).unwrap_or_else(|| skulk(ground, rng))
}

fn next_prowl(ground: &Ground<impl Place>, shy: bool, rng: &mut Rng) -> Tile {
    if shy {
        return skulk(ground, rng);
    }
    pick_near(ground.grid, &ground.choices(|_| true), ground.lure, rng).unwrap_or(ground.here)
}

fn combed(
    tuning: &HunterTuning,
    ground: &Ground<impl Place>,
    lost_at: Tile,
    rng: &mut Rng,
) -> Tile {
    let near = |tile: Tile| ground.place.tiles_apart(tile, lost_at) <= tuning.comb_tiles;
    pick(&ground.choices(|t| near(t) && ground.hides(t)), rng)
        .filter(|_| rng.below(3) > 0)
        .or_else(|| pick(&ground.choices(near), rng))
        .unwrap_or(ground.here)
}

fn far_from_the_post(tuning: &HunterTuning, ground: &Ground<impl Place>, rng: &mut Rng) -> Tile {
    let far = ground.choices(|tile| {
        ground
            .steps_to(tile)
            .is_some_and(|tiles| tiles >= tuning.leave_tiles)
    });
    pick(&far, rng)
        .or_else(|| {
            ground
                .choices(|_| true)
                .into_iter()
                .max_by_key(|tile| ground.steps_to(*tile))
        })
        .unwrap_or(ground.here)
}
