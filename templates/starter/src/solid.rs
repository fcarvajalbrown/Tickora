use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_objects::way;
use tickora_physics::{
    BodySetup, CollisionLevel, CollisionProfile, PhysicsWorld, Placed, Placement, Shape,
};
use tickora_play::mover::is_free;
use tickora_play::{Grid, Nodes, Tile};

use crate::layout::{CREATURE, DOOR, SHUT_DOOR};
use crate::tuning;

const WALLS_CM: i32 = 300;
const GROUND_CM: i32 = 20;

#[derive(Debug)]
struct Paths {
    open: Nodes,
    shut: Nodes,
}

#[derive(Debug)]
pub struct Solids {
    way: way::Solids,
    paths: Option<Paths>,
}

fn block(low: [i32; 3], high: [i32; 3]) -> Placed {
    let half = |axis: usize| Fx::from_ratio((high[axis] - low[axis]).into(), 2);
    let middle = |axis: usize| Fx::from_ratio((high[axis] + low[axis]).into(), 2);
    Placed {
        shape: Shape::Box {
            half: Location::new(half(0), half(1), half(2)),
        },
        place: Placement::at(Location::new(middle(0), middle(1), middle(2))),
    }
}

fn across(grid: &Grid, row: i32, first: i32, last: i32) -> Placed {
    let size = grid.tile_cm();
    let near = (grid.origin_row() - row) * size;
    let left = (first - grid.origin_column()) * size;
    let right = (last + 1 - grid.origin_column()) * size;
    block([near, left, 0], [near + size, right, WALLS_CM])
}

fn ground(grid: &Grid) -> Placed {
    let size = grid.tile_cm();
    let far = (grid.origin_row() + 1) * size;
    let left = -grid.origin_column() * size;
    let low = [far - grid.rows() * size, left, -GROUND_CM];
    block(low, [far, left + grid.columns() * size, 0])
}

fn rooms(grid: &Grid) -> Vec<BodySetup> {
    let kind = |tile: Tile| match (grid.blocks_walking(tile), grid.blocks_sight(tile)) {
        _ if grid.has_mark(tile, DOOR) => None,
        (false, _) => None,
        (true, true) => Some(CollisionProfile::BLOCK_ALL),
        (true, false) => Some(CollisionProfile::SEE_THROUGH),
    };
    [CollisionProfile::BLOCK_ALL, CollisionProfile::SEE_THROUGH]
        .into_iter()
        .filter_map(|profile| {
            let mut shapes = Vec::new();
            for row in -1..=grid.rows() {
                let mut first = None;
                for column in -1..=grid.columns() + 1 {
                    let inside = column <= grid.columns();
                    let solid = inside && kind(Tile::new(row, column)) == Some(profile);
                    match (first, solid) {
                        (None, true) => first = Some(column),
                        (Some(start), false) => {
                            shapes.push(across(grid, row, start, column - 1));
                            first = None;
                        }
                        _ => {}
                    }
                }
            }
            if profile == CollisionProfile::BLOCK_ALL {
                shapes.push(ground(grid));
            }
            (!shapes.is_empty()).then(|| BodySetup {
                profile,
                ..BodySetup::fixed(shapes)
            })
        })
        .collect()
}

impl Solids {
    pub fn new(
        level: CollisionLevel,
        drawn: Option<&Grid>,
        has_letters: bool,
        start: Location,
    ) -> Result<(Solids, Location), String> {
        let rooms = drawn.map(rooms).unwrap_or_default();
        let way = way::Solids::new(level, rooms, tuning::person());
        let start = way.start(start)?;
        let letters = drawn.filter(|_| has_letters);
        let paths = letters.map(|grid| Paths::new(&way.physics(), grid));
        let paths = paths.transpose()?;
        Ok((Solids { way, paths }, start))
    }

    pub fn way(&self) -> &way::Solids {
        &self.way
    }

    pub fn physics(&self) -> PhysicsWorld {
        self.way.physics()
    }

    pub fn nodes(&self, door_is_shut: bool) -> Option<&Nodes> {
        let paths = self.paths.as_ref()?;
        Some(if door_is_shut {
            &paths.shut
        } else {
            &paths.open
        })
    }

    pub fn shut_door(physics: &mut PhysicsWorld, door: Entity, grid: &Grid) {
        let shapes = grid
            .marked(DOOR)
            .into_iter()
            .map(|tile| across(grid, tile.row, tile.column, tile.column))
            .collect();
        physics
            .spawn_body(door, BodySetup::fixed(shapes), Placement::default())
            .expect("a door is a plain box and was taken away before");
    }
}

impl Paths {
    fn new(physics: &PhysicsWorld, grid: &Grid) -> Result<Paths, String> {
        let from = grid.centre(grid.marked(CREATURE)[0]);
        let person = tuning::person();
        let from = person
            .stand(physics, from)
            .ok_or("the creature starts inside something solid")?;
        let found = person.walkable(physics, from);
        if !found.is_whole {
            eprintln!("the level is too large for the creature, which keeps to a part of it");
        }
        let open = Nodes::new(tuning::NODE_CM, &found.points)?;
        let mut shut = grid.clone();
        for tile in grid.marked(DOOR) {
            shut.set_cell(tile, SHUT_DOOR)?;
        }
        let shut = open.only(|at| is_free(&shut, tuning::WALKER.half_width_cm, at.x, at.y))?;
        Ok(Paths { open, shut })
    }
}
