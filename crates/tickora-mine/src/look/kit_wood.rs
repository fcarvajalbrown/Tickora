use std::collections::BTreeMap;

use tickora_render::Mesh;
use tickora_render::mesh::{Primitive, vertex_tangents};

pub(super) const MATERIAL: &str = "look_timber";
const PIXELS: f32 = 1_024.0;
const PIXELS_A_CM: f32 = 16.0;
const APART: f32 = 0.37;
const GREY: f32 = 0.56;
const BROWN: f32 = 0.22;
const BLACK_LOW: f32 = 0.88;
const BLACK_HIGH: f32 = 0.28;
const DIRTY_TO_CM: f32 = 30.0;
const CLEAN_FROM_CM: f32 = 110.0;
const SHELTERED: f32 = 0.35;

pub(super) fn worn_by(mesh: &mut Mesh, old: &str) {
    for part in &mut mesh.primitives {
        if part.material == old && part.normal_map.is_some() {
            wear(part);
        }
    }
}

fn wear(part: &mut Primitive) {
    let timbers = timbers(part);
    let corners = std::mem::take(&mut part.indices);
    let mut worn = Primitive {
        material: MATERIAL.to_string(),
        base_color: [1.0; 4],
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        colors: Vec::new(),
        indices: Vec::new(),
        normal_map: part.normal_map.take(),
    };
    let grain: BTreeMap<usize, usize> = (timbers.iter())
        .map(|timber| (*timber, longest(part, &timbers, *timber)))
        .collect();
    for triangle in corners.chunks_exact(3) {
        let at = [0, 1, 2].map(|corner| triangle[corner] as usize);
        let places = at.map(|corner| part.positions[corner]);
        let timber = timbers[at[0]];
        let along = grain[&timber];
        let faces = facing(places);
        let mut sides = [0, 1, 2].into_iter().filter(|axis| *axis != along);
        let sides = [sides.next().unwrap_or(0), sides.next().unwrap_or(1)];
        let end = faces[along] > faces[sides[0]].max(faces[sides[1]]);
        let [run, across] = if end {
            sides
        } else if faces[sides[0]] > faces[sides[1]] {
            [along, sides[1]]
        } else {
            [along, sides[0]]
        };
        let moved = (timber % 97) as f32 * APART;
        for (corner, place) in at.into_iter().zip(places) {
            worn.indices.push(worn.positions.len() as u32);
            worn.positions.push(place);
            worn.normals.push(part.normals[corner]);
            let to_uv = |axis: usize| place[axis] * PIXELS_A_CM / PIXELS + moved;
            worn.uvs.push([to_uv(across), to_uv(run)]);
            worn.colors.push(paint(place[2]));
        }
    }
    if let Some(map) = &mut worn.normal_map {
        map.scale = 1.0;
        map.tangents = vertex_tangents(&worn.positions, &worn.normals, &worn.uvs, &worn.indices);
    }
    *part = worn;
}

fn paint(high: f32) -> [u8; 4] {
    let clean = ((high - DIRTY_TO_CM) / (CLEAN_FROM_CM - DIRTY_TO_CM)).clamp(0.0, 1.0);
    let black = BLACK_LOW + (BLACK_HIGH - BLACK_LOW) * clean;
    [GREY, BROWN, black, SHELTERED].map(|share| (share * 255.0).round() as u8)
}

fn facing([a, b, c]: [[f32; 3]; 3]) -> [f32; 3] {
    let one: [f32; 3] = std::array::from_fn(|axis| b[axis] - a[axis]);
    let other: [f32; 3] = std::array::from_fn(|axis| c[axis] - a[axis]);
    [0, 1, 2].map(|axis| {
        let [next, last] = [(axis + 1) % 3, (axis + 2) % 3];
        (one[next] * other[last] - one[last] * other[next]).abs()
    })
}

fn longest(part: &Primitive, timbers: &[usize], timber: usize) -> usize {
    let of_it = || {
        let all = part.positions.iter().zip(timbers);
        all.filter(|(_, of)| **of == timber).map(|(place, _)| place)
    };
    let long = |axis: usize| {
        let low = of_it().map(|p| p[axis]).fold(f32::MAX, f32::min);
        let high = of_it().map(|p| p[axis]).fold(f32::MIN, f32::max);
        high - low
    };
    let longer = |one: usize, other: usize| if long(other) > long(one) { other } else { one };
    longer(longer(0, 1), 2)
}

fn timbers(part: &Primitive) -> Vec<usize> {
    let mut first = BTreeMap::new();
    let mut timber: Vec<usize> = (part.positions.iter().enumerate())
        .map(|(at, place)| {
            let place = place.map(|value| (value * 10.0).round() as i32);
            *first.entry(place).or_insert(at)
        })
        .collect();
    let joined = timber.clone();
    loop {
        let mut changed = false;
        for triangle in part.indices.chunks_exact(3) {
            let at = [0, 1, 2].map(|corner| joined[triangle[corner] as usize]);
            let least = at.iter().map(|one| timber[*one]).min().unwrap_or(0);
            for one in at {
                changed |= timber[one] != least;
                timber[one] = least;
            }
        }
        if !changed {
            return joined.into_iter().map(|one| timber[one]).collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::near::near;

    #[test]
    fn the_timbers_near_the_eye_wear_the_wood_of_the_kit_at_its_scale_and_along_the_grain() {
        let mut mesh = Mesh::clone(&near().logs.close);
        let before = mesh.triangle_count();
        for part in &mut mesh.primitives {
            wear(part);
        }
        assert_eq!(mesh.triangle_count(), before);
        for part in &mesh.primitives {
            assert_eq!(part.material, MATERIAL);
            let map = part.normal_map.as_ref().unwrap();
            assert_eq!(map.tangents.len(), part.positions.len());
            for (places, uvs) in part.positions.chunks_exact(3).zip(part.uvs.chunks_exact(3)) {
                let up = (places[1][2] - places[0][2]).abs();
                let aside = (places[1][0] - places[0][0]).hypot(places[1][1] - places[0][1]);
                if up > 60.0 && up > 20.0 * aside {
                    let run = (uvs[1][1] - uvs[0][1]).abs() * PIXELS / up;
                    assert!((run - PIXELS_A_CM).abs() < 0.5, "{run}");
                }
            }
        }
    }

    #[test]
    fn wood_is_black_at_the_floor_and_grey_above() {
        let [low, high] = [0.0, 150.0].map(paint);
        assert!(low[2] > low[0] && high[0] > high[2]);
    }
}
