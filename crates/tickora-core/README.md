# tickora-core

The deterministic part of Tickora: fixed-point numbers, a seeded PCG32 generator, an FNV-1a state hasher, an input log, a tick runner, a small ECS and Unreal-style noise events. It has no dependencies, no clock and no I/O.

## Sim, Runner and replay

A game implements `Sim`. `Runner` owns it with the generator and the tick counter. Everything that enters the simulation goes through an `InputLog`, so a seed, a tick count and a log replay the run.

```rust
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent, InputLog};
use tickora_core::rng::Rng;
use tickora_core::sim::{Runner, Sim};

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
```

`replay_hash` chains the state hash of every tick, so two runs that diverge and meet again still differ.

## World and Component

Entities are index and generation pairs. A component names itself, hashes itself and lists its fields, which is what lets a tool read the state of any game.

```rust
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::hash::StateHasher;

#[derive(Debug, PartialEq)]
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
