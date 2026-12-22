use tickora_audio::component::{self as audio, SoundEmitter, audio_rng};
use tickora_audio::{Listener, TakeHistory};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::InputEvent;
use tickora_core::noise::{self, Hearing, Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::sim::Sim;

use crate::command::Command;
use crate::component::{FuelCan, Generator, Lamp, Mode, Monster, Outcome, Player};
use crate::grid::Grid;
use crate::hands::{GAIT_TICKS, LAMP_EASE_TICKS, REACH_TICKS};
use crate::power::{self, Action, CAN_FUEL, MAX_FUEL, START_FUEL};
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

pub struct Mine {
    grid: Grid,
    world: World,
    player: Entity,
    monster: Entity,
    generator: Entity,
    lift: Entity,
    audio_rng: Rng,
    takes: TakeHistory,
    scape: Soundscape,
}

impl Mine {
    pub fn new(seed: u64) -> Self {
        Mine::with_grid(Grid::mine(), audio_rng(seed))
    }

    pub fn with_grid(grid: Grid, audio_rng: Rng) -> Self {
        let mut world = World::new();
        world.register::<Player>();
        world.register::<Lamp>();
        world.register::<Monster>();
        world.register::<Generator>();
        world.register::<FuelCan>();
        noise::register(&mut world);
        audio::register(&mut world);
        let at = |cell: u8| grid.find(cell)[0];
        let start = grid.centre(at(b'S'));
        let player = place(&mut world, start);
        put(&mut world, player, Player::default());
        put(&mut world, player, Lamp::default());
        put(&mut world, player, Listener::default());
        let monster = place(&mut world, grid.centre(at(b'M')));
        put(
            &mut world,
            monster,
            Monster {
                mode: Mode::Patrol,
                target: at(b'M'),
                facing: at(b'M').neighbours()[2],
                timer: 0,
                stride: Fx::ZERO,
                sees_player: false,
            },
        );
        put(
            &mut world,
            monster,
            Hearing {
                range: Fx::from_int(monster::HEARING_CM),
            },
        );
        let generator = place(&mut world, grid.centre(at(b'G')));
        put(
            &mut world,
            generator,
            Generator {
                running: true,
                fuel: START_FUEL,
            },
        );
        let lift = place(&mut world, grid.centre(at(b'L')));
        for tile in grid.find(b'F') {
            let can = place(&mut world, grid.centre(tile));
            put(&mut world, can, FuelCan { ticks: CAN_FUEL });
        }
        let scape = Soundscape::new(&mut world, &audio_rng);
        let mut mine = Mine {
            grid,
            world,
            player,
            monster,
            generator,
            lift,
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

    pub fn player_lit(&self) -> bool {
        self.get::<Lamp>(self.player).on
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
            player.cans,
            *self.get(self.generator),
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
        let mut heard = Noise::new(at, loudness);
        heard.instigator = Some(self.player);
        noise::emit(&mut self.world, heard);
    }

    fn toggle_lamp(&mut self) {
        let lamp: &mut Lamp = self.edit(self.player);
        lamp.on = !lamp.on;
        lamp.ticks_on = 0;
        lamp.easing = LAMP_EASE_TICKS - lamp.easing;
        let on = lamp.on;
        let at = self.location(self.player);
        self.play(sounds::LAMP_CLICK, at);
        if on {
            self.start_loop(self.player, sounds::LAMP_LOOP);
        } else {
            self.stop_loop(self.player);
        }
    }

    fn burn_lamp(&mut self) {
        let lamp: &mut Lamp = self.edit(self.player);
        if !lamp.on {
            return;
        }
        lamp.ticks_on = lamp.ticks_on.wrapping_add(1);
        if lamp.ticks_on.is_multiple_of(LAMP_NOISE_TICKS) {
            let at = self.location(self.player);
            self.make_noise(at, LAMP_LOUDNESS);
        }
    }

    fn use_nearby(&mut self) {
        let generator = self.location(self.generator);
        let here = self.location(self.player);
        let action = self.action();
        if action.is_some_and(|action| action != Action::NoFuel) {
            self.edit::<Player>(self.player).reach = REACH_TICKS;
        }
        match action {
            Some(Action::PickUp(can)) => {
                self.world.despawn(can);
                self.edit::<Player>(self.player).cans += 1;
                self.play(sounds::CAN_PICKUP, here);
            }
            Some(Action::Pour) => {
                self.edit::<Player>(self.player).cans -= 1;
                power::pour(self.edit(self.generator), CAN_FUEL);
                self.play(sounds::CAN_POUR, generator);
                if !self.lamps_powered() {
                    self.start_generator();
                }
            }
            Some(Action::Start) => self.start_generator(),
            Some(Action::Stop) => {
                self.edit::<Generator>(self.generator).running = false;
                self.stop_generator_sound();
            }
            Some(Action::NoFuel) => self.dry_click(),
            None => {}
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
        if power::burn(self.edit(self.generator)) {
            self.stop_generator_sound();
        }
    }

    fn hunt(&mut self, tick: u64, rng: &mut Rng) {
        let quarry = monster::Quarry {
            entity: self.player,
            at: self.location(self.player),
            lit: self.player_lit(),
        };
        let report = monster::step(&mut self.world, &self.grid, tick, rng, self.monster, quarry);
        let at = self.location(self.monster);
        if report.alerted {
            self.play(sounds::MONSTER_ALERT, at);
        }
        if report.footfall {
            self.play(sounds::MONSTER_STEP, at);
        }
        self.monster_voice(report.from, report.to);
        if report.caught {
            self.edit::<Player>(self.player).outcome = Outcome::Caught;
            self.play(sounds::CAUGHT, quarry.at);
        }
    }

    fn restart(&mut self) {
        let audible = self.scape.is_on();
        *self = Mine::with_grid(self.grid.clone(), self.audio_rng.clone());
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
        let ramp = |value: u32, up: bool| {
            if up {
                (value + 1).min(GAIT_TICKS)
            } else {
                value.saturating_sub(1)
            }
        };
        player.gait = ramp(player.gait, moving);
        player.hurry = ramp(player.hurry, moving && player.run);
    }

    fn apply(&mut self, command: Command) {
        if command == Command::Restart {
            self.restart();
            return;
        }
        if self.outcome() != Outcome::Playing {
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
            Command::Lamp => self.toggle_lamp(),
            Command::Use => self.use_nearby(),
            Command::Restart => {}
        }
    }

    fn walk(&mut self) {
        let player: Player = *self.get(self.player);
        let from = self.location(self.player);
        let to = movement::slide(&self.grid, from, movement::velocity(&player));
        *self.edit::<Location>(self.player) = to;
        let (length, sound, loudness) = if player.run {
            (movement::RUN_STRIDE_CM, sounds::STEP_RUN, RUN_LOUDNESS)
        } else {
            (movement::WALK_STRIDE_CM, sounds::STEP_WALK, WALK_LOUDNESS)
        };
        let travelled = movement::distance(from, to);
        let stride = &mut self.edit::<Player>(self.player).stride;
        if movement::footfall(stride, travelled, length) {
            self.play(sound, to);
            self.make_noise(to, loudness);
        }
    }

    fn follow_with_listener(&mut self) {
        let mut location = self.location(self.player);
        location.z = Fx::from_int(170);
        let yaw = Fx::from_ratio(i64::from(self.get::<Player>(self.player).yaw), 100);
        *self.edit::<Listener>(self.player) = Listener { location, yaw };
    }

    fn reach_lift(&mut self) {
        let at = self.location(self.player);
        if self.grid.tile_at(at.x, at.y) == self.grid.find(b'L')[0] {
            self.edit::<Player>(self.player).outcome = Outcome::Escaped;
            self.play(sounds::ESCAPED, at);
        }
    }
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
            self.burn_lamp();
            self.burn_fuel();
            self.hunt(tick, rng);
            if self.outcome() == Outcome::Playing {
                self.reach_lift();
            }
        }
        self.settle_hands(tick);
        self.soundscape();
        self.follow_with_listener();
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
        let (state, increment) = self.audio_rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(increment);
        self.takes.hash_into(hasher);
        self.scape.hash_into(hasher);
    }
}
