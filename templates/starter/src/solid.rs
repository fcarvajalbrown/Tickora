use tickora_audio::Occluder;
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{
    BodySetup, Channel, CollisionLevel, CollisionProfile, PhysicsWorld, Placed, Placement,
    QueryParams, Shape,
};
use tickora_play::mover::{approach, distance, heading, is_free};
use tickora_play::{Grid, GridOccluder, Nodes, Place, Stalker, Tile};

use crate::layout::{CREATURE, DOOR, SHUT_DOOR};
use crate::tuning;

const WALLS_CM: i32 = 300;
const GROUND_CM: i32 = 20;
const START_DROP_CM: i32 = 50;
const NODES_AHEAD: usize = 10;
const FAR_FROM_A_NODE_CM: i32 = 200;
const STRAIGHT_AT_CM: i32 = 200;
const FACING_TILES: i64 = 8;
const LOWEST_SOUND_CM: i32 = 100;
const DEGREES_IN_A_RADIAN: i32 = 5_730;

#[derive(Debug)]
struct Paths {
    open: Nodes,
    shut: Nodes,
}

#[derive(Debug)]
pub struct Solids {
    level: CollisionLevel,
    rooms: Vec<BodySetup>,
    paths: Option<Paths>,
}

pub struct Around<'a> {
    pub physics: &'a PhysicsWorld,
    pub nodes: &'a Nodes,
    pub creature: Location,
    pub player: Location,
}

pub struct Muffling<'a> {
    physics: &'a PhysicsWorld,
    ways: Option<(&'a Nodes, GridOccluder<'a>)>,
}

fn on(channel: Channel) -> QueryParams<'static> {
    QueryParams::on(channel)
}

fn above(at: Location, cm: i32) -> Location {
    Location::new(at.x, at.y, at.z + Fx::from_int(cm))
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
        letters: Option<&Grid>,
        start: Location,
    ) -> Result<(Solids, Location), String> {
        let mut solids = Solids {
            level,
            rooms: letters.map(rooms).unwrap_or_default(),
            paths: None,
        };
        let physics = solids.physics();
        let drop = Fx::from_int(START_DROP_CM);
        let start = tuning::body()
            .stand(&physics, start, drop, &on(Channel::Characters))
            .ok_or("the player starts inside something solid or with no floor under him")?;
        if let Some(thing) = solids.level.inside(above(start, tuning::CHEST_CM)) {
            return Err(format!(
                "the player starts inside {thing}; if it is meant as a room, make its material double sided"
            ));
        }
        if let Some(grid) = letters {
            solids.paths = Some(Paths::new(&physics, grid)?);
        }
        Ok((solids, start))
    }

    pub fn physics(&self) -> PhysicsWorld {
        let mut world = PhysicsWorld::new();
        world
            .set_level(Some(self.level.clone()))
            .expect("the collision of a level is checked when it is built");
        for (index, room) in (0..).zip(&self.rooms) {
            let entity = Entity::new(u32::MAX - index, 0);
            world
                .spawn_body(entity, room.clone(), Placement::default())
                .expect("a room is made of plain boxes");
        }
        world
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
        let body = tuning::body();
        let characters = on(Channel::Characters);
        let from = body
            .stand(physics, from, Fx::from_int(START_DROP_CM), &characters)
            .ok_or("the creature starts inside something solid")?;
        let (cell, most) = (tuning::NODE_CM, tuning::MOST_NODES);
        let found = body.walkable(physics, from, cell, most, &characters);
        if !found.is_whole {
            eprintln!("the level is too large for the creature, which keeps to a part of it");
        }
        let open = Nodes::new(cell, &found.points)?;
        let mut shut = grid.clone();
        for tile in grid.marked(DOOR) {
            shut.set_cell(tile, SHUT_DOOR)?;
        }
        let shut = open.only(|at| is_free(&shut, tuning::WALKER.half_width_cm, at.x, at.y))?;
        Ok(Paths { open, shut })
    }
}

impl Around<'_> {
    fn sees_through(&self, from: Location, to: Location) -> bool {
        let sight = on(Channel::Sight);
        self.physics.line_trace(from, to, &sight).is_none()
    }

    fn shows(&self, from: Location, to: Location) -> bool {
        [tuning::EYES_CM, tuning::CHEST_CM]
            .into_iter()
            .any(|height| self.sees_through(from, above(to, height)))
    }

    pub fn lights_up(&self, lamp: &Location, reach_cm: i32) -> bool {
        distance(*lamp, self.player) <= Fx::from_int(reach_cm) && self.shows(*lamp, self.player)
    }

    pub fn on_the_floor(&self, at: Location) -> Location {
        let body = tuning::body();
        body.stand(
            self.physics,
            at,
            body.max_step_height,
            &on(Channel::Characters),
        )
        .unwrap_or(at)
    }

    pub fn turn(&self, stalker: &Stalker, at: Location, yaw: i32, most: i32) -> i32 {
        let here = self.nodes.grid().tile_at(at.x, at.y);
        let x = Fx::from_int(here.row - stalker.facing.row);
        let y = Fx::from_int(stalker.facing.column - here.column);
        let length = (x * x + y * y).sqrt();
        if length == Fx::ZERO {
            return 0;
        }
        let [ahead_x, ahead_y] = heading(yaw);
        let aside = (ahead_x * y - ahead_y * x) / length;
        if ahead_x * x + ahead_y * y <= Fx::ZERO {
            return if aside < Fx::ZERO { -most } else { most };
        }
        let left = (aside * Fx::from_int(DEGREES_IN_A_RADIAN)).floor_to_int();
        left.clamp((-most).into(), most.into()) as i32
    }
}

impl Place for Around<'_> {
    fn grid(&self) -> &Grid {
        self.nodes.grid()
    }

    fn tile_of(&self, at: Location) -> Tile {
        self.nodes
            .nearest(at, FAR_FROM_A_NODE_CM, tuning::CREATURE_ARMS_CM)
            .unwrap_or_else(|| self.grid().tile_at(at.x, at.y))
    }

    fn centre(&self, tile: Tile) -> Location {
        let point = self.nodes.point(tile);
        let point = point.unwrap_or_else(|| self.grid().centre(tile));
        Location::new(point.x, point.y, self.creature.z)
    }

    fn clear(&self, from: &Location, to: &Location) -> bool {
        self.shows(above(*from, tuning::EYES_CM), *to)
    }

    fn within_arms(&self, from: &Location, to: &Location) -> bool {
        (from.z - to.z).abs() <= Fx::from_int(tuning::CREATURE_ARMS_CM) && self.clear(from, to)
    }

    fn within_reach(&self, from: Location, to: Location) -> bool {
        let characters = on(Channel::Characters);
        distance(from, to) <= Fx::from_int(STRAIGHT_AT_CM)
            && tuning::body()
                .walks_straight(self.physics, from, to, &characters)
                .is_some()
    }

    fn step_towards(&self, from: Location, target: Tile, speed: Fx) -> Location {
        let here = self.tile_of(from);
        let mut route = self.nodes.route(here, target, NODES_AHEAD);
        let own = self.nodes.point(here);
        if here == target {
            route.extend(own);
        }
        if route.is_empty() {
            return from;
        }
        let body = tuning::body();
        let characters = on(Channel::Characters);
        let mut ahead = route.len();
        while ahead > 0 {
            let to = route[ahead - 1];
            let end = body.walks_straight(self.physics, from, to, &characters);
            if end.is_some() {
                return approach(from, to, speed);
            }
            ahead /= 2;
        }
        let left = self.grid().walking_distances(target);
        let free = self
            .nodes
            .near(from, tuning::NODE_CM * 2, tuning::CREATURE_ARMS_CM)
            .filter(|(_, point)| {
                body.walks_straight(self.physics, from, *point, &characters)
                    .is_some()
            })
            .min_by_key(|(tile, point)| {
                let tiles = self.grid().distance_in(&left, *tile);
                (tiles.unwrap_or(u32::MAX), distance(from, *point))
            });
        free.map(|(_, point)| point)
            .or(own)
            .map_or(from, |to| approach(from, to, speed))
    }

    fn ahead(&self, from: Location, to: Location) -> Tile {
        let here = self.grid().tile_at(to.x, to.y);
        let (x, y) = ((to.x - from.x).raw(), (to.y - from.y).raw());
        let longest = x.abs().max(y.abs()).max(1);
        let tiles = |part: i64| (part * FACING_TILES / longest) as i32;
        Tile::new(here.row - tiles(x), here.column + tiles(y))
    }
}

impl<'a> Muffling<'a> {
    pub fn new(physics: &'a PhysicsWorld, nodes: Option<&'a Nodes>) -> Muffling<'a> {
        let ways =
            nodes.map(|nodes| (nodes, GridOccluder::new(nodes.grid(), tuning::WALLS_MUFFLE)));
        Muffling { physics, ways }
    }
}

impl Occluder for Muffling<'_> {
    fn occlusion(&self, listener: Location, source: Location) -> i64 {
        let lifted = above(source, LOWEST_SOUND_CM);
        let sound = on(Channel::Sound);
        if self.physics.line_trace(listener, lifted, &sound).is_none() {
            return 0;
        }
        let least = tuning::WALLS_MUFFLE.blocked_at_least;
        let feet = above(listener, -tuning::EYES_CM);
        let round = self.ways.as_ref().and_then(|(nodes, ways)| {
            let near = |at: Location| {
                let tile = nodes.nearest(at, FAR_FROM_A_NODE_CM, tuning::CREATURE_ARMS_CM)?;
                nodes.point(tile)
            };
            Some(ways.occlusion(near(feet)?, near(source)?))
        });
        round.unwrap_or(least).max(least)
    }
}
