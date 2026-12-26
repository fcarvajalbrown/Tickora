use tickora_audio::Occluder;
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{
    BodySetup, Channel, CharacterTuning, CollisionLevel, PhysicsWorld, Placement, QueryParams,
    Struck, Walkable,
};
use tickora_play::mover::{approach, distance, heading};
use tickora_play::{Grid, GridOccluder, Nodes, OcclusionTuning, Place, Stalker, Tile};

use crate::door::Standing;

const START_DROP_CM: i32 = 50;
const NODES_AHEAD: usize = 10;
const FAR_FROM_A_NODE_CM: i32 = 200;
const STRAIGHT_AT_CM: i32 = 200;
const FACING_TILES: i64 = 8;
const LOWEST_SOUND_CM: i32 = 100;
const DEGREES_IN_A_RADIAN: i32 = 5_730;

#[derive(Clone, Copy, Debug)]
pub struct Person {
    pub body: CharacterTuning,
    pub eyes_cm: i32,
    pub chest_cm: i32,
    pub arms_cm: i32,
    pub node_cm: i32,
    pub most_nodes: usize,
}

#[derive(Clone, Debug)]
pub struct Solids {
    level: CollisionLevel,
    rooms: Vec<BodySetup>,
    person: Person,
}

#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub physics: &'a PhysicsWorld,
    pub nodes: &'a Nodes,
    pub creature: Location,
    pub player: Location,
    pub person: Person,
}

pub struct Muffling<'a> {
    physics: &'a PhysicsWorld,
    ways: Option<(&'a Nodes, GridOccluder<'a>)>,
    person: Person,
    walls: OcclusionTuning,
}

fn on(channel: Channel) -> QueryParams<'static> {
    QueryParams::on(channel)
}

fn above(at: Location, cm: i32) -> Location {
    Location::new(at.x, at.y, at.z + Fx::from_int(cm))
}

impl Default for Person {
    fn default() -> Person {
        Person {
            body: CharacterTuning::default(),
            eyes_cm: 165,
            chest_cm: 100,
            arms_cm: 150,
            node_cm: 40,
            most_nodes: 60_000,
        }
    }
}

impl Person {
    pub fn stand(&self, physics: &PhysicsWorld, at: Location) -> Option<Location> {
        let drop = Fx::from_int(START_DROP_CM);
        self.body.stand(physics, at, drop, &on(Channel::Characters))
    }

    pub(crate) fn standing(&self, feet: Location) -> Standing {
        Standing {
            feet,
            radius: self.body.radius,
            height: self.body.standing_height,
        }
    }

    pub(crate) fn nearest(&self, nodes: &Nodes, at: Location) -> Option<Tile> {
        nodes.nearest(at, FAR_FROM_A_NODE_CM, self.arms_cm)
    }

    pub fn walkable(&self, physics: &PhysicsWorld, from: Location) -> Walkable {
        let characters = on(Channel::Characters);
        self.body
            .walkable(physics, from, self.node_cm, self.most_nodes, &characters)
    }
}

impl Solids {
    pub fn new(level: CollisionLevel, rooms: Vec<BodySetup>, person: Person) -> Solids {
        Solids {
            level,
            rooms,
            person,
        }
    }

    pub fn person(&self) -> Person {
        self.person
    }

    pub fn start(&self, at: Location) -> Result<Location, String> {
        let start = self
            .person
            .stand(&self.physics(), at)
            .ok_or("the player starts inside something solid or with no floor under him")?;
        if let Some(thing) = self.level.inside(above(start, self.person.chest_cm)) {
            return Err(format!(
                "the player starts inside {thing}; if it is meant as a room, make its material double sided"
            ));
        }
        Ok(start)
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
}

impl Around<'_> {
    fn sees_through(&self, from: Location, to: Location) -> bool {
        let sight = on(Channel::Sight);
        self.physics.line_trace(from, to, &sight).is_none()
    }

    fn shows(&self, from: Location, to: Location) -> bool {
        [self.person.eyes_cm, self.person.chest_cm]
            .into_iter()
            .any(|height| self.sees_through(from, above(to, height)))
    }

    pub fn lights_up(&self, lamp: &Location, reach_cm: i32) -> bool {
        distance(*lamp, self.player) <= Fx::from_int(reach_cm) && self.shows(*lamp, self.player)
    }

    pub(crate) fn crosses(
        &self,
        from: Location,
        to: Location,
        is_one: impl Fn(Entity) -> bool,
    ) -> bool {
        let [from, to] = [from, to].map(|at| above(at, self.person.chest_cm));
        let characters = on(Channel::Characters);
        let hits = self.physics.line_trace_all(from, to, &characters);
        hits.iter().any(|hit| match hit.struck {
            Struck::Body(entity) => is_one(entity),
            Struck::Level => false,
        })
    }

    pub fn on_the_floor(&self, at: Location) -> Location {
        let body = self.person.body;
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
        self.person
            .nearest(self.nodes, at)
            .unwrap_or_else(|| self.grid().tile_at(at.x, at.y))
    }

    fn centre(&self, tile: Tile) -> Location {
        let point = self.nodes.point(tile);
        let point = point.unwrap_or_else(|| self.grid().centre(tile));
        Location::new(point.x, point.y, self.creature.z)
    }

    fn clear(&self, from: &Location, to: &Location) -> bool {
        self.shows(above(*from, self.person.eyes_cm), *to)
    }

    fn within_arms(&self, from: &Location, to: &Location) -> bool {
        (from.z - to.z).abs() <= Fx::from_int(self.person.arms_cm) && self.clear(from, to)
    }

    fn within_reach(&self, from: Location, to: Location) -> bool {
        let characters = on(Channel::Characters);
        distance(from, to) <= Fx::from_int(STRAIGHT_AT_CM)
            && self
                .person
                .body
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
        let body = self.person.body;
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
            .near(from, self.person.node_cm * 2, self.person.arms_cm)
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
    pub fn new(
        physics: &'a PhysicsWorld,
        nodes: Option<&'a Nodes>,
        person: Person,
        walls: OcclusionTuning,
    ) -> Muffling<'a> {
        let ways = nodes.map(|nodes| (nodes, GridOccluder::new(nodes.grid(), walls)));
        Muffling {
            physics,
            ways,
            person,
            walls,
        }
    }
}

impl Occluder for Muffling<'_> {
    fn occlusion(&self, listener: Location, source: Location) -> i64 {
        let lifted = above(source, LOWEST_SOUND_CM);
        let sound = on(Channel::Sound);
        if self.physics.line_trace(listener, lifted, &sound).is_none() {
            return 0;
        }
        let least = self.walls.blocked_at_least;
        let feet = above(listener, -self.person.eyes_cm);
        let round = self.ways.as_ref().and_then(|(nodes, ways)| {
            let near = |at: Location| {
                let tile = nodes.nearest(at, FAR_FROM_A_NODE_CM, self.person.arms_cm)?;
                nodes.point(tile)
            };
            Some(ways.occlusion(near(feet)?, near(source)?))
        });
        round.unwrap_or(least).max(least)
    }
}
