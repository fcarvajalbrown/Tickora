use std::sync::Arc;

use tickora_app::canvas::Canvas;
use tickora_assets::AssetSet;
use tickora_audio::component::{self as audio, Listener};
use tickora_audio::{Block, Mixer, TakeHistory};
use tickora_core::ecs::{Component, Entity, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputEvent, InputLog};
use tickora_core::noise::{self, Location};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};
use tickora_core::sim::Sim;
use tickora_mcp::Playable;
use tickora_physics::{
    Channel, CharacterMovement, CharacterStep, CharacterTuning, PhysicsWorld, QueryParams, Size,
};
use tickora_render::{PixelRect, Scene3};

use crate::assets::ASSETS;
use crate::command::Command;
use crate::game::words;
use crate::level::Plan;
use crate::view::Player;
use crate::{look, sounds};

const WALK_STRIDE_CM: i32 = 85;
const RUN_STRIDE_CM: i32 = 150;
const HEARD_LANDING: Fx = Fx::from_int(150);

pub struct Rooms {
    plan: Arc<Plan>,
    physics: PhysicsWorld,
    tuning: CharacterTuning,
    world: World,
    player: Entity,
    sound_rng: Rng,
    takes: TakeHistory,
}

impl Rooms {
    pub fn new(plan: Arc<Plan>, sound_rng: Rng) -> Rooms {
        let mut world = World::new();
        world.register::<Player>();
        world.register::<CharacterMovement>();
        noise::register(&mut world);
        audio::register(&mut world);
        let player = world.spawn();
        let tuning = CharacterTuning::default();
        put(&mut world, player, plan.start);
        put(
            &mut world,
            player,
            Player {
                yaw: plan.facing,
                lamp: true,
                ..Player::default()
            },
        );
        let movement = CharacterMovement::standing(&tuning, plan.start);
        put(&mut world, player, movement);
        put(&mut world, player, Listener::default());
        let mut rooms = Rooms {
            physics: plan.physics(),
            plan,
            tuning,
            world,
            player,
            sound_rng,
            takes: TakeHistory::new(),
        };
        rooms.move_the_ears();
        rooms
    }

    pub fn open(seed: u64) -> Result<Rooms, String> {
        Ok(Rooms::new(Arc::new(Plan::open()?), audio::audio_rng(seed)))
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn physics(&self) -> &PhysicsWorld {
        &self.physics
    }

    pub fn player<T: Component>(&self) -> &T {
        self.world
            .get(self.player)
            .expect("the player keeps its components")
    }

    pub fn eye(&self) -> Location {
        self.player::<CharacterMovement>().eye(*self.player())
    }

    fn edit<T: Component>(&mut self) -> &mut T {
        self.world
            .get_mut(self.player)
            .expect("the player keeps its components")
    }

    fn play(&mut self, sound: &str) {
        let at = *self.player();
        let id = sounds::BANK.id(sound).expect("the sound is in the table");
        let (world, rng) = (&mut self.world, &mut self.sound_rng);
        audio::play(world, &sounds::BANK, rng, &mut self.takes, id, at)
            .expect("the sound is in the bank");
    }

    fn apply(&mut self, command: Command) {
        let player = self.edit::<Player>();
        match command {
            Command::Move { forward, right } => (player.forward, player.right) = (forward, right),
            Command::Run(on) => player.running = on,
            Command::Crouch(on) => player.crouching = on,
            Command::Jump => player.jumping = true,
            Command::Look { yaw, pitch } => player.turn(yaw, pitch),
            Command::Lamp => {
                player.lamp = !player.lamp;
                self.play("lamp");
            }
            Command::Restart => {
                *self = Rooms::new(self.plan.clone(), self.sound_rng.clone());
            }
        }
    }

    fn walk(&mut self) {
        let mut movement: CharacterMovement = *self.player();
        let mut feet: Location = *self.player();
        let input = self.player::<Player>().input();
        let params = QueryParams::on(Channel::Characters);
        let step = movement.step(&self.physics, &self.tuning, &mut feet, &input, &params);
        *self.edit() = movement;
        *self.edit() = feet;
        self.edit::<Player>().jumping = false;
        self.sound_of(step, &movement);
    }

    fn sound_of(&mut self, step: CharacterStep, movement: &CharacterMovement) {
        if step.landed_at.is_some_and(|speed| speed >= HEARD_LANDING) {
            self.edit::<Player>().stride = Fx::ZERO;
            self.play("step_run");
            return;
        }
        if !movement.on_ground() {
            return;
        }
        let player = self.edit::<Player>();
        let runs = player.running && movement.size == Size::Standing;
        let (length, sound) = if runs {
            (RUN_STRIDE_CM, "step_run")
        } else {
            (WALK_STRIDE_CM, "step_walk")
        };
        player.stride += step.travelled;
        if player.stride >= Fx::from_int(length) {
            player.stride = Fx::ZERO;
            self.play(sound);
        }
    }

    fn move_the_ears(&mut self) {
        let location = self.eye();
        let yaw = Fx::from_ratio(self.player::<Player>().yaw.into(), 100);
        *self.edit() = Listener { location, yaw };
    }
}

impl Sim for Rooms {
    type Input = Command;

    fn step(&mut self, _tick: u64, inputs: &[InputEvent<Command>], _rng: &mut Rng) {
        audio::clear(&mut self.world);
        noise::clear(&mut self.world);
        for event in inputs {
            self.apply(event.input);
        }
        self.physics.step();
        self.walk();
        self.move_the_ears();
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
        self.physics.hash_into(hasher);
        self.takes.hash_into(hasher);
        let (state, stream) = self.sound_rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(stream);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.save(parts)?;
        self.physics.save(parts)?;
        parts.put("sound", &(&self.takes, &self.sound_rng))
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.load(parts)?;
        self.physics.load(parts)?;
        (self.takes, self.sound_rng) = parts.take("sound")?;
        Ok(())
    }
}

impl Playable for Rooms {
    fn start(seed: u64) -> Rooms {
        Rooms::open(seed).unwrap_or_else(|error| panic!("{error}"))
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
        words(&mut canvas, tick, began);
        canvas.rects
    }

    fn mixer() -> Mixer {
        sounds::mixer()
    }

    fn assets() -> Option<&'static AssetSet> {
        Some(&ASSETS)
    }

    fn sound(mixer: &mut Mixer, rooms: &Rooms) -> Block {
        mixer.render(&rooms.world)
    }
}

fn put<T: Component>(world: &mut World, entity: Entity, component: T) {
    world
        .insert(entity, component)
        .expect("Rooms::new registers every component");
}
