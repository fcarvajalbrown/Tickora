use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use tickora_core::fx::{FRAC_BITS, Fx};
use tickora_core::noise::Location;
use tickora_physics::Axes;
use tickora_project::Hundredths;

use crate::LEAST_LEFT_CM;
use crate::form::Form;
use crate::plane::{Plane, Point, Roll, UNITS_IN_A_CENTIMETRE, Whole3, dot};
use crate::polygon::{Beside, Cell, Polygon, all_without, faces};
use crate::read::{Hole, Shape};

const MOST_KEPT: usize = 4_096;
const SAME_WAY: f64 = 1.0 - 1e-10;
const UPRIGHT: f64 = 0.9999;
const LONG_NORMAL: f64 = (1 << 20) as f64;
const NEARLY_WHOLE: i128 = 1 << 12;

pub type Triangle = [Location; 3];

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub corners: Vec<Location>,
    pub normal: [f64; 3],
    pub along: [f64; 3],
    pub down: [f64; 3],
    pub start: f64,
    pub is_rolled: bool,
    pub by: Option<String>,
    needs_a_middle: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solid {
    pub faces: Vec<Face>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Cut {
    id: String,
    form: Form,
    size: [Hundredths; 3],
    turn: [[i64; 3]; 3],
    away: Whole3,
}

type Key = (Form, [Hundredths; 3], Vec<Cut>);

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn product(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn parts(at: Location) -> [Fx; 3] {
    [at.x, at.y, at.z]
}

fn rows(axes: &Axes) -> [[Fx; 3]; 3] {
    [axes.forward, axes.right, axes.up].map(parts)
}

fn seen_along(row: [Fx; 3], other: [Fx; 3]) -> i64 {
    let sum: i128 = (0..3)
        .map(|k| i128::from(row[k].raw()) * i128::from(other[k].raw()))
        .sum();
    let one = 1i128 << FRAC_BITS;
    let part = (sum + one / 2) >> FRAC_BITS;
    let whole = [-one, 0, one].into_iter();
    let near = whole.min_by_key(|whole| (part - whole).abs()).unwrap_or(0);
    let is_near = (part - near).abs() < NEARLY_WHOLE;
    (if is_near { near } else { part }) as i64
}

fn half_diagonal(shape: &Shape) -> f64 {
    let size = shape.size.map(Hundredths::to_f64);
    product(size, size).sqrt()
}

impl Cut {
    fn seen_from(hole: &Hole, shape: &Shape) -> Option<Cut> {
        let apart = [0, 1, 2].map(|k| hole.shape.at[k].count() - shape.at[k].count());
        let apart_cm = apart.map(|part| part as f64 / 100.0);
        let reach = half_diagonal(&hole.shape) + half_diagonal(shape);
        if product(apart_cm, apart_cm).sqrt() > reach {
            return None;
        }
        let own = rows(&shape.axes);
        let theirs = rows(&hole.shape.axes);
        let turn = own.map(|row| theirs.map(|other| seen_along(row, other)));
        let away = own.map(|row| {
            let sum: i128 = (0..3)
                .map(|k| i128::from(row[k].raw()) * i128::from(apart[k]))
                .sum();
            let units = UNITS_IN_A_CENTIMETRE / 100 * sum;
            ((units + (1 << (FRAC_BITS - 1))) >> FRAC_BITS) as i64
        });
        Some(Cut {
            id: hole.id.clone(),
            form: hole.shape.form,
            size: hole.shape.size,
            turn,
            away,
        })
    }

    fn is_square(&self) -> bool {
        let one = 1i64 << FRAC_BITS;
        let mut parts = self.turn.iter().flatten();
        parts.all(|part| *part == 0 || part.abs() == one)
    }

    fn turned(&self, way: [f64; 3]) -> [f64; 3] {
        let one = (1u64 << FRAC_BITS) as f64;
        self.turn
            .map(|row| product(row.map(|part| part as f64 / one), way))
    }

    fn moved(&self, plane: &Plane) -> Plane {
        let (normal, own) = if self.is_square() {
            let normal = self.turn.map(|row| {
                (0..3)
                    .map(|k| (row[k] >> FRAC_BITS) * plane.normal[k])
                    .sum()
            });
            (normal, i128::from(plane.away))
        } else {
            let longer = LONG_NORMAL / plane.length();
            let normal = plane.normal.map(|part| part as f64 * longer);
            let normal = self.turned(normal).map(|part| part.round() as i64);
            (normal, (plane.away as f64 * longer).round() as i128)
        };
        let away = self.away.map(|units| units as f64);
        let roll = plane.roll.map(|roll| {
            let from = self.turned(roll.from);
            let centimetre = UNITS_IN_A_CENTIMETRE as f64;
            Roll {
                from: [0, 1, 2].map(|k| from[k] + away[k] / centimetre),
                along: self.turned(roll.along),
                start: roll.start,
            }
        });
        Plane {
            normal,
            away: (own + dot(normal, self.away)) as i64,
            roll,
        }
    }

    fn cells(&self) -> Vec<Cell> {
        let cells = self.form.cells(self.size.map(Hundredths::count));
        let moved = |cell: Cell| cell.iter().map(|plane| self.moved(plane)).collect();
        cells.into_iter().map(moved).collect()
    }
}

fn outermost(cells: &[Cell]) -> Vec<Plane> {
    let polygons = cells.iter().flat_map(|cell| faces(cell));
    let corners: Vec<Point> = polygons
        .flat_map(|polygon| polygon.corners)
        .map(|corner| corner.at)
        .collect();
    let holds_all = |plane: &&Plane| corners.iter().all(|corner| plane.side(corner) <= 0);
    cells.iter().flatten().filter(holds_all).copied().collect()
}

fn fitted(mut hole: Vec<Cell>, solid: &[Plane]) -> Option<Vec<Cell>> {
    let least = LEAST_LEFT_CM * UNITS_IN_A_CENTIMETRE as f64;
    let mut pushed: Vec<Plane> = Vec::new();
    for side in outermost(&hole) {
        for wall in solid {
            let way = product(side.direction(), wall.direction());
            let reaches_in = side.distance() + wall.distance();
            if way < -SAME_WAY && reaches_in <= least {
                return None;
            }
            let left = wall.distance() - side.distance();
            if way > SAME_WAY && left.abs() <= least {
                pushed.push(side);
            }
        }
    }
    for side in hole.iter_mut().flatten() {
        let is_pushed = |one: &Plane| one.normal == side.normal && one.away == side.away;
        if pushed.iter().any(is_pushed) {
            side.away += (2.0 * least * side.length()).ceil() as i64;
        }
    }
    Some(hole)
}

fn outer_faces(solid: &[Cell], holes: &[Vec<Cell>]) -> Vec<Polygon> {
    let mut left = Vec::new();
    for (own, cell) in solid.iter().enumerate() {
        let mut polygons = faces(cell);
        for (_, other) in solid.iter().enumerate().filter(|(at, _)| *at != own) {
            polygons = all_without(polygons, other, Beside::Before);
        }
        for hole in holes.iter().flatten() {
            polygons = all_without(polygons, hole, Beside::Behind);
        }
        left.extend(polygons);
    }
    left
}

fn inner_faces(solid: &[Cell], holes: &[Vec<Cell>]) -> Vec<(usize, Polygon)> {
    let cells: Vec<(usize, &Cell)> = holes
        .iter()
        .enumerate()
        .flat_map(|(hole, cells)| cells.iter().map(move |cell| (hole, cell)))
        .collect();
    let mut left = Vec::new();
    for (own, (hole, cell)) in cells.iter().enumerate() {
        let sides = faces(cell);
        let touching = |face: &Polygon| -> Vec<Polygon> {
            let within = solid.iter();
            within
                .filter_map(|solid| face.within(solid, Beside::Before))
                .collect()
        };
        let mut polygons: Vec<Polygon> = sides.iter().flat_map(touching).collect();
        for (at, (_, other)) in cells.iter().enumerate().filter(|(at, _)| *at != own) {
            polygons = all_without(polygons, other, Beside::Before);
            if at < own {
                polygons = all_without(polygons, other, Beside::Behind);
            }
        }
        left.extend(polygons.into_iter().map(|polygon| (*hole, polygon)));
    }
    left
}

fn ends_of(polygon: &Polygon, places: &[Location]) -> Vec<([Fx; 3], [Fx; 3], Plane)> {
    let count = places.len();
    let corners = polygon.corners.iter().enumerate();
    corners
        .map(|(at, corner)| {
            let next = places[(at + 1) % count];
            (parts(places[at]), parts(next), corner.edge)
        })
        .collect()
}

fn with_the_corners_of_neighbours(polygon: &Polygon, all: &[(Point, Location)]) -> Vec<Location> {
    let places: Vec<Location> = polygon.corners.iter().map(|it| it.at.place()).collect();
    let mut corners = Vec::with_capacity(places.len());
    for (from, to, edge) in ends_of(polygon, &places) {
        let long = [0, 1, 2].map(|k| to[k] - from[k]);
        let main = (0..3).fold(0, |most, k| {
            if long[k].abs() > long[most].abs() {
                k
            } else {
                most
            }
        });
        let forth = long[main] > Fx::ZERO;
        let is_between = |place: [Fx; 3]| {
            let inside = |k: usize| {
                let slack = Fx::from_raw(2);
                place[k] >= from[k].min(to[k]) - slack && place[k] <= from[k].max(to[k]) + slack
            };
            let strictly = place[main] != from[main] && place[main] != to[main];
            strictly && (0..3).all(inside)
        };
        let is_on = |point: &Point| polygon.plane.side(point) == 0 && edge.side(point) == 0;
        let mut found: Vec<Location> = all
            .iter()
            .filter(|(point, place)| is_between(parts(*place)) && is_on(point))
            .map(|(_, place)| *place)
            .collect();
        found.sort_by_key(|place| {
            let at = parts(*place)[main];
            if forth { at } else { Fx::ZERO - at }
        });
        found.dedup();
        corners.push(Location::new(from[0], from[1], from[2]));
        corners.extend(found);
    }
    corners
}

fn laid(normal: [f64; 3]) -> [f64; 3] {
    if normal[2].abs() > UPRIGHT {
        return [0.0, normal[2].signum(), 0.0];
    }
    let long = (normal[0] * normal[0] + normal[1] * normal[1]).sqrt();
    [normal[1] / long, -normal[0] / long, 0.0]
}

fn face(polygon: &Polygon, corners: Vec<Location>, by: Option<String>) -> Face {
    let mut corners = corners;
    let mut normal = polygon.plane.direction();
    let turned = if by.is_some() { -1.0 } else { 1.0 };
    if by.is_some() {
        corners.reverse();
        normal = normal.map(|part| -part);
    }
    let (along, start) = match polygon.plane.roll {
        Some(roll) => {
            let start = roll.start - product(roll.from, roll.along);
            (roll.along.map(|part| part * turned), start * turned)
        }
        None => (laid(normal), 0.0),
    };
    Face {
        needs_a_middle: corners.len() > polygon.corners.len(),
        corners,
        normal,
        along,
        down: cross(normal, along),
        start,
        is_rolled: polygon.plane.roll.is_some(),
        by,
    }
}

fn make((form, size, cuts): &Key) -> Solid {
    let solid = form.cells(size.map(Hundredths::count));
    let outside = outermost(&solid);
    let (names, holes): (Vec<&String>, Vec<Vec<Cell>>) = cuts
        .iter()
        .filter_map(|cut| Some((&cut.id, fitted(cut.cells(), &outside)?)))
        .unzip();
    let outer = outer_faces(&solid, &holes);
    let outer = outer.into_iter().map(|polygon| (None, polygon));
    let inner = inner_faces(&solid, &holes);
    let inner = inner
        .into_iter()
        .map(|(hole, polygon)| (Some(names[hole].clone()), polygon));
    let polygons: Vec<(Option<String>, Polygon)> = outer.chain(inner).collect();
    let mut all: Vec<(Point, Location)> = polygons
        .iter()
        .flat_map(|(_, polygon)| &polygon.corners)
        .map(|corner| (corner.at, corner.at.place()))
        .collect();
    all.sort_by_key(|(_, place)| parts(*place));
    all.dedup_by_key(|(_, place)| *place);
    let faces = polygons.into_iter().map(|(by, polygon)| {
        let corners = with_the_corners_of_neighbours(&polygon, &all);
        face(&polygon, corners, by)
    });
    Solid {
        faces: faces.collect(),
    }
}

pub(crate) fn solid(shape: &Shape, holes: &[Hole]) -> Arc<Solid> {
    static KEPT: OnceLock<Mutex<HashMap<Key, Arc<Solid>>>> = OnceLock::new();
    let near = holes.iter().filter_map(|hole| Cut::seen_from(hole, shape));
    let key: Key = (shape.form, shape.size, near.collect());
    let kept = KEPT.get_or_init(Mutex::default);
    let known = |kept: &HashMap<Key, Arc<Solid>>| kept.get(&key).cloned();
    if let Some(known) = known(&kept.lock().unwrap_or_else(PoisonError::into_inner)) {
        return known;
    }
    let made = Arc::new(make(&key));
    let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
    if kept.len() >= MOST_KEPT {
        kept.clear();
    }
    kept.insert(key, Arc::clone(&made));
    made
}

impl Face {
    fn middle(&self) -> Location {
        let count = Fx::from_int(self.corners.len() as i32);
        let sum = self.corners.iter().fold([Fx::ZERO; 3], |sum, corner| {
            let corner = parts(*corner);
            [0, 1, 2].map(|k| sum[k] + corner[k])
        });
        let [x, y, z] = sum.map(|part| part / count);
        Location::new(x, y, z)
    }

    pub fn triangles(&self) -> Vec<Triangle> {
        if self.needs_a_middle {
            let middle = self.middle();
            let next = self.corners.iter().cycle().skip(1);
            let pairs = self.corners.iter().zip(next);
            return pairs.map(|(from, to)| [middle, *from, *to]).collect();
        }
        let pairs = self.corners.windows(2).skip(1);
        pairs
            .map(|pair| [self.corners[0], pair[0], pair[1]])
            .collect()
    }
}

impl Solid {
    pub fn triangles(&self) -> impl Iterator<Item = Triangle> {
        self.faces.iter().flat_map(Face::triangles)
    }

    pub fn is_cut_away(&self) -> bool {
        self.faces.is_empty()
    }
}
