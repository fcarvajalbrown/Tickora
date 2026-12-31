mod support;

use support::{Closures, Game, at, read, solids};
use tickora_core::noise::Location;
use tickora_objects::Standing;
use tickora_physics::{Body, CharacterTuning};

const CRATE: &str = r#"{"id": "crate-a", "kind": "loose_thing", "name": "Crate", "at": [100, 0, 6001],
    "set": {"model": "crate.glb", "weight": 8, "physical_material": "wood"}}"#;
const TICKS_TO_LAND: u32 = 600;

fn above_a_floor_at(x: i32) -> Game<Closures> {
    let ground = solids(&[(at(x, 0, -10), at(1_000, 1_000, 10))]);
    Game::new(read(&[CRATE]), Closures::default()).among(ground)
}

fn tick(game: &mut Game<Closures>) {
    let feet = at(-900, 0, 0);
    let body = CharacterTuning::default();
    let standing = Standing {
        feet,
        radius: body.radius,
        height: body.standing_height,
    };
    let (world, physics) = (&mut game.world, &mut game.physics);
    game.objects
        .move_things(world, physics, &[standing])
        .unwrap();
    physics.step();
    game.objects
        .after_physics(world, physics, &body, feet)
        .unwrap();
    game.tick += 1;
    game.objects.begin_tick(game.tick);
}

fn crate_at(game: &Game<Closures>) -> Location {
    game.world.query::<Body>()[0].1.place.at
}

fn height(game: &Game<Closures>) -> i64 {
    crate_at(game).z.floor_to_int()
}

fn lowest_and_whether_it_came_back(game: &mut Game<Closures>) -> (i64, bool) {
    let mut lowest = i64::MAX;
    let mut came_back = false;
    for _ in 0..TICKS_TO_LAND {
        tick(game);
        let now = height(game);
        came_back |= lowest < now - 1_000;
        lowest = lowest.min(now);
    }
    (lowest, came_back)
}

#[test]
fn a_loose_thing_pushed_down_a_shaft_stays_at_its_bottom() {
    let mut game = above_a_floor_at(0);
    let (lowest, came_back) = lowest_and_whether_it_came_back(&mut game);
    assert!(!came_back, "it went back up after falling to {lowest}");
    assert!(
        (-2..=2).contains(&height(&game)),
        "it lies at {}",
        height(&game)
    );
}

#[test]
fn a_loose_thing_far_below_its_start_is_saved_and_loaded_where_it_lies() {
    let mut game = above_a_floor_at(0);
    for _ in 0..TICKS_TO_LAND {
        tick(&mut game);
    }
    let lies = crate_at(&game);
    let parts = game.save();
    let mut loaded = above_a_floor_at(0);
    loaded.load(parts).unwrap();
    assert_eq!(crate_at(&loaded), lies);
    for _ in 0..TICKS_TO_LAND {
        tick(&mut loaded);
        tick(&mut game);
    }
    assert_eq!(crate_at(&loaded), crate_at(&game));
    assert!((-2..=2).contains(&height(&loaded)));
}

#[test]
fn a_loose_thing_that_leaves_the_world_is_put_back_soon_below_its_lowest_floor() {
    let mut game = above_a_floor_at(9_000);
    let (lowest, came_back) = lowest_and_whether_it_came_back(&mut game);
    assert!(came_back, "it fell to {lowest} and was not put back");
    assert!((-3_030..-2_800).contains(&lowest), "it fell to {lowest}");
}

#[test]
fn where_nothing_is_solid_a_loose_thing_is_still_put_back() {
    let mut game = Game::new(read(&[CRATE]), Closures::default());
    let (lowest, came_back) = lowest_and_whether_it_came_back(&mut game);
    assert!(came_back, "it fell to {lowest} and was not put back");
    assert!((3_000..3_200).contains(&lowest), "it fell to {lowest}");
}
