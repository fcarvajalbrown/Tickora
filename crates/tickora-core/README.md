# tickora-core

The deterministic part of Tickora: fixed-point numbers, a seeded PCG32 generator, an FNV-1a state hasher, an input log, a tick runner, a small ECS, Unreal-style noise events, exposure areas and the rules for an asset path. It writes saved games with serde and rmp-serde and has no other dependencies, no clock, and touches the disk only in `save::file`.

## Sim, Runner and replay

A game implements `Sim`. `Runner` owns it with the generator and the tick counter. Everything that enters the simulation goes through an `InputLog`, so a seed, a tick count and a log replay the run.

```rust
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent, InputLog};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, Save, SaveError};
use tickora_core::sim::{Origin, Runner, Sim};

struct Push(u8);

impl InputCodec for Push {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.0);
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [amount] => Some(Push(*amount)),
            _ => None,
        }
    }
}

#[derive(Default)]
struct Cart {
    position: u64,
}

impl Sim for Cart {
    type Input = Push;

    fn step(&mut self, _tick: u64, inputs: &[InputEvent<Push>], rng: &mut Rng) {
        for event in inputs {
            self.position += u64::from(event.input.0) + u64::from(rng.below(3));
        }
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.position);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        parts.put("position", &self.position)
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.position = parts.take("position")?;
        Ok(())
    }
}

let mut log = InputLog::new();
log.push(2, Push(5));
log.push(7, Push(1));

let mut live = Runner::new(Cart::default(), 42);
let first = live.run(&log, 60);

let restored = InputLog::<Push>::from_bytes(&log.to_bytes()).unwrap();
let mut replay = Runner::new(Cart::default(), 42);
assert_eq!(replay.run(&restored, 60), first);
assert_eq!(replay.state_hash(), live.state_hash());

let origin = Origin { game: "cart", seed: 42, ..Origin::default() };
let file = live.save(origin, &log).unwrap().to_bytes().unwrap();
let save = Save::from_bytes(&file).unwrap();
let (loaded, _) = Runner::load(Cart::default(), &save).unwrap();
assert_eq!(loaded.state_hash(), live.state_hash());
```

`replay_hash` chains the state hash of every tick, so two runs that diverge and meet again still differ.

## Saved games

`Sim::save_state` and `load_state` write and read named parts. `World::save` and `World::load` do it for every component, so a game adds only what it keeps beside its world. `Runner::load` takes a fresh simulation of the same start and level and puts the saved state over it. Loading a part that is missing, unknown or of another shape is an error that names the part.

`Save::from_bytes` refuses a file that is no save, is damaged or was made by a newer version. Every format ends with the same eight-byte check, so a damaged file is never called a newer one. A new field in a component needs `#[serde(default)]` to keep older saves readable.

## World and Component

Entities are index and generation pairs. A component names itself, hashes itself and lists its fields, which is what lets a tool read the state of any game. It derives serde's `Serialize` and `Deserialize`, so it is saved with the rest.

```rust
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::hash::StateHasher;

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Fuel {
    seconds: u32,
}

impl Component for Fuel {
    const NAME: &'static str = "fuel";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.seconds);
    }

    fn fields(&self) -> Fields {
        vec![("seconds", FieldValue::Int(i64::from(self.seconds)))]
    }
}

let mut world = World::new();
world.register::<Fuel>();

let generator = world.spawn();
world.insert(generator, Fuel { seconds: 20 }).unwrap();
let before = world.state_hash();

for (_, fuel) in world.query_mut::<Fuel>() {
    fuel.seconds -= 1;
}

assert_eq!(world.get::<Fuel>(generator), Some(&Fuel { seconds: 19 }));
assert_eq!(world.query_names(&["fuel"]).unwrap(), [generator]);
assert_ne!(world.state_hash(), before);

world.despawn(generator);
assert!(world.get::<Fuel>(generator).is_none());
```

Components must be registered before use, and registration order is part of the state hash.

## Exposure areas

An `AreaBox` is an axis aligned box. An `ExposureArea` gives it an exposure, a white point and a fade time, as HPL3's exposure areas do. `ExposureState` belongs in the simulation: step it once a tick with the player's location, and hash it with the rest of the state. The highest priority wins where areas overlap, then the first in the list, and outside all of them the level's own values apply.

```rust
use tickora_core::area::{AreaBox, Exposure, ExposureArea, ExposureState};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

let at = |x: i32| Location::new(Fx::from_int(x), Fx::ZERO, Fx::ZERO);
let level = Exposure {
    exposure: Fx::ONE,
    white_point: Fx::from_ratio(112, 10),
    fade_ticks: 60,
};
let cellar = ExposureArea {
    volume: AreaBox::new(at(0), Location::new(Fx::from_int(400), Fx::ONE, Fx::ONE)),
    priority: 0,
    settings: Exposure {
        exposure: Fx::from_int(3),
        ..level
    },
};

let mut state = ExposureState::settled(&at(-50), &level, &[cellar]);
assert_eq!(state.exposure(), Fx::ONE);
for _ in 0..30 {
    state.step(&at(50), &level, &[cellar]);
}
assert_eq!(state.exposure(), Fx::from_int(2));
```
