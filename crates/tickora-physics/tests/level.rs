mod common;

use common::*;
use tickora_core::fx::Fx;
use tickora_physics::{
    BodySetup, Channel, CollisionLevel, CollisionProfile, Form, LevelPart, PhysicalMaterial,
    PhysicsWorld, Placed, Placement, QueryParams, Shape, Struck,
};

fn solid(name: &str, shape: Shape, place: Placement) -> LevelPart {
    LevelPart {
        form: Form::Solid(shape, place),
        ..part(name, Vec::new())
    }
}

fn wall(name: &str, x: i32) -> LevelPart {
    part(
        name,
        quad([
            at(x, -100, 0),
            at(x, -100, 200),
            at(x, 100, 200),
            at(x, 100, 0),
        ]),
    )
}

fn sample() -> Vec<LevelPart> {
    let mut iron = wall("iron wall", 150);
    iron.material = PhysicalMaterial::known("metal").unwrap();
    let mut fence = wall("fence", 120);
    fence.profile = CollisionProfile::CHARACTERS_ONLY;
    vec![
        floor_tile("floor a", -200, -200, 200),
        floor_tile("floor b", 0, -200, 200),
        floor_tile("floor c", -200, 0, 200),
        floor_tile("floor d", 0, 0, 200),
        iron,
        fence,
        solid("pillar", ball(30), Placement::at(at(-150, 0, 30))),
        solid(
            "barrel",
            Shape::Cylinder {
                radius: cm(20),
                half_height: cm(40),
            },
            Placement::at(at(-150, 100, 40)),
        ),
        solid(
            "rock",
            Shape::Convex {
                points: vec![at(0, 0, 0), at(20, 0, 0), at(0, 20, 0), at(0, 0, 20)],
            },
            Placement::at(at(-150, -100, 0)),
        ),
        solid(
            "post",
            Shape::Capsule {
                radius: cm(5),
                half_height: cm(50),
            },
            Placement::at(at(-100, 100, 50)),
        ),
        solid("step", block(20, 20, 5), Placement::at(at(-100, -100, 5))),
    ]
}

fn world_with(level: CollisionLevel) -> PhysicsWorld {
    let mut world = PhysicsWorld::new();
    world.set_level(Some(level)).unwrap();
    world
}

#[test]
fn a_hit_on_the_level_names_the_part_and_its_material() {
    let world = world_with(level(&sample()));
    let ask = |from, to, channel| {
        let hit = world
            .line_trace(from, to, &QueryParams::on(channel))
            .unwrap();
        assert_eq!(hit.struck, Struck::Level);
        let name = world.part_name(hit.part.unwrap()).unwrap().to_string();
        (name, hit.material.name)
    };
    let down = |x, y| ask(at(x, y, 190), at(x, y, -10), Channel::Sight).0;
    assert_eq!(down(-50, -50), "floor a");
    assert_eq!(down(50, -50), "floor b");
    assert_eq!(down(-50, 50), "floor c");
    assert_eq!(down(50, 50), "floor d");
    assert_eq!(down(-150, 0), "pillar");
    assert_eq!(down(-150, 100), "barrel");
    assert_eq!(down(-145, -95), "rock");
    assert_eq!(down(-100, 100), "post");
    assert_eq!(down(-100, -100), "step");
    let ahead = |channel| ask(at(0, 0, 100), at(199, 0, 100), channel);
    assert_eq!(ahead(Channel::Sight), ("iron wall".into(), "metal".into()));
    assert_eq!(
        ahead(Channel::Characters),
        ("fence".into(), "default".into())
    );
}

#[test]
fn a_file_brings_back_the_same_level() {
    let built = level(&sample());
    let bytes = built.to_bytes();
    let read = CollisionLevel::from_bytes(&bytes).unwrap();
    assert_eq!(read.to_bytes(), bytes);
    assert_eq!(read.fingerprint(), built.fingerprint());
    let mut worlds = [world_with(built), world_with(read)];
    for world in &mut worlds {
        put(world, 1, crate_of(15, 8), at(-100, -95, 80));
        steps(world, 90);
    }
    assert_eq!(worlds[0].state_hash(), worlds[1].state_hash());
}

#[test]
fn the_bytes_of_a_level_are_the_same_on_every_computer() {
    assert_eq!(level(&sample()).fingerprint(), 9_521_565_959_265_056_789);
}

#[test]
fn a_damaged_file_is_refused() {
    let bytes = level(&sample()).to_bytes();
    for length in 0..bytes.len().min(600) {
        assert!(CollisionLevel::from_bytes(&bytes[..length]).is_err());
    }
    for place in (0..bytes.len()).step_by(37) {
        let mut bad = bytes.clone();
        bad[place] ^= 0x40;
        assert!(CollisionLevel::from_bytes(&bad).is_err(), "{place}");
    }
}

#[test]
fn a_part_that_cannot_be_built_is_named() {
    let flat = part("rug", vec![[at(0, 0, 0), at(50, 0, 0), at(99, 0, 0)]]);
    let far = floor_tile("moon", 10_000_000, 0, 100);
    let empty = part("ghost", Vec::new());
    let ball = solid("ball", ball(0), Placement::default());
    let sheet = solid(
        "sheet",
        Shape::Convex {
            points: vec![at(0, 0, 0), at(9, 0, 0), at(9, 9, 0)],
        },
        Placement::default(),
    );
    let mut ice = floor_tile("ice", 0, 0, 100);
    ice.material.friction = -Fx::ONE;
    for (bad, name) in [
        (flat, "rug"),
        (far, "moon"),
        (empty, "ghost"),
        (ball, "ball"),
        (sheet, "sheet"),
        (ice, "ice"),
    ] {
        let parts = [floor_tile("floor", 0, 0, 200), bad];
        let built = CollisionLevel::build(&parts);
        let said: Vec<String> = built.faults.iter().map(|one| one.to_string()).collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with(&format!("{name}: ")), "{said:?}");
        assert_eq!(built.level.part_names(), ["floor"]);
    }
}

#[test]
fn thin_walls_and_lost_triangles_are_told_by_name() {
    let slab = |name: &str, thick: i32| {
        let top = quad([
            at(0, 0, thick),
            at(80, 0, thick),
            at(80, 80, thick),
            at(0, 80, thick),
        ]);
        let bottom = quad([at(0, 80, 0), at(80, 80, 0), at(80, 0, 0), at(0, 0, 0)]);
        part(name, [top, bottom].concat())
    };
    let mut ragged = floor_tile("ragged", 500, 0, 80);
    if let Form::Triangles(triangles) = &mut ragged.form {
        triangles.push([at(500, 0, 0), at(520, 0, 0), at(540, 0, 0)]);
    }
    let parts = [slab("card", 3), slab("brick", 12), ragged];
    let warnings = CollisionLevel::build(&parts).warnings;
    let said: Vec<String> = warnings.iter().map(|one| one.to_string()).collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("ragged: 1 triangles have no area"));
    assert!(said[1].starts_with("card: is thinner than 5 cm"));
}

#[test]
fn a_box_slides_over_the_joints_between_floor_parts() {
    let mut world = PhysicsWorld::new();
    let mut parts: Vec<LevelPart> = (0..24)
        .map(|index| floor_tile(&format!("tile {index}"), index * 50, -25, 50))
        .collect();
    for one in &mut parts {
        one.material.friction = Fx::ZERO;
    }
    world.set_level(Some(level(&parts))).unwrap();
    let mut sled = BodySetup::loose(vec![Placed::from(block(15, 15, 10))], cm(5));
    sled.material.friction = Fx::ZERO;
    put(&mut world, 1, sled, at(30, 0, 10));
    steps(&mut world, 10);
    world
        .set_speeds(entity(1), at(300, 0, 0), at(0, 0, 0))
        .unwrap();
    for _ in 0..200 {
        world.step();
        let body = world.body(entity(1)).unwrap();
        assert!((body.velocity.x.to_f64() - 300.0).abs() < 1.0, "{body:?}");
        assert!((body.place.at.z.to_f64() - 10.0).abs() < 1.0, "{body:?}");
    }
}

#[test]
fn a_level_can_be_changed_for_another() {
    let mut world = world_with(level(&sample()));
    put(&mut world, 1, crate_of(15, 8), at(60, 60, 15));
    steps(&mut world, 60);
    world
        .set_level(Some(level(&[wall("lone wall", 100)])))
        .unwrap();
    steps(&mut world, 60);
    assert!(height(&world, 1) < -100.0);
    let hit = world.line_trace(
        at(0, 0, 50),
        at(150, 0, 50),
        &QueryParams::on(Channel::Sight),
    );
    let part = hit.unwrap().part.unwrap();
    assert_eq!(world.part_name(part), Some("lone wall"));
    world.set_level(None).unwrap();
    assert!(world.level().is_none());
}
