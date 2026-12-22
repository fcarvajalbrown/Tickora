use tickora_audio::component::{self as audio, audio_rng};
use tickora_audio::{Listener, TakeHistory};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::InputEvent;
use tickora_core::noise::{self, Location};
use tickora_core::rng::Rng;
use tickora_core::sim::Sim;

use crate::command::Command;
use crate::component::{FuelCan, Generator, Lamp, Mode, Monster, Outcome, Player};
use crate::grid::Grid;
use crate::power::{CAN_FUEL, START_FUEL};
use crate::{monster, movement, sounds};

pub struct Mine {
    grid: Grid,
    world: World,
    player: Entity,
    monster: Entity,
    generator: Entity,
    lift: Entity,
    audio_rng: Rng,
    takes: TakeHistory,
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
        let mut mine = Mine {
            grid,
            world,
            player,
            monster,
            generator,
            lift,
            audio_rng,
            takes: TakeHistory::new(),
        };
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
        None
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

    fn restart(&mut self) {
        *self = Mine::with_grid(self.grid.clone(), self.audio_rng.clone());
    }

    fn apply(&mut self, command: Command) {
        if command == Command::Restart {
            self.restart();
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
            Command::Look { yaw, pitch } if player.outcome == Outcome::Playing => {
                movement::turn(player, yaw, pitch);
            }
            _ => {}
        }
    }

    fn walk(&mut self) {
        let player: Player = *self.get(self.player);
        let from = self.location(self.player);
        let to = movement::slide(&self.grid, from, movement::velocity(&player));
        *self.edit::<Location>(self.player) = to;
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
            monster::step(&mut self.world, &self.grid, tick, rng);
            self.reach_lift();
        }
        self.follow_with_listener();
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
        let (state, increment) = self.audio_rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(increment);
        self.takes.hash_into(hasher);
    }
}
