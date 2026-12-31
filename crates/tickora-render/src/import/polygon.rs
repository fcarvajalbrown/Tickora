const MOST_CLIPPED: usize = 256;
const STEPS_FOR_A_FILE: u64 = 200_000_000;

pub(super) struct Cutter {
    steps_left: u64,
}

fn minus(a: [f32; 3], b: [f32; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| f64::from(a[i]) - f64::from(b[i]))
}

fn whole_normal(points: &[[f32; 3]]) -> [f64; 3] {
    let mut normal = [0.0; 3];
    let first = points[0];
    for (at, point) in points.iter().enumerate() {
        let a = minus(*point, first);
        let b = minus(points[(at + 1) % points.len()], first);
        normal[0] += a[1] * b[2] - a[2] * b[1];
        normal[1] += a[2] * b[0] - a[0] * b[2];
        normal[2] += a[0] * b[1] - a[1] * b[0];
    }
    normal
}

fn flattened(points: &[[f32; 3]]) -> Vec<[f64; 2]> {
    let normal = whole_normal(points);
    let along = |axis: usize| normal[axis].abs();
    let first = points[0];
    let apart = points.iter().map(|point| minus(*point, first));
    let (u, v, side) = if along(2) >= along(0) && along(2) >= along(1) {
        (0, 1, normal[2])
    } else if along(1) >= along(0) {
        (2, 0, normal[1])
    } else {
        (1, 2, normal[0])
    };
    let turn = if side < 0.0 { -1.0 } else { 1.0 };
    apart.map(|point| [point[u] * turn, point[v]]).collect()
}

fn area(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn holds(corners: [[f64; 2]; 3], point: [f64; 2]) -> bool {
    let [a, b, c] = corners;
    !corners.contains(&point)
        && area(a, b, point) >= 0.0
        && area(b, c, point) >= 0.0
        && area(c, a, point) >= 0.0
}

fn fan(count: usize) -> Vec<[usize; 3]> {
    (2..count).map(|at| [0, at - 1, at]).collect()
}

impl Cutter {
    pub fn new() -> Cutter {
        Cutter {
            steps_left: STEPS_FOR_A_FILE,
        }
    }

    pub fn cut(&mut self, points: &[[f32; 3]]) -> Vec<[usize; 3]> {
        let count = points.len();
        if !(4..=MOST_CLIPPED).contains(&count) {
            return fan(count);
        }
        let flat = flattened(points);
        let mut turns = (0..count).map(|at| {
            let next = |by: usize| flat[(at + by) % count];
            area(next(0), next(1), next(2))
        });
        if turns.all(|turn| turn >= 0.0) {
            return fan(count);
        }
        self.clip(&flat).unwrap_or_else(|| fan(count))
    }

    fn clip(&mut self, flat: &[[f64; 2]]) -> Option<Vec<[usize; 3]>> {
        let mut left: Vec<usize> = (0..flat.len()).collect();
        let mut triangles = Vec::with_capacity(flat.len() - 2);
        while left.len() > 3 {
            let count = left.len();
            self.steps_left = self.steps_left.checked_sub((count * count) as u64)?;
            let ear = (0..count).find(|at| {
                let corners = [
                    left[(at + count - 1) % count],
                    left[*at],
                    left[(at + 1) % count],
                ];
                let [a, b, c] = corners.map(|corner| flat[corner]);
                area(a, b, c) > 0.0
                    && !(left.iter())
                        .filter(|other| !corners.contains(other))
                        .any(|other| holds([a, b, c], flat[*other]))
            })?;
            let before = left[(ear + count - 1) % count];
            let after = left[(ear + 1) % count];
            triangles.push([before, left[ear], after]);
            left.remove(ear);
        }
        triangles.push([left[0], left[1], left[2]]);
        Some(triangles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(points: &[[f32; 3]], triangles: &[[usize; 3]]) -> f64 {
        let flat = flattened(points);
        let sizes = triangles.iter().map(|corners| {
            let [a, b, c] = corners.map(|corner| flat[corner]);
            area(a, b, c).abs() / 2.0
        });
        sizes.sum()
    }

    #[test]
    fn a_polygon_with_a_corner_inside_is_cut_without_covering_the_gap() {
        let ell = [[0, 0], [2, 0], [2, 1], [1, 1], [1, 2], [0, 2]];
        for start in 0..ell.len() {
            let points: Vec<[f32; 3]> = (0..ell.len())
                .map(|at| ell[(at + start) % ell.len()])
                .map(|[x, y]| [x as f32, 5.0, y as f32])
                .collect();
            let triangles = Cutter::new().cut(&points);
            assert_eq!(triangles.len(), 4);
            assert_eq!(size(&points, &triangles), 3.0);
        }
    }

    #[test]
    fn a_polygon_that_crosses_itself_or_has_no_size_still_gives_triangles() {
        let bow = [[0.0; 3], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        assert_eq!(Cutter::new().cut(&bow).len(), 2);
        assert_eq!(Cutter::new().cut(&[[1.0; 3]; 5]).len(), 3);
    }

    #[test]
    fn the_work_for_one_file_has_an_end() {
        let mut spent = Cutter { steps_left: 0 };
        let arrow = [[0.0; 3], [2.0, 1.0, 0.0], [0.0, 2.0, 0.0], [1.0, 1.0, 0.0]];
        assert_eq!(spent.cut(&arrow), fan(4));
    }
}
