use std::collections::BTreeSet;
use std::sync::Arc;

use tickora_app::Place;
use tickora_app::canvas::Canvas;
use tickora_app::pack_page::{Carried, Contents};
use tickora_assets::AssetSet;
use tickora_audio::component::{self as audio, Listener, PlaySound, SoundEmitter};
use tickora_audio::{Block, Mixer, Mood, MusicCue, Occluder, SoundId, Surroundings, TakeHistory};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputEvent, InputLog};
use tickora_core::noise::{self, Hearing, Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::Sim;
use tickora_mcp::Playable;
pub use tickora_objects::Wanted;
use tickora_objects::way::{Around, Muffling};
use tickora_objects::{
    Arrival, Arriving, Crossing, Journal, MeterStates, OnScreen, Pack, Page, Placed, Shelf, Walk,
    Words, place_to_drop,
};
use tickora_physics::{
    Axes, Channel, CharacterInput, CharacterMovement, CharacterStep, CharacterTuning, Eye,
    Passenger, PhysicsWorld, QueryParams, Struck,
};
use tickora_play::interact::choose;
use tickora_play::mover::{footfall, is_free, leaning};
use tickora_play::{
    Charge, Grid, GridOccluder, Heard, Mode, Mover, Prompt, Quarry, Senses, Spot, Stalker, Stride,
    light,
};
use tickora_project::Saving;
use tickora_render::{PixelRect, Scene3};

use crate::assets::ASSETS;
use crate::command::Command;
use crate::game::{Hints, words};
use crate::layout::{CREATURE, DOOR, EXIT, FLASK, OPEN_DOOR, SHUT_DOOR};
use crate::level::{self, Levels, Plan};
use crate::parts::{Door, Flask, Gait, Lamp, Outcome, Player};
use crate::solid::Solids;
use crate::things::{self, Subtitle, Things};
use crate::{look, sounds, tuning};

const TURN_PER_TICK: i32 = 500;
const CHECKPOINT_WAITS: &str = "checkpoint_waits";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    TakeFlask(Entity),
    OpenDoor,
    ShutDoor,
    DoorBlocked,
    ClimbOut,
    Save,
}

impl Action {
    pub fn prompt(self) -> Prompt {
        match self {
            Action::TakeFlask(_) => Prompt::offer("fill the lamp"),
            Action::OpenDoor => Prompt::offer("open the door"),
            Action::ShutDoor => Prompt::offer("shut the door"),
            Action::DoorBlocked => Prompt::notice("something is in the doorway"),
            Action::ClimbOut => Prompt::offer("climb out"),
            Action::Save => Prompt::offer("save the game"),
        }
    }
}

pub struct Cellar {
    levels: Arc<Levels>,
    shelf: Shelf,
    plan: Arc<Plan>,
    grid: Grid,
    physics: Option<PhysicsWorld>,
    things: Option<Things>,
    world: World,
    player: Entity,
    creature: Option<Entity>,
    door: Option<Entity>,
    sound_rng: Rng,
    takes: TakeHistory,
    passed: BTreeSet<String>,
    checkpoint_waits: bool,
    wanted: Vec<Wanted>,
}

impl Cellar {
    pub fn new(plan: Arc<Plan>, sound_rng: Rng) -> Cellar {
        Cellar::among(Arc::new(Levels::only(plan)), sound_rng)
    }

    pub fn among(levels: Arc<Levels>, sound_rng: Rng) -> Cellar {
        let first = levels.first().clone();
        Cellar::in_level(levels, first, sound_rng)
    }

    fn in_level(levels: Arc<Levels>, plan: Arc<Plan>, sound_rng: Rng) -> Cellar {
        let grid = plan.grid.clone();
        let mut world = World::new();
        world.register::<Player>();
        world.register::<Lamp>();
        world.register::<Door>();
        world.register::<Flask>();
        world.register::<Gait>();
        world.register::<Mover>();
        world.register::<Charge>();
        world.register::<Stalker>();
        noise::register(&mut world);
        audio::register(&mut world);
        let player = world.spawn();
        put(&mut world, player, plan.start);
        let mut place = |mark: &str| {
            let tile = grid.marked(mark).into_iter().next()?;
            let entity = world.spawn();
            put(&mut world, entity, grid.centre(tile));
            Some((entity, tile))
        };
        let [creature, door] = [CREATURE, DOOR].map(&mut place);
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
        if !plan.items.is_empty() && !plan.has_letters {
            world.register::<Pack>();
            put(&mut world, player, Pack::default());
        }
        if !plan.meters.is_empty() {
            world.register::<MeterStates>();
            put(&mut world, player, MeterStates::at_start(&plan.meters));
        }
        if levels.are_several() || plan.has_notes() {
            world.register::<Journal>();
            put(&mut world, player, Journal::default());
        }
        if let Some((creature, tile)) = creature {
            put(&mut world, creature, Stalker::at(tile));
            put(&mut world, creature, Gait::default());
            let range = Fx::from_int(tuning::CREATURE_HEARS_CM);
            put(&mut world, creature, Hearing { range });
        }
        if let Some((door, _)) = door {
            put(&mut world, door, Door::default());
        }
        for tile in grid.marked(FLASK) {
            let flask = world.spawn();
            put(&mut world, flask, grid.centre(tile));
            put(&mut world, flask, Flask);
        }
        let mut cellar = Cellar {
            levels,
            shelf: Shelf::default(),
            plan,
            grid,
            physics: None,
            things: None,
            world,
            player,
            creature: creature.map(|(creature, _)| creature),
            door: door.map(|(door, _)| door),
            sound_rng,
            takes: TakeHistory::new(),
            passed: BTreeSet::new(),
            checkpoint_waits: false,
            wanted: Vec::new(),
        };
        let room = cellar.world.spawn();
        cellar.play_forever("cellar", room);
        if let Some(creature) = cellar.creature {
            cellar.play_forever("creature_breath", creature);
        }
        cellar.make_solid();
        cellar.move_the_ears();
        cellar
    }

    fn make_solid(&mut self) {
        let plan = self.plan.clone();
        let Some(solids) = &plan.solids else {
            return;
        };
        self.world.register::<CharacterMovement>();
        let movement = CharacterMovement::standing(&tuning::body(), plan.start);
        put(&mut self.world, self.player, movement);
        let mut physics = solids.physics();
        let seed = self.sound_rng.raw_parts().0;
        self.things = Things::open(&plan, &mut self.world, &mut physics, seed);
        self.physics = Some(physics);
        self.hang_the_door();
    }

    fn hang_the_door(&mut self) {
        let shut = self.door::<Door>().is_some_and(|door| !door.open);
        if let Some((physics, door)) = self.physics.as_mut().zip(self.door) {
            physics.remove_body(door);
            if shut {
                Solids::shut_door(physics, door, &self.grid);
            }
        }
    }

    pub fn eye(&self) -> Location {
        let feet: Location = *self.player();
        if self.physics.is_some() {
            return self.player::<CharacterMovement>().eye(feet);
        }
        Location::new(feet.x, feet.y, Fx::from_int(tuning::EYES_CM))
    }

    pub fn at(seed: u64, place: Place) -> Result<Cellar, String> {
        let levels = Arc::new(level::open_all(place)?);
        Ok(Cellar::among(levels, audio::audio_rng(seed)))
    }

    pub fn change(&mut self, place: Place) -> Result<(), String> {
        let refused = || "This level takes changes when it starts".to_string();
        let things = self.things.as_mut().ok_or_else(refused)?;
        let first = self.levels.first();
        let is_here = first.file() == self.plan.file();
        let plan = Arc::new(first.changed(place)?);
        self.levels = Arc::new(self.levels.with_first(plan.clone()));
        if is_here {
            things.change(&plan);
            self.plan = plan;
        }
        Ok(())
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn wanted_saves(&self) -> &[Wanted] {
        match &self.things {
            Some(things) => things.wanted_saves(),
            None => &self.wanted,
        }
    }

    pub fn page(&self) -> Option<Page<'_>> {
        self.things.as_ref()?.objects().page()
    }

    pub fn on_screen(&self) -> Option<OnScreen> {
        self.things.as_ref()?.objects().on_screen()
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
        let things = self.things.as_ref();
        let keys = things.map(|things| things.objects().keys_in_hand(&self.world));
        Contents {
            rows: held
                .iter()
                .map(|held| row(held).unwrap_or_default())
                .collect(),
            keys: keys.unwrap_or_default(),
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
        let things = self.things.as_ref();
        things.map_or(Vec::new(), |it| it.subtitles(&self.world, self.eye()))
    }

    pub fn message(&self) -> Option<(&str, u64)> {
        self.things.as_ref()?.message()
    }

    pub fn ending_text(&self) -> Option<&str> {
        let ending = self.things.as_ref()?.ending()?;
        Some(ending.text.as_str()).filter(|text| !text.is_empty())
    }

    pub fn what_there_is(&self) -> &World {
        &self.world
    }

    pub fn used_places(&self) -> &[u16] {
        self.things.as_ref().map_or(&[], Things::used_places)
    }

    pub fn things(&self) -> Option<&Things> {
        self.things.as_ref()
    }

    pub fn prompt(&self) -> Option<Prompt> {
        match self.things.as_ref().zip(self.physics.as_ref()) {
            Some((things, physics)) => things.prompt(&self.world, physics, &self.looks()),
            None => self.action().map(Action::prompt),
        }
    }

    fn looks(&self) -> things::Player {
        let mover = self.player::<Mover>();
        let [pitch, yaw] = [mover.pitch, mover.yaw].map(|turn| Fx::from_ratio(turn.into(), 100));
        let at = self.eye();
        let movement = self.world.get::<CharacterMovement>(self.player);
        let floor = movement.and_then(|it| it.floor).map(|floor| floor.struck);
        things::Player {
            feet: *self.player(),
            eye: at,
            gaze: Axes::from_degrees(pitch, yaw, Fx::ZERO).forward,
            view: Eye { at, pitch, yaw },
            stands_on: match floor {
                Some(Struck::Body(entity)) => Some(entity),
                _ => None,
            },
        }
    }

    fn is_reading(&self) -> bool {
        let things = self.things.as_ref();
        things.is_some_and(|things| things.objects().is_reading())
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn physics(&self) -> Option<&PhysicsWorld> {
        self.physics.as_ref()
    }

    pub fn player<T: Component>(&self) -> &T {
        self.get(self.player)
    }

    pub fn creature<T: Component>(&self) -> Option<&T> {
        self.creature.map(|creature| self.get(creature))
    }

    pub fn door<T: Component>(&self) -> Option<&T> {
        self.door.map(|door| self.get(door))
    }

    pub fn flasks(&self) -> Vec<(Entity, Location)> {
        let flasks = self.world.query2::<Flask, Location>();
        flasks.into_iter().map(|(e, _, at)| (e, *at)).collect()
    }

    pub fn outcome(&self) -> Outcome {
        self.player::<Player>().outcome
    }

    pub fn mood(&self) -> Mood {
        if let Some(things) = &self.things {
            return things.objects().mood(&self.world);
        }
        match self.creature::<Stalker>().map(|it| it.mode) {
            Some(Mode::Hunt) => Mood::Hunted,
            Some(Mode::Investigate | Mode::Search) => Mood::Searched,
            _ => Mood::Calm,
        }
    }

    fn surroundings<'a>(&self, occluder: &'a dyn Occluder) -> Surroundings<'a> {
        let is_playing = self.outcome() == Outcome::Playing;
        let score = self.plan.music().filter(|_| is_playing);
        let things = self.things.as_ref();
        Surroundings {
            occluder: Some(occluder),
            echo: things.and_then(|it| it.objects().echo_at(&self.world, self.eye())),
            music: score.map(|score| MusicCue {
                score,
                mood: self.mood(),
            }),
        }
    }

    pub fn lamp_shines(&self) -> bool {
        self.player::<Lamp>().on && !self.player::<Charge>().is_empty()
    }

    pub fn action(&self) -> Option<Action> {
        if self.outcome() != Outcome::Playing {
            return None;
        }
        let flasks = self
            .flasks()
            .into_iter()
            .map(|(flask, at)| Spot::item(Action::TakeFlask(flask), at, tuning::FLASK_REACH_CM));
        let tile = |mark: &str, action: Action, reach: i32| {
            let tile = self.grid.marked(mark).into_iter().next()?;
            Some(Spot::tile(action, &self.grid, tile, reach))
        };
        let door = self.door::<Door>().and_then(|door| {
            let action = match (door.open, self.doorway_is_clear()) {
                (false, _) => Action::OpenDoor,
                (true, true) => Action::ShutDoor,
                (true, false) => Action::DoorBlocked,
            };
            tile(DOOR, action, tuning::DOOR_REACH_CM)
        });
        let exit = tile(EXIT, Action::ClimbOut, tuning::EXIT_REACH_CM);
        let places = match self.plan.saving {
            Saving::Places => self.plan.save_places.as_slice(),
            Saving::Menu | Saving::Automatic => &[],
        };
        let places = places
            .iter()
            .map(|at| Spot::item(Action::Save, *at, tuning::SAVE_REACH_CM));
        choose(*self.player(), flasks.chain(exit).chain(door).chain(places))
    }

    fn doorway_is_clear(&self) -> bool {
        let mut shut = self.grid.clone();
        set_door(&mut shut, false);
        self.creature::<Location>()
            .into_iter()
            .chain([self.player()])
            .all(|at| is_free(&shut, tuning::WALKER.half_width_cm, at.x, at.y))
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

    fn play(&mut self, sound: &str, at: Location) {
        let id = sounds::BANK.id(sound).expect("the sound is in the table");
        self.play_from_the_bank(id, at);
    }

    fn play_from_the_bank(&mut self, id: SoundId, at: Location) -> Entity {
        let (world, rng) = (&mut self.world, &mut self.sound_rng);
        audio::play(world, &sounds::BANK, rng, &mut self.takes, id, at)
            .expect("the sound is in the bank")
    }

    fn play_forever(&mut self, sound: &str, source: Entity) {
        let id = sounds::BANK.id(sound).expect("the sound is in the table");
        let emitter = audio::emitter(&sounds::BANK, &mut self.sound_rng, id)
            .expect("a loop is one recording");
        put(&mut self.world, source, emitter);
    }

    fn sound_the_things(&mut self) {
        let Some(things) = &mut self.things else {
            return;
        };
        things.keep_what_is_said();
        let begins = things.begins_to_sound();
        let around = things.goes_on_sounding(&self.world);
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
                let mut emitter = audio::emitter(&sounds::BANK, &mut self.sound_rng, wanted.sound)
                    .expect("a placed sound is one recording");
                emitter.gain = wanted.volume;
                put(&mut self.world, entity, emitter);
            }
        }
    }

    fn make_noise(&mut self, loudness: Fx) {
        let mut heard = Noise::new(*self.player(), loudness);
        heard.instigator = Some(self.player);
        noise::emit(&mut self.world, heard);
    }

    fn apply(&mut self, command: Command) {
        if command == Command::Restart {
            *self = Cellar::among(self.levels.clone(), self.sound_rng.clone());
            return;
        }
        if self.outcome() != Outcome::Playing {
            return;
        }
        if self.is_reading() && matches!(command, Command::Look { .. } | Command::Lamp) {
            return;
        }
        if self.is_leaving() && command == Command::Use {
            return;
        }
        if let (Command::Look { yaw, pitch }, Some(things)) = (command, &mut self.things)
            && things.objects().is_handling()
        {
            things.objects_mut().move_hand(yaw, pitch);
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
            Command::Look { yaw, pitch } => mover.turn(&tuning::WALKER, yaw, pitch),
            Command::Lamp => {
                let lamp = self.edit::<Lamp>(self.player);
                lamp.on = !lamp.on;
                self.play("lamp", *self.player());
                self.make_noise(tuning::LAMP_LOUDNESS);
            }
            Command::Use => self.use_nearby(),
            Command::NotSaved { place } => {
                if let Some(things) = &mut self.things {
                    things.give_back_a_use(&mut self.world, place);
                }
            }
            Command::Restart => {}
            Command::Pack => self.put_on_screen(OnScreen::Pack),
            Command::Journal => self.put_on_screen(OnScreen::Journal),
            Command::Page(number) => self.put_on_screen(OnScreen::Page(number.into())),
            Command::Close => {
                if let Some(things) = &mut self.things {
                    things.close_the_screen();
                }
            }
            Command::UseItem(_) | Command::Combine { .. } | Command::Drop(_) => {
                self.handle(command);
            }
            Command::LetGo | Command::Throw | Command::Turn { .. } | Command::Farther { .. } => {
                self.move_what_he_holds(command);
            }
        }
    }

    fn put_on_screen(&mut self, wanted: OnScreen) {
        let is_open = self.on_screen() == Some(wanted);
        let Some(things) = &mut self.things else {
            return;
        };
        if is_open {
            things.close_the_screen();
        } else {
            things.put_on_screen(&self.world, wanted);
        }
    }

    fn handle(&mut self, command: Command) {
        let at: Location = *self.player();
        let yaw = Fx::from_ratio(self.player::<Mover>().yaw.into(), 100);
        let forward = Axes::from_degrees(Fx::ZERO, yaw, Fx::ZERO).forward;
        let Some((things, physics)) = self.things.as_mut().zip(self.physics.as_ref()) else {
            return;
        };
        let (objects, world) = (things.objects_mut(), &mut self.world);
        match command {
            Command::UseItem(row) => {
                objects.use_carried(world, &self.plan.meters, row.into(), at);
            }
            Command::Combine { row, with } => {
                objects.combine_carried(world, (row.into(), with.into()), at);
            }
            Command::Drop(row) => {
                let place = place_to_drop(physics, at, forward);
                objects.drop_carried(world, row.into(), place);
            }
            _ => {}
        }
    }

    fn move_what_he_holds(&mut self, command: Command) {
        let view = self.looks().view;
        let Some((things, physics)) = self.things.as_mut().zip(self.physics.as_mut()) else {
            return;
        };
        let (objects, world) = (things.objects_mut(), &mut self.world);
        match command {
            Command::LetGo => objects.let_go(world, physics),
            Command::Throw => objects.throw(world, physics, &view),
            Command::Turn { yaw, pitch } => objects.turn_held(yaw, pitch),
            Command::Farther { notches } => objects.hold_farther(notches),
            _ => {}
        }
    }

    pub fn holds(&self) -> Option<&str> {
        self.things.as_ref()?.objects().in_his_hand()
    }

    fn body(&self) -> CharacterTuning {
        let body = tuning::body();
        let things = self.things.as_ref();
        if self.plan.pushes_things() {
            body.among_loose_things()
        } else if things.is_some_and(|things| things.objects().has_lifts()) {
            CharacterTuning {
                rides: true,
                ..body
            }
        } else {
            body
        }
    }

    fn climbs_or_lets_go(&mut self, player: &things::Player) -> bool {
        let body = self.body();
        let Some((things, physics)) = self.things.as_mut().zip(self.physics.as_mut()) else {
            return false;
        };
        if things.objects().is_climbing() {
            things.objects_mut().let_go_of_the_climb();
            return true;
        }
        let movement = self.world.get::<CharacterMovement>(self.player);
        let Some(mut movement) = movement.copied() else {
            return false;
        };
        let begins = things.climb(&mut self.world, physics, player, &body, &mut movement);
        *self.edit(self.player) = movement;
        begins
    }

    fn use_nearby(&mut self) {
        let player = self.looks();
        if self.climbs_or_lets_go(&player) {
            return;
        }
        if let Some((things, physics)) = self.things.as_mut().zip(self.physics.as_mut())
            && !self.world.query::<Placed>().is_empty()
            && things.grab(&mut self.world, physics, &player)
        {
            return;
        }
        if let Some((things, physics)) = self.things.as_mut().zip(self.physics.as_ref()) {
            let oil = things.use_looked_at(&mut self.world, physics, &player);
            self.edit::<Charge>(self.player).fill(oil);
            return;
        }
        match self.action() {
            Some(Action::TakeFlask(flask)) => {
                self.world.despawn(flask);
                let charge = self.edit::<Charge>(self.player);
                charge.fill(charge.most);
                self.play("lamp", *self.player());
                self.make_noise(tuning::FLASK_LOUDNESS);
            }
            Some(Action::OpenDoor) => self.swing_door(true, "door_open"),
            Some(Action::ShutDoor) => self.swing_door(false, "door_close"),
            Some(Action::ClimbOut) => self.end(Outcome::Escaped, "escaped"),
            Some(Action::Save) => self.wanted.push(Wanted::ByHand),
            Some(Action::DoorBlocked) | None => {}
        }
    }

    fn swing_door(&mut self, open: bool, sound: &str) {
        let Some(door) = self.door else {
            return;
        };
        set_door(&mut self.grid, open);
        self.edit::<Door>(door).open = open;
        self.hang_the_door();
        self.play(sound, *self.get(door));
        self.make_noise(tuning::DOOR_LOUDNESS);
    }

    fn end_as_the_level_says(&mut self) {
        let ending = self.things.as_ref().and_then(Things::ending);
        match ending.map(|ending| ending.won) {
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
        let stride = if self.physics.is_some() {
            self.walk_among_solids(&mut mover)
        } else {
            mover.step(&tuning::WALKER, &self.grid, *self.player())
        };
        *self.edit(self.player) = Mover {
            forward: wanted.forward,
            right: wanted.right,
            lean: wanted.lean,
            ..mover
        };
        *self.edit(self.player) = stride.to;
        if stride.footfall && mover.running {
            self.play("step_run", stride.to);
            self.make_noise(tuning::RUN_LOUDNESS);
        } else if stride.footfall {
            self.play("step_walk", stride.to);
            self.make_noise(tuning::WALK_LOUDNESS);
        }
    }

    fn turn_to_what_he_climbs(&self, mover: &mut Mover) {
        let [pitch, yaw] = [mover.pitch, mover.yaw].map(|turn| Fx::from_ratio(turn.into(), 100));
        let things = self.things.as_ref();
        let view = things.and_then(|things| things.objects().climb_view(yaw, pitch));
        if let Some((to_yaw, to_pitch)) = view {
            let hundredths = |turn: Fx| (turn * Fx::from_int(100)).floor_to_int() as i32;
            mover.turn(
                &tuning::WALKER,
                hundredths(to_yaw - yaw),
                hundredths(to_pitch - pitch),
            );
        }
    }

    fn walk_among_solids(&mut self, mover: &mut Mover) -> Stride {
        self.turn_to_what_he_climbs(mover);
        let mut movement: CharacterMovement = *self.player();
        let mut feet: Location = *self.player();
        let body = self.body();
        let input = CharacterInput {
            forward: mover.forward,
            right: mover.right,
            lean: leaning(mover.lean),
            yaw: Fx::from_ratio(mover.yaw.into(), 100),
            running: mover.running,
            ..CharacterInput::default()
        };
        let view = self.looks().view;
        let physics = self.physics.as_mut().expect("the level has solid things");
        let mut objects = self.things.as_mut().map(Things::objects_mut);
        let speed = if input.running {
            body.run_speed
        } else {
            body.walk_speed
        };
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
        if let Some(objects) = &mut objects {
            objects.hold_on(&mut self.world, physics, &view, &walk);
            let passenger = Passenger {
                tuning: &body,
                movement: &movement,
                feet,
            };
            objects
                .drive_lifts(&mut self.world, physics, Some(passenger))
                .expect("a lift keeps its body");
        }
        physics.step();
        let slowed = objects.as_ref();
        let slowed = slowed.map_or(body, |it| it.slowed(physics, body, walk.wanted));
        let passes = objects.as_ref();
        let passes = passes.map_or_else(Vec::new, |it| it.not_in_his_way(&self.world));
        let on = QueryParams {
            channel: Channel::Characters,
            ignore: &passes,
        };
        let climbs = objects.as_mut().is_some_and(|objects| {
            let him = (&mut movement, &mut feet);
            objects.climb(&self.world, physics, &body, him, &input)
        });
        let step = if climbs {
            CharacterStep::default()
        } else {
            let step = movement.step(physics, &slowed, &mut feet, &input, &on);
            movement.press_down(physics, &body, feet, &step);
            movement.push_what_is_ahead(physics, &body, feet, &input, &on);
            step
        };
        if let Some(objects) = &mut objects {
            objects
                .after_physics(&mut self.world, physics, &body, feet)
                .expect("a loose thing was put down before");
        }
        if movement.fall_speed >= body.fastest_fall {
            feet = self.plan.start;
            movement = CharacterMovement::standing(&body, feet);
        }
        let walked = if movement.on_ground() {
            step.travelled
        } else {
            Fx::ZERO
        };
        *self.edit(self.player) = movement;
        if step
            .landed_at
            .is_some_and(|speed| speed >= tuning::HARD_LANDING)
        {
            self.play("step_run", feet);
            self.make_noise(tuning::RUN_LOUDNESS);
        }
        let length = if mover.running {
            tuning::WALKER.run_stride_cm
        } else {
            tuning::WALKER.walk_stride_cm
        };
        Stride {
            to: feet,
            footfall: footfall(&mut mover.stride, walked, length),
        }
    }

    fn hunt(&mut self, tick: u64, rng: &mut Rng) {
        noise::hear(&mut self.world, tick);
        let Some(creature) = self.creature else {
            return;
        };
        let at: Location = *self.player();
        let around = self.around();
        let under_a_lamp = self.plan.lamps.iter().any(|lamp| match &around {
            Some(around) => around.lights_up(lamp, tuning::BULB_REACH_CM),
            None => light::reaches(&self.grid, lamp, tuning::BULB_REACH_CM, &at),
        });
        let senses = Senses {
            quarry: Quarry {
                at,
                lit: self.lamp_shines() || under_a_lamp,
            },
            heard: Heard::this_tick(&self.world, creature, tick, self.player),
            shunned_light: None,
            drone: None,
        };
        let mut stalker: Stalker = *self.get(creature);
        let from = *self.get(creature);
        let yaw = self.get::<Gait>(creature).yaw;
        let (report, turn) = match &around {
            Some(around) => {
                let mut report = stalker.step(&tuning::CREATURE, around, from, senses, rng);
                report.to = around.on_the_floor(report.to);
                let turn = around.turn(&stalker, report.to, yaw, TURN_PER_TICK);
                (report, turn)
            }
            None => {
                let report = stalker.step(&tuning::CREATURE, &self.grid, from, senses, rng);
                (report, self.turn_on_tiles(&stalker, report.to, yaw))
            }
        };
        let gait = self.edit::<Gait>(creature);
        gait.yaw = (gait.yaw + turn).rem_euclid(36_000);
        gait.steps = gait.steps.wrapping_add(report.footfall.into());
        *self.edit(creature) = stalker;
        *self.edit(creature) = report.to;
        if report.alerted {
            self.play("creature_alert", report.to);
        }
        if report.footfall {
            self.play("creature_step", report.to);
        }
        if report.caught {
            self.end(Outcome::Caught, "caught");
        }
    }

    fn around(&self) -> Option<Around<'_>> {
        let solids = self.plan.solids.as_ref()?;
        let shut = self.door::<Door>().is_some_and(|door| !door.open);
        Some(Around {
            physics: self.physics.as_ref()?,
            nodes: solids.nodes(shut)?,
            creature: *self.creature()?,
            player: *self.player(),
            person: tuning::person(),
        })
    }

    fn turn_on_tiles(&self, stalker: &Stalker, at: Location, yaw: i32) -> i32 {
        let here = self.grid.tile_at(at.x, at.y);
        let wanted = match (
            here.row - stalker.facing.row,
            stalker.facing.column - here.column,
        ) {
            (0, 1..) => 9_000,
            (..=-1, _) => 18_000,
            (0, ..=-1) => 27_000,
            _ => 0,
        };
        let left = (wanted - yaw + 18_000).rem_euclid(36_000) - 18_000;
        left.clamp(-TURN_PER_TICK, TURN_PER_TICK)
    }

    fn burn(&mut self) {
        if self.lamp_shines() {
            self.edit::<Charge>(self.player).drain(1);
        }
    }

    pub fn is_leaving(&self) -> bool {
        let playing = self.outcome() == Outcome::Playing;
        playing && self.things.as_ref().is_some_and(Things::is_leaving)
    }

    pub fn shelf(&self) -> &Shelf {
        &self.shelf
    }

    fn go_to_another_level(&mut self, rng: &mut Rng) {
        let Some((things, physics)) = self.things.as_mut().zip(self.physics.as_mut()) else {
            return;
        };
        things.objects_mut().let_go(&mut self.world, physics);
        things.objects_mut().let_go_of_the_climb();
        let Some(crossing) = things.run_on_leaving(&mut self.world, rng) else {
            return;
        };
        let plan = self.levels.get(&crossing.into).cloned();
        let plan = plan.expect("the exits of a level are tried when it is read");
        let mut next = Cellar::in_level(self.levels.clone(), plan, self.sound_rng.clone());
        let (is_return, met) = self
            .hand_over_to(&mut next, &crossing)
            .unwrap_or_else(|error| panic!("{error}"));
        let arrival = next.arrive(&crossing);
        if let Some(things) = &mut next.things {
            let arriving = Arriving {
                from: self.plan.file().as_str(),
                sound: arrival.as_ref().map_or("", |it| &it.sound),
                is_return,
                saves: next.plan.saving != Saving::Menu,
            };
            let feet = *next.world.get(next.player).expect("he stands somewhere");
            things.arrive(&mut next.world, feet, &arriving);
            if let Some(physics) = &mut next.physics {
                let open = (&mut next.world, physics);
                things.nobody_behind_the_door(&mut next.shelf, &crossing, feet, open, &met);
            }
        }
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
        let apart = || SaveError::misfit("the level", "it has nothing solid");
        let here = self.things.as_mut().zip(self.physics.as_mut());
        let (before, physics) = here.ok_or_else(apart)?;
        let there = next.things.as_mut().zip(next.physics.as_mut());
        let (things, there) = there.ok_or_else(apart)?;
        let open = (&mut self.world, &mut *physics);
        let met = before.who_follows(&mut next.shelf, crossing, feet, open, things);
        let carried = before.put_away(&mut next.shelf, self.player, &mut self.world, physics)?;
        let player = (next.player, carried);
        let is_return = things.take_out(&mut next.shelf, player, &mut next.world, there, before)?;
        Ok((is_return, met))
    }

    fn at_the_start(&self) -> Arrival {
        Arrival {
            at: self.plan.start,
            yaw: Fx::from_ratio(self.plan.facing.into(), 100),
            sound: String::new(),
        }
    }

    fn arrive(&mut self, crossing: &Crossing) -> Option<Arrival> {
        let things = self.things.as_ref()?;
        let arrival = things.arrival(&crossing.arrives_at).map(|mut arrival| {
            if arrival.sound.is_empty() {
                arrival.sound.clone_from(&crossing.sound);
            }
            arrival
        });
        let arrival = arrival.unwrap_or_else(|| Arrival {
            sound: crossing.sound.clone(),
            ..self.at_the_start()
        });
        let solids = self.plan.solids.as_ref()?;
        let physics = self.physics.as_ref()?;
        let feet = solids.way().room_to_stand(physics, arrival.at);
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
            ..Mover::default()
        };
        mover.turn(&tuning::WALKER, yaw, 0);
        Some(arrival)
    }

    fn check_the_levels_put_away(&self) -> Result<(), SaveError> {
        for away in self.shelf.away() {
            let gone = || SaveError::misfit(away.level(), "no exit leads there any more");
            let plan = self.levels.get(away.level()).ok_or_else(gone)?.clone();
            let rng = self.sound_rng.clone();
            let mut there = Cellar::in_level(self.levels.clone(), plan, rng);
            let open = there.things.as_mut().zip(there.physics.as_mut());
            let (things, physics) = open.ok_or_else(gone)?;
            things
                .fits(away, &mut there.world, physics)
                .map_err(|error| SaveError::misfit(away.level(), error))?;
        }
        Ok(())
    }

    fn play_things(&mut self, mut things: Things, rng: &mut Rng) -> Things {
        let feet: Location = *self.player();
        let physics = self.physics.as_mut().expect("things stand among solids");
        things.run(&mut self.world, physics, feet, rng);
        let start = self.at_the_start();
        things.who_comes_in(&mut self.shelf, &mut self.world, &start);
        self.things = Some(things);
        let stands_still = |cellar: &Cellar| {
            let things = cellar.things.as_ref();
            things.is_some_and(|things| things.objects().stands_still())
        };
        let goes_on = !stands_still(self);
        if goes_on {
            self.walk();
            self.burn();
        }
        let (player, lamp_shines) = (self.looks(), self.lamp_shines());
        let mut things = self.things.take().expect("it was put back above");
        let physics = self.physics.as_ref().expect("things stand among solids");
        if goes_on {
            things.hunt(&mut self.world, physics, &player, lamp_shines);
            let is_running = self.player::<Mover>().running;
            let meters = &self.plan.meters;
            things.move_meters(
                &mut self.world,
                physics,
                meters,
                &player,
                (lamp_shines, is_running),
            );
        } else {
            things.hear_later(&self.world);
        }
        things.look_around(&mut self.world, physics, &player);
        things
    }

    fn pass_checkpoints(&mut self) {
        let at: Location = *self.player();
        let plan = self.plan.clone();
        for checkpoint in plan.checkpoints.iter().filter(|one| one.holds(at)) {
            self.checkpoint_waits |= self.passed.insert(checkpoint.id.clone());
        }
        let hunter = self.creature::<Stalker>();
        let is_hunted = hunter.is_some_and(|it| it.mode == Mode::Hunt);
        if self.checkpoint_waits && !is_hunted {
            self.checkpoint_waits = false;
            self.wanted.push(Wanted::Checkpoint);
        }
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
        self.wanted.clear();
        audio::clear(&mut self.world);
        noise::clear(&mut self.world);
        if let Some(things) = &mut self.things {
            things.begin_tick(tick);
        }
        let leaves = self.is_leaving();
        for event in inputs {
            self.apply(event.input);
        }
        if self.outcome() == Outcome::Playing {
            if leaves && self.is_leaving() {
                self.go_to_another_level(rng);
                self.end_as_the_level_says();
            } else if let Some(things) = self.things.take() {
                let things = self.play_things(things, rng);
                self.things = Some(things);
                self.sound_the_things();
                self.end_as_the_level_says();
            } else {
                self.walk();
                self.burn();
                self.hunt(tick, rng);
            }
            if self.outcome() == Outcome::Playing {
                self.pass_checkpoints();
            } else {
                self.wanted.clear();
            }
        } else {
            let player = self.edit::<Player>(self.player);
            player.ended_ticks = player.ended_ticks.saturating_add(1);
        }
        if let Some(door) = self.door {
            let door = self.edit::<Door>(door);
            door.swing = if door.open {
                (door.swing + 1).min(tuning::DOOR_SWING_TICKS)
            } else {
                door.swing.saturating_sub(1)
            };
        }
        self.move_the_ears();
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
        self.grid.hash_changes(hasher);
        if let Some(physics) = &self.physics {
            physics.hash_into(hasher);
        }
        if let Some(things) = &self.things {
            things.hash_into(hasher);
        }
        self.takes.hash_into(hasher);
        let (state, stream) = self.sound_rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(stream);
        for passed in &self.passed {
            hasher.write_len_prefixed(passed.as_bytes());
        }
        if self.checkpoint_waits {
            hasher.write_len_prefixed(CHECKPOINT_WAITS.as_bytes());
        }
        self.shelf.hash_into(hasher);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.save(parts)?;
        self.grid.save(parts)?;
        if let Some(physics) = &self.physics {
            physics.save(parts)?;
        }
        if let Some(things) = &self.things {
            things.save(parts)?;
        }
        parts.put("sound", &(&self.takes, &self.sound_rng))?;
        self.shelf.save(parts)?;
        if self.checkpoint_waits {
            parts.put(CHECKPOINT_WAITS, &true)?;
        }
        parts.put("checkpoints", &self.passed)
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
        self.grid.load(parts)?;
        if let Some(physics) = &mut self.physics {
            physics.load(parts)?;
        }
        if let Some((things, physics)) = self.things.as_mut().zip(self.physics.as_mut()) {
            things.load(parts, &self.world, physics)?;
            things.know_who_is_here(&self.shelf);
        }
        (self.takes, self.sound_rng) = parts.take("sound")?;
        self.passed = parts.take("checkpoints")?;
        let waits = parts.names().any(|name| name == CHECKPOINT_WAITS);
        self.checkpoint_waits = waits && parts.take(CHECKPOINT_WAITS)?;
        self.wanted.clear();
        Ok(())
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

    fn picture(&self, tick: u64) -> Scene3 {
        look::scene(self, tick, look::eye(self))
    }

    fn overlay(
        &self,
        tick: u64,
        log: &InputLog<Command>,
        (width, height): (u32, u32),
    ) -> Vec<PixelRect> {
        let mut restarts = log.events().iter().rev();
        let restart = restarts.find(|event| event.input == Command::Restart);
        let began = restart.map_or(0, |event| event.tick);
        let mut canvas = Canvas::new(width, height);
        words(&mut canvas, self, tick, began, &Hints::default());
        canvas.rects
    }

    fn mixer() -> Mixer {
        sounds::mixer()
    }

    fn assets() -> Option<&'static AssetSet> {
        Some(&ASSETS)
    }

    fn sound(mixer: &mut Mixer, cellar: &Cellar) -> Block {
        if let (Some(physics), Some(solids)) = (&cellar.physics, &cellar.plan.solids) {
            let shut = cellar.door::<Door>().is_some_and(|door| !door.open);
            let muffling = Muffling::new(
                physics,
                solids.nodes(shut),
                tuning::person(),
                tuning::WALLS_MUFFLE,
            );
            return mixer.render_in(&cellar.world, &cellar.surroundings(&muffling));
        }
        let walls = GridOccluder::new(&cellar.grid, tuning::WALLS_MUFFLE);
        mixer.render_in(&cellar.world, &cellar.surroundings(&walls))
    }
}

fn set_door(grid: &mut Grid, open: bool) {
    let symbol = if open { OPEN_DOOR } else { SHUT_DOOR };
    let tile = grid.marked(DOOR)[0];
    grid.set_cell(tile, symbol)
        .expect("the door is on the map and in the legend");
}

fn put<T: Component>(world: &mut World, entity: Entity, component: T) {
    world
        .insert(entity, component)
        .expect("Cellar::new registers every component");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_checkpoint_among_letters_waits_until_the_hunt_is_over_also_after_a_load() {
        let open = || Cellar::at(1, Place::default()).unwrap();
        let mut cellar = open();
        let plan = cellar.plan.clone();
        let mut middles = plan.grid.tiles().map(|tile| plan.grid.centre(tile));
        let inside = middles.find(|at| plan.checkpoints[0].holds(*at)).unwrap();
        let (player, creature) = (cellar.player, cellar.creature.unwrap());
        *cellar.edit::<Location>(player) = inside;
        cellar.edit::<Stalker>(creature).mode = Mode::Hunt;
        for _ in 0..3 {
            cellar.pass_checkpoints();
            assert_eq!(cellar.wanted, []);
        }
        let mut parts = Parts::default();
        cellar.save_state(&mut parts).unwrap();
        let mut loaded = open();
        loaded.load_state(&mut parts).unwrap();
        parts.finish().unwrap();
        for mut cellar in [cellar, loaded] {
            cellar.edit::<Stalker>(creature).mode = Mode::Search;
            for _ in 0..3 {
                cellar.pass_checkpoints();
            }
            assert_eq!(cellar.wanted, [Wanted::Checkpoint]);
        }
    }
}
