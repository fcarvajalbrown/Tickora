use std::collections::BTreeSet;

use tickora_audio::component::{self as audio, SoundEmitter, audio_rng};
use tickora_audio::{Listener, TakeHistory};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::InputEvent;
use tickora_core::noise::{self, Hearing, Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::Sim;
use tickora_play::{
    Brace, Collapse, Crank, Director, Door, Hoist, Hunter, Stance, Stride, Timeline,
};

use crate::command::Command;
use crate::component::{Belt, FuelCan, Generator, Hide, Lamp, Monster, Outcome, Player, Prop};
use crate::dream::words::Line;
use crate::dream::{Dream, SavedDream};
use crate::grid::{DOOR, FUEL_CAN, GENERATOR, Grid, LIFT, MONSTER, Start, Tile, Tools};
use crate::hands::REACH_TICKS;
use crate::lantern::{Lantern, SHUTTER_TICKS};
use crate::power::{
    self, Action, CAN_FUEL, DOOR_TUNING, Flicker, LAMP_CHARGE_TICKS, MAX_FUEL, START_FUEL,
};
use crate::trial::{self, Knocking};
use crate::words::Words;
use crate::{monster, movement, sounds};

mod hide;
mod lift;
mod props;
mod roof;
mod seek;
mod soundscape;
mod summons;
mod tools;
pub use hide::SCREAM_LOUDNESS;
pub use lift::{BELL_LOUDNESS, CRANK_LOUDNESS};
pub use props::{KNOCK_WARNING_TICKS, PROP_LOUDNESS};
pub use roof::{
    ENTRANCE_WARNING_TICKS, LAST_WARNING_TICKS, ROOF_LOUDNESS, SETTLE_TICKS, WEAK_ROOF_NOTICE_CM,
    WEAK_WARNING_TICKS,
};
use soundscape::Soundscape;
pub use soundscape::{
    AMBIENT_FAR_CM, AMBIENT_MAX_TICKS, AMBIENT_MIN_TICKS, AMBIENT_NEAR_CM, GROWL_COOLDOWN_TICKS,
    SPUTTER_FUEL_TICKS,
};
pub use summons::{FIRST_BELL_TICKS, GIVE_WAY_TICKS, SETTLE_WARNING_TICKS, SUMMONS, Summons};

pub const WALK_LOUDNESS: Fx = Fx::from_raw(644_245_094);
pub const RUN_LOUDNESS: Fx = Fx::ONE;
pub const LAMP_LOUDNESS: Fx = Fx::from_raw(1_503_238_554);
pub const LAMP_NOISE_TICKS: u32 = 30;
pub const CLICK_LOUDNESS: Fx = Fx::from_raw(429_496_730);
pub const PICKUP_LOUDNESS: Fx = Fx::from_raw(858_993_459);
pub const POUR_LOUDNESS: Fx = Fx::from_raw(2_147_483_648);
pub const WIND_LOUDNESS: Fx = Fx::from_raw(3_435_973_837);
pub const GENERATOR_START_LOUDNESS: Fx = Fx::from_int(2);
pub const GENERATOR_HUM_LOUDNESS: Fx = Fx::ONE;
pub const WIND_NOISE_TICKS: u32 = 20;
pub const SURFACE_START_YAW: i32 = 27_000;
pub const DREAM_AFTER_TICKS: u64 = 180;
const MONSTER_BODY_CM: i32 = 120;
pub(crate) const EAR_HEIGHT_CM: i32 = 170;

pub struct Mine {
    grid: Grid,
    hunting_ground: Grid,
    start: Start,
    world: World,
    player: Entity,
    monster: Entity,
    generator: Entity,
    lift: Entity,
    door: Option<Entity>,
    roofs: Vec<Entity>,
    summons: Entity,
    hide: Entity,
    lamplight: BTreeSet<Tile>,
    audio_rng: Rng,
    takes: TakeHistory,
    scape: Soundscape,
    dream: Option<Box<Dream>>,
}

impl Mine {
    pub fn new(seed: u64) -> Self {
        Mine::starting(seed, Start::Surface)
    }

    pub fn starting(seed: u64, start: Start) -> Self {
        Mine::supplied(seed, start, Tools::ALL)
    }

    pub fn supplied(seed: u64, start: Start, tools: Tools) -> Self {
        let grid = Grid::mine_with(tools);
        let start = match trial::chosen() {
            Some(_) if start != Start::Dream => grid.usual_start(),
            _ => start,
        };
        let mine = Mine::with_grid_from(grid, audio_rng(seed), start);
        match start {
            Start::Dream => mine.asleep(),
            Start::Surface | Start::Underground => mine,
        }
    }

    pub(crate) fn with_the_lamp_room_open() -> Self {
        let mut mine = Mine::starting(0, Start::Surface);
        mine.open_door();
        if let Some(door) = mine.door {
            mine.edit::<Door>(door).finish(&DOOR_TUNING);
        }
        mine
    }

    fn asleep(self) -> Self {
        let mut mine = self.escaped();
        mine.fall_asleep();
        mine
    }

    pub fn escaped(mut self) -> Self {
        self.edit::<Player>(self.player).outcome = Outcome::Escaped;
        self
    }

    pub fn dream(&self) -> Option<&Dream> {
        self.dream.as_deref()
    }

    pub fn dreaming(mut self, change: impl FnOnce(Dream) -> Dream) -> Self {
        self.dream = self.dream.map(|dream| Box::new(change(*dream)));
        self
    }

    pub fn story(&self) -> Outcome {
        match &self.dream {
            Some(dream) => dream.outcome(),
            None if self.outcome() == Outcome::Escaped => Outcome::Playing,
            None => self.outcome(),
        }
    }

    pub fn cans_left(&self) -> usize {
        self.world.query2::<FuelCan, Location>().len()
    }

    pub fn falls_asleep(&self, ticks: u64) -> f64 {
        let player: &Player = self.get(self.player);
        if player.outcome != Outcome::Escaped || self.dream.is_some() {
            return 0.0;
        }
        let since = ticks.saturating_sub(player.ended) as f64;
        (since / DREAM_AFTER_TICKS as f64).min(1.0)
    }

    fn fall_asleep(&mut self) {
        let seed = self.audio_rng.raw_parts().0;
        let dream = Dream::new(
            seed,
            self.lamp_charge().0,
            self.get::<Lamp>(self.player).shut,
        );
        self.dream = Some(Box::new(dream));
    }

    pub fn with_lamp_charge(mut self, charge: u32) -> Self {
        self.edit::<Lamp>(self.player).charge = charge.min(LAMP_CHARGE_TICKS);
        self
    }

    pub fn with_the_shutter(mut self, shut: bool) -> Self {
        let lamp: &mut Lamp = self.edit(self.player);
        lamp.shut = shut;
        lamp.shutter = if shut { SHUTTER_TICKS } else { 0 };
        self
    }

    pub fn with_grid(grid: Grid, audio_rng: Rng) -> Self {
        let start = grid.usual_start();
        Mine::with_grid_from(grid, audio_rng, start)
    }

    pub fn with_grid_from(mut grid: Grid, audio_rng: Rng, start: Start) -> Self {
        let equipped = start != Start::Surface;
        let mut world = World::new();
        world.register::<Player>();
        world.register::<Lamp>();
        world.register::<Monster>();
        world.register::<Director>();
        world.register::<Generator>();
        world.register::<FuelCan>();
        world.register::<Hoist>();
        world.register::<Crank>();
        world.register::<Brace>();
        world.register::<Door>();
        world.register::<Collapse>();
        world.register::<Timeline>();
        world.register::<Belt>();
        world.register::<Prop>();
        world.register::<Hide>();
        if trial::knocks() {
            world.register::<Knocking>();
        }
        noise::register(&mut world);
        audio::register(&mut world);
        let at = |mark: &str| grid.marked(mark)[0];
        let first = grid.centre(grid.start_tile(start));
        let player = place(&mut world, grounded(&grid, first));
        let yaw = match start {
            Start::Surface => SURFACE_START_YAW,
            Start::Underground => trial::first_yaw(),
            Start::Dream => 0,
        };
        let standing = Player {
            yaw,
            descended: equipped,
            ..Player::default()
        };
        put(&mut world, player, standing);
        put(
            &mut world,
            player,
            Lamp {
                charge: LAMP_CHARGE_TICKS,
                on: equipped && trial::starts_lit(),
                held: equipped,
                shut: true,
                shutter: SHUTTER_TICKS,
                ..Lamp::default()
            },
        );
        put(&mut world, player, Listener::default());
        put(&mut world, player, Belt::default());
        put(&mut world, player, Brace::default());
        let monster = place(&mut world, grid.centre(at(MONSTER)));
        put(&mut world, monster, Monster::from(Hunter::at(at(MONSTER))));
        put(&mut world, monster, Director::default());
        if trial::knocks() {
            put(&mut world, monster, seek::mind_at(at(MONSTER), &audio_rng));
        }
        put(
            &mut world,
            monster,
            Hearing {
                range: Fx::from_int(monster::HEARING_CM),
            },
        );
        let generator = place(&mut world, grid.centre(at(GENERATOR)));
        put(
            &mut world,
            generator,
            Generator {
                running: true,
                fuel: START_FUEL,
            },
        );
        let lift = place(&mut world, grid.centre(at(LIFT)));
        put(&mut world, lift, Hoist::default());
        put(&mut world, lift, Crank::default());
        for tile in grid.marked(FUEL_CAN) {
            let can = place(&mut world, grid.centre(tile));
            put(&mut world, can, FuelCan { ticks: CAN_FUEL });
        }
        let scape = Soundscape::new(&mut world, &audio_rng);
        let doorway = grid.marked(DOOR).first().copied();
        let door = doorway.map(|tile| {
            let entity = place(&mut world, grounded(&grid, grid.centre(tile)));
            let mut door = Door::shut(tile);
            if equipped {
                door.open(&DOOR_TUNING, &mut grid)
                    .expect("the legend has an open door");
                door.finish(&DOOR_TUNING);
            }
            put(&mut world, entity, door);
            entity
        });
        let roofs = roof::stand_roofs(&mut world, &grid);
        let gate = grid.centre(grid.arch().unwrap_or(grid.marked(LIFT)[0]));
        let summons = place(&mut world, grounded(&grid, gate));
        put(&mut world, summons, Timeline::default());
        tools::lay_out(&mut world, &grid);
        let lamplight = power::lit_tiles(&grid);
        let hide = hide::stand_by(&mut world, &grid, &lamplight, &audio_rng);
        let mut mine = Mine {
            lamplight,
            hunting_ground: grid.hunting_ground(),
            grid,
            start,
            world,
            player,
            monster,
            generator,
            lift,
            door,
            roofs,
            summons,
            hide,
            audio_rng,
            takes: TakeHistory::new(),
            scape,
            dream: None,
        };
        mine.start_loop(mine.generator, sounds::GENERATOR_LOOP);
        mine.start_loop(mine.monster, sounds::MONSTER_LOOP);
        if mine.get::<Lamp>(mine.player).on {
            mine.start_loop(mine.player, sounds::LAMP_LOOP);
        }
        mine.lay_beds();
        mine.fuel_tone();
        mine.follow_with_listener();
        mine
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn world(&self) -> &World {
        self.dream
            .as_ref()
            .map_or(&self.world, |dream| dream.world())
    }

    pub fn player(&self) -> Entity {
        self.player
    }

    pub fn monster(&self) -> Entity {
        self.monster
    }

    pub fn generator(&self) -> Entity {
        self.generator
    }

    pub fn lift(&self) -> Entity {
        self.lift
    }

    pub fn start(&self) -> Start {
        self.start
    }

    pub fn hunting_ground(&self) -> &Grid {
        &self.hunting_ground
    }

    pub fn door_entity(&self) -> Option<Entity> {
        self.door
    }

    pub fn door(&self) -> Option<&Door> {
        self.door.map(|door| self.get(door))
    }

    pub fn has_lamp(&self) -> bool {
        self.get::<Lamp>(self.player).held
    }

    pub fn on_surface(&self) -> bool {
        let at = self.location(self.player);
        self.grid.out_of_reach(self.grid.tile_at(at.x, at.y))
    }

    pub fn outcome(&self) -> Outcome {
        self.get::<Player>(self.player).outcome
    }

    pub fn get<T: Component>(&self, entity: Entity) -> &T {
        self.world
            .get(entity)
            .expect("the mine never removes this component")
    }

    pub fn location(&self, entity: Entity) -> Location {
        *self.get(entity)
    }

    pub fn prompt(&self) -> Option<&'static str> {
        self.words().map(|words| words.english)
    }

    pub fn words(&self) -> Option<Words> {
        if let Some(dream) = &self.dream {
            return dream.line().map(Line::words);
        }
        self.saving_the_roof()
            .or_else(|| self.danger())
            .or_else(|| self.action().map(Action::words))
            .or_else(|| self.bad_roof())
            .or_else(|| self.called_down())
            .filter(|_| self.outcome() == Outcome::Playing)
    }

    pub fn lamps_powered(&self) -> bool {
        self.get::<Generator>(self.generator).running
    }

    pub fn fuel_fraction(&self) -> (u32, u32) {
        (self.get::<Generator>(self.generator).fuel, MAX_FUEL)
    }

    pub fn flicker_stage(&self) -> Flicker {
        power::flicker(*self.get(self.generator))
    }

    pub fn lamp_charge(&self) -> (u32, u32) {
        (self.get::<Lamp>(self.player).charge, LAMP_CHARGE_TICKS)
    }

    pub fn lamp_shining(&self) -> bool {
        self.get::<Lamp>(self.player).shines()
    }

    pub fn player_lit(&self) -> bool {
        self.lantern().lights_its_bearer() || self.stands_under_a_lamp()
    }

    pub fn stands_under_a_lamp(&self) -> bool {
        self.lamps_powered() && power::is_lit(&self.grid, &self.location(self.player))
    }

    pub fn lantern(&self) -> Lantern {
        let (lamp, player) = (self.get(self.player), self.get(self.player));
        Lantern::held(lamp, player, self.location(self.player))
    }

    fn lantern_is_on_the_monster(&self) -> bool {
        let at = self.location(self.monster);
        self.lantern().lights(&self.grid, at, MONSTER_BODY_CM)
    }

    fn action(&self) -> Option<Action> {
        let player: &Player = self.get(self.player);
        if player.outcome != Outcome::Playing {
            return None;
        }
        let carrier = power::Carrier {
            at: self.location(self.player),
            has_lamp: self.has_lamp(),
            cans: player.cans,
            belt: *self.belt(),
        };
        power::action(
            &self.grid,
            carrier,
            *self.get(self.generator),
            *self.hoist(),
            &self.items(),
            &self.weak_roofs(),
        )
    }

    fn edit<T: Component>(&mut self, entity: Entity) -> &mut T {
        self.world
            .get_mut(entity)
            .expect("the mine never removes this component")
    }

    pub(crate) fn play(&mut self, sound: &str, at: Location) {
        let bank = sounds::sound_bank();
        let sound = bank.id(sound).expect("the mine bank has its sounds");
        audio::play(
            &mut self.world,
            bank,
            &mut self.audio_rng,
            &mut self.takes,
            sound,
            at,
        )
        .expect("audio::register was called on this world");
    }

    fn start_loop(&mut self, entity: Entity, sound: &str) {
        let bank = sounds::sound_bank();
        let sound = bank.id(sound).expect("the mine bank has its sounds");
        let emitter = audio::emitter(bank, &mut self.audio_rng, sound)
            .expect("the mine loops are single sources");
        put(&mut self.world, entity, emitter);
    }

    fn stop_loop(&mut self, entity: Entity) {
        self.world
            .remove::<SoundEmitter>(entity)
            .expect("audio::register was called on this world");
    }

    fn is_looping(&self, entity: Entity) -> bool {
        self.world.get::<SoundEmitter>(entity).is_some()
    }

    fn lift_tile(&self) -> Tile {
        self.grid.marked(LIFT)[0]
    }

    fn refresh_hunting_ground(&mut self) {
        self.hunting_ground = if self.shaft_in_use() {
            self.grid.hunting_ground_with_the_shaft_shut()
        } else {
            self.grid.hunting_ground()
        };
    }

    fn make_noise(&mut self, at: Location, loudness: Fx) {
        if self.on_surface() {
            return;
        }
        let mut heard = Noise::new(at, loudness);
        heard.instigator = Some(self.player);
        noise::emit(&mut self.world, heard);
    }

    fn toggle_lamp(&mut self) {
        let lamp: &mut Lamp = self.edit(self.player);
        lamp.toggle();
        let (on, charged) = (lamp.on, lamp.charge > 0);
        let at = self.location(self.player);
        self.play(sounds::LAMP_CLICK, at);
        self.make_noise(at, CLICK_LOUDNESS);
        if on && charged {
            self.start_loop(self.player, sounds::LAMP_LOOP);
        } else if !on && charged {
            self.stop_loop(self.player);
        }
    }

    fn turn_the_shutter(&mut self) {
        let lamp: &mut Lamp = self.edit(self.player);
        lamp.shut = !lamp.shut;
        let at = self.location(self.player);
        self.play(sounds::LAMP_SHUTTER, at);
        self.make_noise(at, CLICK_LOUDNESS);
    }

    fn burn_lamp(&mut self) {
        let burnt = self.edit::<Lamp>(self.player).burn(LAMP_NOISE_TICKS);
        if burnt.hisses {
            let at = self.location(self.player);
            let hiss = if trial::knocks() {
                trial::loudness(trial::tune().lamp_hiss)
            } else {
                LAMP_LOUDNESS
            };
            self.make_noise(at, hiss);
        }
        if burnt.goes_out {
            self.stop_loop(self.player);
        }
    }

    fn wind_lamp(&mut self) {
        let winding = self.get::<Player>(self.player).winding;
        let wound = self
            .edit::<Lamp>(self.player)
            .wind(winding, WIND_NOISE_TICKS);
        if wound.clicks {
            let at = self.location(self.player);
            self.play(sounds::WIND_RATCHET, at);
            let ratchet = if trial::knocks() {
                trial::loudness(trial::tune().winding)
            } else {
                WIND_LOUDNESS
            };
            self.make_noise(at, ratchet);
        }
        if wound.relights {
            self.start_loop(self.player, sounds::LAMP_LOOP);
        }
    }

    fn use_nearby(&mut self) {
        let generator = self.location(self.generator);
        let here = self.location(self.player);
        let action = self.action();
        let reaches = |action: Action| action.is_offered() && action != Action::Crank;
        if action.is_some_and(reaches) {
            self.edit::<Player>(self.player).reach = REACH_TICKS;
        }
        match action {
            Some(Action::TakeLamp) => {
                self.edit::<Lamp>(self.player).held = true;
                self.play(sounds::CAN_PICKUP, here);
                self.toggle_lamp();
                self.open_door();
            }
            Some(Action::PickUp(can)) => {
                self.world.despawn(can);
                self.edit::<Player>(self.player).cans += 1;
                self.play(sounds::CAN_PICKUP, here);
                self.make_noise(here, PICKUP_LOUDNESS);
            }
            Some(Action::Pour) => {
                self.edit::<Player>(self.player).cans -= 1;
                power::pour(self.edit(self.generator), CAN_FUEL);
                self.play(sounds::CAN_POUR, generator);
                self.make_noise(here, POUR_LOUDNESS);
                if !self.lamps_powered() {
                    self.start_generator();
                }
            }
            Some(Action::Start) => self.start_generator(),
            Some(Action::Stop) => {
                self.edit::<Generator>(self.generator).running = false;
                self.stop_generator_sound();
            }
            Some(Action::NoFuel) => self.dry_click(generator),
            Some(Action::RingBell) => self.ring_for_the_cage(),
            Some(Action::TakeProp(prop)) => self.take_the_prop(prop),
            Some(Action::SetProp(roof)) => self.set_the_prop(roof),
            Some(Action::KnockOut(roof)) => self.knock_the_prop_out(roof),
            Some(Action::NoLamp | Action::CageComing | Action::Board | Action::Crank) | None => {}
        }
    }

    fn open_door(&mut self) {
        let Some(entity) = self.door else {
            return;
        };
        let mut door: Door = *self.get(entity);
        let opened = door
            .open(&DOOR_TUNING, &mut self.grid)
            .expect("the legend has an open door");
        *self.edit(entity) = door;
        if opened {
            self.refresh_hunting_ground();
            self.play(sounds::CREAK, self.location(entity));
        }
    }

    fn swing_door(&mut self) {
        if let Some(entity) = self.door {
            self.edit::<Door>(entity).step(&DOOR_TUNING);
        }
    }

    fn start_generator(&mut self) {
        self.edit::<Generator>(self.generator).running = true;
        self.play(sounds::GENERATOR_START, self.location(self.generator));
        self.start_loop(self.generator, sounds::GENERATOR_LOOP);
        self.make_noise(self.beside_the_generator(), GENERATOR_START_LOUDNESS);
    }

    fn beside_the_generator(&self) -> Location {
        self.near_side_of(self.grid.marked(GENERATOR)[0])
    }

    fn stop_generator_sound(&mut self) {
        self.play(sounds::GENERATOR_STOP, self.location(self.generator));
        self.stop_loop(self.generator);
    }

    fn burn_fuel(&mut self) {
        let descended = self.get::<Player>(self.player).descended;
        if descended && power::burn(self.edit(self.generator)) {
            self.stop_generator_sound();
        }
    }

    fn hunt(&mut self, tick: u64, rng: &mut Rng) {
        if self.knocking().is_some() {
            self.seek(rng);
            return;
        }
        let quarry = monster::Quarry {
            entity: self.player,
            at: self.location(self.player),
            lit: self.player_lit() || self.lantern_is_on_the_monster(),
        };
        let hum = Noise::new(self.location(self.generator), GENERATOR_HUM_LOUDNESS);
        let power = self.lamps_powered().then_some(monster::Power {
            lamplight: &self.lamplight,
            hum,
        });
        let shaft = [self.lift_tile()];
        let told = monster::Told {
            quarry,
            power,
            in_view: self.shows_the_monster(),
            milestone: self.get::<Hoist>(self.lift).called || self.crank().turning,
            clear: &shaft,
        };
        let listened = self.get::<Monster>(self.monster).listens();
        let report = monster::step(
            &mut self.world,
            &self.hunting_ground,
            tick,
            rng,
            self.monster,
            told,
        );
        let at = self.location(self.monster);
        if report.alerted {
            self.play(sounds::MONSTER_ALERT, at);
        }
        if report.footfall {
            self.play(sounds::MONSTER_STEP, at);
        }
        self.monster_voice(report.before, report.after);
        if !listened {
            self.monster_taps();
        }
        if report.caught {
            self.edit::<Player>(self.player).outcome = Outcome::Caught;
            self.play(sounds::CAUGHT, quarry.at);
        }
    }

    fn shows_the_monster(&self) -> bool {
        if self.lantern_is_on_the_monster() {
            return true;
        }
        let (eye, at) = (self.location(self.player), self.location(self.monster));
        let apart = movement::distance(eye, at);
        self.stands_under_a_lamp()
            && apart <= Fx::from_int(monster::SIGHT_LIT_CM)
            && self.grid.line_clear(&eye, &at)
    }

    fn restart(&mut self) {
        let audible = self.scape.is_on();
        let mut grid = self.grid.clone();
        grid.undo_changes();
        *self = Mine::with_grid_from(grid, self.audio_rng.clone(), self.start);
        if self.start == Start::Dream {
            self.edit::<Player>(self.player).outcome = Outcome::Escaped;
            self.fall_asleep();
        }
        if !audible {
            self.silence_soundscape();
        }
    }

    fn settle_hands(&mut self, tick: u64) {
        let playing = self.outcome() == Outcome::Playing;
        if !playing {
            let player: &mut Player = self.edit(self.player);
            if player.ended == 0 {
                player.ended = tick + 1;
            }
            return;
        }
        let lamp: &mut Lamp = self.edit(self.player);
        lamp.easing = lamp.easing.saturating_sub(1);
        lamp.move_the_shutter();
        let coming = self.brace().is_coming();
        self.edit::<Player>(self.player).settle_the_body(coming);
    }

    fn apply(&mut self, command: Command) {
        if command.starts_over() {
            self.restart();
            return;
        }
        if self.outcome() != Outcome::Playing {
            return;
        }
        let needs_lamp = matches!(
            command,
            Command::Lamp | Command::Wind(true) | Command::Shutter
        );
        if needs_lamp && !self.has_lamp() {
            return;
        }
        let player_entity = self.player;
        let player = self.edit::<Player>(player_entity);
        match command {
            Command::Move { forward, right } => {
                player.forward = forward;
                player.right = right;
            }
            Command::Run(on) => player.run = on,
            Command::Look { yaw, pitch } => movement::turn(player, yaw, pitch),
            Command::Wind(on) => player.winding = on,
            Command::Hold(on) => player.holding = on,
            Command::Creep(on) => self.creep(on),
            Command::Lamp => self.toggle_lamp(),
            Command::Shutter => self.turn_the_shutter(),
            Command::Use => self.use_nearby(),
            Command::Restart | Command::Begin => {}
        }
    }

    fn stance(&self) -> Stance {
        movement::stance(self.get(self.player), self.location(self.player))
    }

    fn walk(&mut self) {
        self.drop_the_prop_to_run();
        let from = self.location(self.player);
        let mut player: Player = *self.get(self.player);
        let stride = if self.creeps() {
            self.walk_creeping(&mut player, from)
        } else {
            movement::walk(&mut player, &self.grid, from)
        };
        self.arrive(player, stride);
    }

    fn arrive(&mut self, mut player: Player, stride: Stride) {
        let Stride { to, footfall } = stride;
        let to = grounded(&self.grid, to);
        let tile = self.grid.tile_at(to.x, to.y);
        player.descended |= !self.grid.on_surface(tile) || self.grid.way_down() == Some(tile);
        *self.edit::<Player>(self.player) = player;
        *self.edit::<Location>(self.player) = to;
        let loudness = self.step_loudness(&player);
        let sound = if player.sprinting() && !self.creeps() {
            sounds::STEP_RUN
        } else {
            sounds::STEP_WALK
        };
        if footfall {
            self.play(sound, to);
            self.make_noise(to, loudness);
            self.groan_overhead();
        }
    }

    fn follow_with_listener(&mut self) {
        let mut location = self.location(self.player);
        location.z += Fx::from_int(EAR_HEIGHT_CM);
        let yaw = Fx::from_ratio(i64::from(self.get::<Player>(self.player).yaw), 100);
        *self.edit::<Listener>(self.player) = Listener { location, yaw };
    }
}

fn grounded(grid: &Grid, at: Location) -> Location {
    Location::new(at.x, at.y, grid.floor_height(at.x, at.y))
}

pub(crate) fn place(world: &mut World, at: Location) -> Entity {
    let entity = world.spawn();
    put(world, entity, at);
    entity
}

pub(crate) fn put<T: Component>(world: &mut World, entity: Entity, component: T) {
    world
        .insert(entity, component)
        .expect("Mine::with_grid registers every component");
}

impl Sim for Mine {
    type Input = Command;

    fn step(&mut self, tick: u64, inputs: &[InputEvent<Command>], rng: &mut Rng) {
        let told = |command| inputs.iter().any(|event| event.input == command);
        let wakes = |dream: &Dream| {
            told(Command::Begin) || dream.outcome() == Outcome::Escaped && told(Command::Restart)
        };
        if let Some(dream) = self.dream.as_mut().filter(|dream| !wakes(dream)) {
            dream.step(tick, inputs, rng);
            return;
        }
        audio::clear(&mut self.world);
        noise::clear(&mut self.world);
        let before = self.stance();
        for event in inputs {
            self.apply(event.input);
        }
        if self.outcome() == Outcome::Playing {
            if !self.take_up_the_crank(before) {
                self.walk();
            }
            self.work_roofs();
        } else {
            self.settle_roofs();
        }
        if self.outcome() == Outcome::Playing {
            self.call_down();
            self.swing_door();
            self.wind_lamp();
            self.burn_lamp();
            self.burn_fuel();
            self.run_hoist();
            self.turn_the_crank();
            if !trial::without_the_hide() {
                self.startle();
            }
            self.hunt(tick, rng);
            if self.outcome() == Outcome::Playing {
                self.ride_the_lift();
            }
        }
        self.settle_hands(tick);
        self.soundscape();
        self.follow_with_listener();
        let ended = self.get::<Player>(self.player).ended;
        if self.outcome() == Outcome::Escaped && tick + 1 >= ended + DREAM_AFTER_TICKS {
            self.fall_asleep();
        }
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
        self.grid.hash_changes(hasher);
        let (state, increment) = self.audio_rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(increment);
        self.takes.hash_into(hasher);
        self.scape.hash_into(hasher);
        if let Some(dream) = &self.dream {
            dream.hash_state(hasher);
        }
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.save(parts)?;
        self.grid.save(parts)?;
        parts.put("sound", &(&self.takes, &self.audio_rng))?;
        parts.put("soundscape", &self.scape)?;
        let dream = self.dream.as_ref().map(|dream| dream.save()).transpose()?;
        parts.put_packed("dream", &dream)
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.load(parts)?;
        self.grid.load(parts)?;
        (self.takes, self.audio_rng) = parts.take("sound")?;
        self.scape = parts.take("soundscape")?;
        let dream: Option<SavedDream> = parts.take("dream")?;
        self.dream = dream.map(Dream::load).transpose()?.map(Box::new);
        self.refresh_hunting_ground();
        Ok(())
    }
}
