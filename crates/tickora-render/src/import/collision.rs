use super::Motion;
use crate::mesh::{gltf_direction_to_unreal, gltf_to_unreal};

const PREFIXES: [(&str, CollisionKind); 4] = [
    ("UBX_", CollisionKind::Box),
    ("USP_", CollisionKind::Sphere),
    ("UCP_", CollisionKind::Capsule),
    ("UCX_", CollisionKind::Convex),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionKind {
    Box,
    Sphere,
    Capsule,
    Convex,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CollisionPiece {
    pub name: String,
    pub kind: CollisionKind,
    pub center: [f32; 3],
    pub half_edges: [[f32; 3]; 3],
    pub points: Vec<[f32; 3]>,
}

impl CollisionKind {
    pub(super) fn of(name: &str) -> Option<CollisionKind> {
        let prefix = |(prefix, _): &&(&str, CollisionKind)| name.starts_with(prefix);
        PREFIXES.iter().find(prefix).map(|(_, kind)| *kind)
    }
}

impl CollisionPiece {
    pub(super) fn new(
        name: &str,
        kind: CollisionKind,
        points: &[[f32; 3]],
        motion: &Motion,
    ) -> Option<CollisionPiece> {
        let first = *points.first()?;
        let (low, high) = points.iter().fold((first, first), |(low, high), point| {
            (
                [0, 1, 2].map(|axis| low[axis].min(point[axis])),
                [0, 1, 2].map(|axis| high[axis].max(point[axis])),
            )
        });
        let half = |axis: usize| (high[axis] - low[axis]) / 2.0;
        let center = [0, 1, 2].map(|axis| low[axis] + half(axis));
        let edge = |axis: usize| {
            let column = motion.points[axis];
            let along = [column[0], column[1], column[2]].map(|part| part * half(axis));
            gltf_direction_to_unreal(along).map(|part| part * crate::mesh::CENTIMETRES_PER_METRE)
        };
        Some(CollisionPiece {
            name: name.to_string(),
            kind,
            center: gltf_to_unreal(motion.point(center)),
            half_edges: [edge(0), edge(2), edge(1)],
            points: points
                .iter()
                .map(|point| gltf_to_unreal(motion.point(*point)))
                .collect(),
        })
    }

    pub(super) fn is_finite(&self) -> bool {
        let edges = self.half_edges.iter().flatten();
        let points = self.points.iter().flatten();
        edges
            .chain(points)
            .chain(&self.center)
            .all(|value| value.is_finite())
    }
}
