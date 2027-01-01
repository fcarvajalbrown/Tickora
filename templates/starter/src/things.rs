use std::collections::BTreeSet;

use tickora_app::report::tell;
use tickora_audio::{SoundBank, SoundId};
use tickora_core::console::Line;
use tickora_core::debugging::Watched;
use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_objects::console::{Asked, Here};
use tickora_objects::{
    Arrival, Arriving, Away, CreatureMind, Crossing, Doing, Ending, Entry, Glance, LevelProgress,
    Objects, OnScreen, OpenLevel, Prey, Prompt, Scripts, Seen, Shelf, Standing, Wanted,
};
use tickora_physics::{
    Channel, CharacterMovement, CharacterTuning, Eye, PhysicsWorld, QueryParams,
};
use tickora_play::mover::distance;
use tickora_project::Meters;

use crate::level::Plan;
use crate::{sounds, tuning};

const AT_THE_THING_ITSELF_CM: i32 = 5;
const MOST_MISTAKES_TOLD: usize = 100;
pub const MESSAGE_TICKS: u64 = 4 * tuning::TICKS_PER_SECOND as u64;
const THINGS_ARE_HEARD_TO_CM: i32 = 2_400;
const BREATH_IS_HEARD_TO_CM: i32 = 1_400;
const HIS_LAMP: &str = "his own lamp";

pub struct Things {
    objects: Objects,
    scripts: Scripts,
    level: String,
    file: String,
    tick: u64,
    mistakes: BTreeSet<String>,
    message: Option<(String, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subtitle {
    pub text: String,
    pub is_speech: bool,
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
    pub view: Eye,
    pub stands_on: Option<Entity>,
    pub eyes_cm: i32,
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
    pub fn open(plan: &Plan, world: &mut World, physics: &mut PhysicsWorld, seed: u64) -> Things {
        let mut objects = Objects::open(&plan.setup(), world)
            .expect("the objects of a level are tried when it is read");
        let _ = objects.place_creatures(world, &plan.solids, seed);
        let things = Things {
            objects,
            scripts: Scripts::read(plan.project(), plan.file()),
            level: plan.level().name.clone(),
            file: plan.file().to_string(),
            tick: 0,
            mistakes: BTreeSet::new(),
            message: None,
        };
        things.make_solid(world, physics);
        things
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

    pub fn be_watched(&mut self, by: Option<&Watched>) {
        self.objects.be_watched(by);
        self.scripts.be_watched(by);
    }

    pub fn scripts(&self) -> &Scripts {
        &self.scripts
    }

    pub fn hear_the_console(&mut self, line: Line, here: Here) -> Asked {
        self.objects.hear_the_console(line, here, &self.scripts)
    }

    pub fn objects(&self) -> &Objects {
        &self.objects
    }

    pub fn change(&mut self, plan: &Plan) {
        self.objects.change(&plan.setup());
        self.scripts = Scripts::read(plan.project(), plan.file());
    }

    pub fn objects_mut(&mut self) -> &mut Objects {
        &mut self.objects
    }

    pub fn put_on_screen(&mut self, world: &World, wanted: OnScreen) {
        self.objects.put_on_screen(world, wanted);
    }

    pub fn close_the_screen(&mut self) {
        self.objects.close_the_screen();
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

    pub fn climb(
        &mut self,
        world: &mut World,
        physics: &mut PhysicsWorld,
        player: &Player,
        body: &CharacterTuning,
        movement: &mut CharacterMovement,
    ) -> bool {
        let looked_at = player.sees(physics, &[], |seen| self.objects.in_hand(world, seen));
        let looked_at = looked_at.map(|(id, _)| id);
        let here = (world, physics);
        self.objects
            .climb_or_let_go(here, looked_at.as_deref(), body, movement, player.feet)
    }

    pub fn grab(&mut self, world: &mut World, physics: &mut PhysicsWorld, player: &Player) -> bool {
        let looked_at = player.sees(physics, &[], |seen| self.objects.in_hand(world, seen));
        looked_at.is_some_and(|(id, _)| {
            let stands = (player.feet, player.stands_on);
            self.objects.grab(world, physics, &id, &player.view, stands)
        })
    }

    pub fn begins_to_sound(&self, bank: &SoundBank) -> Vec<(SoundId, Location, Fx)> {
        let heard = self.objects.sounds().iter();
        let reach = Fx::from_int(THINGS_ARE_HEARD_TO_CM);
        heard
            .filter_map(|heard| {
                Some((
                    sounds::placed(bank, &heard.file, reach, false)?,
                    heard.at,
                    heard.strength,
                ))
            })
            .collect()
    }

    pub fn subtitles(&self, world: &World, ear: Location) -> Vec<Subtitle> {
        let stands_still = self.objects.stands_still();
        let read = self.objects.playing(world);
        read.filter(|it| (it.is_loop || !stands_still) && it.is_read_at(ear))
            .map(|it| Subtitle {
                text: it.subtitle.to_string(),
                is_speech: it.is_speech,
            })
            .collect()
    }

    pub fn goes_on_sounding(&self, world: &World, bank: &SoundBank) -> Vec<Around> {
        let stands_still = self.objects.stands_still();
        let placed = self.objects.playing(world);
        let placed = placed.filter(move |it| it.is_loop || !stands_still);
        let placed = placed.filter_map(|it| {
            let is_voice = it.is_speech && !it.subtitle.is_empty();
            let find = if is_voice {
                sounds::spoken
            } else {
                sounds::placed
            };
            Some(Around {
                id: it.id.to_string(),
                sound: find(bank, it.file, it.reach, it.is_loop)?,
                volume: it.volume,
                at: it.at,
                starts: it.ticks_played == 1,
                is_loop: it.is_loop,
            })
        });
        let breaths = self.objects.creatures(world).filter_map(|it| {
            Some(Around {
                id: it.id.to_string(),
                sound: sounds::placed(bank, it.breath, Fx::from_int(BREATH_IS_HEARD_TO_CM), true)?,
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

    pub fn run_on_leaving(&mut self, world: &mut World, rng: &mut Rng) -> Option<Crossing> {
        self.objects.close_the_note(world);
        self.objects.run_functions(world, rng, &mut self.scripts);
        self.tell_each_mistake_once();
        self.objects.begin_crossing(world)
    }

    pub fn is_leaving(&self) -> bool {
        self.objects.crossing().is_some()
    }

    pub fn who_follows(
        &mut self,
        shelf: &mut Shelf,
        crossing: &Crossing,
        feet: Location,
        (world, physics): (&mut World, &mut PhysicsWorld),
        there: &Things,
    ) -> BTreeSet<String> {
        let mut open = OpenLevel {
            world,
            physics,
            objects: &mut self.objects,
        };
        let bodies = there.objects.bodies();
        shelf.who_follows(crossing, &self.file, feet, &mut open, &bodies)
    }

    pub fn put_away(
        &mut self,
        shelf: &mut Shelf,
        player: Entity,
        world: &mut World,
        physics: &mut PhysicsWorld,
    ) -> Result<Parts, SaveError> {
        let open = OpenLevel {
            world,
            physics,
            objects: &mut self.objects,
        };
        shelf.put_away(self.tick, &self.file, player, open)
    }

    pub fn take_out(
        &mut self,
        shelf: &mut Shelf,
        (player, carried): (Entity, Parts),
        world: &mut World,
        physics: &mut PhysicsWorld,
        before: &mut Things,
    ) -> Result<bool, SaveError> {
        let open = OpenLevel {
            world,
            physics,
            objects: &mut self.objects,
        };
        let is_return = shelf.take_out(before.tick, &self.file, player, carried, open)?;
        self.make_solid(world, physics);
        self.objects.goes_on_telling(&mut before.objects);
        self.tick = before.tick;
        self.mistakes = std::mem::take(&mut before.mistakes);
        self.message = before.message.take();
        self.keep_what_is_said();
        Ok(is_return)
    }

    pub fn open_level<'a>(
        &'a mut self,
        world: &'a mut World,
        physics: &'a mut PhysicsWorld,
    ) -> OpenLevel<'a> {
        OpenLevel {
            world,
            physics,
            objects: &mut self.objects,
        }
    }

    pub fn fits(
        &mut self,
        away: &Away,
        world: &mut World,
        physics: &mut PhysicsWorld,
    ) -> Result<LevelProgress, SaveError> {
        away.take_out(world, physics, &mut self.objects)?;
        Ok(self.objects.progress(world))
    }

    pub fn arrival(&self, wanted: &str) -> Option<Arrival> {
        self.objects.arrival(wanted)
    }

    pub fn arrive(&mut self, world: &mut World, feet: Location, arriving: &Arriving) {
        self.objects.arrive(world, feet, arriving);
    }

    pub fn nobody_behind_the_door(
        &mut self,
        shelf: &mut Shelf,
        crossing: &Crossing,
        feet: Location,
        (world, physics): (&mut World, &mut PhysicsWorld),
        met: &BTreeSet<String>,
    ) {
        let mut open = OpenLevel {
            world,
            physics,
            objects: &mut self.objects,
        };
        shelf.arrive(crossing, feet, &mut open, met);
    }

    pub fn who_comes_in(&mut self, shelf: &mut Shelf, world: &mut World, start: &Arrival) {
        shelf.tick(world, &mut self.objects, start);
    }

    pub fn know_who_is_here(&mut self, shelf: &Shelf) {
        shelf.tell_who_is_here(&mut self.objects);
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
            || !self.objects.is_out_of_sight()
                && player.sees(physics, &[], |seen| {
                    self.objects.lights_the_player(world, seen)
                });
        let noises = noises_in(world);
        let prey = Prey {
            feet: player.feet,
            eyes_cm: player.eyes_cm,
            is_lit,
            noises: &noises,
        };
        self.objects.move_creatures(world, physics, &prey);
    }

    pub fn glance(&self, world: &World, feet: Location) -> Glance {
        let noises = noises_in(world);
        let prey = Prey {
            feet,
            eyes_cm: tuning::EYES_CM,
            is_lit: false,
            noises: &noises,
        };
        self.objects.glance(world, &prey)
    }

    pub fn minds(
        &self,
        world: &World,
        physics: &PhysicsWorld,
        player: &Player,
        his_lamp_shines: bool,
    ) -> Vec<CreatureMind> {
        let lamps = if self.objects.is_out_of_sight() {
            Vec::new()
        } else {
            player.sees(physics, &[], |seen| {
                self.objects.lamps_on_the_player(world, seen)
            })
        };
        let his_own = his_lamp_shines.then(|| HIS_LAMP.to_string());
        let lights: Vec<String> = his_own.into_iter().chain(lamps).collect();
        let noises = noises_in(world);
        let prey = Prey {
            feet: player.feet,
            eyes_cm: player.eyes_cm,
            is_lit: !lights.is_empty(),
            noises: &noises,
        };
        self.objects.minds(world, physics, &prey, &lights)
    }

    pub fn move_meters(
        &mut self,
        world: &mut World,
        physics: &PhysicsWorld,
        meters: &Meters,
        player: &Player,
        (his_lamp_shines, is_running): (bool, bool),
    ) {
        let is_lit = his_lamp_shines
            || player.sees(physics, &[], |seen| {
                self.objects.lights_the_player(world, seen)
            });
        let doing = Doing {
            feet: player.feet,
            is_lit,
            is_running,
            lamp_is_on: his_lamp_shines,
            eye: player.eye,
        };
        self.objects.move_meters(world, meters, &doing);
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
