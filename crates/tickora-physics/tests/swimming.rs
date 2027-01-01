mod common;

use common::walking::*;
use common::*;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{
    BodySetup, Channel, CharacterInput, LevelPart, Placed, Placement, QueryParams, Shape, Size,
    SwimTuning,
};

const SURFACE: i32 = 0;

fn pool() -> Vec<LevelPart> {
    vec![
        slab("bed", at(0, -500, -420), at(1_000, 500, -400)),
        slab("shore", at(-600, -500, -420), at(0, 500, 20)),
        slab("far shore", at(1_000, -500, -420), at(1_600, 500, 200)),
    ]
}

struct Swimmer(Walker);

impl Swimmer {
    fn new(feet: Location) -> Swimmer {
        Swimmer(Walker::new(standing_on(&pool()), feet))
    }

    fn swim(&mut self, input: CharacterInput, ticks: u32) {
        let params = QueryParams::on(Channel::Characters);
        for _ in 0..ticks {
            let it = &mut self.0;
            it.movement.swim(
                &it.world,
                &it.tuning,
                &SwimTuning::default(),
                (&mut it.feet, cm(SURFACE)),
                &input,
                &params,
            );
        }
    }

    fn eyes(&self) -> Fx {
        self.0.movement.eye(self.0.feet).z
    }
}

fn deep(z: i32) -> Location {
    at(500, 0, z)
}

#[test]
fn a_swimmer_rises_until_his_eyes_are_above_the_water_and_stays() {
    let mut swimmer = Swimmer::new(deep(-390));
    swimmer.swim(REST, 600);
    let eyes = swimmer.eyes();
    assert!(eyes > cm(9) && eyes < cm(13), "{}", eyes.to_f64());
    swimmer.swim(LEAP, 60);
    assert!((swimmer.eyes() - eyes).abs() < cm(2));
}

#[test]
fn he_dives_where_he_looks_or_by_crouching_and_stops_at_the_bed() {
    let mut swimmer = Swimmer::new(deep(-168));
    let level = CharacterInput {
        pitch: cm(-10),
        ..EAST
    };
    swimmer.swim(level, 60);
    assert!(swimmer.eyes() > cm(9));
    let down = CharacterInput {
        pitch: cm(-60),
        ..EAST
    };
    swimmer.swim(down, 60);
    assert!(swimmer.eyes() < cm(-60), "{}", swimmer.eyes().to_f64());
    let sinks = CharacterInput {
        crouching: true,
        ..REST
    };
    swimmer.swim(sinks, 400);
    let bed = swimmer.0.feet.z;
    assert!(bed > cm(-432) && bed < cm(-400), "{}", bed.to_f64());
    let up = CharacterInput {
        pitch: cm(60),
        ..EAST
    };
    swimmer.swim(up, 60);
    assert!(swimmer.0.feet.z > bed + cm(60));
    assert_eq!(swimmer.0.movement.size, Size::Standing);
}

#[test]
fn he_swims_only_where_he_cannot_stand_with_his_head_out() {
    let swimmer = Swimmer::new(deep(-168));
    let params = QueryParams::on(Channel::Characters);
    let (world, tuning) = (&swimmer.0.world, &swimmer.0.tuning);
    let swims = |feet: Location, surface: i32| tuning.swims(world, feet, cm(surface), &params);
    assert!(swims(deep(-168), 0));
    assert!(swims(deep(-400), 0));
    assert!(!swims(deep(-400), -300));
    assert!(!swims(deep(-400), -250));
    assert!(swims(deep(-400), -250 + 30));
}

#[test]
fn he_finds_a_low_edge_and_none_that_is_too_high() {
    let swimmer = Swimmer::new(at(45, 0, -168));
    let params = QueryParams::on(Channel::Characters);
    let (world, tuning) = (&swimmer.0.world, &swimmer.0.tuning);
    let edge =
        |feet: Location, yaw: i32| tuning.edge_ahead(world, feet, cm(SURFACE), cm(yaw), &params);
    assert!(edge(at(45, 0, -168), 180).is_some());
    assert!(edge(at(45, 0, -168), 0).is_none());
    assert!(edge(at(955, 0, -168), 0).is_none());
}

fn thing(weight: i32, floats: bool) {
    let mut world = standing_on(&pool());
    let half = at(20, 20, 20);
    let shape = Placed {
        shape: Shape::Box { half },
        place: Placement::at(at(0, 0, 20)),
    };
    let setup = BodySetup::loose(vec![shape], cm(weight));
    world
        .spawn_body(entity(7), setup, Placement::at(deep(100)))
        .unwrap();
    for _ in 0..1_200 {
        world.float(entity(7), cm(SURFACE), false).unwrap();
        world.step();
    }
    let body = world.body(entity(7)).unwrap();
    let z = body.place.at.z;
    if floats {
        assert!(z > cm(-50) && z < cm(45), "{}", z.to_f64());
    } else {
        assert!(z < cm(-350), "{}", z.to_f64());
    }
    let speed = body.velocity.z.to_f64();
    assert!(speed.abs() < 3.0, "{weight} kg at {speed} cm a second");
}

#[test]
fn a_light_box_floats_and_a_heavy_one_sinks() {
    thing(20, true);
    thing(5, true);
    thing(120, false);
}
