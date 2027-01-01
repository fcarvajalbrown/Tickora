use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    Axes, Channel, CharacterInput, CharacterMovement, CharacterStep, CharacterTuning, Climb,
    ClimbArea, ClimbTuning, ClimbWay, Climbing, PhysicsWorld, QueryParams, Surroundings,
};
use tickora_play::{Mover, MoverTuning, Prompt};
use tickora_script::{Kept, Thing};

use crate::events::hash_text;
use crate::hand::Offer;
use crate::plan::{Body, Row};
use crate::stages::Objects;
use crate::volume::Volume;
use crate::water::InWater;

const THICKNESS: Fx = Fx::from_int(10);
const HIS_WEIGHT: Fx = Fx::from_int(80);
const CLIMBS: &str = "climbs";
const PUSHES_THINGS: &str = "pushes_things";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Climbed {
    id: String,
    climb: Climb,
}

impl Climbed {
    pub fn new(id: &str, climb: Climb) -> Climbed {
        Climbed {
            id: id.to_string(),
            climb,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ClimbPlan {
    area: ClimbArea,
    loudness: Fx,
    hold_sound: String,
    rung_sound: String,
}

impl ClimbPlan {
    fn new(row: &Row, way: ClimbWay) -> ClimbPlan {
        ClimbPlan {
            area: ClimbArea {
                way,
                foot: row.at,
                yaw: row.turn[1],
                half_width: row.number("width").to_fx() / Fx::from_int(2),
                height: row.number("height").to_fx(),
            },
            loudness: row.share("loudness"),
            hold_sound: row.text("sound"),
            rung_sound: row.text("rung_sound"),
        }
    }

    pub fn ladder(row: &Row) -> ClimbPlan {
        ClimbPlan::new(row, ClimbWay::Ladder)
    }

    pub fn ledge(row: &Row) -> ClimbPlan {
        let ahead = Axes::from_degrees(Fx::ZERO, row.turn[1], Fx::ZERO).forward;
        let deep = row.number("depth").to_fx();
        let onto = Location::new(
            row.at.x + ahead.x * deep,
            row.at.y + ahead.y * deep,
            row.at.z + row.number("height").to_fx(),
        );
        ClimbPlan::new(row, ClimbWay::Ledge { onto })
    }

    fn is_ladder(&self) -> bool {
        self.area.way == ClimbWay::Ladder
    }
}

pub(crate) fn offer(plan: &ClimbPlan) -> Option<Offer> {
    let area = &plan.area;
    let half = Location::new(
        THICKNESS,
        area.half_width,
        (area.height + THICKNESS) / Fx::from_int(2),
    );
    let foot = area.foot;
    let middle = Location::new(foot.x, foot.y, foot.z + half.z);
    let axes = Axes::from_degrees(Fx::ZERO, area.yaw, Fx::ZERO);
    Some(Offer {
        prompt: Prompt::offer("climb"),
        volumes: vec![Volume::around(middle, axes, half)],
    })
}

impl Objects {
    pub fn is_climbing(&self) -> bool {
        self.climbed().is_some()
    }

    pub fn climbs(&self) -> Option<&str> {
        self.climbed().map(|it| it.id.as_str())
    }

    pub fn turn_to_what_he_climbs(&self, tuning: &MoverTuning, mover: &mut Mover) {
        let Some(climbed) = self.climbed() else {
            return;
        };
        let [yaw, pitch] = [mover.yaw, mover.pitch].map(|turn| Fx::from_ratio(turn.into(), 100));
        let (to_yaw, to_pitch) = climbed.climb.view(yaw, pitch);
        let hundredths = |turn: Fx| (turn * Fx::from_int(100)).floor_to_int() as i32;
        mover.turn(
            tuning,
            hundredths(to_yaw - yaw),
            hundredths(to_pitch - pitch),
        );
    }

    pub fn his_body(&self, body: CharacterTuning) -> CharacterTuning {
        let pushes = self.plan().setting(&Thing::Level, PUSHES_THINGS);
        if pushes == Ok(Kept::Flag(true)) {
            body.among_loose_things()
        } else if self.has_lifts() || self.has_carts() {
            CharacterTuning {
                rides: true,
                ..body
            }
        } else {
            body
        }
    }

    pub fn climb_or_let_go(
        &mut self,
        (world, physics): (&mut World, &mut PhysicsWorld),
        looked_at: Option<&str>,
        body: &CharacterTuning,
        movement: &mut CharacterMovement,
        feet: Location,
    ) -> bool {
        if self.is_climbing() {
            self.let_go_of_the_climb();
            return true;
        }
        looked_at.is_some_and(|id| self.begin_climb((world, physics), id, body, movement, feet))
    }

    pub fn move_the_player(
        &mut self,
        world: &World,
        physics: &mut PhysicsWorld,
        body: &CharacterTuning,
        (movement, feet): (&mut CharacterMovement, &mut Location),
        input: &CharacterInput,
    ) -> CharacterStep {
        if self.bent().flies {
            return self.fly(world, physics, body, (movement, feet), input);
        }
        if self.stays_near(world, movement, input)
            || self.stays_hidden(world, movement, input)
            || self.climb(world, physics, body, (&mut *movement, &mut *feet), input)
        {
            return CharacterStep::default();
        }
        let passes = self.not_in_his_way(world);
        let on = QueryParams {
            channel: Channel::Characters,
            ignore: &passes,
        };
        let (before, fell_at) = (*feet, -movement.velocity.z);
        let him = (&mut *movement, &mut *feet);
        let wading = match self.wades_or_swims(world, physics, body, him, input, &on) {
            InWater::Swam(step) => return step,
            InWater::Walks(wading) => wading,
        };
        let wanted = input.direction();
        let speed = wading.speed(movement.size, input.running);
        let wanted = Location::new(wanted.x * speed, wanted.y * speed, Fx::ZERO);
        let slowed = self.slowed(physics, wading, wanted);
        let step = movement.step(physics, &slowed, feet, input, &on);
        self.splashes(world, (before, *feet), fell_at, body.mass.max(HIS_WEIGHT));
        movement.press_down(physics, body, *feet, &step);
        movement.push_what_is_ahead(physics, body, *feet, input, &on);
        step
    }

    fn fly(
        &mut self,
        world: &World,
        physics: &PhysicsWorld,
        body: &CharacterTuning,
        (movement, feet): (&mut CharacterMovement, &mut Location),
        input: &CharacterInput,
    ) -> CharacterStep {
        let passes = self.not_in_his_way(world);
        let on = QueryParams {
            channel: Channel::Characters,
            ignore: &passes,
        };
        let walls = Some(&on).filter(|_| !self.bent().through_walls);
        movement.fly(physics, body, feet, input, walls)
    }

    fn begin_climb(
        &mut self,
        (world, physics): (&mut World, &mut PhysicsWorld),
        id: &str,
        body: &CharacterTuning,
        movement: &mut CharacterMovement,
        feet: Location,
    ) -> bool {
        let plan = self.plan();
        let Some((row, Body::Climb(climb))) = plan.row(id).map(|row| (row, &row.body)) else {
            return false;
        };
        self.let_go(world, physics);
        let passes = self.not_in_his_way(world);
        let around = Surroundings {
            world: physics,
            body,
            climbing: &ClimbTuning::default(),
            params: QueryParams {
                channel: Channel::Characters,
                ignore: &passes,
            },
        };
        let Some(begun) = Climb::begin(&around, &climb.area, movement, feet) else {
            self.note(row, None, "cannot be climbed: there is no room");
            return true;
        };
        *self.climbed_mut() = Some(Climbed {
            id: row.id.clone(),
            climb: begun,
        });
        self.raise(row, "taken", Some(Thing::Player));
        self.noise_by(Some(&Thing::Player), feet, climb.loudness);
        self.sound(&climb.hold_sound, feet);
        true
    }

    pub fn let_go_of_the_climb(&mut self) {
        let Some(climbed) = self.climbed_mut().take() else {
            return;
        };
        let plan = self.plan();
        if let Some(row) = plan.row(&climbed.id)
            && matches!(row.body, Body::Climb(_))
        {
            self.raise(row, "let_go", Some(Thing::Player));
        }
    }

    fn climb(
        &mut self,
        world: &World,
        physics: &PhysicsWorld,
        body: &CharacterTuning,
        (movement, feet): (&mut CharacterMovement, &mut Location),
        input: &CharacterInput,
    ) -> bool {
        let Some(mut climbed) = self.climbed().cloned() else {
            return false;
        };
        let plan = self.plan();
        let row = plan.row(&climbed.id).filter(|row| row.is_on(world));
        let (row, climb) = match row.map(|row| (row, &row.body)) {
            Some((row, Body::Climb(climb))) => (row, Some(climb)),
            Some((row, Body::Water(_))) => (row, None),
            _ => {
                self.let_go_of_the_climb();
                return false;
            }
        };
        let passes = self.not_in_his_way(world);
        let around = Surroundings {
            world: physics,
            body,
            climbing: &ClimbTuning::default(),
            params: QueryParams {
                channel: Channel::Characters,
                ignore: &passes,
            },
        };
        let was_over = climbed.climb.is_over_the_top();
        let step = climbed.climb.step(&around, movement, feet, input);
        let is_over = climbed.climb.is_over_the_top();
        *self.climbed_mut() = Some(climbed);
        if let Some(climb) = climb.filter(|_| step.at_a_rung) {
            self.noise_by(Some(&Thing::Player), *feet, climb.loudness);
            self.sound(&climb.rung_sound, *feet);
        }
        let is_on_the_ledge = step.ended && climb.is_none_or(|it| !it.is_ladder()) && !step.blocked;
        if climb.is_some() && (is_over && !was_over || is_on_the_ledge) {
            self.raise(row, "reached_top", Some(Thing::Player));
        }
        if step.ended && (is_over || is_on_the_ledge) {
            *self.climbed_mut() = None;
        } else if step.ended {
            self.let_go_of_the_climb();
        }
        true
    }

    pub(crate) fn hash_climbed(&self, hasher: &mut StateHasher) {
        if let Some(climbed) = self.climbed() {
            hash_text(hasher, CLIMBS);
            hash_text(hasher, &climbed.id);
            Climbing(Some(climbed.climb)).hash_into(hasher);
        }
    }
}
