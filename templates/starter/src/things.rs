use std::collections::BTreeSet;

use tickora_app::report::tell;
use tickora_audio::SoundId;
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_objects::{Ending, Entry, Objects, Prey, Prompt, Scripts, Seen, Standing, Wanted};
use tickora_physics::{Channel, PhysicsWorld, QueryParams};
use tickora_play::mover::distance;

use crate::level::Plan;
use crate::{sounds, tuning};

const AT_THE_THING_ITSELF_CM: i32 = 5;
const MOST_MISTAKES_TOLD: usize = 100;
pub const MESSAGE_TICKS: u64 = 4 * tuning::TICKS_PER_SECOND as u64;
const THINGS_ARE_HEARD_TO_CM: i32 = 2_400;
const BREATH_IS_HEARD_TO_CM: i32 = 1_400;

pub struct Things {
    objects: Objects,
    scripts: Scripts,
    level: String,
    tick: u64,
    mistakes: BTreeSet<String>,
    message: Option<(String, u64)>,
}

pub struct Around {
    pub id: String,
    pub sound: SoundId,
    pub volume: Fx,
    pub at: Location,
    pub starts: bool,
    pub is_loop: bool,
}

fn in_words(mistake: &Entry) -> String {
    let mut words = mistake.object.clone();
    if let Some(event) = &mistake.event {
        words += &format!(", {event}");
    }
    if let Some(function) = &mistake.function {
        words += &format!(", function {function:?}");
    }
    format!("{words}: {}", mistake.what)
}

pub struct Player {
    pub feet: Location,
    pub eye: Location,
    pub gaze: Location,
}

fn is_clear(physics: &PhysicsWorld, from: Location, to: Location) -> bool {
    let sight = QueryParams::on(Channel::Sight);
    physics
        .line_trace(from, to, &sight)
        .is_none_or(|hit| distance(hit.at, to) <= Fx::from_int(AT_THE_THING_ITSELF_CM))
}

fn noises_in(world: &World) -> Vec<Noise> {
    world.query::<Noise>().iter().map(|it| *it.1).collect()
}

impl Player {
    fn sees<T>(
        &self,
        physics: &PhysicsWorld,
        creatures: &[(String, Location)],
        then: impl FnOnce(&Seen) -> T,
    ) -> T {
        then(&Seen {
            feet: self.feet,
            eye: self.eye,
            gaze: self.gaze,
            creatures,
            is_clear: &|from, to| is_clear(physics, from, to),
        })
    }
}

impl Things {
    pub fn open(
        plan: &Plan,
        world: &mut World,
        physics: &mut PhysicsWorld,
        seed: u64,
    ) -> Option<Things> {
        let solids = plan.solids.as_ref().filter(|_| !plan.has_letters)?;
        let mut objects = Objects::open(&plan.setup(), world)
            .expect("the objects of a level are tried when it is read");
        match objects.place_creatures(world, solids.way(), seed) {
            Ok(warnings) => {
                for warning in warnings {
                    eprintln!("{}: {warning}", plan.level().name);
                }
            }
            Err(reason) => eprintln!("{}: no creature moves: {reason}", plan.level().name),
        }
        let things = Things {
            objects,
            scripts: Scripts::read(plan.project(), plan.file()),
            level: plan.level().name.clone(),
            tick: 0,
            mistakes: BTreeSet::new(),
            message: None,
        };
        things.make_solid(world, physics);
        Some(things)
    }

    fn make_solid(&self, world: &World, physics: &mut PhysicsWorld) {
        self.objects
            .place_solids(world, physics)
            .expect("a door is a plain box");
    }

    fn creatures(&self, world: &World) -> Vec<(String, Location)> {
        let creatures = self.objects.creatures(world);
        creatures.map(|it| (it.id.to_string(), it.at)).collect()
    }

    pub fn objects(&self) -> &Objects {
        &self.objects
    }

    pub fn change(&mut self, plan: &Plan) {
        self.objects.change(&plan.setup());
        self.scripts = Scripts::read(plan.project(), plan.file());
    }

    pub fn begin_tick(&mut self, tick: u64) {
        self.tick = tick;
        self.objects.begin_tick(tick);
    }

    pub fn mistakes(&self) -> impl Iterator<Item = &str> {
        self.mistakes.iter().map(String::as_str)
    }

    pub fn message(&self) -> Option<(&str, u64)> {
        let (text, said_at) = self.message.as_ref()?;
        let left = MESSAGE_TICKS.checked_sub(self.tick.saturating_sub(*said_at))?;
        (left > 0).then_some((text.as_str(), left))
    }

    pub fn keep_what_is_said(&mut self) {
        if let Some(said) = self.objects.said() {
            self.message = Some((said.to_string(), self.tick));
        }
    }

    pub fn begins_to_sound(&self) -> Vec<(SoundId, Location)> {
        let heard = self.objects.sounds().iter();
        let reach = Fx::from_int(THINGS_ARE_HEARD_TO_CM);
        heard
            .filter_map(|heard| Some((sounds::placed(&heard.file, reach, false)?, heard.at)))
            .collect()
    }

    pub fn goes_on_sounding(&self, world: &World) -> Vec<Around> {
        let stands_still = self.objects.stands_still();
        let placed = self.objects.playing(world);
        let placed = placed.filter(move |it| it.is_loop || !stands_still);
        let placed = placed.filter_map(|it| {
            Some(Around {
                id: it.id.to_string(),
                sound: sounds::placed(it.file, it.reach, it.is_loop)?,
                volume: it.volume,
                at: it.at,
                starts: it.ticks_played == 1,
                is_loop: it.is_loop,
            })
        });
        let breaths = self.objects.creatures(world).filter_map(|it| {
            Some(Around {
                id: it.id.to_string(),
                sound: sounds::placed(it.breath, Fx::from_int(BREATH_IS_HEARD_TO_CM), true)?,
                volume: Fx::ONE,
                at: it.at,
                starts: false,
                is_loop: true,
            })
        });
        placed.chain(breaths).collect()
    }

    fn tell_each_mistake_once(&mut self) {
        let entries = self.objects.trace();
        let new = entries.filter(|entry| entry.is_mistake && entry.tick == self.tick);
        for mistake in new.map(in_words) {
            if self.mistakes.len() < MOST_MISTAKES_TOLD && self.mistakes.insert(mistake.clone()) {
                tell(format!("{}: {mistake}", self.level));
            }
        }
    }

    pub fn prompt(&self, world: &World, physics: &PhysicsWorld, player: &Player) -> Option<Prompt> {
        let in_hand = player.sees(physics, &[], |seen| self.objects.in_hand(world, seen));
        in_hand.map(|(_, prompt)| prompt)
    }

    pub fn use_looked_at(
        &mut self,
        world: &mut World,
        physics: &PhysicsWorld,
        player: &Player,
    ) -> u32 {
        let before = self.objects.oil_ticks();
        player.sees(physics, &[], |seen| {
            self.objects.use_looked_at(world, seen);
        });
        self.objects.oil_ticks() - before
    }

    pub fn run(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        feet: Location,
        rng: &mut Rng,
    ) {
        self.objects.run_functions(world, rng, &mut self.scripts);
        self.tell_each_mistake_once();
        let body = tuning::body();
        let standing = Standing {
            feet,
            radius: body.radius,
            height: body.standing_height,
        };
        self.objects
            .move_things(world, physics, &[standing])
            .expect("a door is a plain box");
    }

    pub fn hear_later(&mut self, world: &World) {
        self.objects.hear_later(&noises_in(world));
    }

    pub fn hunt(
        &mut self,
        world: &mut World,
        physics: &PhysicsWorld,
        player: &Player,
        his_lamp_shines: bool,
    ) {
        let is_lit = his_lamp_shines
            || player.sees(physics, &[], |seen| {
                self.objects.lights_the_player(world, seen)
            });
        let noises = noises_in(world);
        let prey = Prey {
            feet: player.feet,
            is_lit,
            noises: &noises,
        };
        self.objects.move_creatures(world, physics, &prey);
    }

    pub fn look_around(&mut self, world: &mut World, physics: &PhysicsWorld, player: &Player) {
        let creatures = self.creatures(world);
        player.sees(physics, &creatures, |seen| {
            self.objects.look_around(world, seen);
        });
    }

    pub fn ending(&self) -> Option<&Ending> {
        self.objects.ending()
    }

    pub fn wanted_saves(&self) -> &[Wanted] {
        self.objects.wanted_saves()
    }

    pub fn used_places(&self) -> &[u16] {
        self.objects.used_places()
    }

    pub fn give_back_a_use(&mut self, world: &mut World, place: u16) {
        self.objects.give_back_a_use(world, place);
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        self.objects.hash_into(hasher);
    }

    pub fn save(&self, parts: &mut Parts) -> Result<(), SaveError> {
        self.objects.save(parts)
    }

    pub fn load(
        &mut self,
        parts: &mut Parts,
        world: &World,
        physics: &mut PhysicsWorld,
    ) -> Result<(), SaveError> {
        self.objects.load(parts, world)?;
        self.make_solid(world, physics);
        Ok(())
    }
}
