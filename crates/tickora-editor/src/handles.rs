use egui::{Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};
use tickora_level::Ray;
use tickora_level::ray::{along, dot, minus};
use tickora_project::{Edit, Field, Hundredths, Kinds, Object, Value};
use tickora_render::Rotator;
use tickora_render::math::Vec3;
use tickora_shapes::is_shape;

use crate::fields::dragged;
use crate::look::{self, HandleSizes};
use crate::sight::Sight;
use crate::tools::{Axes, Tool, Tools};

const PLANE_FROM: f64 = 0.22;
const PLANE_TO: f64 = 0.42;
const OVER_A_PLANE: f32 = 4.0;
const SHORTEST: f32 = 14.0;
const FLATTEST: f64 = 0.12;
const RING_STEPS: usize = 64;
const BEHIND: f64 = -0.25;
const FARTHEST_CM: f64 = 1e6;
const SMALLEST_FACTOR: f64 = 0.001;
const RING_PLANES: [[usize; 2]; 3] = [[2, 1], [0, 2], [0, 1]];
const WORLD: [Vec3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Axis(usize),
    Back(usize),
    Plane(usize),
    Ring(usize),
    Whole,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    Still,
    Slide(Vec3),
    Spin { ring: usize, degrees: f64 },
    Grow(f64),
    Stretch { axis: usize, by: f64 },
    Pull { axis: usize, by: f64, back: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    pub origin: Vec3,
    pub axes: [Vec3; 3],
    pub tool: Tool,
    of_world: bool,
    sides: bool,
    one_by_one: bool,
    sizes: HandleSizes,
}

struct Part {
    grip: Grip,
    line: Vec<Pos2>,
    fill: Vec<Pos2>,
}

fn place(object: &Object) -> Vec3 {
    object.at.map(Hundredths::to_f64)
}

fn axes(object: &Object) -> [Vec3; 3] {
    let [pitch, yaw, roll] = object.turn.map(Hundredths::to_f64);
    Rotator::new(pitch, yaw, roll).axes()
}

pub fn rotator([forward, right, up]: [Vec3; 3]) -> Rotator {
    let flat = forward[0].hypot(forward[1]);
    let pitch = forward[2].atan2(flat);
    let (yaw, roll) = if flat > 1e-9 {
        (forward[1].atan2(forward[0]), (-right[2]).atan2(up[2]))
    } else {
        ((-right[0]).atan2(right[1]), 0.0)
    };
    Rotator::new(pitch.to_degrees(), yaw.to_degrees(), roll.to_degrees())
}

fn spun(vector: Vec3, [from, to]: [Vec3; 2], degrees: f64) -> Vec3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (one, other) = (dot(vector, from), dot(vector, to));
    let turned = along(vector, from, one * cos - other * sin - one);
    along(turned, to, one * sin + other * cos - other)
}

fn size_of<'a>(object: &'a Object, kinds: &'a Kinds) -> Option<(&'static str, &'a Value)> {
    let scale = object.get(kinds, "scale").map(|value| ("scale", value));
    let size = object.get(kinds, "size").map(|value| ("size", value));
    scale
        .filter(|(_, value)| matches!(value, Value::Fixed(_)))
        .or(size.filter(|(_, value)| matches!(value, Value::Vector(_))))
}

pub fn can_be_sized(object: &Object, kinds: &Kinds) -> bool {
    size_of(object, kinds).is_some()
}

fn square(centre: Pos2, half: f32) -> Vec<Pos2> {
    [
        vec2(-half, -half),
        vec2(half, -half),
        vec2(half, half),
        vec2(-half, half),
    ]
    .map(|corner| centre + corner)
    .to_vec()
}

fn off_line(at: Pos2, from: Pos2, to: Pos2) -> f32 {
    let way = to - from;
    let share = (at - from).dot(way) / way.length_sq().max(f32::EPSILON);
    at.distance(from + way * share.clamp(0.0, 1.0))
}

fn inside(at: Pos2, corners: &[Pos2]) -> bool {
    let mut sides = corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(from, to)| (*to - *from).rot90().dot(at - *from));
    let left = sides.clone().all(|side| side >= 0.0);
    corners.len() > 2 && (left || sides.all(|side| side <= 0.0))
}

impl Handle {
    pub fn of(
        objects: &[&Object],
        tools: &Tools,
        kinds: &Kinds,
        sizes: HandleSizes,
    ) -> Option<Handle> {
        let main = objects.last()?;
        let mut handle = Handle {
            origin: place(main),
            axes: WORLD,
            tool: tools.tool,
            of_world: tools.axes == Axes::World && tools.tool != Tool::Size,
            sides: false,
            one_by_one: false,
            sizes,
        };
        if !handle.of_world {
            handle.axes = axes(main);
        }
        if tools.tool == Tool::Size {
            let sizes: Vec<&Value> = objects
                .iter()
                .filter_map(|object| size_of(object, kinds))
                .map(|(_, value)| value)
                .collect();
            if sizes.is_empty() {
                return None;
            }
            handle.sides = sizes.iter().all(|size| matches!(size, Value::Vector(_)));
            let mut sized = objects.iter().filter(|it| can_be_sized(it, kinds));
            handle.one_by_one = sized.all(|it| is_shape(it.base_kind(kinds)));
        }
        Some(handle)
    }

    pub fn moved(mut self, motion: Motion) -> Handle {
        if let Motion::Slide(by) = motion {
            self.origin = along(self.origin, by, 1.0);
        }
        self
    }

    fn ring_point(&self, ring: usize, angle: f64, radius: f64) -> Vec3 {
        let [from, to] = RING_PLANES[ring].map(|axis| self.axes[axis]);
        let (sin, cos) = angle.sin_cos();
        along(along(self.origin, from, cos * radius), to, sin * radius)
    }

    fn ring(&self, sight: &Sight, ring: usize, whole: bool) -> Vec<(f64, Option<Pos2>)> {
        let Some(radius) = sight.centimetres(self.origin, self.sizes.length) else {
            return Vec::new();
        };
        let to_eye = minus(sight.lens.camera.location, self.origin);
        let distance = dot(to_eye, to_eye).sqrt();
        (0..=RING_STEPS)
            .map(|step| {
                let angle = step as f64 / RING_STEPS as f64 * std::f64::consts::TAU;
                let at = self.ring_point(ring, angle, radius);
                let facing = dot(minus(at, self.origin), to_eye) / (radius * distance);
                let shown = whole || facing > BEHIND;
                (angle, sight.point(at).filter(|_| shown))
            })
            .collect()
    }

    fn arm(&self, sight: &Sight, axis: usize, way: f64) -> Option<[Pos2; 2]> {
        let length = sight.centimetres(self.origin, self.sizes.length)?;
        let end = along(self.origin, self.axes[axis], length * way);
        let arm = [sight.point(self.origin)?, sight.point(end)?];
        (arm[0].distance(arm[1]) >= SHORTEST).then_some(arm)
    }

    fn parts(&self, sight: &Sight, held: Option<Grip>) -> Vec<Part> {
        let mut parts = Vec::new();
        let Some(middle) = sight.point(self.origin) else {
            return parts;
        };
        for axis in 0..3 {
            match self.tool {
                Tool::Move => {
                    parts.extend(self.plane(sight, axis));
                    parts.extend(self.arm(sight, axis, 1.0).map(|[from, to]| {
                        let way = (to - from).normalized();
                        let side = way.rot90() * self.sizes.tip * 0.4;
                        let neck = to - way * self.sizes.tip;
                        Part {
                            grip: Grip::Axis(axis),
                            line: vec![from, neck],
                            fill: vec![to, neck + side, neck - side],
                        }
                    }));
                }
                Tool::Turn => {
                    let grip = Grip::Ring(axis);
                    let points = self.ring(sight, axis, held == Some(grip));
                    let lines = points.split(|(_, at)| at.is_none());
                    parts.extend(lines.filter(|line| line.len() > 1).map(|line| Part {
                        grip,
                        line: line.iter().filter_map(|(_, at)| *at).collect(),
                        fill: Vec::new(),
                    }));
                }
                Tool::Size => {
                    let ways: &[f64] = if self.one_by_one {
                        &[1.0, -1.0]
                    } else {
                        &[1.0]
                    };
                    parts.extend(ways.iter().filter_map(|way| {
                        let [from, to] = self.arm(sight, axis, *way)?;
                        Some(Part {
                            grip: match (self.sides, *way < 0.0) {
                                (false, _) => Grip::Whole,
                                (true, false) => Grip::Axis(axis),
                                (true, true) => Grip::Back(axis),
                            },
                            line: vec![from, to],
                            fill: square(to, self.sizes.middle * 0.7),
                        })
                    }));
                }
            }
        }
        if self.tool == Tool::Size {
            parts.push(Part {
                grip: Grip::Whole,
                line: Vec::new(),
                fill: square(middle, self.sizes.middle),
            });
        }
        parts
    }

    fn plane(&self, sight: &Sight, axis: usize) -> Option<Part> {
        let to_eye = minus(sight.lens.camera.location, self.origin);
        let facing = dot(to_eye, self.axes[axis]) / dot(to_eye, to_eye).sqrt();
        if facing.abs() < FLATTEST {
            return None;
        }
        let length = sight.centimetres(self.origin, self.sizes.length)?;
        let [one, other] = [(axis + 1) % 3, (axis + 2) % 3].map(|axis| self.axes[axis]);
        let corners = [
            (PLANE_FROM, PLANE_FROM),
            (PLANE_TO, PLANE_FROM),
            (PLANE_TO, PLANE_TO),
            (PLANE_FROM, PLANE_TO),
        ];
        let corners = corners.map(|(a, b)| {
            sight.point(along(
                along(self.origin, one, a * length),
                other,
                b * length,
            ))
        });
        let fill: Option<Vec<Pos2>> = corners.into_iter().collect();
        Some(Part {
            grip: Grip::Plane(axis),
            line: Vec::new(),
            fill: fill?,
        })
    }

    pub fn grip_at(&self, sight: &Sight, at: Pos2) -> Option<Grip> {
        let parts = self.parts(sight, None);
        let near = parts.iter().filter_map(|part| {
            let lines = part.line.windows(2);
            let off = lines.map(|ends| off_line(at, ends[0], ends[1]));
            let mut off = off.fold(f32::INFINITY, f32::min);
            if inside(at, &part.fill) {
                let flat = matches!(part.grip, Grip::Plane(_));
                off = off.min(if flat { OVER_A_PLANE } else { 0.0 });
            }
            (off <= self.sizes.reach).then_some((off, part.grip))
        });
        near.min_by(|one, other| one.0.total_cmp(&other.0))
            .map(|(_, grip)| grip)
    }

    pub fn covers(&self, sight: &Sight) -> Rect {
        let parts = self.parts(sight, None).into_iter();
        let mut covered = Rect::NOTHING;
        for point in parts.flat_map(|part| part.line.into_iter().chain(part.fill)) {
            covered.extend_with(point);
        }
        covered
    }

    pub fn draw(&self, sight: &Sight, painter: &Painter, hot: Option<Grip>, held: bool) {
        let look = look::of(painter.ctx());
        let colors = look.handle_colors();
        let edge_color = look.colors.handle_edge;
        let held = hot.filter(|_| held);
        for part in self.parts(sight, held) {
            let lit = hot == Some(part.grip);
            if held.is_some() && !lit && self.tool == Tool::Turn {
                continue;
            }
            let color = match part.grip {
                _ if lit => look.colors.held_handle,
                Grip::Axis(axis) | Grip::Back(axis) | Grip::Plane(axis) | Grip::Ring(axis) => {
                    colors[axis]
                }
                Grip::Whole => look.colors.text,
            };
            let flat = matches!(part.grip, Grip::Plane(_));
            if part.line.len() > 1 {
                let under = Stroke::new(self.sizes.line + 2.0, edge_color);
                painter.add(Shape::line(part.line.clone(), under));
                painter.add(Shape::line(part.line, Stroke::new(self.sizes.line, color)));
            }
            if part.fill.len() > 2 {
                let (fill, edge) = if flat {
                    (color.gamma_multiply(0.35), color)
                } else {
                    (color, edge_color)
                };
                painter.add(Shape::convex_polygon(
                    part.fill,
                    fill,
                    Stroke::new(1.0, edge),
                ));
            }
        }
    }

    pub fn motion(
        &self,
        sight: &Sight,
        grip: Grip,
        from: Pos2,
        to: Pos2,
        tools: &Tools,
    ) -> Option<Motion> {
        if from == to {
            return Some(Motion::Still);
        }
        let rays = [from, to].map(|at| sight.ray(at));
        match (self.tool, grip) {
            (Tool::Move, Grip::Axis(axis)) => {
                let by = self.along_axis(axis, rays)?;
                Some(Motion::Slide(self.stepped(tools, axis, by, [0.0; 3])))
            }
            (Tool::Move, Grip::Plane(axis)) => {
                let by = between(rays, self.origin, self.axes[axis])?;
                let sides = [(axis + 1) % 3, (axis + 2) % 3];
                Some(Motion::Slide(sides.iter().fold([0.0; 3], |slide, side| {
                    self.stepped(tools, *side, dot(by, self.axes[*side]), slide)
                })))
            }
            (Tool::Turn, Grip::Ring(ring)) => {
                let way = self.tangent(sight, ring, from)?;
                let degrees = f64::from((to - from).dot(way) / self.sizes.length).to_degrees();
                let degrees = tools.angle.round(degrees);
                Some(Motion::Spin { ring, degrees })
            }
            (Tool::Size, Grip::Axis(axis) | Grip::Back(axis)) if self.one_by_one => {
                let back = matches!(grip, Grip::Back(_));
                let by = self.along_axis(axis, rays)?;
                let by = if back { -by } else { by };
                Some(Motion::Pull { axis, by, back })
            }
            (Tool::Size, Grip::Axis(axis)) => {
                let by = self.along_axis(axis, rays)? * 2.0;
                Some(Motion::Stretch { axis, by })
            }
            (Tool::Size, Grip::Whole) => {
                let out = from - sight.point(self.origin)?;
                let way = if out.length() > self.sizes.middle * 2.0 {
                    out.normalized()
                } else {
                    vec2(1.0, -1.0).normalized()
                };
                let factor = 1.0 + f64::from((to - from).dot(way) / self.sizes.length);
                Some(Motion::Grow(factor.max(SMALLEST_FACTOR)))
            }
            _ => None,
        }
    }

    fn along_axis(&self, axis: usize, rays: [Ray; 2]) -> Option<f64> {
        let axis = self.axes[axis];
        let to_origin = minus(self.origin, rays[0].from);
        let normal = along(to_origin, axis, -dot(to_origin, axis));
        Some(dot(between(rays, self.origin, normal)?, axis))
    }

    fn stepped(&self, tools: &Tools, axis: usize, by: f64, slide: Vec3) -> Vec3 {
        let start = if self.of_world {
            self.origin[axis]
        } else {
            0.0
        };
        let by = tools.place.round(start + by) - start;
        along(slide, self.axes[axis], by)
    }

    fn tangent(&self, sight: &Sight, ring: usize, near: Pos2) -> Option<Vec2> {
        let radius = sight.centimetres(self.origin, self.sizes.length)?;
        let points = self.ring(sight, ring, false);
        let seen = points
            .iter()
            .filter_map(|(angle, at)| Some((*angle, (*at)?)));
        let (angle, _) = seen.min_by(|one, other| {
            let off = |at: Pos2| at.distance_sq(near);
            off(one.1).total_cmp(&off(other.1))
        })?;
        let way = |angle: f64| {
            let [before, after] =
                [-0.01, 0.01].map(|step| sight.point(self.ring_point(ring, angle + step, radius)));
            Some((after? - before?) / (0.02 * self.sizes.length))
        };
        let here = way(angle)?;
        if f64::from(here.length()) > FLATTEST {
            return Some(here.normalized());
        }
        let to_eye = minus(sight.lens.camera.location, self.origin);
        let [from, to] = RING_PLANES[ring].map(|axis| dot(to_eye, self.axes[axis]));
        Some(way(to.atan2(from))?.normalized())
    }

    pub fn edits(
        &self,
        motion: Motion,
        objects: &[Object],
        tools: &Tools,
        kinds: &Kinds,
    ) -> Vec<Edit> {
        let changes = objects.iter().flat_map(|object| {
            let fields = self.fields(motion, object, tools, kinds);
            fields
                .into_iter()
                .map(|field| Edit::Change(object.id().clone(), field))
        });
        changes.collect()
    }

    fn fields(&self, motion: Motion, object: &Object, tools: &Tools, kinds: &Kinds) -> Vec<Field> {
        match motion {
            Motion::Still => Vec::new(),
            Motion::Slide(by) => vec![Field::At(stored(along(place(object), by, 1.0)))],
            Motion::Spin { degrees: 0.0, .. } => Vec::new(),
            Motion::Spin { ring, degrees } => {
                let plane = RING_PLANES[ring].map(|axis| self.axes[axis]);
                let turned = axes(object).map(|axis| spun(axis, plane, degrees));
                let Rotator { pitch, yaw, roll } = rotator(turned);
                let from_middle = minus(place(object), self.origin);
                let at = along(self.origin, spun(from_middle, plane, degrees), 1.0);
                vec![
                    Field::At(stored(at)),
                    Field::Turn(stored([pitch, yaw, roll])),
                ]
            }
            Motion::Grow(factor) => resized(object, kinds, |_, size, fixed| {
                let snap = if fixed { tools.scale } else { tools.place };
                snap.resize(size, size * factor)
            }),
            Motion::Pull { axis, by, back } => pulled(object, kinds, tools, (axis, by, back)),
            Motion::Stretch { axis, by } => resized(object, kinds, |part, size, _| {
                if part == axis {
                    tools.place.resize(size, size + by)
                } else {
                    size
                }
            }),
        }
    }

    pub fn says(&self, motion: Motion, main: Option<&Object>, kinds: &Kinds) -> String {
        let shown = |number: f64| Hundredths::nearest(number).unwrap_or_default();
        match motion {
            Motion::Still => String::new(),
            Motion::Slide(by) => {
                let parts = (0..3).map(|axis| (axis, shown(dot(by, self.axes[axis]))));
                let parts = parts.filter(|(_, part)| *part != Hundredths::ZERO);
                let parts: Vec<String> = parts
                    .map(|(axis, part)| format!("{} {part} cm", ["X", "Y", "Z"][axis]))
                    .collect();
                format!("Move {}", parts.join(", "))
            }
            Motion::Spin { ring, degrees } => {
                let name = ["Roll", "Pitch", "Yaw"][ring];
                format!("{name} {}\u{b0}", shown(degrees))
            }
            Motion::Grow(_) | Motion::Stretch { .. } | Motion::Pull { .. } => {
                match main.and_then(|object| size_of(object, kinds)) {
                    Some((_, Value::Fixed(scale))) => format!("Scale {scale}"),
                    Some((_, Value::Vector([x, y, z]))) => format!("Size {x}, {y}, {z} cm"),
                    _ => "Size".to_string(),
                }
            }
        }
    }
}

fn between(rays: [Ray; 2], point: Vec3, normal: Vec3) -> Option<Vec3> {
    let [from, to] = rays.map(|ray| ray.meets_plane(point, normal));
    let by = minus(to?, from?);
    by.iter().all(|part| part.abs() < FARTHEST_CM).then_some(by)
}

fn stored(numbers: Vec3) -> [Hundredths; 3] {
    let (min, max) = (Hundredths::MIN.to_f64(), Hundredths::MAX.to_f64());
    numbers.map(|number| Hundredths::nearest(number.clamp(min, max)).unwrap_or_default())
}

fn pulled(
    object: &Object,
    kinds: &Kinds,
    tools: &Tools,
    (axis, by, back): (usize, f64, bool),
) -> Vec<Field> {
    let mut fields = resized(object, kinds, |part, size, _| {
        if part == axis {
            tools.place.resize(size, size + by)
        } else {
            size
        }
    });
    let before = size_of(object, kinds).map(|(_, value)| value);
    let grown = match (before, fields.first()) {
        (Some(Value::Vector(before)), Some(Field::Setting(_, Some(Value::Vector(after))))) => {
            after[axis].to_f64() - before[axis].to_f64()
        }
        _ => 0.0,
    };
    let from_the_middle = if axis == 2 { 0.0 } else { grown / 2.0 };
    let moved = match (axis, back) {
        (2, true) => -grown,
        (_, true) => -from_the_middle,
        (_, false) => from_the_middle,
    };
    if moved != 0.0 {
        let at = along(place(object), axes(object)[axis], moved);
        fields.push(Field::At(stored(at)));
    }
    fields
}

fn resized(object: &Object, kinds: &Kinds, wanted: impl Fn(usize, f64, bool) -> f64) -> Vec<Field> {
    let Some((name, value)) = size_of(object, kinds) else {
        return Vec::new();
    };
    let kind = kinds.get(object.kind());
    let Some(takes) = kind.and_then(|kind| kind.setting(name)).map(|it| &it.takes) else {
        return Vec::new();
    };
    let value = match value {
        Value::Fixed(size) => dragged(takes, value, 0, wanted(0, size.to_f64(), true)),
        Value::Vector(sizes) => (0..3).try_fold(value.clone(), |value, part| {
            dragged(
                takes,
                &value,
                part,
                wanted(part, sizes[part].to_f64(), false),
            )
        }),
        _ => None,
    };
    let field = |value| Field::Setting(name.to_string(), Some(value));
    value.map(field).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rotator_comes_back_from_its_axes_also_straight_up() {
        for pitch in [-90.0, -89.0, -20.0, 0.0, 45.0, 90.0] {
            for yaw in [-170.0, 0.0, 35.5, 180.0] {
                for roll in [-150.0, 0.0, 15.0] {
                    let axes = Rotator::new(pitch, yaw, roll).axes();
                    let back = rotator(axes).axes();
                    for (one, other) in axes.iter().flatten().zip(back.iter().flatten()) {
                        assert!((one - other).abs() < 1e-9, "{pitch} {yaw} {roll}");
                    }
                }
            }
        }
    }

    #[test]
    fn each_ring_adds_to_its_own_angle() {
        for (ring, wanted) in [
            (0, [0.0, 0.0, 30.0]),
            (1, [30.0, 0.0, 0.0]),
            (2, [0.0, 30.0, 0.0]),
        ] {
            let plane = RING_PLANES[ring].map(|axis| WORLD[axis]);
            let Rotator { pitch, yaw, roll } = rotator(WORLD.map(|axis| spun(axis, plane, 30.0)));
            for (found, wanted) in [pitch, yaw, roll].iter().zip(wanted) {
                assert!((found - wanted).abs() < 1e-9, "ring {ring}: {found}");
            }
        }
    }
}
