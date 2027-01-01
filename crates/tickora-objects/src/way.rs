use std::sync::OnceLock;

use tickora_audio::Occluder;
use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{
    Channel, CharacterTuning, CollisionLevel, Mobility, PhysicsWorld, Placement, QueryParams,
    Shape, Size, Struck, Walkable,
};
use tickora_play::mover::{approach, distance, heading};
use tickora_play::{Grid, Nodes, Place, Stalker, Tile};

use crate::door::Standing;

use crate::points::Found;

const BESIDE_CM: [i32; 4] = [25, 50, 75, 100];
const AROUND: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const START_DROP_CM: i32 = 50;
const SAFE_DROP_CM: i32 = 300;
const OVER_THE_FLOOR_CM: i32 = 20;
pub(crate) const NODES_AHEAD: usize = 10;
const FAR_FROM_A_NODE_CM: i32 = 200;
const STRAIGHT_AT_CM: i32 = 200;
const FACING_TILES: i64 = 8;
const LOWEST_SOUND_CM: i32 = 100;
const SPECK: Fx = Fx::from_raw(Fx::ONE.raw() / 2);
const NODES_OUT: i32 = 4;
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
    person: Person,
    pub(crate) found: OnceLock<Found>,
}

#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub physics: &'a PhysicsWorld,
    pub nodes: &'a Nodes,
    pub creature: Location,
    pub player: Location,
    pub player_eyes_cm: i32,
    pub person: Person,
}

pub(crate) struct Walk {
    pub to: Location,
    pub blocked_at: Option<Tile>,
}

pub struct Muffling<'a> {
    physics: &'a PhysicsWorld,
    behind_a_wall: i64,
}

fn on(channel: Channel) -> QueryParams<'static> {
    QueryParams::on(channel)
}

fn bodies(struck: Vec<Struck>) -> Vec<Entity> {
    let struck = struck.into_iter();
    let bodies = struck.filter_map(|it| match it {
        Struck::Body(entity) => Some(entity),
        Struck::Level => None,
    });
    bodies.collect()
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
    pub fn new(level: CollisionLevel, person: Person) -> Solids {
        Solids {
            level,
            person,
            found: OnceLock::new(),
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

    pub fn room_to_stand(&self, physics: &PhysicsWorld, at: Location) -> Option<Location> {
        let drop = Fx::from_int(START_DROP_CM);
        self.places_near(physics, at, drop).next()
    }

    pub fn safe_to_stand(&self, physics: &PhysicsWorld, at: Location) -> Option<Location> {
        let drop = Fx::from_int(SAFE_DROP_CM);
        let chest = |feet: &Location| above(*feet, self.person.chest_cm);
        let mut places = self.places_near(physics, at, drop);
        places.find(|feet| self.level.inside(chest(feet)).is_none())
    }

    fn places_near<'a>(
        &'a self,
        physics: &'a PhysicsWorld,
        at: Location,
        drop: Fx,
    ) -> impl Iterator<Item = Location> + 'a {
        let beside = BESIDE_CM.into_iter().flat_map(move |far| {
            let ways = AROUND.into_iter();
            ways.map(move |(x, y)| {
                let [x, y] = [x, y].map(|way: i32| Fx::from_int(way * far));
                Location::new(at.x + x, at.y + y, at.z)
            })
        });
        let characters = on(Channel::Characters);
        let body = self.person.body;
        [at].into_iter()
            .chain(beside)
            .filter_map(move |at| body.stand(physics, at, drop, &characters))
    }

    pub(crate) fn floor_at(&self, physics: &PhysicsWorld, at: Location) -> Option<Location> {
        let over = above(at, OVER_THE_FLOOR_CM);
        let under = above(at, -OVER_THE_FLOOR_CM);
        let speck = Shape::Sphere { radius: SPECK };
        let characters = on(Channel::Characters);
        let around = physics.overlap(&speck, Placement::at(over), &characters);
        let is_buried = around.is_ok_and(|around| around.contains(&Struck::Level));
        if is_buried || self.level.inside(over).is_some() {
            return None;
        }
        let floor = physics.line_trace(over, under, &characters)?;
        Some(Location::new(at.x, at.y, floor.at.z))
    }

    pub fn physics(&self) -> PhysicsWorld {
        let mut world = PhysicsWorld::new();
        world
            .set_level(Some(self.level.clone()))
            .expect("the collision of a level is checked when it is built");
        world
    }
}

impl Around<'_> {
    fn sees_through(&self, from: Location, to: Location) -> bool {
        let sight = on(Channel::Sight);
        self.physics.line_trace(from, to, &sight).is_none()
    }

    fn shows(&self, from: Location, to: Location) -> bool {
        let eyes = self.player_eyes_cm;
        let chest = self.person.chest_cm * eyes / self.person.eyes_cm.max(1);
        [eyes, chest]
            .into_iter()
            .any(|height| self.sees_through(from, above(to, height)))
    }

    pub(crate) fn crosses(
        &self,
        from: Location,
        to: Location,
        is_one: impl Fn(Entity) -> bool,
    ) -> bool {
        self.crosses_at(self.person.chest_cm, from, to, is_one)
    }

    pub(crate) fn crosses_at(
        &self,
        height_cm: i32,
        from: Location,
        to: Location,
        is_one: impl Fn(Entity) -> bool,
    ) -> bool {
        let [from, to] = [from, to].map(|at| above(at, height_cm));
        let characters = on(Channel::Characters);
        let hits = self.physics.line_trace_all(from, to, &characters);
        hits.iter().any(|hit| match hit.struck {
            Struck::Body(entity) => is_one(entity),
            Struck::Level => false,
        })
    }

    pub(crate) fn fits(&self, feet: Location) -> bool {
        let characters = on(Channel::Characters);
        let body = self.person.body;
        body.fits(self.physics, feet, Size::Standing, &characters)
    }

    pub(crate) fn bodies_met_at(&self, feet: Location) -> Vec<Entity> {
        let characters = on(Channel::Characters);
        let body = self.person.body;
        let touched = body.touches(self.physics, feet, Size::Standing, &characters);
        bodies(touched.unwrap_or_default())
    }

    pub(crate) fn bodies_it_stands_in(
        &self,
        feet: Location,
        is_door: impl Fn(Entity) -> bool,
    ) -> Vec<Entity> {
        let mut stands_in = self.bodies_met_at(feet);
        stands_in.retain(|entity| {
            let setup = self.physics.setup(*entity);
            let is_loose = setup.is_some_and(|it| it.mobility == Mobility::Dynamic);
            is_loose || is_door(*entity)
        });
        stands_in
    }

    pub(crate) fn way_out(
        &self,
        from: Location,
        stands_in: &[Entity],
        is_door: impl Fn(Entity) -> bool,
    ) -> Option<Location> {
        let chest = Placement::at(above(from, self.person.chest_cm));
        let speck = Shape::Sphere { radius: SPECK };
        let characters = on(Channel::Characters);
        let around_the_chest = self.physics.overlap(&speck, chest, &characters);
        let around_the_chest = bodies(around_the_chest.unwrap_or_default());
        let through = QueryParams {
            channel: Channel::Characters,
            ignore: stands_in,
        };
        let within = self.person.node_cm * NODES_OUT;
        let near = self.nodes.near(from, within, self.person.arms_cm);
        let mut near: Vec<(Fx, Tile, Location)> = near
            .map(|(tile, point)| (distance(from, point), tile, point))
            .collect();
        near.sort_unstable_by_key(|(away, tile, _)| (*away, *tile));
        let mut points = near.into_iter().map(|(_, _, point)| point);
        points.find(|point| {
            let shut_out = |entity: Entity| is_door(entity) && !around_the_chest.contains(&entity);
            self.fits(*point)
                && !self.crosses(from, *point, shut_out)
                && self.walks_through(from, *point, &through)
        })
    }

    fn walks_through(&self, from: Location, to: Location, params: &QueryParams) -> bool {
        let body = self.person.body;
        let end = body.walks_straight(self.physics, from, to, params);
        end.is_some_and(|end| self.nodes.is_on_one_floor(end, to))
    }

    fn walks(&self, from: Location, to: Location) -> bool {
        self.walks_through(from, to, &on(Channel::Characters))
    }

    pub(crate) fn runs_over(
        &self,
        from: Location,
        to: Location,
        tiles: impl Fn(Tile) -> bool,
    ) -> bool {
        let parts = (distance(from, to) / Fx::from_int(self.person.node_cm / 4)).floor_to_int() + 1;
        let mut feet = from;
        (1..=parts).any(|part| {
            let share = Fx::from_ratio(part, parts);
            feet.x = from.x + (to.x - from.x) * share;
            feet.y = from.y + (to.y - from.y) * share;
            let spot = self.nodes.spot_at(feet);
            spot.is_some_and(|(tile, point)| {
                feet.z = point.z;
                tiles(tile)
            })
        })
    }

    pub(crate) fn walk(
        &self,
        from: Location,
        target: Tile,
        speed: Fx,
        nodes_ahead: usize,
        keeps_off: impl Fn(Tile) -> bool,
    ) -> Walk {
        let here = self.tile_of(from);
        let steps = self.nodes.steps(here, target, nodes_ahead);
        let next = steps.first().map_or(here, |(tile, _)| *tile);
        let mut route: Vec<Location> = steps.into_iter().map(|(_, point)| point).collect();
        let own = self.nodes.point(here);
        if here == target {
            route.extend(own);
        }
        if route.is_empty() {
            return Walk {
                to: from,
                blocked_at: None,
            };
        }
        let mut ahead = route.len();
        while ahead > 0 {
            let to = route[ahead - 1];
            if self.walks(from, to) && !self.runs_over(from, to, &keeps_off) {
                return Walk {
                    to: approach(from, to, speed),
                    blocked_at: None,
                };
            }
            ahead /= 2;
        }
        let free = self
            .nodes
            .near(from, self.person.node_cm * 2, self.person.arms_cm)
            .filter(|(tile, point)| self.walks(from, *point) && !keeps_off(*tile))
            .min_by_key(|(tile, point)| {
                let tiles = self.nodes.steps_between(*tile, target);
                (tiles.unwrap_or(u32::MAX), distance(from, *point))
            });
        let to = free.map(|(_, point)| point).or(own);
        Walk {
            to: to.map_or(from, |to| approach(from, to, speed)),
            blocked_at: Some(next),
        }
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
            .unwrap_or_else(|| self.nodes.tile_under(at))
    }

    fn centre(&self, tile: Tile) -> Location {
        let point = self.nodes.point(tile);
        let point = point.unwrap_or_else(|| self.grid().centre(tile));
        if self.nodes.is_on_one_floor(point, self.creature) {
            Location::new(point.x, point.y, self.creature.z)
        } else {
            point
        }
    }

    fn clear(&self, from: &Location, to: &Location) -> bool {
        self.shows(above(*from, self.person.eyes_cm), *to)
    }

    fn within_arms(&self, from: &Location, to: &Location) -> bool {
        (from.z - to.z).abs() <= Fx::from_int(self.person.arms_cm) && self.clear(from, to)
    }

    fn within_reach(&self, from: Location, to: Location) -> bool {
        distance(from, to) <= Fx::from_int(STRAIGHT_AT_CM) && self.walks(from, to)
    }

    fn step_towards(&self, from: Location, target: Tile, speed: Fx) -> Location {
        self.walk(from, target, speed, NODES_AHEAD, |_| false).to
    }

    fn ahead(&self, from: Location, to: Location) -> Tile {
        let here = self.grid().tile_at(to.x, to.y);
        let (x, y) = ((to.x - from.x).raw(), (to.y - from.y).raw());
        let longest = x.abs().max(y.abs()).max(1);
        let tiles = |part: i64| (part * FACING_TILES / longest) as i32;
        Tile::new(here.row - tiles(x), here.column + tiles(y))
    }

    fn reached_from(&self, here: Tile) -> impl Fn(Tile) -> bool {
        self.nodes.joined(here)
    }

    fn steps_to(&self, goal: Tile) -> impl Fn(Tile) -> Option<u32> {
        move |tile| self.nodes.steps_between(tile, goal)
    }

    fn tiles_reached_from(&self, here: Tile) -> Vec<Tile> {
        self.nodes.tiles_joined(here)
    }

    fn is_dead_end(&self, tile: Tile) -> bool {
        self.nodes.is_dead_end(tile)
    }

    fn away(&self, from: Location, to: Location) -> Fx {
        self.nodes.away(from, to)
    }

    fn tiles_apart(&self, here: Tile, there: Tile) -> u32 {
        let ends = self.nodes.point(here).zip(self.nodes.point(there));
        if ends.is_some_and(|(here, there)| !self.nodes.is_on_one_floor(here, there)) {
            return self.nodes.steps_between(here, there).unwrap_or(u32::MAX);
        }
        here.row.abs_diff(there.row) + here.column.abs_diff(there.column)
    }
}

impl<'a> Muffling<'a> {
    pub fn new(physics: &'a PhysicsWorld, behind_a_wall: i64) -> Muffling<'a> {
        Muffling {
            physics,
            behind_a_wall,
        }
    }
}

impl Occluder for Muffling<'_> {
    fn occlusion(&self, listener: Location, source: Location) -> i64 {
        let lifted = above(source, LOWEST_SOUND_CM);
        let sound = on(Channel::Sound);
        match self.physics.line_trace(listener, lifted, &sound) {
            None => 0,
            Some(_) => self.behind_a_wall,
        }
    }
}
