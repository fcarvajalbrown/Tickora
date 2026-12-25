use tickora_core::fx::{FRAC_BITS, Fx};
use tickora_core::noise::Location;
use tickora_physics::{Axes, Form, Placement, Rotation, Shape};
use tickora_render::{CollisionKind, CollisionPiece, Imported};

const FURTHEST_CM: f64 = 10_000_000.0;
const UNEVEN: f64 = 0.01;
const CROOKED: f64 = 0.01;
const SMALLEST_CM: f64 = 0.05;

type Forms = Vec<(Option<String>, Form)>;

pub struct Placing {
    pub at: Location,
    pub axes: Axes,
    pub scale: Fx,
}

impl Placing {
    fn point(&self, point: [f32; 3]) -> Result<Location, String> {
        let at = location(point.map(f64::from))?;
        let turned = self.axes.turn(Location::new(
            at.x * self.scale,
            at.y * self.scale,
            at.z * self.scale,
        ));
        Ok(Location::new(
            turned.x + self.at.x,
            turned.y + self.at.y,
            turned.z + self.at.z,
        ))
    }
}

fn whole(value: f64) -> Result<Fx, String> {
    if !value.is_finite() || value.abs() > FURTHEST_CM {
        return Err("has a corner more than 100 km away".to_string());
    }
    Ok(Fx::from_raw(
        (value * (1i64 << FRAC_BITS) as f64).round() as i64
    ))
}

fn location([x, y, z]: [f64; 3]) -> Result<Location, String> {
    Ok(Location::new(whole(x)?, whole(y)?, whole(z)?))
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn mean(a: f64, b: f64) -> f64 {
    (a + b) / 2.0
}

fn even(sizes: &[f64]) -> bool {
    let most = sizes.iter().copied().fold(0.0, f64::max);
    sizes.iter().all(|size| most - size <= most * UNEVEN)
}

fn solid(piece: &CollisionPiece, placing: &Placing) -> Result<Form, String> {
    if piece.kind == CollisionKind::Convex {
        return convex(&piece.points, placing);
    }
    let edges = piece.half_edges.map(|edge| edge.map(f64::from));
    let sizes = edges.map(|edge| dot(edge, edge).sqrt());
    if sizes.iter().any(|size| *size < SMALLEST_CM) {
        return Err("is flat, so it has no inside".to_string());
    }
    let ways = [0, 1, 2].map(|axis| edges[axis].map(|part| part / sizes[axis]));
    let crooked = [(0, 1), (1, 2), (2, 0)]
        .iter()
        .any(|(a, b)| dot(ways[*a], ways[*b]).abs() > CROOKED);
    if crooked {
        return Err("is slanted; apply its scale and rotation before saving".to_string());
    }
    let sized = |size: f64| Ok::<Fx, String>(whole(size)? * placing.scale);
    let (shape, forward, right) = match piece.kind {
        CollisionKind::Sphere => {
            if !even(&sizes) {
                return Err("is a ball scaled more one way than another".to_string());
            }
            let radius = sized(sizes[0])?;
            (Shape::Sphere { radius }, ways[0], ways[1])
        }
        CollisionKind::Capsule => {
            let long = (0..3).fold(2, |best, axis| {
                if sizes[axis] > sizes[best] {
                    axis
                } else {
                    best
                }
            });
            let (one, other) = ((long + 1) % 3, (long + 2) % 3);
            if !even(&[sizes[one], sizes[other]]) {
                return Err("is a capsule scaled more one way than another".to_string());
            }
            let radius = sized(mean(sizes[one], sizes[other]))?;
            let half_height = sized(sizes[long])?.max(radius);
            let shape = Shape::Capsule {
                radius,
                half_height,
            };
            (shape, ways[one], ways[other])
        }
        CollisionKind::Box | CollisionKind::Convex => {
            let half = Location::new(sized(sizes[0])?, sized(sizes[1])?, sized(sizes[2])?);
            (Shape::Box { half }, ways[0], ways[1])
        }
    };
    let up = cross(forward, right);
    let turned = |way: [f64; 3]| Ok::<Location, String>(placing.axes.turn(location(way)?));
    let axes = Axes {
        forward: turned(forward)?,
        right: turned(right)?,
        up: turned(up)?,
    };
    let place = Placement {
        at: placing.point(piece.center)?,
        turn: Rotation::from_axes(&axes),
    };
    Ok(Form::Solid(shape, place))
}

fn convex(points: &[[f32; 3]], placing: &Placing) -> Result<Form, String> {
    let mut points = points
        .iter()
        .map(|point| placing.point(*point))
        .collect::<Result<Vec<Location>, String>>()?;
    points.sort_unstable_by_key(|at| [at.x, at.y, at.z]);
    points.dedup();
    let Some((low, high)) = points.first().zip(points.last()) else {
        return Err("has no corners".to_string());
    };
    let half = Fx::from_ratio(1, 2);
    let middle = |axis: fn(&Location) -> Fx| {
        let least = points.iter().map(axis).min().unwrap_or(axis(low));
        let most = points.iter().map(axis).max().unwrap_or(axis(high));
        (least + most) * half
    };
    let at = Location::new(middle(|at| at.x), middle(|at| at.y), middle(|at| at.z));
    let local = points
        .iter()
        .map(|point| Location::new(point.x - at.x, point.y - at.y, point.z - at.z))
        .collect();
    Ok(Form::Solid(
        Shape::Convex { points: local },
        Placement::at(at),
    ))
}

fn triangles(model: &Imported, placing: &Placing) -> Result<Form, String> {
    let mut triangles = Vec::new();
    for primitive in &model.mesh.primitives {
        for corners in primitive.indices.chunks_exact(3) {
            let corner = |at: usize| placing.point(primitive.positions[corners[at] as usize]);
            triangles.push([corner(0)?, corner(1)?, corner(2)?]);
        }
    }
    Ok(Form::Triangles(triangles))
}

fn all_points(model: &Imported) -> Vec<[f32; 3]> {
    let parts = model.mesh.primitives.iter();
    parts
        .flat_map(|part| part.positions.iter().copied())
        .collect()
}

fn whole_box(model: &Imported, placing: &Placing) -> Result<Form, String> {
    let (low, high) = model.mesh.bounds().ok_or("has no triangles")?;
    let half = [0, 1, 2].map(|axis| (high[axis] - low[axis]) / 2.0);
    let edge = |axis: usize| [0, 1, 2].map(|part| if part == axis { half[axis] } else { 0.0 });
    let piece = CollisionPiece {
        name: String::new(),
        kind: CollisionKind::Box,
        center: [0, 1, 2].map(|axis| low[axis] + half[axis]),
        half_edges: [edge(0), edge(1), edge(2)],
        points: Vec::new(),
    };
    solid(&piece, placing)
}

pub fn forms(model: &Imported, way: &str, placing: &Placing) -> Result<Forms, String> {
    if way == "auto" && !model.collision.is_empty() {
        return model
            .collision
            .iter()
            .map(|piece| {
                let form =
                    solid(piece, placing).map_err(|reason| format!("{}: {reason}", piece.name))?;
                Ok((Some(piece.name.clone()), form))
            })
            .collect();
    }
    let form = match way {
        "auto" | "triangles" => triangles(model, placing)?,
        "convex" => convex(&all_points(model), placing)?,
        "box" => whole_box(model, placing)?,
        _ => return Err(format!("has the unknown collision {way:?}")),
    };
    Ok(vec![(None, form)])
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use tickora_assets::{AssetPath, AssetSource, Folder, read_model};
    use tickora_core::rng::Rng;
    use tickora_project::Hundredths;
    use tickora_render::{MeshInstance, Rotator};

    use super::*;

    const MOST_APART_CM: f64 = 0.005;

    #[test]
    fn every_corner_is_placed_where_the_renderer_draws_it() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/gen/render_fixtures");
        let assets = Folder::open(root).unwrap();
        let file = AssetPath::new("meshes/marker.glb").unwrap();
        let bytes = assets.read(&file).unwrap();
        let model = read_model(&assets, "marker", &file, &bytes).unwrap();
        let mesh = Arc::new(model.mesh.clone());
        let mut rng = Rng::from_seed(9);
        for round in 0..200 {
            let mut pick = |most: u32| {
                Hundredths::nearest(f64::from(rng.below(most * 200)) / 100.0 - f64::from(most))
                    .unwrap()
            };
            let at = [pick(3_000), pick(3_000), pick(500)];
            let turn = [pick(360), pick(360), pick(360)];
            let scale = Hundredths::nearest(0.5 + f64::from(round) / 100.0).unwrap();
            let [x, y, z] = at.map(|part| part.to_fx());
            let [pitch, yaw, roll] = turn.map(|part| part.to_fx());
            let placing = Placing {
                at: Location::new(x, y, z),
                axes: Axes::from_degrees(pitch, yaw, roll),
                scale: scale.to_fx(),
            };
            let place = at.map(|part| part.to_fx().to_f64());
            let [pitch, yaw, roll] = turn.map(|part| part.to_fx().to_f64());
            let mut drawn = MeshInstance::new(mesh.clone(), place);
            drawn.rotation = Rotator::new(pitch, yaw, roll);
            drawn.scale = scale.to_fx().to_f64();
            let drawn = drawn.model();
            for point in all_points(&model) {
                let solid = placing.point(point).unwrap();
                let [x, y, z] = point.map(f64::from);
                let seen = drawn.apply([x, y, z, 1.0]);
                for (solid, seen) in [solid.x, solid.y, solid.z].iter().zip(seen) {
                    let apart = (solid.to_f64() - seen).abs();
                    assert!(apart < MOST_APART_CM, "round {round}: {apart} cm apart");
                }
            }
        }
    }
}
