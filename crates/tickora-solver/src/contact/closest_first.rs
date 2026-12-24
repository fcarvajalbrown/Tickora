use crate::real::Real;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TentativeTriangle {
    pub(crate) squared_distance: Real,
    pub(crate) index: i32,
}

const SHORT_PART: usize = 16;

fn is_closer(triangles: &[TentativeTriangle], i: usize, j: usize) -> bool {
    triangles[i].squared_distance < triangles[j].squared_distance
}

fn sort_short_part(triangles: &mut [TentativeTriangle], first: usize, last: usize) {
    for start in first + 1..=last {
        let mut place = start;
        while place > first && is_closer(triangles, place, place - 1) {
            triangles.swap(place, place - 1);
            place -= 1;
        }
    }
}

fn sort_three(triangles: &mut [TentativeTriangle], a: usize, b: usize, c: usize) {
    if is_closer(triangles, b, a) {
        if is_closer(triangles, c, b) {
            triangles.swap(a, c);
        } else {
            triangles.swap(a, b);
            if is_closer(triangles, c, b) {
                triangles.swap(b, c);
            }
        }
    } else if is_closer(triangles, c, b) {
        triangles.swap(b, c);
        if is_closer(triangles, b, a) {
            triangles.swap(a, b);
        }
    }
}

fn split(triangles: &mut [TentativeTriangle], first: usize, last: usize) -> usize {
    let middle = first + ((last - first) >> 1);
    sort_three(triangles, first + 1, middle, last);
    triangles.swap(first, middle);
    let mut i = first + 1;
    let mut j = last;
    loop {
        i += 1;
        while is_closer(triangles, i, first) {
            i += 1;
        }
        j -= 1;
        while is_closer(triangles, first, j) {
            j -= 1;
        }
        if i >= j {
            break;
        }
        triangles.swap(i, j);
    }
    triangles.swap(first, j);
    j
}

pub(crate) fn sort_closest_first(triangles: &mut [TentativeTriangle]) {
    if triangles.len() < 2 {
        return;
    }
    let mut parts = vec![(0, triangles.len() - 1)];
    while let Some((first, last)) = parts.pop() {
        if last - first + 1 < SHORT_PART {
            sort_short_part(triangles, first, last);
        } else {
            let pivot = split(triangles, first, last);
            parts.push((first, pivot - 1));
            parts.push((pivot + 1, last));
        }
    }
}
