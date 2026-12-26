use tickora_core::ecs::{Component, Entity, Fields, Seats, World};
use tickora_core::hash::StateHasher;
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError};

const WORLDS: u64 = 1_000;

macro_rules! number {
    ($name:ident, $shown:literal) => {
        #[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        struct $name(u32);

        impl Component for $name {
            const NAME: &'static str = $shown;

            fn hash_into(&self, hasher: &mut StateHasher) {
                hasher.write_u32(self.0);
            }

            fn fields(&self) -> Fields {
                Vec::new()
            }
        }
    };
}

number!(Weight, "weight");
number!(Age, "age");
number!(Pocket, "pocket");

fn empty() -> World {
    let mut world = World::new();
    world.register::<Weight>();
    world.register::<Age>();
    world.register::<Pocket>();
    world
}

fn random(rng: &mut Rng) -> (World, Entity) {
    let mut world = empty();
    let all: Vec<Entity> = (0..rng.below(12) + 3).map(|_| world.spawn()).collect();
    let player = all[rng.below(all.len() as u32) as usize];
    let mut shuffled = all.clone();
    for last in (1..shuffled.len()).rev() {
        shuffled.swap(last, rng.below(last as u32 + 1) as usize);
    }
    for entity in &shuffled {
        if *entity == player || rng.chance(2, 3) {
            world.insert(*entity, Weight(rng.next_u32())).unwrap();
        }
    }
    for entity in all.iter().rev() {
        if *entity == player || rng.chance(2, 3) {
            world.insert(*entity, Age(rng.next_u32())).unwrap();
        }
    }
    world.insert(player, Pocket(rng.next_u32())).unwrap();
    (world, player)
}

fn order<T: Component + Clone>(world: &World) -> Vec<(Entity, T)> {
    let found = world.query::<T>().into_iter();
    found
        .map(|(entity, value)| (entity, value.clone()))
        .collect()
}

#[test]
fn who_is_lifted_out_and_put_back_leaves_no_trace() {
    let mut rng = Rng::from_seed(5);
    for _ in 0..WORLDS {
        let (mut world, player) = random(&mut rng);
        let hash = world.state_hash();
        let orders = (order::<Weight>(&world), order::<Age>(&world));

        let (parts, seats) = world.lift(player).unwrap();
        assert!(world.is_alive(player));
        assert!(!world.has::<Weight>(player) && !world.has::<Pocket>(player));
        assert_ne!(world.state_hash(), hash);
        let others = orders.0.iter().filter(|(entity, _)| *entity != player);
        let others: Vec<(Entity, Weight)> = others.cloned().collect();
        assert_eq!(order::<Weight>(&world), others);

        world.put_in(player, parts, &seats).unwrap();
        assert_eq!(world.state_hash(), hash);
        assert_eq!((order::<Weight>(&world), order::<Age>(&world)), orders);
    }
}

#[test]
fn the_player_carries_what_he_has_into_another_world_and_stands_first_there() {
    let mut old = empty();
    let player = old.spawn();
    old.insert(player, Weight(70)).unwrap();
    old.insert(player, Pocket(3)).unwrap();
    let (parts, _) = old.lift(player).unwrap();

    let mut new = empty();
    let same = new.spawn();
    let other = new.spawn();
    assert_eq!(same, player);
    new.insert(other, Weight(9)).unwrap();
    new.put_in(same, parts, &Seats::default()).unwrap();
    let there = [(same, Weight(70)), (other, Weight(9))];
    assert_eq!(order::<Weight>(&new), there);
    assert_eq!(new.get::<Pocket>(same), Some(&Pocket(3)));
}

#[test]
fn a_world_without_one_of_his_components_refuses_him_and_stays_as_it_was() {
    let mut old = empty();
    let player = old.spawn();
    old.insert(player, Weight(70)).unwrap();
    old.insert(player, Pocket(3)).unwrap();
    let (parts, seats) = old.lift(player).unwrap();

    let mut poor = World::new();
    poor.register::<Weight>();
    let there = poor.spawn();
    let before = poor.state_hash();
    let refused = poor.put_in(there, parts.clone(), &seats);
    let pocket = "component pocket".to_string();
    assert_eq!(refused, Err(SaveError::Extra(pocket)));
    assert_eq!(poor.state_hash(), before);

    old.insert(player, Weight(1)).unwrap();
    let twice = old.put_in(player, parts, &seats).unwrap_err();
    assert!(twice.to_string().contains("component weight"), "{twice}");
}

#[test]
fn nobody_who_is_gone_can_be_lifted_or_put_in() {
    let mut world = empty();
    let gone = world.spawn();
    world.despawn(gone);
    assert!(world.lift(gone).is_err());
    let nothing = world.put_in(gone, Parts::default(), &Seats::default());
    assert!(nothing.is_err());
}
