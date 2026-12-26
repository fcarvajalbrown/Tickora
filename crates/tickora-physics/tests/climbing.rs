mod common;

use common::walking::*;
use common::*;
use tickora_core::ecs::Component;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::turn::Axes;
use tickora_physics::{
    BodySetup, Channel, CharacterInput, Climb, ClimbArea, ClimbStep, ClimbTuning, ClimbWay,
    Climbing, LevelPart, Placed, QueryParams, Size, Surroundings,
};

const HASH_AFTER_THE_LADDER: u64 = 17_339_913_939_882_661_984;

fn ladder(height: i32) -> ClimbArea {
    ClimbArea {
        way: ClimbWay::Ladder,
        foot: at(100, 0, 0),
        yaw: Fx::ZERO,
        half_width: cm(30),
        height: cm(height),
    }
}

fn shelf(height: i32) -> Vec<LevelPart> {
    vec![
        slab("ground", at(-1_000, -500, -20), at(1_000, 500, 0)),
        slab("shelf", at(100, -200, 0), at(600, 200, height)),
    ]
}

struct Climber {
    walker: Walker,
    climbing: ClimbTuning,
    climb: Option<Climb>,
}

impl Climber {
    fn new(parts: &[LevelPart], feet: Location) -> Climber {
        let mut walker = Walker::new(standing_on(parts), feet);
        walker.go(REST, 2);
        Climber {
            walker,
            climbing: ClimbTuning::default(),
            climb: None,
        }
    }

    fn sees(&self, area: &ClimbArea, pitch: i32, yaw: i32) -> bool {
        let gaze = Axes::from_degrees(cm(pitch), cm(yaw), Fx::ZERO).forward;
        let eye = self.walker.movement.eye(self.walker.feet);
        let params = QueryParams::on(Channel::Sight);
        let world = &self.walker.world;
        let seen = world.climb_in_sight(&[*area], eye, gaze, &self.climbing, &params);
        seen.is_some()
    }

    fn take(&mut self, area: &ClimbArea) -> bool {
        let around = Surroundings {
            world: &self.walker.world,
            body: &self.walker.tuning,
            climbing: &self.climbing,
            params: QueryParams::on(Channel::Characters),
        };
        let (movement, feet) = (&mut self.walker.movement, self.walker.feet);
        self.climb = Climb::begin(&around, area, movement, feet);
        self.climb.is_some()
    }

    fn step(&mut self, input: CharacterInput) -> ClimbStep {
        let Some(climb) = &mut self.climb else {
            self.walker.step(input);
            return ClimbStep::default();
        };
        let around = Surroundings {
            world: &self.walker.world,
            body: &self.walker.tuning,
            climbing: &self.climbing,
            params: QueryParams::on(Channel::Characters),
        };
        let (movement, feet) = (&mut self.walker.movement, &mut self.walker.feet);
        let step = climb.step(&around, movement, feet, &input);
        if step.ended {
            self.climb = None;
        }
        step
    }

    fn until_it_ends(&mut self, input: CharacterInput) -> u32 {
        let ticks = (1..=600).find(|_| self.step(input).ended);
        ticks.unwrap_or_else(|| panic!("still at {:?}", self.walker.place()))
    }

    fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        Climbing(self.climb).hash_into(&mut hasher);
        self.walker.movement.hash_into(&mut hasher);
        Component::hash_into(&self.walker.feet, &mut hasher);
        hasher.finish()
    }
}

#[test]
fn he_climbs_a_ladder_and_steps_off_at_the_top() {
    let mut climber = Climber::new(&shelf(300), at(20, 5, 0));
    let area = ladder(300);
    assert!(climber.sees(&area, 0, 0));
    assert!(!climber.sees(&area, 0, 90) && !climber.sees(&area, 0, 180));
    assert!(climber.take(&area));
    let mut rungs = 0;
    for _ in 0..30 {
        assert!(!climber.climb.unwrap().is_on_the_ladder());
        climber.step(REST);
    }
    assert!(climber.climb.unwrap().is_on_the_ladder());
    let [x, y, z] = climber.walker.place();
    assert!((x - 58.0).abs() < 0.1 && y.abs() < 0.1 && (z - 10.0).abs() < 0.1);
    for _ in 0..60 {
        rungs += u32::from(climber.step(EAST).at_a_rung);
    }
    let up = climber.walker.place()[2];
    assert!((up - 120.0).abs() < 0.5 && rungs == 3, "{up} {rungs}");
    for _ in 0..60 {
        climber.step(REST);
    }
    assert_eq!(climber.walker.place()[2], up);
    climber.until_it_ends(EAST);
    for _ in 0..30 {
        climber.step(REST);
    }
    let [x, _, z] = climber.walker.place();
    assert!(climber.walker.movement.on_ground());
    assert!(x > 95.0 && (z - 300.0).abs() < 0.05, "{x} {z}");
}

#[test]
fn he_takes_a_ladder_from_above_and_climbs_down_to_the_floor() {
    let mut climber = Climber::new(&shelf(300), at(160, 0, 300));
    let area = ladder(300);
    assert!(climber.sees(&area, -71, 180));
    assert!(!climber.sees(&area, -10, 180));
    assert!(climber.take(&area));
    for tick in 0..72 {
        assert!(!climber.climb.unwrap().is_on_the_ladder(), "{tick}");
        climber.step(REST);
    }
    assert!(climber.climb.unwrap().is_on_the_ladder());
    assert!((climber.walker.place()[2] - 148.0).abs() < 0.1);
    climber.until_it_ends(BACK);
    for _ in 0..30 {
        climber.step(REST);
    }
    let [x, _, z] = climber.walker.place();
    assert!(climber.walker.movement.on_ground());
    assert!((x - 58.0).abs() < 1.0 && z.abs() < 0.05, "{x} {z}");
}

#[test]
fn something_over_the_ladder_stops_him_halfway() {
    let mut climber = Climber::new(&shelf(400), at(40, 0, 0));
    let board = BodySetup::fixed(vec![Placed::from(block(30, 30, 10))]);
    put(&mut climber.walker.world, 9, board, at(60, 0, 270));
    assert!(climber.take(&ladder(400)));
    let mut was_blocked = false;
    for _ in 0..240 {
        let step = climber.step(EAST);
        was_blocked |= step.blocked;
        assert!(!step.ended);
    }
    let z = climber.walker.place()[2];
    assert!(was_blocked && (60.0..72.0).contains(&z), "{z}");
    climber.until_it_ends(BACK);
}

#[test]
fn what_stands_in_the_way_makes_him_let_go() {
    let mut climber = Climber::new(&shelf(300), at(160, 0, 300));
    let board = BodySetup::fixed(vec![Placed::from(block(30, 100, 10))]);
    put(&mut climber.walker.world, 9, board, at(40, 0, 400));
    assert!(climber.take(&ladder(300)));
    let ticks = climber.until_it_ends(REST);
    assert!(ticks < 72);
    for _ in 0..60 {
        climber.step(REST);
    }
    assert!(climber.walker.movement.on_ground());
}

#[test]
fn he_falls_when_he_lets_go_and_jumps_off_when_he_jumps() {
    let on_it = || {
        let mut climber = Climber::new(&shelf(400), at(40, 0, 0));
        assert!(climber.take(&ladder(400)));
        for _ in 0..150 {
            climber.step(EAST);
        }
        assert!(climber.walker.place()[2] > 200.0);
        climber
    };
    let mut climber = on_it();
    climber.climb = None;
    let landed = (0..120).find_map(|_| climber.walker.step(REST).landed_at);
    assert!(landed.unwrap() > cm(500), "{landed:?}");
    let mut climber = on_it();
    let from = climber.walker.place()[2];
    let jump = CharacterInput {
        jumping: true,
        ..REST
    };
    assert!(climber.step(jump).ended);
    climber.walker.go(REST, 10);
    assert!(climber.walker.place()[2] > from + 20.0);
}

#[test]
fn a_marked_ledge_carries_him_up_and_he_crouches_under_a_low_roof() {
    let area = ClimbArea {
        way: ClimbWay::Ledge {
            onto: at(140, 0, 150),
        },
        ..ladder(150)
    };
    let mut climber = Climber::new(&shelf(150), at(40, 0, 0));
    assert!(climber.take(&area));
    assert_eq!(climber.until_it_ends(REST), 60);
    assert_eq!(climber.walker.feet, at(140, 0, 150));
    climber.step(REST);
    assert!(climber.walker.movement.on_ground());
    assert!(!climber.take(&area));

    let mut parts = shelf(150);
    parts.push(slab("roof", at(100, -200, 290), at(600, 200, 310)));
    let mut climber = Climber::new(&parts, at(40, 0, 0));
    assert!(climber.take(&area));
    climber.until_it_ends(REST);
    for _ in 0..30 {
        climber.step(REST);
    }
    assert_eq!(climber.walker.movement.size, Size::Crouching);
    let [x, _, z] = climber.walker.place();
    assert!((x - 140.0).abs() < 0.1 && (z - 150.0).abs() < 0.05);
}

#[test]
fn the_view_turns_to_the_ladder_and_then_only_so_far_aside() {
    let mut climber = Climber::new(&shelf(300), at(40, 0, 0));
    assert!(climber.take(&ladder(300)));
    let (mut yaw, mut pitch) = (cm(300), cm(20));
    for _ in 0..30 {
        (yaw, pitch) = climber.climb.unwrap().view(yaw, pitch);
        climber.step(REST);
    }
    let off = (yaw - cm(360)).to_f64().abs();
    assert!(off < 0.01 && pitch.to_f64().abs() < 0.01, "{off} {pitch:?}");
    let climb = climber.climb.unwrap();
    assert_eq!(climb.view(cm(150), cm(-70)), (cm(120), cm(-60)));
    assert_eq!(climb.view(cm(-90), cm(30)), (cm(-90), cm(30)));
}

#[test]
fn every_stage_of_a_climb_has_its_own_hash_and_it_is_the_same_everywhere() {
    let mut climber = Climber::new(&shelf(300), at(20, 5, 0));
    let mut all = vec![climber.hash()];
    assert!(climber.take(&ladder(300)));
    all.push(climber.hash());
    for _ in 0..45 {
        climber.step(EAST);
        all.push(climber.hash());
    }
    let count = all.len();
    let last = climber.hash();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), count);
    assert_eq!(last, HASH_AFTER_THE_LADDER);
}
