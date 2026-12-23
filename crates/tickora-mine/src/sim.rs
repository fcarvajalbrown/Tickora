use std::collections::BTreeSet;

use tickora_audio::component::{self as audio, SoundEmitter, audio_rng};
use tickora_audio::{Listener, TakeHistory};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::InputEvent;
use tickora_core::noise::{self, Hearing, Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::sim::Sim;
use tickora_play::{Charge, Door, Stalker, Stride};

use crate::command::Command;
use crate::component::{FuelCan, Generator, Lamp, Monster, Outcome, Player, Winch};
use crate::grid::{DOOR, FUEL_CAN, GENERATOR, Grid, LIFT, MONSTER, Start, Tile};
use crate::hands::{GAIT_TICKS, LAMP_EASE_TICKS, REACH_TICKS};
use crate::power::{
    self, Action, CAN_FUEL, DOOR_TUNING, Flicker, LAMP_CHARGE_TICKS, LAMP_WIND_PER_TICK,
    LIFT_REFUSED_TICKS, MAX_FUEL, START_FUEL, WINCH_TICKS,
};
use crate::{monster, movement, sounds};

mod soundscape;
use soundscape::Soundscape;
pub use soundscape::{
    AMBIENT_FAR_CM, AMBIENT_MAX_TICKS, AMBIENT_MIN_TICKS, AMBIENT_NEAR_CM, GROWL_COOLDOWN_TICKS,
    SPUTTER_FUEL_TICKS,
};

pub const WALK_LOUDNESS: Fx = Fx::from_raw(644_245_094);
pub const RUN_LOUDNESS: Fx = Fx::ONE;
pub const LAMP_LOUDNESS: Fx = Fx::from_raw(1_503_238_554);
pub const LAMP_NOISE_TICKS: u32 = 30;
pub const CLICK_LOUDNESS: Fx = Fx::from_raw(429_496_730);
pub const PICKUP_LOUDNESS: Fx = Fx::from_raw(858_993_459);
pub const POUR_LOUDNESS: Fx = Fx::from_raw(2_147_483_648);
pub const WIND_LOUDNESS: Fx = Fx::from_raw(3_435_973_837);
pub const WIND_NOISE_TICKS: u32 = 20;
pub const WINCH_LOUDNESS: Fx = Fx::from_raw(5_368_709_120);
pub const WINCH_NOISE_TICKS: u32 = 30;
pub const SURFACE_START_YAW: i32 = 27_000;
const EAR_HEIGHT_CM: i32 = 170;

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
    lamplight: BTreeSet<Tile>,
    audio_rng: Rng,
    takes: TakeHistory,
    scape: Soundscape,
}

impl Mine {
    pub fn new(seed: u64) -> Self {
        Mine::starting(seed, Start::Surface)
    }

    pub fn starting(seed: u64, start: Start) -> Self {
        Mine::with_grid_from(Grid::mine(), audio_rng(seed), start)
    }

    pub fn with_lamp_charge(mut self, charge: u32) -> Self {
        self.edit::<Lamp>(self.player).charge = charge.min(LAMP_CHARGE_TICKS);
        self
    }

    pub fn with_grid(grid: Grid, audio_rng: Rng) -> Self {
        let start = grid.usual_start();
        Mine::with_grid_from(grid, audio_rng, start)
    }

    pub fn with_grid_from(mut grid: Grid, audio_rng: Rng, start: Start) -> Self {
        let equipped = start == Start::Underground;
        let mut world = World::new();
        world.register::<Player>();
        world.register::<Lamp>();
        world.register::<Monster>();
        world.register::<Generator>();
        world.register::<FuelCan>();
        world.register::<Winch>();
        world.register::<Door>();
        noise::register(&mut world);
        audio::register(&mut world);
        let at = |mark: &str| grid.marked(mark)[0];
        let first = grid.centre(grid.start_tile(start));
        let player = place(&mut world, grounded(&grid, first));
        let yaw = match start {
            Start::Surface => SURFACE_START_YAW,
            Start::Underground => 0,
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
                held: equipped,
                ..Lamp::default()
            },
        );
        put(&mut world, player, Listener::default());
        let monster = place(&mut world, grid.centre(at(MONSTER)));
        put(&mut world, monster, Monster::from(Stalker::at(at(MONSTER))));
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
        put(&mut world, lift, Winch::default());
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
        let lamplight = power::lit_tiles(&grid);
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
            audio_rng,
            takes: TakeHistory::new(),
            scape,
        };
        mine.start_loop(mine.generator, sounds::GENERATOR_LOOP);
        mine.start_loop(mine.monster, sounds::MONSTER_LOOP);
        let ambience = mine.world.spawn();
        mine.start_loop(ambience, sounds::MINE_LOOP);
        mine.fuel_tone();
        mine.follow_with_listener();
        mine
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn world(&self) -> &World {
        &self.world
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
        self.grid.on_surface(self.grid.tile_at(at.x, at.y))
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
        self.action().map(Action::prompt)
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
        let lamp: &Lamp = self.get(self.player);
        lamp.on && lamp.charge > 0
    }

    pub fn winch_fraction(&self) -> (u32, u32) {
        (self.get::<Winch>(self.lift).progress, WINCH_TICKS)
    }

    pub fn winching(&self) -> bool {
        self.get::<Winch>(self.lift).running
    }

    pub fn lift_refused(&self) -> bool {
        self.get::<Winch>(self.lift).refused > 0
    }

    pub fn player_lit(&self) -> bool {
        self.lamp_shining()
            || self.lamps_powered() && power::is_lit(&self.grid, &self.location(self.player))
    }

    fn action(&self) -> Option<Action> {
        let player: &Player = self.get(self.player);
        if player.outcome != Outcome::Playing {
            return None;
        }
        let cans: Vec<(Entity, Location)> = self
            .world
            .query2::<FuelCan, Location>()
            .into_iter()
            .map(|(entity, _, at)| (entity, *at))
            .collect();
        power::action(
            &self.grid,
            self.location(self.player),
            self.has_lamp(),
            player.cans,
            *self.get(self.generator),
            self.winching(),
            &cans,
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
        lamp.on = !lamp.on;
        lamp.ticks_on = 0;
        lamp.easing = LAMP_EASE_TICKS - lamp.easing;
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

    fn burn_lamp(&mut self) {
        if !self.lamp_shining() {
            return;
        }
        let lamp: &mut Lamp = self.edit(self.player);
        let mut charge = battery(lamp);
        charge.drain(1);
        lamp.charge = charge.left;
        lamp.ticks_on = lamp.ticks_on.wrapping_add(1);
        let (ticks_on, charge) = (lamp.ticks_on, lamp.charge);
        if ticks_on.is_multiple_of(LAMP_NOISE_TICKS) {
            let at = self.location(self.player);
            self.make_noise(at, LAMP_LOUDNESS);
        }
        if charge == 0 {
            self.stop_loop(self.player);
        }
    }

    fn wind_lamp(&mut self) {
        let winding = self.get::<Player>(self.player).winding;
        let lamp: &mut Lamp = self.edit(self.player);
        let mut charge = battery(lamp);
        if !winding || charge.is_full() {
            lamp.wound = 0;
            return;
        }
        let dead = charge.is_empty();
        charge.fill(LAMP_WIND_PER_TICK);
        lamp.charge = charge.left;
        lamp.wound += 1;
        let (wound, on) = (lamp.wound, lamp.on);
        if wound % WIND_NOISE_TICKS == 1 {
            let at = self.location(self.player);
            self.play(sounds::WIND_RATCHET, at);
            self.make_noise(at, WIND_LOUDNESS);
        }
        if dead && on {
            self.start_loop(self.player, sounds::LAMP_LOOP);
        }
    }

    fn run_winch(&mut self) {
        let powered = self.lamps_powered();
        let near = power::by_lift(&self.grid, self.location(self.player));
        let winch: &mut Winch = self.edit(self.lift);
        winch.refused = winch.refused.saturating_sub(1);
        if !winch.running {
            return;
        }
        if !powered || !near {
            winch.running = false;
            self.stop_loop(self.lift);
            return;
        }
        winch.progress += 1;
        if winch.progress % WINCH_NOISE_TICKS == 1 {
            let at = self.location(self.lift);
            self.make_noise(at, WINCH_LOUDNESS);
        }
    }

    fn use_nearby(&mut self) {
        let generator = self.location(self.generator);
        let here = self.location(self.player);
        let action = self.action();
        if action.is_some_and(|action| action.offer().usable) {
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
            Some(Action::NoPower) => {
                let lift = self.location(self.lift);
                self.edit::<Winch>(self.lift).refused = LIFT_REFUSED_TICKS;
                self.dry_click(lift);
            }
            Some(Action::StartWinch) => {
                self.edit::<Winch>(self.lift).running = true;
                self.start_loop(self.lift, sounds::WINCH_LOOP);
            }
            Some(Action::NoLamp | Action::Winching) | None => {}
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
            self.hunting_ground = self.grid.hunting_ground();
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
        let quarry = monster::Quarry {
            entity: self.player,
            at: self.location(self.player),
            lit: self.player_lit(),
        };
        let lamps = self.lamps_powered().then_some(&self.lamplight);
        let report = monster::step(
            &mut self.world,
            &self.hunting_ground,
            tick,
            rng,
            self.monster,
            quarry,
            lamps,
        );
        let at = self.location(self.monster);
        if report.alerted {
            self.play(sounds::MONSTER_ALERT, at);
        }
        if report.footfall {
            self.play(sounds::MONSTER_STEP, at);
        }
        self.monster_voice(report.before, report.after);
        if report.caught {
            self.edit::<Player>(self.player).outcome = Outcome::Caught;
            self.play(sounds::CAUGHT, quarry.at);
        }
    }

    fn restart(&mut self) {
        let audible = self.scape.is_on();
        let mut grid = self.grid.clone();
        grid.undo_changes();
        *self = Mine::with_grid_from(grid, self.audio_rng.clone(), self.start);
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
        let player: &mut Player = self.edit(self.player);
        player.reach = player.reach.saturating_sub(1);
        let moving = player.forward != 0 || player.right != 0;
        let sprinting = player.sprinting();
        let ramp = |value: u32, up: bool| {
            if up {
                (value + 1).min(GAIT_TICKS)
            } else {
                value.saturating_sub(1)
            }
        };
        player.gait = ramp(player.gait, moving);
        player.hurry = ramp(player.hurry, moving && sprinting);
    }

    fn apply(&mut self, command: Command) {
        if command == Command::Restart {
            self.restart();
            return;
        }
        if self.outcome() != Outcome::Playing {
            return;
        }
        let needs_lamp = matches!(command, Command::Lamp | Command::Wind(true));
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
            Command::Lamp => self.toggle_lamp(),
            Command::Use => self.use_nearby(),
            Command::Restart => {}
        }
    }

    fn walk(&mut self) {
        let from = self.location(self.player);
        let mut player: Player = *self.get(self.player);
        let Stride { to, footfall } = movement::walk(&mut player, &self.grid, from);
        let to = grounded(&self.grid, to);
        let tile = self.grid.tile_at(to.x, to.y);
        player.descended |= !self.grid.on_surface(tile) || self.grid.way_down() == Some(tile);
        *self.edit::<Player>(self.player) = player;
        *self.edit::<Location>(self.player) = to;
        let (sound, loudness) = if player.sprinting() {
            (sounds::STEP_RUN, RUN_LOUDNESS)
        } else {
            (sounds::STEP_WALK, WALK_LOUDNESS)
        };
        if footfall {
            self.play(sound, to);
            self.make_noise(to, loudness);
        }
    }

    fn follow_with_listener(&mut self) {
        let mut location = self.location(self.player);
        location.z += Fx::from_int(EAR_HEIGHT_CM);
        let yaw = Fx::from_ratio(i64::from(self.get::<Player>(self.player).yaw), 100);
        *self.edit::<Listener>(self.player) = Listener { location, yaw };
    }

    fn ride_the_lift(&mut self) {
        if self.get::<Winch>(self.lift).progress >= WINCH_TICKS {
            let at = self.location(self.player);
            self.edit::<Player>(self.player).outcome = Outcome::Escaped;
            self.play(sounds::ESCAPED, at);
        }
    }
}

fn battery(lamp: &Lamp) -> Charge {
    Charge::new(lamp.charge, LAMP_CHARGE_TICKS)
}

fn grounded(grid: &Grid, at: Location) -> Location {
    Location::new(at.x, at.y, grid.floor_height(at.x, at.y))
}

fn place(world: &mut World, at: Location) -> Entity {
    let entity = world.spawn();
    put(world, entity, at);
    entity
}

fn put<T: Component>(world: &mut World, entity: Entity, component: T) {
    world
        .insert(entity, component)
        .expect("Mine::with_grid registers every component");
}

impl Sim for Mine {
    type Input = Command;

    fn step(&mut self, tick: u64, inputs: &[InputEvent<Command>], rng: &mut Rng) {
        audio::clear(&mut self.world);
        noise::clear(&mut self.world);
        for event in inputs {
            self.apply(event.input);
        }
        if self.outcome() == Outcome::Playing {
            self.walk();
            self.swing_door();
            self.wind_lamp();
            self.burn_lamp();
            self.burn_fuel();
            self.run_winch();
            self.hunt(tick, rng);
            if self.outcome() == Outcome::Playing {
                self.ride_the_lift();
            }
        }
        self.settle_hands(tick);
        self.soundscape();
        self.follow_with_listener();
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
        self.grid.hash_changes(hasher);
        let (state, increment) = self.audio_rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(increment);
        self.takes.hash_into(hasher);
        self.scape.hash_into(hasher);
    }
}
