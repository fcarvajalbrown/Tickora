use std::collections::BTreeSet;
use std::sync::Arc;

use tickora_app::Place;
use tickora_app::canvas::Canvas;
use tickora_app::meters::{self, ShownMeters};
use tickora_app::pack_page::{Carried, Contents};
use tickora_assets::AssetSet;
use tickora_audio::component::{self as audio, Listener, PlaySound, SoundEmitter};
use tickora_audio::{
    Block, Mixer, Mood, MusicCue, Occluder, Score, SoundId, Surroundings, TakeHistory,
};
use tickora_core::console::{IS_BUILT_IN, Line};
use tickora_core::debugging::{Values, Watched};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputEvent, InputLog};
use tickora_core::noise::{self, Location, Noise};
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::Sim;
use tickora_mcp::Playable;
pub use tickora_objects::Wanted;
use tickora_objects::console::{Asked, Here};
use tickora_objects::way::Muffling;
use tickora_objects::{
    Arrival, Arriving, CreatureMind, Crossing, Glance, Journal, Mark, MeterStates, OnScreen, Pack,
    Page, PageRead, Placed, Progress, Shelf, Standpoint, Walk, Who, Words, place_to_drop,
};
use tickora_physics::{
    Axes, CharacterInput, CharacterMovement, CharacterTuning, Eye, Passenger, PhysicsWorld, Struck,
};
use tickora_play::mover::{footfall, leaning};
use tickora_play::{Charge, Mover, Prompt, Stride};
use tickora_project::Saving;
use tickora_render::{PixelRect, Scene3};

use crate::assets::ASSETS;
use crate::command::Command;
use crate::console::OURS;
use crate::game::{Hints, words};
use crate::level::{self, Levels, Plan};
use crate::parts::{Gait, Lamp, Outcome, Player};
use crate::things::{self, Subtitle, Things};
use crate::{look, sounds, tuning};

pub struct Cellar {
    levels: Arc<Levels>,
    shelf: Shelf,
    plan: Arc<Plan>,
    physics: PhysicsWorld,
    things: Things,
    world: World,
    player: Entity,
    sound_rng: Rng,
    takes: TakeHistory,
    jumps: bool,
}

impl Cellar {
    pub fn new(plan: Arc<Plan>, sound_rng: Rng) -> Cellar {
        Cellar::among(Arc::new(Levels::only(plan)), sound_rng)
    }

    pub fn among(levels: Arc<Levels>, sound_rng: Rng) -> Cellar {
        let first = levels.first().clone();
        Cellar::in_level(levels, first, sound_rng)
    }

    fn in_level(levels: Arc<Levels>, plan: Arc<Plan>, mut sound_rng: Rng) -> Cellar {
        let mut world = World::new();
        world.register::<Player>();
        world.register::<Lamp>();
        world.register::<Mover>();
        world.register::<Charge>();
        noise::register(&mut world);
        audio::register(&mut world);
        let player = world.spawn();
        put(&mut world, player, plan.start);
        let seconds = |count: u32| count * tuning::TICKS_PER_SECOND;
        put(&mut world, player, Player::default());
        let mut facing = Mover::default();
        facing.turn(&tuning::WALKER, plan.facing, 0);
        put(&mut world, player, facing);
        put(&mut world, player, Lamp { on: true });
        put(
            &mut world,
            player,
            Charge::new(
                seconds(tuning::LAMP_STARTS_WITH_SECONDS),
                seconds(tuning::LAMP_SECONDS),
            ),
        );
        put(&mut world, player, Listener::default());
        if !plan.items.is_empty() {
            world.register::<Pack>();
            put(&mut world, player, Pack::default());
        }
        if !plan.meters.is_empty() {
            world.register::<MeterStates>();
            meters::register(&mut world);
            put(&mut world, player, MeterStates::at_start(&plan.meters));
            put(&mut world, player, ShownMeters::default());
        }
        if levels.are_several() || plan.has_notes() {
            world.register::<Journal>();
            put(&mut world, player, Journal::default());
        }
        let room = world.spawn();
        let bank = &plan.rules.bank;
        let hum = bank.id("cellar").expect("the hum is in the table");
        let hum = audio::emitter(bank, &mut sound_rng, hum).expect("a loop is one recording");
        put(&mut world, room, hum);
        world.register::<CharacterMovement>();
        let movement = CharacterMovement::standing(&tuning::body(), plan.start);
        put(&mut world, player, movement);
        let mut physics = plan.solids.physics();
        let seed = sound_rng.raw_parts().0;
        let things = Things::open(&plan, &mut world, &mut physics, seed);
        let mut cellar = Cellar {
            levels,
            shelf: Shelf::default(),
            plan,
            physics,
            things,
            world,
            player,
            sound_rng,
            takes: TakeHistory::new(),
            jumps: false,
        };
        cellar.move_the_ears();
        cellar
    }

    pub fn eye(&self) -> Location {
        let standing = self.player::<CharacterMovement>().eye(*self.player());
        self.things.objects().eye_of_the_player(standing)
    }

    pub fn at(seed: u64, place: Place) -> Result<Cellar, String> {
        let levels = Arc::new(level::open_all(place)?);
        Ok(Cellar::among(levels, audio::audio_rng(seed)))
    }

    pub fn change(&mut self, place: Place) -> Result<(), String> {
        let first = self.levels.first();
        let is_here = first.file() == self.plan.file();
        let plan = Arc::new(first.changed(place)?);
        self.levels = Arc::new(self.levels.with_first(plan.clone()));
        if is_here {
            self.things.change(&plan);
            self.plan = plan;
        }
        Ok(())
    }

    pub fn levels(&self) -> &Levels {
        &self.levels
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn be_watched(&mut self, by: Option<&Watched>) {
        self.things.be_watched(by);
    }

    pub fn values(&self, object: Option<&str>) -> Values {
        let objects = self.things.objects();
        objects.values(&self.world, &self.plan.meters, object)
    }

    pub fn boxes_run(&mut self) -> tickora_app::BoxesRun {
        let objects = self.things.objects_mut();
        let ran = objects.take_boxes_run();
        let waits = objects.waiting().iter();
        let waits = waits.filter_map(|call| {
            let (function, id) = call.box_that_waits()?;
            Some((function.to_string(), id.to_string(), call.ticks_left))
        });
        tickora_app::BoxesRun {
            ran,
            waits: waits.collect(),
        }
    }

    pub fn wanted_saves(&self) -> &[Wanted] {
        self.things.wanted_saves()
    }

    pub fn page(&self) -> Option<Page<'_>> {
        self.things.objects().page()
    }

    pub fn on_screen(&self) -> Option<OnScreen> {
        self.things.objects().on_screen()
    }

    pub fn contents(&self) -> Contents {
        let items = &self.plan.items;
        let pack = self.world.get::<Pack>(self.player);
        let held = pack.map_or(&[][..], Pack::rows);
        let row = |held: &tickora_objects::Held| {
            let item = items.get(&held.item)?;
            let goes_with = |other: &str, is_the_same_row: bool| {
                items.made_of(&held.item, other).is_some() && (!is_the_same_row || held.count > 1)
            };
            Some(Carried {
                label: item.label.clone(),
                count: held.count,
                about: item.text.clone(),
                can_use: !item.gives.is_empty() || !item.run.is_empty(),
                can_drop: item.can_drop,
                goes_with: pack
                    .map_or(&[][..], Pack::rows)
                    .iter()
                    .enumerate()
                    .filter(|(_, other)| goes_with(&other.item, std::ptr::eq(*other, held)))
                    .map(|(row, _)| row)
                    .collect(),
            })
        };
        Contents {
            rows: held
                .iter()
                .map(|held| row(held).unwrap_or_default())
                .collect(),
            keys: self.things.objects().keys_in_hand(&self.world),
        }
    }

    pub fn pages(&self) -> Vec<Words> {
        let journal = self.world.get::<Journal>(self.player);
        let pages = journal.map_or(&[][..], Journal::pages).iter();
        let words = pages.map(|page| {
            let plan = self.levels.get(&page.level);
            let words = plan.and_then(|plan| plan.words_of(&page.note));
            words.unwrap_or_else(|| Words {
                title: page.note.clone(),
                text: Vec::new(),
            })
        });
        words.collect()
    }

    pub fn subtitles(&self) -> Vec<Subtitle> {
        self.things.subtitles(&self.world, self.eye())
    }

    pub fn message(&self) -> Option<(&str, u64)> {
        self.things.message()
    }

    pub fn ending_text(&self) -> Option<&str> {
        let ending = self.things.ending()?;
        Some(ending.text.as_str()).filter(|text| !text.is_empty())
    }

    pub fn what_there_is(&self) -> &World {
        &self.world
    }

    pub fn used_places(&self) -> &[u16] {
        self.things.used_places()
    }

    pub fn things(&self) -> &Things {
        &self.things
    }

    pub fn glance(&self) -> Glance {
        self.things.glance(&self.world, *self.player())
    }

    pub fn minds(&self) -> Vec<CreatureMind> {
        let (player, lamp_shines) = (self.looks(), self.lamp_shines());
        self.things
            .minds(&self.world, &self.physics, &player, lamp_shines)
    }

    pub fn prompt(&self) -> Option<Prompt> {
        self.things.prompt(&self.world, &self.physics, &self.aims())
    }

    fn looks(&self) -> things::Player {
        let mover = self.player::<Mover>();
        self.looks_along(mover.yaw, mover.pitch)
    }

    fn aims(&self) -> things::Player {
        let mover = self.player::<Mover>();
        let [yaw, pitch] = self.things.objects().aims_beside_the_view();
        self.looks_along(mover.yaw + yaw, mover.pitch + pitch)
    }

    fn looks_along(&self, yaw: i32, pitch: i32) -> things::Player {
        let [pitch, yaw] = [pitch, yaw].map(|turn| Fx::from_ratio(turn.into(), 100));
        let at = self.eye();
        let movement = self.player::<CharacterMovement>();
        let floor = movement.floor;
        things::Player {
            feet: *self.player(),
            eye: at,
            gaze: Axes::from_degrees(pitch, yaw, Fx::ZERO).forward,
            view: Eye { at, pitch, yaw },
            eyes_cm: movement.eye_height.floor_to_int() as i32,
            stands_on: match floor.map(|floor| floor.struck) {
                Some(Struck::Body(entity)) => Some(entity),
                _ => None,
            },
        }
    }

    fn is_reading(&self) -> bool {
        self.things.objects().is_reading()
    }

    pub fn physics(&self) -> &PhysicsWorld {
        &self.physics
    }

    pub fn player<T: Component>(&self) -> &T {
        self.get(self.player)
    }

    pub fn gait(&self) -> Gait {
        Gait::of(self.player(), self.player())
    }

    pub fn swims(&self) -> bool {
        let objects = self.things.objects();
        !self.player::<CharacterMovement>().on_ground()
            && objects.is_in_water(&self.world, *self.player())
    }

    pub fn look_turns_the_view(&self) -> bool {
        let objects = self.things.objects();
        !objects.is_handling() && !objects.has_a_pointer()
    }

    pub fn mark_near(&self) -> Option<Mark> {
        self.things.objects().mark_near(&self.world)
    }

    pub fn outcome(&self) -> Outcome {
        self.player::<Player>().outcome
    }

    pub fn mood(&self) -> Mood {
        self.things.objects().mood(&self.world)
    }

    fn music(&self) -> Option<Arc<Score>> {
        let is_playing = self.outcome() == Outcome::Playing;
        self.plan.music().filter(|_| is_playing)
    }

    fn surroundings<'a>(
        &self,
        occluder: &'a dyn Occluder,
        score: Option<&'a Arc<Score>>,
    ) -> Surroundings<'a> {
        let objects = self.things.objects();
        Surroundings {
            occluder: Some(occluder),
            echo: objects.echo_at(&self.world, self.eye()),
            head_pitch: Fx::from_ratio(self.player::<Mover>().pitch.into(), 100),
            music: score.map(|score| MusicCue {
                score,
                mood: self.mood(),
            }),
        }
    }

    pub fn lamp_shines(&self) -> bool {
        self.player::<Lamp>().on && !self.player::<Charge>().is_empty()
    }

    fn get<T: Component>(&self, entity: Entity) -> &T {
        self.world
            .get(entity)
            .expect("the entity keeps its components")
    }

    fn edit<T: Component>(&mut self, entity: Entity) -> &mut T {
        self.world
            .get_mut(entity)
            .expect("the entity keeps its components")
    }

    fn play_softly(&mut self, sound: &str, at: Location, volume: Fx) {
        let sound = self.play(sound, at);
        self.edit::<PlaySound>(sound).gain *= volume;
    }

    fn play(&mut self, sound: &str, at: Location) -> Entity {
        let id = self
            .plan
            .rules
            .bank
            .id(sound)
            .expect("the sound is in the table");
        self.play_from_the_bank(id, at)
    }

    fn play_from_the_bank(&mut self, id: SoundId, at: Location) -> Entity {
        let (world, rng) = (&mut self.world, &mut self.sound_rng);
        audio::play(world, &self.plan.rules.bank, rng, &mut self.takes, id, at)
            .expect("the sound is in the bank")
    }

    fn sound_the_things(&mut self) {
        let bank = &self.plan.rules.bank;
        self.things.keep_what_is_said();
        let begins = self.things.begins_to_sound(bank);
        let around = self.things.goes_on_sounding(&self.world, bank);
        for (id, at, strength) in begins {
            let sound = self.play_from_the_bank(id, at);
            if strength < Fx::ONE {
                let sound = self.edit::<PlaySound>(sound);
                sound.gain *= strength;
            }
        }
        let placed = self.world.query::<Placed>().into_iter();
        let wanted = placed.map(|(entity, placed)| {
            let sounding = around.iter().position(|it| it.id == placed.id);
            (entity, sounding)
        });
        let wanted: Vec<(Entity, Option<usize>)> = wanted.collect();
        for (entity, sounding) in wanted {
            let now = self.world.get::<SoundEmitter>(entity).map(|it| it.sound);
            let Some(wanted) = sounding.map(|place| &around[place]) else {
                if now.is_some() {
                    self.world
                        .remove::<SoundEmitter>(entity)
                        .expect("Cellar::new registers every component");
                }
                continue;
            };
            put(&mut self.world, entity, wanted.at);
            let is_missing = wanted.is_loop && now != Some(wanted.sound);
            if is_missing || wanted.starts && !wanted.is_loop {
                let mut emitter =
                    audio::emitter(&self.plan.rules.bank, &mut self.sound_rng, wanted.sound)
                        .expect("a placed sound is one recording");
                emitter.gain = wanted.volume;
                put(&mut self.world, entity, emitter);
            }
        }
    }

    fn show_the_meters(&mut self) {
        let Some(states) = self.world.get::<MeterStates>(self.player).cloned() else {
            return;
        };
        let value = |name: &str| states.get(name).map(|state| state.value());
        let (bank, rng) = (&self.plan.rules.bank, &mut self.sound_rng);
        let emitter = |file: &str| {
            let sound = sounds::placed(bank, file, Fx::ZERO, true)?;
            audio::emitter(bank, rng, sound).ok()
        };
        let meters = &self.plan.meters;
        meters::show(&mut self.world, self.player, meters, value, emitter)
            .expect("Cellar::new registers every component");
    }

    pub fn shown_meters(&self) -> Option<&ShownMeters> {
        self.world.get(self.player)
    }

    fn make_noise(&mut self, loudness: Fx) {
        let mut heard = Noise::new(*self.player(), loudness);
        heard.instigator = Some(self.player);
        noise::emit(&mut self.world, heard);
    }

    fn is_too_wet_for_the_lamp(&self) -> bool {
        let objects = self.things.objects();
        objects.puts_out_his_lamp(&self.world, self.eye())
    }

    fn apply(&mut self, command: Command) {
        if command == Command::Restart {
            *self = Cellar::among(self.levels.clone(), self.sound_rng.clone());
            return;
        }
        if let Command::Console(line) = command {
            self.hear_the_console(line);
            return;
        }
        if self.outcome() != Outcome::Playing {
            return;
        }
        let needs_his_eyes = matches!(
            command,
            Command::Look { .. } | Command::Lamp | Command::Jump
        );
        if self.is_reading() && needs_his_eyes {
            return;
        }
        if self.is_leaving() && command == Command::Use {
            return;
        }
        if let Command::Look { yaw, pitch } = command
            && self.things.objects().is_handling()
        {
            self.things.objects_mut().move_hand(yaw, pitch);
            return;
        }
        if let Command::Look { yaw, pitch } = command
            && self.things.objects_mut().move_the_pointer(yaw, pitch)
        {
            return;
        }
        let mover = self.edit::<Mover>(self.player);
        match command {
            Command::Move { forward, right } => {
                (mover.forward, mover.right, mover.lean) = (forward, right, [0, 0]);
            }
            Command::Lean { forward, right } => {
                (mover.forward, mover.right, mover.lean) = (0, 0, [forward, right]);
            }
            Command::Run(on) => mover.running = on,
            Command::Crouch(on) => mover.crouching = on && tuning::MAY_CROUCH,
            Command::Jump => self.jumps = tuning::MAY_JUMP,
            Command::Look { yaw, pitch } => mover.turn(&tuning::WALKER, yaw, pitch),
            Command::Lamp if self.is_too_wet_for_the_lamp() => {}
            Command::Lamp => {
                let lamp = self.edit::<Lamp>(self.player);
                lamp.on = !lamp.on;
                self.play("lamp", *self.player());
                self.make_noise(tuning::LAMP_LOUDNESS);
            }
            Command::Use => self.use_nearby(),
            Command::NotSaved { place } => {
                self.things.give_back_a_use(&mut self.world, place);
            }
            Command::Restart | Command::Console(_) => {}
            Command::Pack => self.put_on_screen(OnScreen::Pack),
            Command::Journal => self.put_on_screen(OnScreen::Journal),
            Command::Page(number) => self.put_on_screen(OnScreen::Page(number.into())),
            Command::Close => self.things.close_the_screen(),
            Command::UseItem(_) | Command::Combine { .. } | Command::Drop(_) => {
                self.handle(command);
            }
            Command::LetGo | Command::Throw | Command::Turn { .. } | Command::Farther { .. } => {
                self.move_what_he_holds(command);
            }
        }
    }

    fn hear_the_console(&mut self, line: Line) {
        if !IS_BUILT_IN {
            return;
        }
        let words = line.words();
        let (name, rest) = words.split_first().expect("a line has a word");
        if let Some(ours) = OURS.iter().find(|order| order.name == name) {
            let answer = (ours.run)(self, rest);
            self.things.objects_mut().answer_in_the_console(answer);
            return;
        }
        let plan = self.plan.clone();
        let here = Here {
            feet: *self.player(),
            yaw: self.player::<Mover>().yaw,
            world: &mut self.world,
            meters: &plan.meters,
            levels: &self.levels.files(),
        };
        let at = match self.things.hear_the_console(line, here) {
            Asked::Nothing => return,
            Asked::StandAt(at) => at,
            Asked::FindAFooting => *self.player(),
        };
        let is_through = self.things.objects().is_flying();
        let room = self.plan.solids.room_to_stand(&self.physics, at);
        let feet = room.or(Some(at).filter(|_| is_through));
        let Some(feet) = feet else {
            let why = "there is no room to stand there, so he stays".to_string();
            self.things.objects_mut().answer_in_the_console(Err(why));
            return;
        };
        let objects = self.things.objects_mut();
        objects.let_go(&mut self.world, &mut self.physics);
        objects.let_go_of_the_climb();
        *self.edit(self.player) = feet;
        *self.edit(self.player) = CharacterMovement::standing(&tuning::body(), feet);
    }

    pub fn fill_the_lamp(&mut self, words: &[String]) -> Result<String, String> {
        let seconds = words.first().and_then(|word| word.parse::<u16>().ok());
        let seconds = seconds.ok_or("it is: lamp SECONDS")?;
        let charge = self.edit::<Charge>(self.player);
        charge.fill(u32::from(seconds) * tuning::TICKS_PER_SECOND);
        Ok("the lamp has oil".to_string())
    }

    fn put_on_screen(&mut self, wanted: OnScreen) {
        if self.on_screen() == Some(wanted) {
            self.things.close_the_screen();
        } else {
            self.things.put_on_screen(&self.world, wanted);
        }
    }

    fn handle(&mut self, command: Command) {
        let at: Location = *self.player();
        let yaw = Fx::from_ratio(self.player::<Mover>().yaw.into(), 100);
        let forward = Axes::from_degrees(Fx::ZERO, yaw, Fx::ZERO).forward;
        let (objects, world) = (self.things.objects_mut(), &mut self.world);
        match command {
            Command::UseItem(row) => {
                objects.use_carried(world, &self.plan.meters, row.into(), at);
            }
            Command::Combine { row, with } => {
                objects.combine_carried(world, (row.into(), with.into()), at);
            }
            Command::Drop(row) => {
                let place = place_to_drop(&self.physics, at, forward);
                objects.drop_carried(world, row.into(), place);
            }
            _ => {}
        }
    }

    fn move_what_he_holds(&mut self, command: Command) {
        let view = self.aims().view;
        let (objects, physics) = (self.things.objects_mut(), &mut self.physics);
        let world = &mut self.world;
        match command {
            Command::LetGo => objects.let_go(world, physics),
            Command::Throw => objects.throw(world, physics, &view),
            Command::Turn { yaw, pitch } => objects.turn_held(yaw, pitch),
            Command::Farther { notches } => objects.hold_farther(notches),
            _ => {}
        }
    }

    pub fn holds(&self) -> Option<&str> {
        self.things.objects().in_his_hand()
    }

    fn body(&self) -> CharacterTuning {
        self.things.objects().his_body(tuning::body())
    }

    fn climbs_or_lets_go(&mut self, player: &things::Player) -> bool {
        let body = self.body();
        let mut movement: CharacterMovement = *self.player();
        let (world, physics) = (&mut self.world, &mut self.physics);
        let things = &mut self.things;
        let begins = things.climb(world, physics, player, &body, &mut movement);
        *self.edit(self.player) = movement;
        if self.things.objects().is_climbing() {
            self.edit::<Mover>(self.player).crouching = false;
        }
        begins
    }

    fn use_nearby(&mut self) {
        let player = self.aims();
        if self.climbs_or_lets_go(&player) {
            return;
        }
        let (world, physics) = (&mut self.world, &mut self.physics);
        let is_empty = world.query::<Placed>().is_empty();
        if !is_empty && self.things.grab(world, physics, &player) {
            return;
        }
        let oil = self.things.use_looked_at(world, physics, &player);
        self.edit::<Charge>(self.player).fill(oil);
    }

    fn end_as_the_level_says(&mut self) {
        match self.things.ending().map(|ending| ending.won) {
            Some(true) => self.end(Outcome::Escaped, "escaped"),
            Some(false) => self.end(Outcome::Caught, "caught"),
            None => {}
        }
    }

    fn end(&mut self, outcome: Outcome, sound: &str) {
        self.edit::<Player>(self.player).outcome = outcome;
        self.play(sound, *self.player());
    }

    fn walk(&mut self) {
        let mut mover: Mover = *self.player();
        let wanted = mover;
        if self.is_reading() {
            (mover.forward, mover.right, mover.lean) = (0, 0, [0, 0]);
        }
        let stride = self.walk_among_solids(&mut mover);
        *self.edit(self.player) = Mover {
            forward: wanted.forward,
            right: wanted.right,
            lean: wanted.lean,
            ..mover
        };
        *self.edit(self.player) = stride.to;
        if !stride.footfall {
            return;
        }
        let gait = self.gait();
        let him = (stride.to, self.eye());
        let objects = self.things.objects_mut();
        let wet = objects.wet_step(&self.world, &tuning::body(), him, gait.loudness());
        if !wet.is_some_and(|step| step.was_heard) {
            match gait {
                Gait::Crouching => {
                    self.play_softly("step_walk", stride.to, tuning::CROUCHED_STEP_VOLUME);
                }
                Gait::Walking => drop(self.play("step_walk", stride.to)),
                Gait::Running => drop(self.play("step_run", stride.to)),
            }
        }
        self.make_noise(wet.map_or(gait.loudness(), |step| step.loudness));
    }

    fn drown_the_lamp(&mut self) {
        let is_drowned = self.player::<Lamp>().on && self.is_too_wet_for_the_lamp();
        if is_drowned {
            self.edit::<Lamp>(self.player).on = false;
            self.play("lamp", *self.player());
        }
    }

    fn walk_among_solids(&mut self, mover: &mut Mover) -> Stride {
        let objects = self.things.objects();
        objects.turn_to_what_he_climbs(&tuning::WALKER, mover);
        objects.turn_to_where_he_looks_out(&tuning::WALKER, mover);
        let mut movement: CharacterMovement = *self.player();
        let mut feet: Location = *self.player();
        let body = self.body();
        let stands_up_to_jump = self.jumps && movement.on_ground();
        let input = CharacterInput {
            forward: mover.forward,
            right: mover.right,
            lean: leaning(mover.lean),
            yaw: Fx::from_ratio(mover.yaw.into(), 100),
            pitch: Fx::from_ratio(mover.pitch.into(), 100),
            running: mover.running,
            crouching: mover.crouching && !stands_up_to_jump,
            jumping: self.jumps,
        };
        let view = self.aims().view;
        let physics = &mut self.physics;
        let objects = self.things.objects_mut();
        let speed = body.speed(movement.size, input.running);
        let way = input.direction();
        let [ahead, aside] = input.lean.unwrap_or([
            Fx::from_int(input.forward.into()),
            Fx::from_int(input.right.into()),
        ]);
        let walk = Walk {
            feet,
            forward: ahead,
            right: aside,
            wanted: Location::new(way.x * speed, way.y * speed, Fx::ZERO),
        };
        objects.hold_on(&mut self.world, physics, &view, &walk);
        let passenger = Passenger {
            tuning: &body,
            movement: &movement,
            feet,
        };
        objects
            .drive_lifts(&mut self.world, physics, Some(passenger))
            .expect("a lift keeps its body");
        physics.step();
        let him = (&mut movement, &mut feet);
        let step = objects.move_the_player(&self.world, physics, &body, him, &input);
        mover.crouching &= !step.jumped;
        objects
            .after_physics(&mut self.world, physics, &body, feet)
            .expect("a loose thing was put down before");
        if !movement.on_ground() && is_out_of_the_world(physics, feet) {
            feet = self.plan.start;
            movement = CharacterMovement::standing(&body, feet);
        }
        let walked = if movement.on_ground() || step.swam {
            step.travelled
        } else {
            Fx::ZERO
        };
        *self.edit(self.player) = movement;
        let landed_at = step.landed_at.filter(|at| *at >= tuning::HEARD_LANDING);
        if let Some(speed) = landed_at {
            let loudness = tuning::landing_loudness(speed);
            let volume = loudness.clamp(tuning::LEAST_LANDING_VOLUME, Fx::ONE);
            self.play_softly("step_run", feet, volume);
            self.make_noise(loudness);
        }
        let length = Gait::of(mover, &movement).stride_cm(step.swam);
        Stride {
            to: feet,
            footfall: footfall(&mut mover.stride, walked, length),
        }
    }

    fn burn(&mut self) {
        if self.lamp_shines() {
            self.edit::<Charge>(self.player).drain(1);
        }
    }

    pub fn is_leaving(&self) -> bool {
        self.outcome() == Outcome::Playing && self.things.is_leaving()
    }

    pub fn shelf(&self) -> &Shelf {
        &self.shelf
    }

    fn go_to_another_level(&mut self, rng: &mut Rng) {
        let objects = self.things.objects_mut();
        objects.let_go(&mut self.world, &mut self.physics);
        objects.let_go_of_the_climb();
        let Some(crossing) = self.things.run_on_leaving(&mut self.world, rng) else {
            return;
        };
        let plan = self.levels.get(&crossing.into).cloned();
        let plan = plan.expect("the exits of a level are tried when it is read");
        let mut next = Cellar::in_level(self.levels.clone(), plan, self.sound_rng.clone());
        let (is_return, met) = self
            .hand_over_to(&mut next, &crossing)
            .unwrap_or_else(|error| panic!("{error}"));
        let arrival = next.arrive(&crossing);
        let arriving = Arriving {
            from: self.plan.file().as_str(),
            sound: &arrival.sound,
            is_return,
            saves: next.plan.saving != Saving::Menu,
        };
        let feet: Location = *next.player();
        next.things.arrive(&mut next.world, feet, &arriving);
        let open = (&mut next.world, &mut next.physics);
        next.things
            .nobody_behind_the_door(&mut next.shelf, &crossing, feet, open, &met);
        *self = next;
        self.sound_the_things();
    }

    fn hand_over_to(
        &mut self,
        next: &mut Cellar,
        crossing: &Crossing,
    ) -> Result<(bool, BTreeSet<String>), SaveError> {
        let feet: Location = *self.player();
        next.shelf = std::mem::take(&mut self.shelf);
        std::mem::swap(&mut next.takes, &mut self.takes);
        let (before, things) = (&mut self.things, &mut next.things);
        let open = (&mut self.world, &mut self.physics);
        let met = before.who_follows(&mut next.shelf, crossing, feet, open, things);
        let (world, physics) = (&mut self.world, &mut self.physics);
        let carried = before.put_away(&mut next.shelf, self.player, world, physics)?;
        let player = (next.player, carried);
        let (world, physics) = (&mut next.world, &mut next.physics);
        let is_return = things.take_out(&mut next.shelf, player, world, physics, before)?;
        Ok((is_return, met))
    }

    fn at_the_start(&self) -> Arrival {
        Arrival {
            at: self.plan.start,
            yaw: Fx::from_ratio(self.plan.facing.into(), 100),
            sound: String::new(),
        }
    }

    fn arrive(&mut self, crossing: &Crossing) -> Arrival {
        let arrival = self.things.arrival(&crossing.arrives_at);
        let arrival = arrival.map(|mut arrival| {
            if arrival.sound.is_empty() {
                arrival.sound.clone_from(&crossing.sound);
            }
            arrival
        });
        let arrival = arrival.unwrap_or_else(|| Arrival {
            sound: crossing.sound.clone(),
            ..self.at_the_start()
        });
        let feet = self.plan.solids.room_to_stand(&self.physics, arrival.at);
        let feet = feet.unwrap_or(self.plan.start);
        let yaw = arrival.yaw_in_hundredths();
        *self.edit(self.player) = feet;
        *self.edit(self.player) = CharacterMovement::standing(&tuning::body(), feet);
        let mover = self.edit::<Mover>(self.player);
        *mover = Mover {
            forward: mover.forward,
            right: mover.right,
            lean: mover.lean,
            running: mover.running,
            crouching: mover.crouching,
            ..Mover::default()
        };
        mover.turn(&tuning::WALKER, yaw, 0);
        arrival
    }

    fn check_the_levels_put_away(&mut self) -> Result<(), SaveError> {
        let mut left = Vec::new();
        for away in self.shelf.away() {
            let gone = || SaveError::misfit(away.level(), "no exit leads there any more");
            let plan = self.levels.get(away.level()).ok_or_else(gone)?.clone();
            let rng = self.sound_rng.clone();
            let mut there = Cellar::in_level(self.levels.clone(), plan, rng);
            let progress = there
                .things
                .fits(away, &mut there.world, &mut there.physics)
                .map_err(|error| SaveError::misfit(away.level(), error))?;
            left.push((away.level().to_string(), progress));
        }
        for (level, progress) in left {
            self.shelf.knows_what_was_left(&level, progress);
        }
        Ok(())
    }

    fn who(&self) -> Who<'_> {
        let mover = self.player::<Mover>();
        Who {
            entity: self.player,
            yaw: mover.yaw,
            pitch: mover.pitch,
            meters: &self.plan.meters,
        }
    }

    fn laid_over(
        &self,
        level: &str,
        progress: &mut Progress,
        told: &mut Vec<String>,
    ) -> Option<Cellar> {
        let plan = self.levels.get(level)?.clone();
        let rng = self.sound_rng.clone();
        let mut there = Cellar::in_level(self.levels.clone(), plan.clone(), rng);
        let (world, physics) = (&mut there.world, &mut there.physics);
        let mut open = there.things.open_level(world, physics);
        progress.lay_over(&mut open, &plan.ground(), told);
        Some(there)
    }

    fn goes_on(&mut self, mut progress: Progress, told: &mut Vec<String>) {
        let plan = self.plan.clone();
        let is_a_page = |page: &PageRead| {
            let there = self.levels.get(&page.level);
            there.is_some_and(|plan| plan.words_of(&page.note).is_some())
        };
        let who = Who {
            entity: self.player,
            yaw: 0,
            pitch: 0,
            meters: &plan.meters,
        };
        let (world, player) = (&mut self.world, who.entity);
        let objects = self.things.objects_mut();
        self.shelf.goes_on(&progress, plan.file().as_str(), objects);
        progress.give_back_what_he_has((&mut *world, &*objects), &who, is_a_page, told);
        progress.give_back::<Player>(world, player, told);
        progress.give_back::<Lamp>(world, player, told);
        progress.give_back::<Charge>(world, player, told);
        let open = self.things.open_level(world, &mut self.physics);
        let Standpoint { feet, yaw, pitch } = progress.goes_on_at(&open, &plan.ground());
        open.objects.stands_in_the_exits(open.world, feet);
        *self.edit(player) = feet;
        *self.edit(player) = CharacterMovement::standing(&tuning::body(), feet);
        let mover = self.edit::<Mover>(player);
        *mover = Mover::default();
        mover.turn(&tuning::WALKER, yaw, pitch);
        self.move_the_ears();
    }

    fn play_things(&mut self, rng: &mut Rng) {
        let feet: Location = *self.player();
        self.things
            .run(&mut self.world, &mut self.physics, feet, rng);
        let start = self.at_the_start();
        self.things
            .who_comes_in(&mut self.shelf, &mut self.world, &start);
        let goes_on = !self.things.objects().stands_still();
        if goes_on {
            self.walk();
            self.drown_the_lamp();
            self.burn();
        }
        let (player, lamp_shines) = (self.looks(), self.lamp_shines());
        if goes_on {
            self.things
                .hunt(&mut self.world, &self.physics, &player, lamp_shines);
            let is_running = self.gait() == Gait::Running;
            self.things.move_meters(
                &mut self.world,
                &self.physics,
                &self.plan.meters,
                &player,
                (lamp_shines, is_running),
            );
        } else {
            self.things.hear_later(&self.world);
        }
        self.things
            .look_around(&mut self.world, &self.physics, &player);
    }

    pub fn muffling(&self) -> Muffling<'_> {
        Muffling::new(&self.physics, tuning::WALLS_MUFFLE)
    }

    fn move_the_ears(&mut self) {
        let location = self.eye();
        let yaw = Fx::from_ratio(self.player::<Mover>().yaw.into(), 100);
        *self.edit(self.player) = Listener { location, yaw };
    }
}

impl Sim for Cellar {
    type Input = Command;

    fn step(&mut self, tick: u64, inputs: &[InputEvent<Command>], rng: &mut Rng) {
        audio::clear(&mut self.world);
        noise::clear(&mut self.world);
        self.things.begin_tick(tick);
        self.jumps = false;
        let leaves = self.is_leaving();
        for event in inputs {
            self.apply(event.input);
        }
        if self.outcome() == Outcome::Playing {
            if leaves && self.is_leaving() {
                self.go_to_another_level(rng);
            } else {
                self.play_things(rng);
                self.sound_the_things();
                self.show_the_meters();
            }
            self.end_as_the_level_says();
        } else {
            let player = self.edit::<Player>(self.player);
            player.ended_ticks = player.ended_ticks.saturating_add(1);
            meters::silence(&mut self.world);
        }
        self.move_the_ears();
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
        self.physics.hash_into(hasher);
        self.things.hash_into(hasher);
        self.takes.hash_into(hasher);
        let (state, stream) = self.sound_rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(stream);
        self.shelf.hash_into(hasher);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.save(parts)?;
        self.physics.save(parts)?;
        self.things.save(parts)?;
        parts.put("sound", &(&self.takes, &self.sound_rng))?;
        self.shelf.save(parts)
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        let shelf = Shelf::load(parts)?;
        let here = shelf.here().unwrap_or(self.levels.first().file().as_str());
        if here != self.plan.file().as_str() {
            let plan = self.levels.get(here).cloned();
            let plan =
                plan.ok_or_else(|| SaveError::misfit(here, "no exit leads there any more"))?;
            *self = Cellar::in_level(self.levels.clone(), plan, self.sound_rng.clone());
        }
        self.shelf = shelf;
        self.check_the_levels_put_away()?;
        self.world.load(parts)?;
        let meters = self.world.get::<MeterStates>(self.player);
        if meters.is_some_and(|it| !it.fits(&self.plan.meters)) {
            let changed = "they are other ones now";
            return Err(SaveError::misfit("the meters", changed));
        }
        self.physics.load(parts)?;
        self.things.load(parts, &self.world, &mut self.physics)?;
        self.things.know_who_is_here(&self.shelf);
        (self.takes, self.sound_rng) = parts.take("sound")?;
        Ok(())
    }

    fn progress(&self) -> Result<Option<Parts>, SaveError> {
        let here = (&self.world, self.things.objects());
        let level = self.plan.file().as_str();
        Progress::of(&self.shelf, level, here, &self.who())
            .keep::<Player>(&self.world, self.player)?
            .keep::<Lamp>(&self.world, self.player)?
            .keep::<Charge>(&self.world, self.player)?
            .into_parts()
            .map(Some)
    }

    fn with_progress(&self, parts: Parts, told: &mut Vec<String>) -> Result<Cellar, SaveError> {
        let mut progress = Progress::read(parts, told)?;
        let mut here = progress.here().to_string();
        if self.levels.get(&here).is_none() {
            let first = self.levels.first().file().as_str();
            told.push(format!("{here} is gone, so he goes on in {first}"));
            here = first.to_string();
        }
        let gone = || SaveError::Missing(here.clone());
        let next = self.laid_over(&here, &mut progress, told);
        let mut next = next.ok_or_else(gone)?;
        for level in progress.levels().into_iter().filter(|it| *it != here) {
            let Some(mut there) = self.laid_over(&level, &mut progress, told) else {
                told.push(format!("{level} is gone, so it is left out"));
                continue;
            };
            let (world, physics) = (&mut there.world, &mut there.physics);
            let things = &mut there.things;
            things.put_away(&mut next.shelf, there.player, world, physics)?;
        }
        next.goes_on(progress, told);
        Ok(next)
    }
}

impl Playable for Cellar {
    fn start(seed: u64) -> Cellar {
        Cellar::at(seed, Place::default()).unwrap_or_else(|error| panic!("{error}"))
    }

    fn start_at(seed: u64, start: &str) -> Result<Cellar, String> {
        Cellar::at(seed, Place::named(start))
    }

    fn world(&self) -> &World {
        &self.world
    }

    fn glance(&self) -> Option<Glance> {
        Some(Cellar::glance(self))
    }

    fn minds(&self) -> Option<Vec<CreatureMind>> {
        Some(Cellar::minds(self))
    }

    fn be_watched(&mut self, by: Option<&Watched>) {
        Cellar::be_watched(self, by);
    }

    fn script(&self, file: &str) -> Option<&str> {
        let file = AssetPath::new(file).ok()?;
        let here = self.plan.project().script(&file);
        here.or_else(|| {
            let levels = self.levels.files().into_iter();
            levels
                .filter_map(|level| self.levels.get(level.as_str()))
                .find_map(|plan| plan.project().script(&file))
        })
    }

    fn values(&self, object: Option<&str>) -> Option<Values> {
        Some(Cellar::values(self, object))
    }

    fn picture(&self, tick: u64) -> Scene3 {
        look::scene(self, tick, look::eye(self))
    }

    fn overlay(
        &self,
        _tick: u64,
        _log: &InputLog<Command>,
        (width, height): (u32, u32),
    ) -> Vec<PixelRect> {
        let mut canvas = Canvas::new(width, height);
        words(&mut canvas, self, &Hints::default());
        canvas.rects
    }

    fn mixer() -> Mixer {
        sounds::mixer()
    }

    fn assets() -> Option<&'static AssetSet> {
        Some(&ASSETS)
    }

    fn sound(mixer: &mut Mixer, cellar: &Cellar) -> Block {
        mixer.wear(sounds::heard(&cellar.plan.rules));
        let music = cellar.music();
        let muffling = cellar.muffling();
        mixer.render_in(
            &cellar.world,
            &cellar.surroundings(&muffling, music.as_ref()),
        )
    }
}

fn is_out_of_the_world(physics: &PhysicsWorld, feet: Location) -> bool {
    let margin = Fx::from_int(tuning::OUT_OF_THE_WORLD_CM);
    let lowest = physics.lowest_solid();
    lowest.is_some_and(|lowest| feet.z < lowest - margin)
}

fn put<T: Component>(world: &mut World, entity: Entity, component: T) {
    world
        .insert(entity, component)
        .expect("Cellar::new registers every component");
}
