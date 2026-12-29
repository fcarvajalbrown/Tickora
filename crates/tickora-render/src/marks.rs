use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Map, Value};
use tickora_core::rng::Rng;

use crate::camera::Rotator;
use crate::decal::{DecalBox, DecalLook, Marks, Reached, Stain, cell_of};
use crate::math::Vec3;
use crate::mesh::Mesh;
use crate::scene3::MeshInstance;

pub const MOST_STAINS: usize = 4_096;
const TRIES: usize = 8;
const DEEPEST_CM: f64 = 30.0;
const WITHIN_45_DEGREES: f64 = std::f64::consts::FRAC_1_SQRT_2;
const MOST_EACH_SQUARE_METRE: f64 = 20.0;
const REST_CM: f64 = 170.0;
const REST_SAMPLES: usize = 4_096;
const FORMAT: &str = "tickora-marks";
const MEMBERS: [&str; 18] = [
    "name",
    "material",
    "on",
    "faces",
    "height",
    "each_square_metre",
    "near",
    "one_for_each",
    "apart",
    "width",
    "ratio",
    "turn",
    "opacity",
    "cell",
    "order",
    "hangs",
    "rests",
    "share",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Faces {
    Up,
    Side,
    Down,
    #[default]
    Any,
}

impl Faces {
    fn take(self, normal: Vec3) -> bool {
        match self {
            Faces::Up => normal[2] > WITHIN_45_DEGREES,
            Faces::Down => normal[2] < -WITHIN_45_DEGREES,
            Faces::Side => normal[2].abs() <= WITHIN_45_DEGREES,
            Faces::Any => true,
        }
    }

    fn says(self) -> &'static str {
        match self {
            Faces::Up => " faces up",
            Faces::Side => " stands upright",
            Faces::Down => " faces down",
            Faces::Any => " is there",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Near {
    pub kind: String,
    pub within: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub name: String,
    pub material: String,
    pub on: Vec<String>,
    pub faces: Faces,
    pub height: Option<[f64; 2]>,
    pub each_square_metre: f64,
    pub near: Option<Near>,
    pub one_for_each: bool,
    pub apart: f64,
    pub width: [f64; 2],
    pub ratio: f64,
    pub turn: [f64; 2],
    pub opacity: [f64; 2],
    pub cell: Option<u32>,
    pub order: i16,
    pub hangs: bool,
    pub rests: f64,
    pub share: f64,
}

struct Members<'a> {
    rule: &'a str,
    told: &'a Map<String, Value>,
}

impl Members<'_> {
    fn wrong(&self, member: &str, should: &str) -> String {
        format!("rule {:?}: {member:?} should be {should}", self.rule)
    }

    fn number(&self, member: &str, [low, high]: [f64; 2]) -> Result<Option<f64>, String> {
        let Some(value) = self.told.get(member) else {
            return Ok(None);
        };
        let number = value.as_f64().filter(|n| (low..=high).contains(n));
        number
            .map(Some)
            .ok_or_else(|| self.wrong(member, &format!("a number from {low} to {high}")))
    }

    fn range(&self, member: &str, [low, high]: [f64; 2]) -> Result<Option<[f64; 2]>, String> {
        let Some(value) = self.told.get(member) else {
            return Ok(None);
        };
        let range = match value.as_array().map(Vec::as_slice) {
            Some([from, to]) => from.as_f64().zip(to.as_f64()),
            _ => None,
        };
        range
            .filter(|(from, to)| low <= *from && from <= to && *to <= high)
            .map(|(from, to)| Some([from, to]))
            .ok_or_else(|| {
                self.wrong(
                    member,
                    &format!("two numbers, the smaller one first, from {low} to {high}"),
                )
            })
    }

    fn flag(&self, member: &str) -> Result<bool, String> {
        match self.told.get(member) {
            None => Ok(false),
            Some(value) => value
                .as_bool()
                .ok_or_else(|| self.wrong(member, "true or false")),
        }
    }

    fn text(&self, member: &str) -> Result<String, String> {
        let text = self.told.get(member).and_then(Value::as_str);
        text.filter(|text| !text.is_empty())
            .map(str::to_string)
            .ok_or_else(|| self.wrong(member, "a name"))
    }

    fn on(&self) -> Result<Vec<String>, String> {
        let Some(value) = self.told.get("on") else {
            return Ok(Vec::new());
        };
        let names = value.as_array().and_then(|names| {
            let names = names.iter().map(|name| name.as_str().map(str::to_string));
            names.collect::<Option<Vec<String>>>()
        });
        names
            .filter(|names| !names.is_empty())
            .ok_or_else(|| self.wrong("on", "a list of names of materials"))
    }

    fn faces(&self) -> Result<Faces, String> {
        match self.told.get("faces").map(|value| value.as_str()) {
            None | Some(Some("any")) => Ok(Faces::Any),
            Some(Some("up")) => Ok(Faces::Up),
            Some(Some("side")) => Ok(Faces::Side),
            Some(Some("down")) => Ok(Faces::Down),
            _ => Err(self.wrong("faces", "up, side, down or any")),
        }
    }

    fn near(&self) -> Result<Option<Near>, String> {
        let Some(value) = self.told.get("near") else {
            return Ok(None);
        };
        let kind = value.get("kind").and_then(Value::as_str);
        let within = value.get("within").and_then(Value::as_f64);
        kind.zip(within.filter(|within| *within > 0.0))
            .map(|(kind, within)| {
                Some(Near {
                    kind: kind.to_string(),
                    within,
                })
            })
            .ok_or_else(|| self.wrong("near", "{\"kind\": a kind, \"within\": centimetres}"))
    }

    fn cell(&self) -> Result<Option<u32>, String> {
        let Some(value) = self.told.get("cell") else {
            return Ok(None);
        };
        let cell = value.as_u64().and_then(|cell| u32::try_from(cell).ok());
        cell.map(Some)
            .ok_or_else(|| self.wrong("cell", "a whole number from 0"))
    }

    fn order(&self) -> Result<i16, String> {
        let Some(value) = self.told.get("order") else {
            return Ok(0);
        };
        let order = value.as_i64().and_then(|order| i16::try_from(order).ok());
        order.ok_or_else(|| self.wrong("order", "a small whole number"))
    }
}

const FAR: f64 = 1e6;
const SIZES: [f64; 2] = [0.1, 1e4];

impl Rule {
    fn read(value: &Value) -> Result<Rule, String> {
        let told = value.as_object().ok_or("each rule should be an object")?;
        let name = told.get("name").and_then(Value::as_str);
        let name = name.ok_or("each rule needs a \"name\"")?;
        let members = Members { rule: name, told };
        let unknown = told.keys().find(|key| !MEMBERS.contains(&key.as_str()));
        if let Some(unknown) = unknown {
            return Err(format!("rule {name:?}: {unknown:?} is not a known member"));
        }
        let near = members.near()?;
        let one_for_each = members.flag("one_for_each")?;
        if one_for_each && near.is_none() {
            return Err(format!("rule {name:?}: \"one_for_each\" needs \"near\""));
        }
        let each = members.number("each_square_metre", [0.0, MOST_EACH_SQUARE_METRE])?;
        if each.is_none() && !one_for_each {
            return Err(format!(
                "rule {name:?}: needs \"each_square_metre\" or \"one_for_each\""
            ));
        }
        let width = members
            .range("width", SIZES)?
            .ok_or_else(|| members.wrong("width", "two sizes in centimetres"))?;
        let shares = [0.0, 1.0];
        Ok(Rule {
            name: name.to_string(),
            material: members.text("material")?,
            on: members.on()?,
            faces: members.faces()?,
            height: members.range("height", [-FAR, FAR])?,
            each_square_metre: each.unwrap_or(0.0),
            near,
            one_for_each,
            apart: members
                .number("apart", [0.0, FAR])?
                .unwrap_or((width[0] + width[1]) / 4.0),
            width,
            ratio: members.number("ratio", [0.01, 100.0])?.unwrap_or(1.0),
            turn: members
                .range("turn", [-360.0, 360.0])?
                .unwrap_or([0.0, 360.0]),
            opacity: members.range("opacity", shares)?.unwrap_or([1.0, 1.0]),
            cell: members.cell()?,
            order: members.order()?,
            hangs: members.flag("hangs")?,
            rests: members.number("rests", shares)?.unwrap_or(0.0),
            share: members.number("share", shares)?.unwrap_or(1.0),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules {
    pub file: String,
    pub rules: Vec<Rule>,
}

impl Rules {
    pub fn parse(file: &str, text: &str) -> Result<Rules, String> {
        let said = |reason: String| format!("{file}: {reason}");
        let told: Value = serde_json::from_str(text).map_err(|e| said(e.to_string()))?;
        if told["format"] != FORMAT || told["version"] != 0 {
            return Err(said(format!(
                "should have \"format\": {FORMAT:?} and \"version\": 0"
            )));
        }
        let rules = told["rules"].as_array();
        let rules = rules.ok_or_else(|| said("needs a list of \"rules\"".to_string()))?;
        let rules: Vec<Rule> = rules
            .iter()
            .map(Rule::read)
            .collect::<Result<_, _>>()
            .map_err(said)?;
        let mut names = BTreeSet::new();
        if let Some(twice) = rules.iter().find(|rule| !names.insert(&rule.name)) {
            return Err(said(format!("two rules are called {:?}", twice.name)));
        }
        Ok(Rules {
            file: file.to_string(),
            rules,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub bounds: DecalBox,
    pub seed: u64,
    pub amount: f64,
}

pub struct Surface<'a> {
    pub id: &'a str,
    pub instance: &'a MeshInstance,
}

pub struct Thing<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub at: Vec3,
}

pub struct Place<'a> {
    pub surfaces: &'a [Surface<'a>],
    pub things: &'a [Thing<'a>],
    pub looks: &'a BTreeMap<String, DecalLook>,
    pub known: &'a (dyn Fn(&str) -> bool + Sync),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    pub stain: Stain,
    pub rule: usize,
    pub on: String,
    pub normal: Vec3,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub laid: Vec<Laid>,
    pub said: Vec<String>,
}

impl Layout {
    pub fn stains(&self) -> Vec<Stain> {
        self.laid.iter().map(|laid| laid.stain.clone()).collect()
    }
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn less(a: Vec3, b: Vec3) -> Vec3 {
    [0, 1, 2].map(|axis| a[axis] - b[axis])
}

fn along(a: Vec3, b: Vec3, share: f64) -> Vec3 {
    [0, 1, 2].map(|axis| a[axis] + b[axis] * share)
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(v: Vec3) -> f64 {
    dot(v, v).sqrt()
}

fn unit(v: Vec3) -> Vec3 {
    let long = length(v);
    if long > 0.0 {
        v.map(|part| part / long)
    } else {
        v
    }
}

pub fn off_surface(normal: Vec3, turn: f64) -> Rotator {
    let [x, y, z] = unit(normal);
    let pitch = z.clamp(-1.0, 1.0).acos().to_degrees();
    let yaw = if x.hypot(y) > 1e-9 {
        (-y).atan2(-x).to_degrees()
    } else {
        0.0
    };
    let upright = Rotator::new(pitch, yaw, 0.0).axes();
    let (sin, cos) = turn.to_radians().sin_cos();
    let forward = along(upright[0].map(|part| part * cos), upright[1], sin);
    let level = forward[0].hypot(forward[1]);
    let (pitch, yaw) = (forward[2].atan2(level), forward[1].atan2(forward[0]));
    let bare = Rotator::new(pitch.to_degrees(), yaw.to_degrees(), 0.0).axes();
    let roll = dot(upright[2], bare[1]).atan2(dot(upright[2], bare[2]));
    Rotator::new(pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees())
}

fn mixed(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn drawn_for(seed: u64, rule: &str, id: &str) -> Rng {
    let start = mixed(0xcbf2_9ce4_8422_2325, &seed.to_le_bytes());
    let rule = mixed(mixed(start, rule.as_bytes()), &[0xff]);
    Rng::new(mixed(rule, id.as_bytes()), rule)
}

fn share(rng: &mut Rng) -> f64 {
    f64::from(rng.next_u32()) / 4_294_967_296.0
}

fn between([low, high]: [f64; 2], share: f64) -> f64 {
    low + (high - low) * share
}

struct Field {
    seed: u64,
    sorted: Vec<f64>,
}

impl Field {
    fn new(seed: u64) -> Field {
        let mut field = Field {
            seed,
            sorted: Vec::new(),
        };
        let mut rng = drawn_for(seed, "rests", "samples");
        let mut sorted: Vec<f64> = (0..REST_SAMPLES)
            .map(|_| field.at([0; 3].map(|_: i32| share(&mut rng) * 100.0 * REST_CM)))
            .collect();
        sorted.sort_by(f64::total_cmp);
        field.sorted = sorted;
        field
    }

    fn at(&self, point: Vec3) -> f64 {
        let place = point.map(|part| part / REST_CM);
        let low = place.map(f64::floor);
        let ease = |axis: usize| {
            let share = place[axis] - low[axis];
            share * share * (3.0 - 2.0 * share)
        };
        let shares = [ease(0), ease(1), ease(2)];
        (0..8)
            .map(|corner: usize| {
                let bits = [0, 1, 2].map(|axis| corner >> axis & 1);
                let mut hash = mixed(0xcbf2_9ce4_8422_2325, &self.seed.to_le_bytes());
                for axis in 0..3 {
                    let at = low[axis] as i64 + bits[axis] as i64;
                    hash = mixed(hash, &at.to_le_bytes());
                }
                let weight: f64 = (0..3)
                    .map(|axis| [1.0 - shares[axis], shares[axis]][bits[axis]])
                    .product();
                weight * share(&mut Rng::new(hash, 1))
            })
            .sum()
    }

    fn rests(&self, point: Vec3, part: f64) -> bool {
        let last = self.sorted.len() - 1;
        part > 0.0 && self.at(point) < self.sorted[((last as f64 * part) as usize).min(last)]
    }
}

struct Face {
    corners: [Vec3; 3],
    normals: [Vec3; 3],
    normal: Vec3,
    area: f64,
    material: usize,
}

impl Face {
    fn lowest_and_highest(&self) -> [f64; 2] {
        let heights = self.corners.map(|corner| corner[2]);
        [
            heights.iter().copied().fold(f64::INFINITY, f64::min),
            heights.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        ]
    }

    fn mix(of: &[Vec3; 3], [a, b]: [f64; 2]) -> Vec3 {
        [0, 1, 2].map(|i| of[0][i] * (1.0 - a - b) + of[1][i] * a + of[2][i] * b)
    }

    fn normal_at(&self, shares: [f64; 2]) -> Vec3 {
        let bent = unit(Face::mix(&self.normals, shares));
        if dot(bent, self.normal) > 0.5 {
            bent
        } else {
            self.normal
        }
    }

    fn nearest(&self, to: Vec3) -> [f64; 2] {
        let [a, b, c] = self.corners;
        let (ab, ac, ap) = (less(b, a), less(c, a), less(to, a));
        let (d1, d2) = (dot(ab, ap), dot(ac, ap));
        if d1 <= 0.0 && d2 <= 0.0 {
            return [0.0, 0.0];
        }
        let bp = less(to, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        if d3 >= 0.0 && d4 <= d3 {
            return [1.0, 0.0];
        }
        let vc = d1 * d4 - d3 * d2;
        if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            return [d1 / (d1 - d3), 0.0];
        }
        let cp = less(to, c);
        let (d5, d6) = (dot(ab, cp), dot(ac, cp));
        if d6 >= 0.0 && d5 <= d6 {
            return [0.0, 1.0];
        }
        let vb = d5 * d2 - d1 * d6;
        if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            return [0.0, d2 / (d2 - d6)];
        }
        let va = d3 * d6 - d5 * d4;
        if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
            let share = (d4 - d3) / ((d4 - d3) + (d5 - d6));
            return [1.0 - share, share];
        }
        let whole = va + vb + vc;
        [vb / whole, vc / whole]
    }
}

struct Ground<'a> {
    id: &'a str,
    around: Extent,
    materials: Vec<&'a str>,
    faces: Vec<Face>,
}

fn ground<'a>(surface: &Surface<'a>) -> Ground<'a> {
    let model = surface.instance.model();
    let mesh: &'a Mesh = &surface.instance.mesh;
    let put = |v: [f32; 3], w: f64| -> Vec3 {
        let [x, y, z] = v.map(f64::from);
        let [x, y, z, _] = model.apply([x, y, z, w]);
        [x, y, z]
    };
    let mut faces = Vec::with_capacity(mesh.triangle_count());
    for (material, primitive) in mesh.primitives.iter().enumerate() {
        for triangle in primitive.indices.chunks_exact(3) {
            let at = [0, 1, 2].map(|i| triangle[i] as usize);
            let corners = at.map(|at| put(primitive.positions[at], 1.0));
            let normals = at.map(|at| unit(put(primitive.normals[at], 0.0)));
            let face = cross(less(corners[1], corners[0]), less(corners[2], corners[0]));
            let mean = along(along(normals[0], normals[1], 1.0), normals[2], 1.0);
            let normal = unit(face);
            faces.push(Face {
                corners,
                normals,
                normal: if dot(normal, mean) < 0.0 {
                    normal.map(|part| -part)
                } else {
                    normal
                },
                area: length(face) / 2.0,
                material,
            });
        }
    }
    let primitives = mesh.primitives.iter();
    Ground {
        id: surface.id,
        around: extent(faces.iter().flat_map(|face| face.corners)),
        materials: primitives.map(|part| part.material.as_str()).collect(),
        faces,
    }
}

struct Hand<'a> {
    area: &'a Area,
    floor: f64,
    rows: [[f64; 4]; 3],
    field: Field,
    looks: &'a BTreeMap<String, DecalLook>,
    things: Vec<&'a Thing<'a>>,
}

impl<'a> Hand<'a> {
    fn new(area: &'a Area, place: &'a Place<'a>) -> Hand<'a> {
        let axes = area.bounds.across_up_off();
        let centre = area.bounds.centre;
        let reach: f64 = (0..3)
            .map(|axis| axes[axis][2].abs() * area.bounds.size[axis] / 2.0)
            .sum();
        let rows = [0, 1, 2].map(|axis| {
            let [x, y, z] = axes[axis].map(|part| part / area.bounds.size[axis]);
            [x, y, z, -dot([x, y, z], centre)]
        });
        let mut things: Vec<&Thing<'_>> = place.things.iter().collect();
        things.sort_by_key(|thing| (thing.kind, thing.id));
        Hand {
            area,
            floor: centre[2] - reach,
            rows,
            field: Field::new(area.seed),
            looks: place.looks,
            things,
        }
    }

    fn inside(&self, [x, y, z]: Vec3) -> bool {
        self.rows
            .iter()
            .all(|row| (row[0] * x + row[1] * y + row[2] * z + row[3]).abs() <= 0.5)
    }

    fn heights(&self, rule: &Rule) -> [f64; 2] {
        rule.height.map_or([f64::NEG_INFINITY, f64::INFINITY], |h| {
            h.map(|height| height + self.floor)
        })
    }

    fn fitting<'f>(&self, rule: &Rule, ground: &'f Ground<'_>) -> Vec<&'f Face> {
        let [low, high] = self.heights(rule);
        let [lowest, highest] = ground.around.map(|corner| corner[2]);
        let on = &rule.on;
        let materials = ground.materials.iter();
        let wanted: Vec<bool> = materials
            .map(|&material| on.is_empty() || on.iter().any(|name| name == material))
            .collect();
        if lowest > high || highest < low || !wanted.contains(&true) {
            return Vec::new();
        }
        let fits = |face: &&Face| {
            let [lowest, highest] = face.lowest_and_highest();
            wanted[face.material]
                && rule.faces.take(face.normal)
                && lowest <= high
                && highest >= low
        };
        ground.faces.iter().filter(fits).collect()
    }

    fn takes(&self, rule: &Rule, point: Vec3) -> bool {
        let [low, high] = self.heights(rule);
        let near = rule.near.as_ref().is_none_or(|near| {
            let mut things = self.things.iter().filter(|thing| thing.kind == near.kind);
            things.any(|thing| length(less(thing.at, point)) <= near.within)
        });
        (low..=high).contains(&point[2])
            && self.inside(point)
            && near
            && !self.field.rests(point, rule.rests)
    }

    fn stain(&self, rule: &Rule, look: &DecalLook, at: Vec3, normal: Vec3, rng: &mut Rng) -> Stain {
        let width = between(rule.width, share(rng));
        let high = width * rule.ratio;
        let rotation = off_surface(normal, between(rule.turn, share(rng)));
        let opacity = look.opacity * between(rule.opacity, share(rng)) as f32;
        let [columns, rows] = look.cells;
        let by_lot = rng.below(columns * rows);
        let up = rotation.axes()[0];
        let bounds = DecalBox {
            centre: along(at, up, if rule.hangs { -high / 2.0 } else { 0.0 }),
            rotation,
            size: [width, high, width.max(high).min(DEEPEST_CM)],
        };
        Stain {
            cell: cell_of(look.cells, rule.cell.unwrap_or(by_lot)),
            opacity,
            bumps: look.bumps,
            order: rule.order,
            onto: (!rule.on.is_empty()).then(|| Arc::from(rule.on.as_slice())),
            ..Stain::new(&rule.material, look.paints, bounds)
        }
    }

    fn scattered(&self, number: usize, rule: &Rule, ground: &Ground<'_>) -> Vec<Laid> {
        let look = &self.looks[&rule.material];
        let fitting = self.fitting(rule, ground);
        if fitting.is_empty() {
            return Vec::new();
        }
        let mut all = 0.0;
        let up_to: Vec<f64> = fitting
            .iter()
            .map(|face| {
                all += face.area;
                all
            })
            .collect();
        let mut rng = drawn_for(self.area.seed, &rule.name, ground.id);
        let wanted = all / 10_000.0 * rule.each_square_metre * self.area.amount;
        let count = wanted.floor() as usize + usize::from(share(&mut rng) < wanted.fract());
        let mut laid: Vec<Laid> = Vec::new();
        for _ in 0..count.min(MOST_STAINS) {
            let mut own = Rng::new(rng.next_u64(), 2);
            for _ in 0..TRIES {
                let part = share(&mut own) * all;
                let at = up_to.partition_point(|sum| *sum <= part);
                let (mut a, mut b) = (share(&mut own), share(&mut own));
                if a + b > 1.0 {
                    (a, b) = (1.0 - a, 1.0 - b);
                }
                let Some(face) = fitting.get(at) else {
                    continue;
                };
                let point = Face::mix(&face.corners, [a, b]);
                if !self.takes(rule, point) {
                    break;
                }
                let normal = face.normal_at([a, b]);
                let stain = self.stain(rule, look, point, normal, &mut own);
                let close = |other: &Laid| {
                    length(less(other.stain.bounds.centre, stain.bounds.centre)) < rule.apart
                };
                if laid.iter().any(close) {
                    continue;
                }
                laid.push(Laid {
                    stain,
                    rule: number,
                    on: ground.id.to_string(),
                    normal: face.normal,
                });
                break;
            }
        }
        laid
    }

    fn one_each(&self, number: usize, rule: &Rule, grounds: &[Ground<'_>]) -> Vec<Laid> {
        let Some(near) = &rule.near else {
            return Vec::new();
        };
        let look = &self.looks[&rule.material];
        let grounds: Vec<(&Ground<'_>, Vec<&Face>)> = grounds
            .iter()
            .map(|ground| (ground, self.fitting(rule, ground)))
            .filter(|(_, fitting)| !fitting.is_empty())
            .collect();
        let things = self.things.iter().filter(|thing| thing.kind == near.kind);
        things
            .filter_map(|thing| {
                let mut rng = drawn_for(self.area.seed, &rule.name, thing.id);
                if share(&mut rng) >= rule.share * self.area.amount {
                    return None;
                }
                let mut best: Option<(f64, &Ground<'_>, &Face, [f64; 2], Vec3)> = None;
                for (ground, fitting) in &grounds {
                    if away_from(&ground.around, thing.at) > near.within {
                        continue;
                    }
                    for face in fitting {
                        let shares = face.nearest(thing.at);
                        let point = Face::mix(&face.corners, shares);
                        let away = length(less(point, thing.at));
                        let nearer = best.as_ref().is_none_or(|best| away < best.0);
                        if nearer && away <= near.within && self.takes(rule, point) {
                            best = Some((away, ground, face, shares, point));
                        }
                    }
                }
                let (_, ground, face, shares, point) = best?;
                let normal = face.normal_at(shares);
                Some(Laid {
                    stain: self.stain(rule, look, point, normal, &mut rng),
                    rule: number,
                    on: ground.id.to_string(),
                    normal: face.normal,
                })
            })
            .collect()
    }
}

fn shared<T: Sync, R: Send>(threads: usize, items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = threads.min(items.len());
    if threads <= 1 {
        return items.iter().map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let one = || {
        let take = || {
            let at = next.fetch_add(1, Ordering::Relaxed);
            items.get(at).map(|item| (at, item))
        };
        let made = std::iter::from_fn(take).map(|(at, item)| (at, work(item)));
        made.collect::<Vec<_>>()
    };
    let mut made: Vec<(usize, R)> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..threads).map(|_| scope.spawn(one)).collect();
        running
            .into_iter()
            .flat_map(|one| one.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    made.sort_by_key(|(at, _)| *at);
    made.into_iter().map(|(_, one)| one).collect()
}

fn away_from([low, high]: &Extent, point: Vec3) -> f64 {
    length([0, 1, 2].map(|axis| {
        (low[axis] - point[axis])
            .max(point[axis] - high[axis])
            .max(0.0)
    }))
}

pub fn lay(rules: &Rules, area: &Area, place: &Place<'_>, threads: usize) -> Layout {
    let mut said = Vec::new();
    let mut told = |rule: &Rule, reason: String| {
        said.push(format!("{}, rule {:?}: {reason}", rules.file, rule.name));
    };
    let mut sound: Vec<(usize, &Rule)> = Vec::new();
    for (number, rule) in rules.rules.iter().enumerate() {
        let unknown = rule.on.iter().find(|name| !(place.known)(name));
        if !place.looks.contains_key(&rule.material) {
            told(rule, format!("no stain is called {:?}", rule.material));
        } else if let Some(unknown) = unknown {
            told(rule, format!("no material is called {unknown:?}"));
        } else {
            sound.push((number, rule));
        }
    }
    let mut surfaces: Vec<&Surface<'_>> = place.surfaces.iter().collect();
    surfaces.sort_by_key(|surface| surface.id);
    let grounds = shared(threads, &surfaces, |surface| ground(surface));
    let hand = Hand::new(area, place);
    let scattered = shared(threads, &grounds, |ground| {
        let rules = sound.iter().filter(|(_, rule)| !rule.one_for_each);
        rules
            .flat_map(|(number, rule)| hand.scattered(*number, rule, ground))
            .collect::<Vec<Laid>>()
    });
    let each: Vec<&(usize, &Rule)> = sound.iter().filter(|(_, rule)| rule.one_for_each).collect();
    let singles = shared(threads, &each, |(number, rule)| {
        hand.one_each(*number, rule, &grounds)
    });
    let mut laid: Vec<Laid> = scattered.into_iter().chain(singles).flatten().collect();
    laid.sort_by_key(|one| one.rule);
    for (number, rule) in &sound {
        let laid_by_it = laid.iter().any(|one| one.rule == *number);
        let fits = |ground: &Ground<'_>| !hand.fitting(rule, ground).is_empty();
        if !laid_by_it && !grounds.iter().any(fits) {
            told(
                rule,
                format!("no surface fits. Nothing here{}", rule.faces.says()),
            );
        } else if let (false, true, Some(near)) = (laid_by_it, rule.one_for_each, &rule.near) {
            let within = near.within;
            told(
                rule,
                format!("no surface fits within {within} cm of a {}", near.kind),
            );
        }
    }
    if laid.len() > MOST_STAINS {
        said.push(format!(
            "{}: {} stains, {MOST_STAINS} are drawn",
            rules.file,
            laid.len()
        ));
        laid.truncate(MOST_STAINS);
    }
    Layout { laid, said }
}

type Extent = [Vec3; 2];

fn extent(points: impl IntoIterator<Item = Vec3>) -> Extent {
    let empty = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    points.into_iter().fold(empty, |[low, high], point| {
        [
            [0, 1, 2].map(|axis| low[axis].min(point[axis])),
            [0, 1, 2].map(|axis| high[axis].max(point[axis])),
        ]
    })
}

pub fn box_extent(bounds: &DecalBox) -> Extent {
    let axes = bounds.across_up_off();
    let half = [0, 1, 2].map(|row| {
        (0..3)
            .map(|axis| axes[axis][row].abs() * bounds.size[axis] / 2.0)
            .sum::<f64>()
    });
    [
        less(bounds.centre, half),
        [0, 1, 2].map(|axis| bounds.centre[axis] + half[axis]),
    ]
}

fn meets(one: &Extent, other: &Extent) -> bool {
    (0..3).all(|axis| one[0][axis] <= other[1][axis] && other[0][axis] <= one[1][axis])
}

pub fn stick(
    placed: &[(&MeshInstance, Vec<Arc<Mesh>>)],
    stains: &[Stain],
    threads: usize,
) -> (Vec<Option<Arc<Marks>>>, Vec<Reached>) {
    let extents: Vec<Extent> = stains.iter().map(|one| box_extent(&one.bounds)).collect();
    let cut = shared(threads, placed, |(instance, levels)| {
        let around = extent(
            instance
                .corners()
                .into_iter()
                .map(|corner| [corner[0], corner[1], corner[2]]),
        );
        let touching: Vec<usize> = (0..stains.len())
            .filter(|&at| meets(&around, &extents[at]))
            .collect();
        if touching.is_empty() {
            return (None, Vec::new());
        }
        let near: Vec<Stain> = touching.iter().map(|&at| stains[at].clone()).collect();
        let (marks, reached) = Marks::cut(levels, &instance.model(), &near);
        let reached: Vec<(usize, Reached)> = touching.into_iter().zip(reached).collect();
        (marks.map(Arc::new), reached)
    });
    let mut all = vec![Reached::default(); stains.len()];
    let mut marks = Vec::with_capacity(cut.len());
    for (found, reached) in cut {
        marks.push(found);
        for (at, one) in reached {
            all[at] = all[at].and(one);
        }
    }
    (marks, all)
}

pub fn without_a_cut(instances: &[MeshInstance]) -> Vec<String> {
    let bare = instances.iter().filter(|instance| {
        let marks = instance.marks.as_ref();
        marks.is_some_and(|marks| marks.of(&instance.mesh).is_none())
    });
    let names: BTreeSet<&str> = bare.map(|one| one.mesh.name.as_str()).collect();
    names
        .into_iter()
        .map(|name| {
            format!("the mesh {name:?} is drawn without its stains: they were cut for other levels of detail")
        })
        .collect()
}
