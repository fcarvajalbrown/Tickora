use tickora_core::ecs::{Component, Entity, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{self, Hearing, Location};
use tickora_core::rng::Rng;
use tickora_play::mover::distance;
use tickora_play::{
    Act, Brief, Burden, Heard, Hunter, HunterTuning, Mode, Quarry, Senses, StalkerTuning, Temper,
    Tile, Tricks,
};

use super::component::Sleep;
use super::{Dream, place};
use crate::component::{Outcome, Player};
use crate::sim::{place as stand, put};
use crate::sounds;

pub const PROWL_CM_PER_TICK: Fx = Fx::from_int(3);
pub const ANSWER_CM_PER_TICK: Fx = Fx::from_raw(11 << 31);
pub const HUNT_CM_PER_TICK: Fx = Fx::from_int(8);
pub const HEARING_CM: i32 = 3_000;
pub const HUNTS_WITHIN_CM: i32 = 900;
pub const CATCH_CM: i32 = 140;
pub const REARS_TICKS: u32 = 45;
pub const LISTENS_TICKS: u32 = 240;
pub const WALK_CYCLE_CM: i32 = 180;
pub const HUNT_CYCLE_CM: i32 = 320;
const COUNTED_TICKS: u32 = 100_000;
const WALK_LANDS: [Fx; 4] = [
    Fx::ZERO,
    Fx::from_raw(1 << 30),
    Fx::from_raw(9 << 28),
    Fx::from_raw(3 << 30),
];
const HUNT_LANDS: [Fx; 4] = [
    Fx::ZERO,
    Fx::from_raw(9 << 26),
    Fx::from_raw(19 << 26),
    Fx::from_raw(7 << 28),
];

pub const TUNING: HunterTuning = HunterTuning {
    body: StalkerTuning {
        shy: TEMPER,
        bold: TEMPER,
        investigate_cm_per_tick: ANSWER_CM_PER_TICK,
        hunt_cm_per_tick: HUNT_CM_PER_TICK,
        stride_cm: WALK_CYCLE_CM,
        catch_cm: CATCH_CM,
        sight_lit_cm: 0,
        sight_dark_cm: 0,
        sight_cosine_squared: (1, 1),
        loud: Fx::ONE,
        turn_ticks: 60,
        prowl_picks: 2,
        drone_picks: 3,
    },
    notice_full: u32::MAX,
    notice_near_cm: 0,
    notice_fades: 1,
    ear_hunts_cm: HUNTS_WITHIN_CM,
    search_spots: 0,
    comb_tiles: 0,
    listen_ticks: LISTENS_TICKS,
    sweep_spots: 0,
    lurk_ticks: 0,
    stay_tiles: 3,
    stay_ticks: 1_200,
    leave_tiles: 12,
    clear_tiles: 0,
    burden: Burden::NONE,
};
const TEMPER: Temper = Temper {
    patrol_cm_per_tick: PROWL_CM_PER_TICK,
    wait_ticks: 90,
    search_ticks: LISTENS_TICKS,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    #[default]
    Asleep,
    Awake,
    Fallen,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Asleep => "asleep",
            Stage::Awake => "awake",
            Stage::Fallen => "fallen",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Mare {
    pub stage: Stage,
    pub hunter: Hunter,
    pub gait: Fx,
    pub rears: u32,
    pub since: u32,
}

impl Mare {
    fn at(tile: Tile) -> Mare {
        Mare {
            stage: Stage::Asleep,
            hunter: Hunter::at(tile),
            gait: Fx::ZERO,
            rears: 0,
            since: 0,
        }
    }

    pub fn hunts(&self) -> bool {
        self.stage == Stage::Awake && self.hunter.mode() == Mode::Hunt
    }

    pub fn listens(&self) -> bool {
        self.stage == Stage::Awake && self.rears == 0 && self.hunter.timer > 0
    }

    fn steps(&mut self, moved: Fx) -> impl Iterator<Item = usize> + use<> {
        let (cycle, lands) = if self.hunts() {
            (HUNT_CYCLE_CM, HUNT_LANDS)
        } else {
            (WALK_CYCLE_CM, WALK_LANDS)
        };
        hooves_down(&mut self.gait, moved, cycle, lands)
    }
}

fn hooves_down(
    gait: &mut Fx,
    moved: Fx,
    cycle: i32,
    lands: [Fx; 4],
) -> impl Iterator<Item = usize> + use<> {
    let before = *gait;
    let after = before + moved / Fx::from_int(cycle);
    *gait = if after >= Fx::ONE {
        after - Fx::ONE
    } else {
        after
    };
    (0..lands.len()).filter(move |hoof| {
        [lands[*hoof], lands[*hoof] + Fx::ONE]
            .into_iter()
            .any(|lands| before < lands && lands <= after)
    })
}

pub(crate) fn walks(gait: &mut Fx, moved: Fx) -> usize {
    hooves_down(gait, moved, WALK_CYCLE_CM, WALK_LANDS).count()
}

impl Component for Mare {
    const NAME: &'static str = "mare";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.stage.name().as_bytes());
        self.hunter.hash_into(hasher);
        self.gait.hash_into(hasher);
        hasher.write_u32(self.rears);
        hasher.write_u32(self.since);
    }

    fn fields(&self) -> Fields {
        let text = |name: &str| FieldValue::Text(name.to_string());
        vec![
            ("stage", text(self.stage.name())),
            ("act", text(self.hunter.act.name())),
            (
                "target_row",
                FieldValue::Int(i64::from(self.hunter.target.row)),
            ),
            (
                "target_column",
                FieldValue::Int(i64::from(self.hunter.target.column)),
            ),
            ("timer", FieldValue::Int(i64::from(self.hunter.timer))),
            ("rears", FieldValue::Int(i64::from(self.rears))),
            ("since", FieldValue::Int(i64::from(self.since))),
        ]
    }
}

impl Dream {
    pub(super) fn bring_the_mare(&mut self) {
        let lair = self.place.lair();
        let entity = stand(&mut self.world, self.place.grid.centre(lair));
        put(&mut self.world, entity, Mare::at(lair));
        let ears = Hearing {
            range: Fx::from_int(HEARING_CM),
        };
        put(&mut self.world, entity, ears);
        self.mare = Some(entity);
    }

    pub fn mare(&self) -> Option<&Mare> {
        self.mare.map(|entity| self.get(entity))
    }

    pub fn mare_location(&self) -> Option<Location> {
        self.mare.map(|entity| self.location(entity))
    }

    pub fn mare_tile(&self) -> Option<Tile> {
        let at = self.mare_location()?;
        Some(self.place.grid.tile_at(at.x, at.y))
    }

    pub fn mare_entity(&self) -> Option<Entity> {
        self.mare
    }

    pub fn with_the_mare_at(mut self, tile: Tile, facing: Tile, act: Act) -> Self {
        let Some(entity) = self.mare else {
            return self;
        };
        *self.edit(entity) = super::grounded(&self.place.grid, self.place.grid.centre(tile));
        let mare: &mut Mare = self.edit(entity);
        mare.stage = Stage::Awake;
        mare.hunter = Hunter::at(tile);
        mare.hunter.facing = facing;
        mare.hunter.act = act;
        self.edit::<Sleep>(self.sleep).woken = true;
        self
    }

    pub(super) fn work_the_mare(&mut self, tick: u64, rng: &mut Rng) {
        noise::hear(&mut self.world, tick);
        let Some(entity) = self.mare else {
            return;
        };
        let mut mare: Mare = *self.get(entity);
        if mare.stage == Stage::Fallen || !self.sleep().woken {
            return;
        }
        if mare.stage == Stage::Asleep {
            mare.stage = Stage::Awake;
            mare.hunter.act = Act::Answer;
            mare.hunter.target = self.place.ledge();
            self.start_loop(entity, sounds::MARE_BREATH_LOOP);
        }
        if mare.rears > 0 {
            mare.rears -= 1;
        } else {
            self.lead_the_mare(entity, &mut mare, tick, rng);
        }
        *self.edit(entity) = mare;
        let (at, quarry) = (self.location(entity), self.location(self.player));
        if distance(at, quarry) <= Fx::from_int(CATCH_CM) {
            self.edit::<Player>(self.player).outcome = Outcome::Caught;
            self.play(sounds::CAUGHT, quarry);
        }
    }

    fn lead_the_mare(&mut self, entity: Entity, mare: &mut Mare, tick: u64, rng: &mut Rng) {
        let from = self.location(entity);
        let senses = Senses {
            quarry: Quarry {
                at: self.location(self.player),
                lit: false,
            },
            heard: Heard::this_tick(&self.world, entity, tick, self.player),
            shunned_light: None,
            drone: Some(self.crank_station().at),
        };
        let brief = Brief {
            order: None,
            tricks: Tricks::NONE,
            clear: &[],
        };
        let stood = mare.hunter.timer > 0;
        let (report, _) = mare
            .hunter
            .step(&TUNING, &self.place.grid, from, senses, brief, rng);
        let to = super::grounded(&self.place.grid, report.to);
        *self.edit(entity) = to;
        if report.alerted {
            mare.rears = REARS_TICKS;
            self.play(sounds::MARE_SCREAM, to);
        } else if !stood && mare.listens() {
            self.play(sounds::MARE_SNORT, to);
        }
        let on_props = self
            .place
            .grid
            .has_mark(self.place.grid.tile_at(to.x, to.y), place::GANGWAY);
        for hoof in mare.steps(distance(from, report.to)) {
            self.play(sounds::MARE_STEP, to);
            if on_props && hoof % 2 == 0 {
                self.play(sounds::GANGWAY_GROAN, to);
            }
        }
    }

    pub(super) fn drop_the_mare(&mut self) {
        let Some(entity) = self.mare else {
            return;
        };
        let at = self.location(entity);
        let stands = self.get::<Mare>(entity).stage != Stage::Fallen;
        if stands && self.is_void(self.place.grid.tile_at(at.x, at.y)) {
            let mare: &mut Mare = self.edit(entity);
            mare.stage = Stage::Fallen;
            mare.since = 0;
            self.edit::<Sleep>(self.sleep).beast_fell = true;
            self.stop_loop(entity);
            self.play(sounds::MARE_FALLS, at);
        }
    }

    pub(super) fn count_her_fall(&mut self) {
        let Some(entity) = self.mare else {
            return;
        };
        let mare: &mut Mare = self.edit(entity);
        if mare.stage == Stage::Fallen {
            mare.since = (mare.since + 1).min(COUNTED_TICKS);
        }
    }
}
