use std::collections::BTreeSet;

use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_play::{Nodes, Tile};
use tickora_project::{Object, Warning};

use crate::cart;
use crate::plan::{Body, Plan, Row};
use crate::points::{Points, Region};
use crate::rail::Cell;
use crate::volume::Volume;
use crate::water::TooDeep;
use crate::way::Person;

const START: &str = "start";
const LEAST_TO_WALK: usize = 2;
const CANNOT_LEAVE: &str = "stands in a no-go area with no way out, so it never moves";
const NOWHERE_TO_WALK: &str = "has nowhere to walk: the no-go areas close every way";

#[derive(Clone, Debug)]
pub(crate) struct NoGoPlan {
    volume: Volume,
    lets_in: String,
}

impl NoGoPlan {
    pub fn around(volume: Volume) -> NoGoPlan {
        NoGoPlan {
            volume,
            lets_in: String::new(),
        }
    }

    pub fn new(object: &Object, row: &Row) -> NoGoPlan {
        NoGoPlan {
            volume: Volume::new(object, row.size()),
            lets_in: row.text("lets_in"),
        }
    }

    fn holds(&self, feet: Location, person: &Person) -> bool {
        let height = person.body.standing_height;
        self.volume.is_near(feet, Fx::ZERO, [height, Fx::ZERO])
    }

    pub fn closes(&self, feet: Location, person: &Person) -> bool {
        let aside = Fx::from_int(person.node_cm);
        let height = person.body.standing_height;
        let step = person.body.max_step_height;
        self.volume.is_near(feet, aside, [height, step])
    }

    pub fn keeps_out(&self, creature: &str) -> bool {
        self.lets_in != creature
    }
}

pub(crate) struct Closed<'a> {
    pub row: &'a Row,
    pub area: &'a NoGoPlan,
    water: Option<&'a TooDeep>,
    under_carts: Option<(&'a Plan, &'a Cell)>,
}

impl Closed<'_> {
    pub fn is_shut(&self, world: &World, creature: &str) -> bool {
        if let Some((plan, cell)) = self.under_carts {
            return cart::covers(plan, world, cell);
        }
        match self.water {
            Some(water) => water.is_shut(world, self.row),
            None => self.row.is_on(world) && self.area.keeps_out(creature),
        }
    }

    fn is_shut_at_the_start(&self, creature: &str) -> bool {
        if self.under_carts.is_some() {
            return false;
        }
        match self.water {
            Some(water) => water.is_shut_at_the_start(self.row),
            None => self.row.flag("enabled") && self.area.keeps_out(creature),
        }
    }
}

pub(crate) fn areas(plan: &Plan) -> impl Iterator<Item = Closed<'_>> {
    let of_rows = plan.rows.iter().flat_map(|row| {
        let (own, water) = match &row.body {
            Body::NoGo(area) => (Some(area), &[][..]),
            Body::Water(water) => (None, water.too_deep.as_slice()),
            _ => (None, &[][..]),
        };
        let own = own.map(|area| Closed {
            row,
            area,
            water: None,
            under_carts: None,
        });
        let water = water.iter().map(move |water| Closed {
            row,
            area: &water.area,
            water: Some(water),
            under_carts: None,
        });
        own.into_iter().chain(water)
    });
    let under_carts = plan.track.cells.iter().filter_map(|cell| {
        Some(Closed {
            row: plan.row(&cell.row)?,
            area: &cell.area,
            water: None,
            under_carts: Some((plan, cell)),
        })
    });
    of_rows.chain(under_carts)
}

pub(crate) fn holds_a_place(
    plan: &Plan,
    is_shut: &[bool],
    feet: Location,
    person: &Person,
) -> bool {
    let shut = areas(plan).zip(is_shut).filter(|(_, is_shut)| **is_shut);
    shut.map(|(closed, _)| closed.area)
        .any(|area| area.holds(feet, person))
}

fn cuts_off(nodes: &Nodes, closed: &BTreeSet<Tile>, from: Tile, to: Tile) -> bool {
    !closed.contains(&to) && nodes.joined(from)(to) && !nodes.with_closed(closed).joined(from)(to)
}

fn about_one(
    plan: &Plan,
    region: &Region,
    creature: &Row,
    stands_at: Location,
    person: &Person,
) -> Option<Warning> {
    let nodes = region.gates.all();
    let shut: Vec<(&Row, BTreeSet<Tile>)> = areas(plan)
        .filter(|closed| closed.is_shut_at_the_start(&creature.id))
        .map(|closed| {
            let tiles = nodes.tiles_where(|at| closed.area.closes(*at, person));
            (closed.row, tiles)
        })
        .collect();
    let closed: BTreeSet<Tile> = shut.iter().flat_map(|(_, tiles)| tiles).copied().collect();
    if closed.is_empty() {
        return None;
    }
    let warning = |row: &Row, reason: String| {
        Some(Warning {
            object: Some(row.id.clone()),
            reason,
        })
    };
    let own = person.nearest(nodes, stands_at)?;
    let Some(from) = nodes.nearest_where(own, |tile| !closed.contains(&tile)) else {
        return warning(creature, CANNOT_LEAVE.to_string());
    };
    if nodes.with_closed(&closed).tiles_joined(from).len() < LEAST_TO_WALK {
        return warning(creature, NOWHERE_TO_WALK.to_string());
    }
    let start = plan.rows.iter().find(|row| row.kind.base() == START)?;
    let start = person.nearest(nodes, start.at)?;
    if !cuts_off(nodes, &closed, from, start) {
        return None;
    }
    let alone = shut
        .iter()
        .find(|(_, tiles)| cuts_off(nodes, tiles, from, start));
    let (area, _) = alone.or(shut.iter().find(|(_, tiles)| !tiles.is_empty()))?;
    let creature = creature.shown();
    warning(
        area,
        format!("cuts off every way from {creature} to where the player starts"),
    )
}

pub(crate) fn warnings(
    plan: &Plan,
    points: &Points,
    stand_at: &[(String, Location)],
    person: &Person,
) -> Vec<Warning> {
    let told = stand_at.iter().filter_map(|(id, at)| {
        let creature = plan.row(id)?;
        about_one(plan, points.region(id)?, creature, *at, person)
    });
    told.collect()
}
