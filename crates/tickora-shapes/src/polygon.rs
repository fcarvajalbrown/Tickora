use crate::plane::{FAR, Plane, Point, dot, meet};

pub(crate) type Cell = Vec<Plane>;

#[derive(Clone, Debug)]
pub(crate) struct Corner {
    pub at: Point,
    pub edge: Plane,
}

#[derive(Clone, Debug)]
pub(crate) struct Polygon {
    pub plane: Plane,
    pub corners: Vec<Corner>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Beside {
    Before,
    Behind,
}

struct Halves {
    within: Polygon,
    outside: Polygon,
}

enum Split {
    Within,
    Outside,
    OnIt { same_way: bool },
    Both(Box<Halves>),
}

fn bound(axis: usize, sign: i64) -> Plane {
    let mut normal = [0; 3];
    normal[axis] = sign;
    Plane {
        normal,
        away: FAR,
        roll: None,
    }
}

impl Polygon {
    fn all_of(plane: Plane) -> Polygon {
        let size = plane.normal.map(i64::abs);
        let main = (0..3).fold(
            0,
            |most, axis| if size[axis] > size[most] { axis } else { most },
        );
        let (a, b) = ((main + 1) % 3, (main + 2) % 3);
        let mut edges = [bound(b, -1), bound(a, 1), bound(b, 1), bound(a, -1)];
        if plane.normal[main] < 0 {
            edges.reverse();
        }
        let corners = (0..4).map(|k| Corner {
            at: meet(&plane, &edges[(k + 3) % 4], &edges[k]),
            edge: edges[k],
        });
        Polygon {
            plane,
            corners: corners.collect(),
        }
    }

    fn part(&self, sides: &[i128], cut: &Plane, keep: i128) -> Polygon {
        let mut corners = Vec::with_capacity(self.corners.len() + 1);
        for (at, corner) in self.corners.iter().enumerate() {
            let here = sides[at] * keep;
            let next = sides[(at + 1) % sides.len()] * keep;
            if here > 0 || (here == 0 && next >= 0) {
                corners.push(corner.clone());
            } else if here == 0 {
                corners.push(Corner {
                    at: corner.at,
                    edge: *cut,
                });
            }
            if here * next < 0 {
                let edge = if here > 0 { *cut } else { corner.edge };
                corners.push(Corner {
                    at: meet(&self.plane, &corner.edge, cut),
                    edge,
                });
            }
        }
        Polygon {
            plane: self.plane,
            corners,
        }
    }

    fn split(&self, cut: &Plane) -> Split {
        let sides: Vec<i128> = self.corners.iter().map(|it| cut.side(&it.at)).collect();
        let some_within = sides.iter().any(|side| *side < 0);
        let some_outside = sides.iter().any(|side| *side > 0);
        match (some_within, some_outside) {
            (true, false) => Split::Within,
            (false, true) => Split::Outside,
            (false, false) => Split::OnIt {
                same_way: dot(cut.normal, self.plane.normal) > 0,
            },
            (true, true) => Split::Both(Box::new(Halves {
                within: self.part(&sides, cut, -1),
                outside: self.part(&sides, cut, 1),
            })),
        }
    }

    pub fn within(&self, cell: &[Plane], beside: Beside) -> Option<Polygon> {
        let mut rest = self.clone();
        for plane in cell {
            match rest.split(plane) {
                Split::Within => {}
                Split::Outside => return None,
                Split::OnIt { same_way } => {
                    if same_way != (beside == Beside::Behind) {
                        return None;
                    }
                }
                Split::Both(halves) => rest = halves.within,
            }
        }
        Some(rest)
    }

    fn without(self, cell: &[Plane], beside: Beside) -> Vec<Polygon> {
        if self.within(cell, beside).is_none() {
            return vec![self];
        }
        let mut left = Vec::new();
        let mut rest = self;
        for plane in cell {
            if let Split::Both(halves) = rest.split(plane) {
                left.push(halves.outside);
                rest = halves.within;
            }
        }
        left
    }
}

pub(crate) fn all_without(from: Vec<Polygon>, cell: &[Plane], beside: Beside) -> Vec<Polygon> {
    from.into_iter()
        .flat_map(|polygon| polygon.without(cell, beside))
        .collect()
}

pub(crate) fn faces(cell: &[Plane]) -> Vec<Polygon> {
    let others = |own: usize| {
        let planes = cell.iter().enumerate();
        planes
            .filter(move |(at, _)| *at != own)
            .map(|(_, plane)| *plane)
    };
    cell.iter()
        .enumerate()
        .filter_map(|(at, plane)| {
            let rest: Cell = others(at).collect();
            Polygon::all_of(*plane).within(&rest, Beside::Behind)
        })
        .collect()
}
