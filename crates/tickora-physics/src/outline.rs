use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::level::{Form, Triangle};
use crate::shape::{Geometry, Placed, Placement};
use crate::turn::{Axes, sin_cos};
use crate::units::{centimetres, to_centimetres};

pub type Edge = [Location; 2];

const SIDES: i64 = 16;
const QUARTERS: i64 = 4;

fn along(from: Location, way: Location, by: Fx) -> Location {
    Location::new(
        from.x + way.x * by,
        from.y + way.y * by,
        from.z + way.z * by,
    )
}

fn round(middle: Location, across: Location, up: Location, radius: Fx) -> Vec<Edge> {
    let at = |side: i64| {
        let (sine, cosine) = sin_cos(Fx::from_ratio(360 * side, SIDES));
        along(along(middle, across, radius * cosine), up, radius * sine)
    };
    (0..SIDES).map(|side| [at(side), at(side + 1)]).collect()
}

fn ball(middle: Location, axes: &Axes, radius: Fx) -> Vec<Edge> {
    [
        (axes.forward, axes.right),
        (axes.right, axes.up),
        (axes.up, axes.forward),
    ]
    .into_iter()
    .flat_map(|(across, up)| round(middle, across, up, radius))
    .collect()
}

fn sides(triangle: &Triangle) -> [Edge; 3] {
    let [a, b, c] = *triangle;
    [[a, b], [b, c], [c, a]]
}

fn placed(at: Location, place: &Placement, axes: &Axes, scale: Fx) -> Location {
    let turned = axes.turn(Location::new(at.x * scale, at.y * scale, at.z * scale));
    along(place.at, turned, Fx::ONE)
}

impl Placed {
    pub fn outline(&self) -> Vec<Edge> {
        let axes = self.place.turn.axes();
        match self.geometry() {
            None => Vec::new(),
            Some(Geometry::Sphere(sphere)) => ball(
                centimetres(sphere.center),
                &axes,
                to_centimetres(sphere.radius),
            ),
            Some(Geometry::Capsule(capsule)) => {
                let radius = to_centimetres(capsule.radius);
                let ends = [capsule.center1, capsule.center2].map(centimetres);
                let mut edges: Vec<Edge> = ends
                    .iter()
                    .flat_map(|end| ball(*end, &axes, radius))
                    .collect();
                edges.extend((0..QUARTERS).map(|quarter| {
                    let (sine, cosine) = sin_cos(Fx::from_ratio(360 * quarter, QUARTERS));
                    ends.map(|end| {
                        let out = along(end, axes.forward, radius * cosine);
                        along(out, axes.right, radius * sine)
                    })
                }));
                edges
            }
            Some(Geometry::Hull(hull)) => {
                let point = |index: u8| hull.points.get(usize::from(index)).copied();
                let edges = hull.edges.iter().enumerate();
                edges
                    .filter(|(at, edge)| *at < usize::from(edge.twin))
                    .filter_map(|(_, edge)| {
                        let twin = hull.edges.get(usize::from(edge.twin))?;
                        Some([
                            centimetres(point(edge.origin)?),
                            centimetres(point(twin.origin)?),
                        ])
                    })
                    .collect()
            }
        }
    }
}

impl Form {
    pub fn outline(&self) -> Vec<Edge> {
        match self {
            Form::Triangles(triangles) | Form::BothSides(triangles) => {
                triangles.iter().flat_map(sides).collect()
            }
            Form::Copy { of, place, scale } => {
                let axes = place.turn.axes();
                let edges = of.triangles.iter().flat_map(sides);
                edges
                    .map(|edge| edge.map(|end| placed(end, place, &axes, *scale)))
                    .collect()
            }
            Form::Solid(shape, place) => Placed {
                shape: shape.clone(),
                place: *place,
            }
            .outline(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::level::Model;
    use crate::shape::Shape;
    use crate::turn::Rotation;

    fn at(x: i32, y: i32, z: i32) -> Location {
        let [x, y, z] = [x, y, z].map(Fx::from_int);
        Location::new(x, y, z)
    }

    fn is_near(one: Location, other: Location) -> bool {
        let near = Fx::from_ratio(1, 10);
        [one.x - other.x, one.y - other.y, one.z - other.z]
            .into_iter()
            .all(|part| part.abs() <= near)
    }

    #[test]
    fn a_box_has_twelve_edges_that_end_in_its_corners() {
        let form = Form::Solid(
            Shape::Box {
                half: at(10, 20, 30),
            },
            Placement::at(at(100, 0, 0)),
        );
        let edges = form.outline();
        assert_eq!(edges.len(), 12);
        for end in edges.iter().flatten() {
            let away = Location::new((end.x - Fx::from_int(100)).abs(), end.y.abs(), end.z.abs());
            assert!(is_near(away, at(10, 20, 30)), "{end:?}");
        }
    }

    #[test]
    fn a_copy_is_sized_then_turned_then_moved() {
        let model = Model {
            triangles: vec![[at(1, 0, 0), at(0, 1, 0), at(0, 0, 1)]],
            both_sides: false,
        };
        let turn = Rotation::from_degrees(Fx::ZERO, Fx::from_int(90), Fx::ZERO);
        let form = Form::Copy {
            of: Arc::new(model),
            place: Placement {
                at: at(5, 0, 0),
                turn,
            },
            scale: Fx::from_int(10),
        };
        let edges = form.outline();
        assert_eq!(edges.len(), 3);
        assert!(is_near(edges[0][0], at(5, 10, 0)), "{edges:?}");
        assert!(is_near(edges[1][1], at(5, 0, 10)), "{edges:?}");
    }

    #[test]
    fn round_shapes_reach_as_far_as_their_size() {
        let highest = |shape: Shape| {
            let edges = Placed::from(shape).outline();
            edges
                .iter()
                .flatten()
                .map(|end| end.z)
                .reduce(Fx::max)
                .unwrap()
        };
        let radius = Fx::from_int(20);
        let half_height = Fx::from_int(90);
        let near = Fx::from_ratio(1, 10);
        assert!((highest(Shape::Sphere { radius }) - radius).abs() <= near);
        for tall in [
            Shape::Capsule {
                radius,
                half_height,
            },
            Shape::Cylinder {
                radius,
                half_height,
            },
        ] {
            assert!((highest(tall) - half_height).abs() <= near);
        }
    }
}
