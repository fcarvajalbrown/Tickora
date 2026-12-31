use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{Channel, PhysicsWorld, QueryParams};
use tickora_play::nav::Gates;
use tickora_play::{Nodes, Tile};
use tickora_project::Warning;

use crate::creature;
use crate::door::{self, DoorPlan, Passage};
use crate::no_go;
use crate::plan::{Body, Plan, Row};
use crate::rounds;
use crate::stages::Objects;
use crate::way::{Around, Person, Solids};

const JOINED_WITHIN_CM: i32 = 60;
const BESIDE_CM: [i32; 3] = [40, 80, 120];
const SWINGS_OVER_ALL: &str = "swings over all the room on one side, so a creature shut in there has no place to stand while it opens, and breaks it";
const STANDS_IN_A_DOOR: &str =
    "stands in a shut door with no room beside it, so it does not move until that opens";
const WAYS: [(i32, i32); 8] = [
    (1, 0),
    (0, 1),
    (-1, 0),
    (0, -1),
    (1, 1),
    (-1, 1),
    (-1, -1),
    (1, -1),
];

#[derive(Clone, Debug)]
pub(crate) struct Region {
    pub gates: Gates,
    pub swept: Vec<BTreeSet<Tile>>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Points {
    pub person: Option<Person>,
    pub passages: Vec<Passage>,
    no_go: Vec<bool>,
    regions: Vec<Region>,
    region_of: BTreeMap<String, usize>,
}

fn walks(person: &Person, physics: &PhysicsWorld, from: Location, to: Location) -> bool {
    let characters = QueryParams::on(Channel::Characters);
    let end = person.body.walks_straight(physics, from, to, &characters);
    end.is_some()
}

fn doors(plan: &Plan) -> impl Iterator<Item = (&Row, &DoorPlan)> {
    plan.rows.iter().filter_map(|row| match &row.body {
        Body::Door(door) => Some((row, door)),
        _ => None,
    })
}

pub(crate) fn door_at(plan: &Plan, index: usize) -> Option<(&Row, &DoorPlan)> {
    doors(plan).nth(index)
}

pub(crate) fn index_of_the_door(plan: &Plan, id: &str) -> Option<usize> {
    doors(plan).position(|(row, _)| row.id == id)
}

impl Region {
    fn new(nodes: Nodes, plan: &Plan, person: &Person) -> Region {
        let mut gates = Gates::new(nodes);
        let mut swept = Vec::new();
        for (_, door) in doors(plan) {
            gates.add(|at| door.closes(*at, person));
            swept.push(gates.all().tiles_where(|at| door.sweeps(*at, person)));
        }
        Region { gates, swept }
    }

    fn has_a_side_without_room(&self, door: usize) -> bool {
        let (closes, sweeps) = (self.gates.closes(door), &self.swept[door]);
        let grid = self.gates.all().grid();
        let is_beside = |tile: &Tile| !grid.blocks_walking(*tile) && !closes.contains(tile);
        let mut seen: BTreeSet<Tile> = BTreeSet::new();
        for first in closes.iter().flat_map(|tile| tile.neighbours()) {
            if !is_beside(&first) || !seen.insert(first) {
                continue;
            }
            let mut reached = vec![first];
            let mut has_room = false;
            while let Some(tile) = reached.pop() {
                if !sweeps.contains(&tile) {
                    has_room = true;
                    continue;
                }
                let next = tile.neighbours().into_iter().filter(is_beside);
                reached.extend(next.filter(|next| seen.insert(*next)));
            }
            if !has_room {
                return true;
            }
        }
        false
    }

    fn holds(&self, at: Location, person: &Person, physics: &PhysicsWorld) -> bool {
        let nodes = self.gates.all();
        let rise = person.body.max_step_height.floor_to_int() as i32;
        let mut near = nodes.near(at, JOINED_WITHIN_CM, rise);
        near.any(|(_, point)| walks(person, physics, at, point))
    }
}

type Shape = Vec<(String, Location, [Fx; 3], Option<DoorPlan>)>;

#[derive(Clone, Debug)]
pub(crate) struct Found {
    shape: Shape,
    points: Points,
    warnings: Vec<Warning>,
    stand_at: Vec<(String, Location)>,
}

fn shape(plan: &Plan) -> Shape {
    let rows = plan.rows.iter().filter_map(|row| match &row.body {
        Body::Creature(_) => Some((row, None)),
        Body::Door(door) => Some((row, Some(door.clone()))),
        _ => None,
    });
    rows.map(|(row, door)| (row.id.clone(), row.at, row.turn, door))
        .collect()
}

struct Search<'a> {
    person: Person,
    bare: &'a PhysicsWorld,
    with_doors_open: &'a PhysicsWorld,
}

impl Search<'_> {
    fn start(&self, at: Location) -> Option<Location> {
        let open = self.with_doors_open;
        let at = self.person.stand(self.bare, at)?;
        let beside = BESIDE_CM.iter().flat_map(|far| {
            WAYS.iter().map(move |(x, y)| {
                let (x, y) = (Fx::from_int(x * far), Fx::from_int(y * far));
                Location::new(at.x + x, at.y + y, at.z)
            })
        });
        self.person.stand(open, at).or_else(|| {
            beside
                .filter(|to| walks(&self.person, self.bare, at, *to))
                .find_map(|to| self.person.stand(open, to))
        })
    }
}

impl Points {
    pub fn find(
        plan: &Plan,
        solids: &Solids,
        world: &mut World,
        seed: u64,
    ) -> Result<(Points, Vec<Warning>), String> {
        let shape = shape(plan);
        let known = solids.found.get().filter(|found| found.shape == shape);
        let found = match known {
            Some(found) => found.clone(),
            None => {
                let found = Points::search(shape, plan, solids, world)?;
                solids.found.get_or_init(|| found.clone());
                found
            }
        };
        let Found {
            mut points,
            mut warnings,
            stand_at,
            ..
        } = found;
        let person = solids.person();
        for region in &mut points.regions {
            for (_, area) in no_go::areas(plan) {
                region.gates.add(|at| area.closes(*at, &person));
            }
        }
        warnings.extend(no_go::warnings(plan, &points, &stand_at, &person));
        warnings.extend(rounds::warnings(plan, &points, &person));
        for row in &plan.rows {
            if let Body::Creature(creature) = &row.body
                && let Some(reason) = creature.mistake_in_its_tree()
            {
                warnings.push(Warning {
                    object: Some(row.id.clone()),
                    reason: reason.to_string(),
                });
            }
        }
        for (id, at) in stand_at {
            if let Some(row) = plan.row(&id) {
                let nodes = points.region(&id).map(|region| region.gates.all());
                creature::place(world, row, at, nodes, &person, seed);
            }
        }
        Ok((points, warnings))
    }

    fn search(shape: Shape, plan: &Plan, solids: &Solids, world: &World) -> Result<Found, String> {
        let person = solids.person();
        let mut points = Points {
            person: Some(person),
            ..Points::default()
        };
        let mut warnings = Vec::new();
        let creatures = plan.rows.iter().filter_map(|row| match &row.body {
            Body::Creature(creature) => Some((row, creature.start())),
            _ => None,
        });
        let creatures: Vec<(&Row, Location)> = creatures.collect();
        if creatures.is_empty() {
            return Ok(Found {
                shape,
                points,
                warnings,
                stand_at: Vec::new(),
            });
        }
        let bare = solids.physics();
        let mut with_doors_open = solids.physics();
        for (row, door) in doors(plan) {
            door::stand_open(row, door, &mut with_doors_open).map_err(|error| error.to_string())?;
        }
        let search = Search {
            person,
            bare: &bare,
            with_doors_open: &with_doors_open,
        };
        for (row, at) in creatures {
            let mut warn = |reason: String| {
                warnings.push(Warning {
                    object: Some(row.id.clone()),
                    reason,
                });
            };
            let Some(start) = search.start(at) else {
                warn("stands where it cannot walk, so it never moves".to_string());
                continue;
            };
            let mut regions = points.regions.iter();
            let known = regions.position(|region| region.holds(start, &person, &with_doors_open));
            let index = match known {
                Some(index) => index,
                None => {
                    let found = person.walkable(&with_doors_open, start);
                    if found.points.len() < 2 {
                        warn("stands where it cannot walk, so it never moves".to_string());
                    }
                    if !found.is_whole {
                        warn("the level is too large for it, so it keeps to a part".to_string());
                    }
                    if let Some(at) = found.floors_above_each_other {
                        let [x, y, z] = [at.x, at.y, at.z].map(Fx::floor_to_int);
                        warn(format!(
                            "two floors lie above each other here; the creature uses only one: {x}, {y}, {z}"
                        ));
                    }
                    let nodes = Nodes::new(person.node_cm, &found.points)?;
                    points.regions.push(Region::new(nodes, plan, &person));
                    points.regions.len() - 1
                }
            };
            points.region_of.insert(row.id.clone(), index);
        }
        for (index, (row, door)) in doors(plan).enumerate() {
            let mut regions = points.regions.iter();
            if door.lets_creatures_open_it()
                && regions.any(|region| region.has_a_side_without_room(index))
            {
                warnings.push(Warning {
                    object: Some(row.id.clone()),
                    reason: SWINGS_OVER_ALL.to_string(),
                });
            }
        }
        let mut stand_at = Vec::new();
        let mut as_it_starts = solids.physics();
        for (row, door) in doors(plan) {
            door::stand(world, row, door, &mut as_it_starts).map_err(|error| error.to_string())?;
        }
        for row in &plan.rows {
            let Body::Creature(creature) = &row.body else {
                continue;
            };
            let at = person.stand(&bare, creature.start());
            let nodes = points.region(&row.id).map(|region| region.gates.all());
            let at = at.unwrap_or(creature.start());
            let is_walled_in = nodes.is_some_and(|nodes| {
                let around = Around {
                    physics: &as_it_starts,
                    nodes,
                    creature: at,
                    player: at,
                    player_eyes_cm: person.eyes_cm,
                    person,
                };
                let is_door =
                    |entity: Entity| doors(plan).any(|(door, _)| door.entity == Some(entity));
                let stands_in = around.bodies_it_stands_in(at, is_door);
                !stands_in.is_empty() && around.way_out(at, &stands_in, is_door).is_none()
            });
            if is_walled_in {
                warnings.push(Warning {
                    object: Some(row.id.clone()),
                    reason: STANDS_IN_A_DOOR.to_string(),
                });
            }
            stand_at.push((row.id.clone(), at));
        }
        Ok(Found {
            shape,
            points,
            warnings,
            stand_at,
        })
    }

    pub fn look_at_the_doors(&mut self, plan: &Plan, world: &World, creature: &str) {
        let passages = doors(plan).map(|(row, door)| door::passage(world, row, door));
        self.passages = passages.collect();
        let no_go = no_go::areas(plan);
        let no_go = no_go.map(|(row, area)| row.is_on(world) && area.keeps_out(creature));
        self.no_go = no_go.collect();
        let closed = self.passages.iter().map(|it| *it == Passage::Closed);
        let closed: Vec<bool> = closed.chain(self.no_go.iter().copied()).collect();
        for region in &mut self.regions {
            region.gates.shut(&closed);
        }
    }

    pub fn has_no_go_areas(&self) -> bool {
        self.no_go.contains(&true)
    }

    pub fn is_no_go(&self, region: &Region, tile: Tile) -> bool {
        let first = self.passages.len();
        let mut shut = self
            .no_go
            .iter()
            .enumerate()
            .filter(|(_, is_shut)| **is_shut);
        shut.any(|(area, _)| region.gates.closes(first + area).contains(&tile))
    }

    pub fn is_in_a_no_go_area(&self, plan: &Plan, at: Location) -> bool {
        let person = self.person.as_ref();
        self.has_no_go_areas()
            && person.is_some_and(|person| no_go::holds_a_place(plan, &self.no_go, at, person))
    }

    pub fn with_doors_alone(&self, region: &Region) -> Arc<Nodes> {
        let doors = self.passages.iter().enumerate();
        let closed = doors.filter(|(_, passage)| **passage == Passage::Closed);
        let closed = closed.flat_map(|(door, _)| region.gates.closes(door));
        region.gates.all().with_closed(&closed.copied().collect())
    }

    pub fn region(&self, creature: &str) -> Option<&Region> {
        self.regions.get(*self.region_of.get(creature)?)
    }

    pub fn nodes_now(&self, plan: &Plan, world: &World, creature: &str) -> Option<Arc<Nodes>> {
        let gates = &self.region(creature)?.gates;
        let passages = doors(plan).map(|(row, door)| door::passage(world, row, door));
        let closed = passages
            .enumerate()
            .filter(|(_, it)| *it == Passage::Closed);
        let closed = closed.flat_map(|(door, _)| gates.closes(door));
        let first = doors(plan).count();
        let areas = no_go::areas(plan).enumerate();
        let shut = areas.filter(|(_, (row, area))| row.is_on(world) && area.keeps_out(creature));
        let shut = shut.flat_map(|(area, _)| gates.closes(first + area));
        Some(
            gates
                .all()
                .with_closed(&closed.chain(shut).copied().collect()),
        )
    }
}

impl Objects {
    pub fn points(&mut self, world: &World, creature: &str) -> Option<&Nodes> {
        let plan = self.plan();
        let points = self.points_mut();
        points.look_at_the_doors(&plan, world, creature);
        points.region(creature).map(|region| region.gates.left())
    }
}
