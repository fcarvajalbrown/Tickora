mod common;

use common::walking::*;
use common::*;
use tickora_core::fx::Fx;
use tickora_core::limits::{LONGEST_MOVING_SIDE_CM, THINNEST_LOOSE_PART_CM};
use tickora_core::noise::Location;
use tickora_physics::{
    BodySetup, Hang, Joint, Lift, PhysicsWorld, Placed, Placement, Rotation, Shape,
};

const LIFT: u32 = 50;
const HALF: i32 = LONGEST_MOVING_SIDE_CM / 2;
const LIGHT: Fx = Fx::from_raw(Fx::ONE.raw() / 16);
const HEAVY: Fx = Fx::from_int(1_000);

fn wide_floor() -> PhysicsWorld {
    let side = 2_000;
    let tiles: Vec<_> = (-5..5)
        .flat_map(|x| (-5..5).map(move |y| (x, y)))
        .map(|(x, y)| floor_tile(&format!("floor {x} {y}"), x * side, y * side, side))
        .collect();
    standing_on(&tiles)
}

fn standing(shape: Shape, half_height: i32) -> Placed {
    Placed {
        shape,
        place: Placement::at(at(0, 0, half_height)),
    }
}

fn largest_shapes() -> [(&'static str, Placed); 5] {
    let thin = cm(THINNEST_LOOSE_PART_CM) / cm(2);
    let cylinder = Shape::Cylinder {
        radius: cm(HALF),
        half_height: cm(HALF),
    };
    let beam = Shape::Box {
        half: Location::new(cm(HALF), thin, thin),
    };
    let sheet = Shape::Box {
        half: Location::new(cm(HALF), cm(HALF), thin),
    };
    [
        ("box", standing(block(HALF, HALF, HALF), HALF)),
        ("ball", standing(ball(HALF), HALF)),
        ("barrel", standing(cylinder, HALF)),
        ("beam", Placed::from(beam)),
        ("sheet", Placed::from(sheet)),
    ]
}

fn stays_in_the_yard(world: &PhysicsWorld, index: u32, what: &str) {
    let at = world.body(entity(index)).unwrap().place.at;
    let far = cm(20 * LONGEST_MOVING_SIDE_CM);
    let is_near = [at.x, at.y, at.z].iter().all(|part| part.abs() < far);
    assert!(is_near, "{what}: {at:?}");
}

#[test]
fn moving_things_of_the_largest_size_fall_spin_and_strike_each_other() {
    for (name, shape) in largest_shapes() {
        for (below, above) in [(HEAVY, LIGHT), (LIGHT, HEAVY)] {
            let mut world = wide_floor();
            let loose = |mass| BodySetup::loose(vec![shape.clone()], mass);
            put(&mut world, 1, loose(below), at(0, 0, 10));
            let over = LONGEST_MOVING_SIDE_CM + 100;
            put(&mut world, 2, loose(above), at(HALF / 2, HALF / 3, over));
            world
                .set_speeds(entity(2), at(300, -200, -900), at(90, 180, 45))
                .unwrap();
            steps(&mut world, 600);
            stays_in_the_yard(&world, 1, name);
            stays_in_the_yard(&world, 2, name);
        }
    }
}

#[test]
fn a_lift_of_the_largest_size_carries_him_and_a_large_crate() {
    let (low, high) = (at(0, 0, 10), at(0, 0, 310));
    let mut world = wide_floor();
    put(&mut world, LIFT, platform(at(HALF, HALF, 10)), low);
    let cube = Placed::from(block(500, 500, 500));
    let crate_on_it = BodySetup::loose(vec![cube], HEAVY);
    put(&mut world, 1, crate_on_it, at(1_200, 1_200, 521));
    let mut walker = Walker::new(world, at(0, 0, 20));
    walker.lift = Some((LIFT, Lift::between(low, high)));
    walker.go(REST, 120);
    walker.lift.as_mut().unwrap().1.goes_up = true;
    walker.go(REST, 480);
    let [_, _, feet] = walker.place();
    assert!((feet - 320.0).abs() < 1.0, "{feet}");
    let on_it = walker.at(1)[2];
    assert!((on_it - 820.0).abs() < 5.0, "{on_it}");
}

#[test]
fn a_lid_and_a_drawer_of_the_largest_size_move_under_a_falling_weight() {
    let thick = 5;
    for joint in [Joint::Hinge, Joint::Slide] {
        let mut world = wide_floor();
        let leaf = Placed {
            shape: block(HALF, HALF, thick),
            place: Placement::at(at(HALF, 0, thick)),
        };
        let hang = Hang {
            joint,
            at: at(0, 0, 0),
            along: match joint {
                Joint::Hinge => at(0, -1, 0),
                Joint::Slide => at(1, 0, 0),
            },
            opens_to: cm(90),
            starts_at: Fx::ZERO,
        };
        let place = Placement {
            at: at(0, 0, 100),
            turn: Rotation::NONE,
        };
        let setup = BodySetup::loose(vec![leaf], HEAVY);
        world.spawn_hung(entity(5), setup, place, &hang).unwrap();
        world.drive(entity(5), cm(60), cm(10_000));
        steps(&mut world, 240);
        let weight = BodySetup::loose(vec![Placed::from(ball(500))], HEAVY);
        put(&mut world, 1, weight, at(HALF, 0, HALF));
        world.drive(entity(5), cm(-60), cm(10_000));
        steps(&mut world, 480);
        let open = world.hung_at(entity(5)).unwrap();
        assert!(open > cm(-5) && open < cm(95), "{joint:?} {open:?}");
        stays_in_the_yard(&world, 1, "the weight");
    }
}
