use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{
    Body, BodySetup, ClimbArea, ClimbWay, Climbing, Lift, Mobility, PhysicalMaterial, PhysicsWorld,
    Placed, Placement, Rotation, Shape,
};

pub const NAME: &str = "climbs";

const LEDGE_EDGE: i32 = 620;
const LEDGE_TOP: i32 = 150;
const LIFT_LOW: [i32; 3] = [555, 450, -50];
const LIFT_HIGH: [i32; 3] = [555, 450, 90];
const LIFT_HALF: [i32; 3] = [60, 60, 30];

struct Crate {
    model: Model,
    at: [i32; 3],
    yaw: i32,
    half: [i32; 3],
    mass: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Model {
    pub mesh: &'static str,
    pub scale: f64,
}

const CRATES: [Crate; 3] = [
    Crate {
        model: Model {
            mesh: "low_crate",
            scale: 1.0,
        },
        at: [330, 250, 0],
        yaw: 0,
        half: [40, 40, 20],
        mass: 60,
    },
    Crate {
        model: Model {
            mesh: "crate",
            scale: 1.0,
        },
        at: [414, 250, 0],
        yaw: 0,
        half: [40, 40, 40],
        mass: 90,
    },
    Crate {
        model: Model {
            mesh: "crate",
            scale: 0.5,
        },
        at: [250, 360, 0],
        yaw: 15,
        half: [20, 20, 20],
        mass: 10,
    },
];

pub struct Climbs {
    pub areas: [ClimbArea; 2],
    pub lift: Entity,
    pub drawn: Vec<(Entity, Model)>,
}

fn at([x, y, z]: [i32; 3]) -> Location {
    Location::new(Fx::from_int(x), Fx::from_int(y), Fx::from_int(z))
}

fn wooden(half: [i32; 3]) -> BodySetup {
    let shape = Placed {
        shape: Shape::Box { half: at(half) },
        place: Placement::at(at([0, 0, half[2]])),
    };
    BodySetup {
        material: PhysicalMaterial::known("wood").unwrap_or_default(),
        ..BodySetup::fixed(vec![shape])
    }
}

pub fn areas() -> [ClimbArea; 2] {
    let area = |way: ClimbWay, y: i32, half_width: i32| ClimbArea {
        way,
        foot: at([LEDGE_EDGE, y, 0]),
        yaw: Fx::ZERO,
        half_width: Fx::from_int(half_width),
        height: Fx::from_int(LEDGE_TOP),
    };
    let onto = at([LEDGE_EDGE + 42, 330, LEDGE_TOP]);
    [
        area(ClimbWay::Ladder, 230, 30),
        area(ClimbWay::Ledge { onto }, 330, 40),
    ]
}

impl Climbs {
    pub fn place(world: &mut World, physics: &mut PhysicsWorld, player: Entity) -> Climbs {
        world.register::<Climbing>();
        world.register::<Lift>();
        world.register::<Body>();
        let known = "Climbs::place registers every component";
        world.insert(player, Climbing::default()).expect(known);
        let mut drawn = Vec::new();
        for one in &CRATES {
            let thing = world.spawn();
            let setup = BodySetup {
                mass: Fx::from_int(one.mass),
                mobility: Mobility::Dynamic,
                ..wooden(one.half)
            };
            let place = Placement {
                at: at(one.at),
                turn: Rotation::from_degrees(Fx::ZERO, Fx::from_int(one.yaw), Fx::ZERO),
            };
            let placed = physics.spawn_body(thing, setup, place);
            placed.expect("the crates of the table are sound");
            drawn.push((thing, one.model));
        }
        let lift = world.spawn();
        let setup = BodySetup {
            mobility: Mobility::Kinematic,
            ..wooden(LIFT_HALF)
        };
        let placed = physics.spawn_body(lift, setup, Placement::at(at(LIFT_LOW)));
        placed.expect("the lift is sound");
        let runs = Lift::between(at(LIFT_LOW), at(LIFT_HIGH));
        world.insert(lift, runs).expect(known);
        let platform = Model {
            mesh: "low_crate",
            scale: 1.5,
        };
        drawn.push((lift, platform));
        physics.write_bodies(world).expect(known);
        Climbs {
            areas: areas(),
            lift,
            drawn,
        }
    }
}
