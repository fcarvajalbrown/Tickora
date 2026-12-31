use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, Entity, Fields, World};
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent, InputLog};
use tickora_core::rng::Rng;
use tickora_core::save::{PROGRESS, Parts, Save, SaveError};
use tickora_core::sim::{Loaded, Opened, Origin, Runner, Sim};

#[derive(Clone, Default, Serialize, Deserialize)]
struct Before {
    health: u32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct OneMore {
    health: u32,
    armour: u32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct OneMoreWithAUsualValue {
    health: u32,
    #[serde(default)]
    armour: u32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct OneMoreInTheMiddle {
    #[serde(default)]
    armour: u32,
    health: u32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Both {
    health: u32,
    ammo: u32,
}

trait Miner: Component + Clone + Default {
    fn health(&mut self) -> &mut u32;
}

macro_rules! miner {
    ($shape:ty, $($field:ident),+) => {
        impl Component for $shape {
            const NAME: &'static str = "miner";

            fn hash_into(&self, hasher: &mut StateHasher) {
                $(hasher.write_u32(self.$field);)+
            }

            fn fields(&self) -> Fields {
                Vec::new()
            }
        }

        impl Miner for $shape {
            fn health(&mut self) -> &mut u32 {
                &mut self.health
            }
        }
    };
}

miner!(Before, health);
miner!(OneMore, health, armour);
miner!(OneMoreWithAUsualValue, health, armour);
miner!(Both, health, ammo);

struct Nothing;

impl InputCodec for Nothing {
    fn encode(&self, _: &mut Vec<u8>) {}

    fn decode(_: &[u8]) -> Option<Self> {
        Some(Nothing)
    }
}

struct Mine<T> {
    world: World,
    miner: Entity,
    keeps_progress: bool,
    shape: std::marker::PhantomData<T>,
}

impl<T: Miner> Mine<T> {
    fn with(miner: T) -> Mine<T> {
        let mut world = World::new();
        world.register::<T>();
        let entity = world.spawn();
        world.insert(entity, miner).unwrap();
        Mine {
            world,
            miner: entity,
            keeps_progress: true,
            shape: std::marker::PhantomData,
        }
    }

    fn empty() -> Mine<T> {
        Mine::with(T::default())
    }

    fn without_progress(mut self) -> Mine<T> {
        self.keeps_progress = false;
        self
    }

    fn health(&self) -> u32 {
        let mut miner = self.world.get::<T>(self.miner).unwrap().clone();
        *miner.health()
    }
}

impl<T: Miner> Sim for Mine<T> {
    type Input = Nothing;

    fn step(&mut self, _: u64, _: &[InputEvent<Nothing>], _: &mut Rng) {}

    fn hash_state(&self, hasher: &mut StateHasher) {
        self.world.hash_into(hasher);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.save(parts)
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.world.load(parts)
    }

    fn progress(&self) -> Result<Option<Parts>, SaveError> {
        let mut parts = Parts::default();
        parts.put("health", &self.health())?;
        Ok(self.keeps_progress.then_some(parts))
    }

    fn with_progress(&self, mut parts: Parts, told: &mut Vec<String>) -> Result<Self, SaveError> {
        let mut miner = T::default();
        *miner.health() = parts.take("health")?;
        told.push("only the health was kept".to_string());
        Ok(Mine::with(miner))
    }
}

fn save_of<T: Miner>(mine: Mine<T>, ticks: u64) -> Save {
    let mut log = InputLog::new();
    log.push(0, Nothing);
    let mut runner = Runner::new(mine, 1);
    runner.run(&log, ticks);
    let origin = Origin {
        game: "mine",
        start: None,
        seed: 1,
    };
    let bytes = runner.save(origin, &log).unwrap().to_bytes();
    Save::from_bytes(&bytes.unwrap()).unwrap()
}

fn opened<T: Miner>(save: &Save) -> Opened<Mine<T>> {
    Runner::open(Mine::empty(), save).unwrap_or_else(|error| panic!("{error}"))
}

fn read_as<T: DeserializeOwned>(mut parts: Parts) -> Result<(), String> {
    let read = parts.take::<T>("miner");
    read.map(|_| ()).map_err(|error| error.to_string())
}

fn by_name() -> Parts {
    let mut parts = Parts::default();
    parts.put("miner", &Before { health: 7 }).unwrap();
    parts
}

fn in_a_plain_row() -> Parts {
    let mut parts = Parts::default();
    parts.put_packed("miner", &Before { health: 7 }).unwrap();
    parts
}

#[test]
fn an_unchanged_game_loads_exactly_and_its_save_can_be_loaded_strictly_too() {
    let save = save_of(Mine::with(Before { health: 7 }), 5);
    let opened = opened::<Before>(&save);
    assert_eq!(opened.loaded, Loaded::Exactly);
    assert_eq!(opened.runner.state_hash(), save.state_hash);
    assert_eq!(opened.runner.replay_hash().hash, save.replay_hash);
    assert_eq!((opened.runner.began_at(), opened.log.len()), (0, 1));
    let (strict, _) = Runner::load(Mine::<Before>::empty(), &save).unwrap();
    assert_eq!(strict.state_hash(), save.state_hash);
}

#[test]
fn an_old_save_opens_with_its_progress_after_a_component_has_one_field_more() {
    let save = save_of(Mine::with(Before { health: 7 }), 5);
    assert!(Runner::load(Mine::<OneMore>::empty(), &save).is_err());
    let opened = opened::<OneMore>(&save);
    let Loaded::WithProgress { why, told } = opened.loaded else {
        panic!("{:?}", opened.loaded);
    };
    assert!(why.contains("component miner"), "{why}");
    assert_eq!(told, ["only the health was kept"]);
    assert_eq!(opened.runner.sim().health(), 7);
    assert_eq!((opened.runner.tick(), opened.log.len()), (5, 0));
}

#[test]
fn a_save_that_comes_back_different_goes_the_way_of_its_progress() {
    let both = || Mine::with(Both { health: 7, ammo: 3 });
    let opened_with = opened::<Before>(&save_of(both(), 5));
    assert!(matches!(opened_with.loaded, Loaded::WithProgress { .. }));
    assert_eq!(opened_with.runner.sim().health(), 7);
    let without = save_of(both().without_progress(), 5);
    let opened_without = opened::<Before>(&without);
    assert_eq!(opened_without.loaded, Loaded::Differently);
}

#[test]
fn a_save_without_progress_is_refused_with_its_own_reason() {
    let save = save_of(Mine::with(Before { health: 7 }).without_progress(), 5);
    let refused = Runner::open(Mine::<OneMore>::empty(), &save).err().unwrap();
    assert!(refused.to_string().contains("component miner"), "{refused}");
}

#[test]
fn a_game_that_keeps_no_progress_refuses_a_save_that_does_not_fit() {
    let mut save = save_of(Mine::with(Before { health: 7 }), 5);
    save.parts.forget("component miner");
    save.parts.forget(PROGRESS);
    save.parts.put_packed(PROGRESS, &Parts::default()).unwrap();
    let refused = Runner::open(Mine::<Before>::empty(), &save).err().unwrap();
    assert_eq!(refused, SaveError::Missing("health".to_string()));
}

#[test]
fn a_run_that_went_on_after_an_update_says_so_in_every_save_that_follows() {
    let save = save_of(Mine::with(Before { health: 7 }), 5);
    let Opened {
        mut runner, log, ..
    } = opened::<OneMore>(&save);
    assert_eq!(runner.began_at(), 5);
    runner.run(&log, 3);
    let origin = Origin {
        game: "mine",
        start: None,
        seed: 1,
    };
    let again = runner.save(origin, &log).unwrap();
    let opened = opened::<OneMore>(&again);
    assert_eq!(opened.loaded, Loaded::Exactly);
    assert_eq!((opened.runner.began_at(), opened.runner.tick()), (5, 8));
}

#[test]
fn a_usual_value_lets_a_named_part_and_the_end_of_a_plain_row_be_read() {
    assert_eq!(read_as::<OneMoreWithAUsualValue>(by_name()), Ok(()));
    assert_eq!(read_as::<OneMoreWithAUsualValue>(in_a_plain_row()), Ok(()));
    assert_eq!(read_as::<OneMoreInTheMiddle>(by_name()), Ok(()));
    assert!(read_as::<OneMoreInTheMiddle>(in_a_plain_row()).is_err());
}
