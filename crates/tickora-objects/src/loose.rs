use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{
    Body as Pose, BodySetup, GrabTuning, PhysicalMaterial, PhysicsError, PhysicsWorld, Placed,
    Placement, Rotation, Shape, Wheels,
};
use tickora_play::Prompt;

use crate::breaking::BreakPlan;
use crate::hand::Offer;
use crate::plan::Row;
use crate::volume::Volume;

const FALLEN_OUT_CM: i32 = 3_000;
const FALLING: Fx = Fx::from_int(500);
const SLOW: Fx = Fx::from_int(300);
const DECK_IS_THICK: Fx = Fx::from_int(5);
const HANDLE_IS_THICK: Fx = Fx::from_int(4);
const WHEELS_AT: Fx = Fx::from_raw(Fx::ONE.raw() / 10 * 7);
const ROLLED_BY_HAND: Fx = Fx::from_int(200);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LooseState {
    pub flies: bool,
    pub leaves_the_hand: bool,
    pub ticks_until_heard: u32,
    pub ticks_until_sound: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct LoosePlan {
    setup: BodySetup,
    place: Placement,
    half: Location,
    pub can_be_held: bool,
    pub weight: Fx,
    pub loudness: Fx,
    pub hit_sound: String,
    pub hard_hit_sound: String,
    pub is_fixed: bool,
    pub breaking: Option<Box<BreakPlan>>,
    pub wheels: Option<Wheels>,
}

impl Component for LooseState {
    const NAME: &'static str = "loose_thing";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.flies);
        hasher.write_bool(self.leaves_the_hand);
        hasher.write_u32(self.ticks_until_heard);
        hasher.write_u32(self.ticks_until_sound);
    }

    fn fields(&self) -> Fields {
        vec![
            ("flies", FieldValue::Bool(self.flies)),
            ("leaves_the_hand", FieldValue::Bool(self.leaves_the_hand)),
            (
                "ticks_until_heard",
                FieldValue::Int(self.ticks_until_heard.into()),
            ),
            (
                "ticks_until_sound",
                FieldValue::Int(self.ticks_until_sound.into()),
            ),
        ]
    }
}

impl LoosePlan {
    pub fn new(row: &Row) -> LoosePlan {
        let two = Fx::from_int(2);
        let [x, y, z] = row.size().map(|side| side.to_fx() / two);
        let half = Location::new(x, y, z);
        let shape = match row.text("shape").as_str() {
            "ball" => Shape::Sphere { radius: z },
            "barrel" => Shape::Cylinder {
                radius: x.min(y),
                half_height: z,
            },
            _ => Shape::Box { half },
        };
        let middle = Placement::at(Location::new(Fx::ZERO, Fx::ZERO, z));
        let shapes = vec![Placed {
            shape,
            place: middle,
        }];
        let weight = row.number("weight").to_fx();
        let material = PhysicalMaterial::known(&row.text("physical_material"));
        let [pitch, yaw, roll] = row.turn;
        let is_fixed = row.flag("fixed");
        let setup = if is_fixed {
            BodySetup::fixed(shapes)
        } else {
            BodySetup::loose(shapes, weight)
        };
        LoosePlan {
            setup: BodySetup {
                material: material.unwrap_or_default(),
                ..setup
            },
            place: Placement {
                at: row.at,
                turn: Rotation::from_degrees(pitch, yaw, roll),
            },
            half,
            can_be_held: row.flag("can_be_held") && !is_fixed,
            weight,
            loudness: row.share("loudness"),
            hit_sound: row.text("hit_sound"),
            hard_hit_sound: row.text("hard_hit_sound"),
            is_fixed,
            breaking: BreakPlan::new(row),
            wheels: None,
        }
    }

    pub fn trolley(row: &Row) -> LoosePlan {
        let two = Fx::from_int(2);
        let [x, y, z] = row.size().map(|side| side.to_fx() / two);
        let deck = row.number("deck_height").to_fx();
        let thick = DECK_IS_THICK.min(deck / two);
        let wheel = (row.number("wheel_size").to_fx() / two).min((deck - thick).max(Fx::ONE));
        let none = Fx::ZERO;
        let part = |half: Location, middle: Location| Placed {
            shape: Shape::Box { half },
            place: Placement::at(middle),
        };
        let bar = HANDLE_IS_THICK / two;
        let mut shapes = vec![part(
            Location::new(x, y, thick / two),
            Location::new(none, none, deck - thick / two),
        )];
        let high = (z * two - deck) / two;
        if high > HANDLE_IS_THICK {
            shapes.extend([Fx::ONE, -Fx::ONE].map(|side| {
                part(
                    Location::new(bar, bar, high),
                    Location::new(bar - x, (y - bar) * side, deck + high),
                )
            }));
            shapes.push(part(
                Location::new(bar, y, bar),
                Location::new(bar - x, none, z * two - bar),
            ));
        }
        let bare = LoosePlan::new(row);
        LoosePlan {
            setup: BodySetup {
                material: bare.setup.material.clone(),
                ..BodySetup::loose(shapes, bare.weight)
            },
            wheels: Some(Wheels {
                ahead: x * WHEELS_AT,
                aside: (y - wheel / two).max(Fx::ONE),
                radius: wheel,
                rolls: row.share("rolls"),
                grips: row.share("grips"),
            }),
            ..bare
        }
    }

    pub fn grab_tuning(&self) -> GrabTuning {
        let usual = GrabTuning::default();
        if self.wheels.is_none() {
            return usual;
        }
        GrabTuning {
            lifts_up_to: Fx::ZERO,
            drag_speed: ROLLED_BY_HAND,
            ..usual
        }
    }

    pub fn top(&self, pose: &Pose) -> Location {
        let axes = pose.place.turn.axes();
        let up = axes.turn(Location::new(
            Fx::ZERO,
            Fx::ZERO,
            self.half.z * Fx::from_int(2),
        ));
        let at = pose.place.at;
        Location::new(at.x + up.x, at.y + up.y, at.z + up.z)
    }

    pub fn setup_held_fast(&self) -> BodySetup {
        BodySetup {
            material: self.setup.material.clone(),
            ..BodySetup::fixed(self.setup.shapes.clone())
        }
    }

    pub fn stands_when_its_middle_is(&self, middle: Location, turn: Rotation) -> Location {
        let up = turn
            .axes()
            .turn(Location::new(Fx::ZERO, Fx::ZERO, self.half.z));
        Location::new(middle.x - up.x, middle.y - up.y, middle.z - up.z)
    }

    pub fn half(&self) -> Location {
        self.half
    }

    pub fn setup(&self) -> &BodySetup {
        &self.setup
    }

    pub fn sound_of_a_hard_hit(&self) -> &str {
        if self.hard_hit_sound.is_empty() {
            &self.hit_sound
        } else {
            &self.hard_hit_sound
        }
    }

    pub fn middle(&self, pose: &Pose) -> Location {
        let axes = pose.place.turn.axes();
        let up = axes.turn(Location::new(Fx::ZERO, Fx::ZERO, self.half.z));
        let at = pose.place.at;
        Location::new(at.x + up.x, at.y + up.y, at.z + up.z)
    }

    pub fn can_be_built(&self, scratch: &mut PhysicsWorld, entity: Entity) -> bool {
        let built = scratch.spawn_body(entity, self.setup.clone(), Placement::default());
        built.is_ok()
    }

    pub fn pose_at_start(&self) -> Pose {
        Pose {
            place: self.place,
            velocity: Location::default(),
            spin: Location::default(),
            asleep: false,
        }
    }

    fn volume(&self, pose: &Pose) -> Volume {
        Volume::around(self.middle(pose), pose.place.turn.axes(), self.half)
    }

    fn put_down(&self, entity: Entity, physics: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        self.put_at(entity, physics, self.place)
    }

    pub fn put_at(
        &self,
        entity: Entity,
        physics: &mut PhysicsWorld,
        place: Placement,
    ) -> Result<(), PhysicsError> {
        match &self.wheels {
            Some(wheels) => {
                physics.spawn_on_wheels(entity, self.setup.clone(), place, wheels)?;
            }
            None => physics.spawn_body(entity, self.setup.clone(), place)?,
        }
        physics.listen_to(entity)
    }

    pub fn stand(&self, row: &Row, physics: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        match row.entity.filter(|it| physics.setup(*it).is_none()) {
            Some(entity) => self.put_down(entity, physics),
            None => Ok(()),
        }
    }

    fn is_out_of_the_world(&self, pose: &Pose, physics: &PhysicsWorld) -> bool {
        let margin = Fx::from_int(FALLEN_OUT_CM);
        let height = pose.place.at.z;
        pose.velocity.z < -FALLING
            && height < self.place.at.z - margin
            && physics
                .lowest_solid()
                .is_none_or(|lowest| height < lowest - margin)
    }

    pub fn follow(
        &self,
        world: &mut World,
        entity: Entity,
        physics: &mut PhysicsWorld,
    ) -> Result<(), PhysicsError> {
        if physics
            .body(entity)
            .is_some_and(|it| self.is_out_of_the_world(&it, physics))
        {
            physics.remove_body(entity);
            self.put_down(entity, physics)?;
        }
        let Some(pose) = physics.body(entity) else {
            return Ok(());
        };
        if let Some(state) = world.get_mut::<LooseState>(entity) {
            state.ticks_until_heard = state.ticks_until_heard.saturating_sub(1);
            state.ticks_until_sound = state.ticks_until_sound.saturating_sub(1);
            let speed = pose.velocity;
            let squared = speed.x * speed.x + speed.y * speed.y + speed.z * speed.z;
            if state.flies && squared < SLOW * SLOW {
                state.flies = false;
                physics.is_fast(entity, false);
            }
        }
        if let Some(kept) = world.get_mut::<Pose>(entity) {
            *kept = pose;
        }
        Ok(())
    }
}

pub(crate) fn offer(world: &World, row: &Row, plan: &LoosePlan, is_heavy: bool) -> Option<Offer> {
    let pose = world.get::<Pose>(row.entity?)?;
    plan.can_be_held.then(|| Offer {
        prompt: Prompt::offer(if is_heavy { "drag" } else { "pick up" }),
        volumes: vec![plan.volume(pose)],
    })
}
