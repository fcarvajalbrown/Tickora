use std::collections::BTreeMap;
use std::sync::Arc;

use tickora_render::decal::{DecalBox, DecalLook, Paints, Stain, cell_of};
use tickora_render::marks::off_surface;
use tickora_render::mesh::Primitive;
use tickora_render::{DrawnIn, Mesh, MeshInstance, PointLight, Rotator};

use super::gallery::offset;
use super::{Frame, TILE, centre, laid, near};
use crate::grid::{Grid, Tile};

const DRAWN_WITHIN_CM: f64 = 1_800.0;
const SUNK_CM: f64 = 0.6;
const FLOOR: &str = "look_floor_";
const ANY_HEIGHT: [f64; 2] = [-50.0, 300.0];

const EASTERN_WALL: usize = 1;
const SOUTHERN_WALL: usize = 2;
const WESTERN_WALL: usize = 3;

#[derive(Clone, Copy)]
enum Thing {
    Cut(Cut),
    Made(&'static str),
    Dyed(&'static Thing, [f32; 3]),
}

#[derive(Clone, Copy)]
struct Cut {
    group: &'static str,
    material: Option<&'static str>,
    along: [f64; 2],
    high: [f64; 2],
}

#[derive(Clone, Copy)]
enum Rests {
    Ground,
    Above(f64),
    Nail(f64),
}

struct Left {
    tile: (i32, i32),
    wall: usize,
    thing: Thing,
    along: f64,
    out: f64,
    rests: Rests,
    turned: f64,
}

const fn cut(group: &'static str, material: Option<&'static str>, along: [f64; 2]) -> Thing {
    Thing::Cut(Cut {
        group,
        material,
        along,
        high: ANY_HEIGHT,
    })
}

const UPTURNED_BOX: Thing = cut("look_things_used_i_a", Some("look_timber"), [-75.0, -25.0]);
const OPEN_BOX: Thing = cut("look_things_used_h_a", Some("look_timber"), [20.0, 70.0]);
const BOTTLE: Thing = cut("look_things_used_i_a", Some("road_gloss"), [15.0, 45.0]);
const CUP: Thing = cut("look_things_used_i_a", Some("things_sheet"), [30.0, 45.5]);
const FLASK: Thing = cut("look_things_used_k_a", Some("things_sheet"), [22.0, 37.0]);
const COIL: Thing = cut("look_things_used_b_a", Some("things_sheet"), [50.0, 90.0]);
const PICK: Thing = cut("look_things_used_k_a", Some("scan_pick"), [-80.0, -20.0]);
const SACK: Thing = cut("look_things_used_s_a", Some("things_sheet"), [-70.0, -25.0]);
const CHAIN_AND_SHOE: Thing = Thing::Cut(Cut {
    group: "look_things_small_f_b",
    material: Some("things_sheet"),
    along: [40.0, 85.0],
    high: [70.0, 160.0],
});
const SHOULDER_BAG: Thing = Thing::Cut(Cut {
    group: "look_things_small_a_b",
    material: Some("things_sheet"),
    along: [-75.0, -30.0],
    high: [70.0, 160.0],
});
const CANVAS_BAG: Thing = Thing::Dyed(&SHOULDER_BAG, [1.3, 1.16, 0.88]);
const DIRTY_BAG: Thing = Thing::Dyed(&SHOULDER_BAG, [0.62, 0.66, 0.5]);
const COAT: Thing = Thing::Dyed(&Thing::Made("near_coat"), [0.95, 0.8, 0.75]);
const CAP: Thing = Thing::Made("near_cap");
const DINNER: Thing = Thing::Made("near_dinner");

macro_rules! left {
    ($($row:literal, $column:literal, $wall:ident: $($thing:ident $along:literal $out:literal $rests:expr, $turned:literal;)*)*) => {
        &[$($(Left {
            tile: ($row, $column),
            wall: $wall,
            thing: $thing,
            along: $along,
            out: $out,
            rests: $rests,
            turned: $turned,
        },)*)*]
    };
}

const LEFT: &[Left] = left![
    3, 8, SOUTHERN_WALL:
        CHAIN_AND_SHOE -70.0 1.0 Rests::Nail(118.0), 0.0;
        COIL -62.0 5.0 Rests::Ground, 24.0;
        FLASK -28.0 9.0 Rests::Ground, -35.0;
    13, 10, EASTERN_WALL:
        CANVAS_BAG 52.0 18.0 Rests::Nail(134.0), 0.0;
        UPTURNED_BOX 84.0 4.0 Rests::Ground, 6.0;
        CUP 88.0 10.0 Rests::Above(21.0), 40.0;
        SACK 26.0 6.0 Rests::Ground, -10.0;
    6, 20, WESTERN_WALL:
        DIRTY_BAG -140.0 2.0 Rests::Nail(152.0), 0.0;
        FLASK -122.0 8.0 Rests::Ground, 20.0;
        COIL -132.0 5.0 Rests::Ground, -15.0;
    11, 2, WESTERN_WALL:
        COAT 36.0 0.0 Rests::Nail(170.0), 0.0;
        CAP 30.0 3.0 Rests::Ground, 24.0;
        FLASK 0.0 14.0 Rests::Ground, 30.0;
        PICK -48.0 1.0 Rests::Ground, 0.0;
    11, 2, EASTERN_WALL:
        OPEN_BOX 2.0 5.0 Rests::Ground, -5.0;
        DINNER 4.0 6.0 Rests::Above(21.0), 0.0;
        BOTTLE -22.0 14.0 Rests::Ground, 40.0;
];

struct Goal {
    tile: (i32, i32),
    wall: usize,
    along: f64,
    out: f64,
    high: f64,
    reach: f64,
    light: f32,
}

const GOALS: [Goal; 3] = [
    Goal {
        tile: (11, 2),
        wall: WESTERN_WALL,
        along: 36.0,
        out: 75.0,
        high: 165.0,
        reach: 150.0,
        light: 20.0,
    },
    Goal {
        tile: (3, 8),
        wall: SOUTHERN_WALL,
        along: -115.0,
        out: 105.0,
        high: 130.0,
        reach: 240.0,
        light: 9.0,
    },
    Goal {
        tile: (13, 10),
        wall: EASTERN_WALL,
        along: 52.0,
        out: 80.0,
        high: 150.0,
        reach: 140.0,
        light: 5.0,
    },
];
const GOAL_FALLOFF: f32 = 1.5;

const FAINT_TILE: (i32, i32) = (13, 9);
const FAINT_ASIDE_CM: f64 = 100.0;
const FAINT_HIGH_CM: f64 = 150.0;
const FAINT_REACH_CM: f64 = 300.0;

const DRAGGED: &str = "marks/damp";
const DRAGGED_ONTO: &str = "look_floor_coal";
const DRAGGED_DEEP_CM: f64 = 24.0;
const DRAGGED_OVER_OTHERS: i16 = 6;

struct Streak {
    tiles: [(i32, i32); 2],
    from_the_first: [f64; 2],
    size: [f64; 2],
    turned: f64,
    cell: u32,
    opacity: f32,
}

const STREAKS: [Streak; 2] = [
    Streak {
        tiles: [(3, 7), (3, 8)],
        from_the_first: [6.0, 40.0],
        size: [52.0, 150.0],
        turned: 82.0,
        cell: 7,
        opacity: 0.85,
    },
    Streak {
        tiles: [(3, 7), (3, 8)],
        from_the_first: [-8.0, 160.0],
        size: [46.0, 150.0],
        turned: 97.0,
        cell: 2,
        opacity: 0.8,
    },
];

pub(super) fn dragged(
    grid: &Grid,
    looks: &BTreeMap<String, DecalLook>,
) -> BTreeMap<(i32, i32), Vec<Stain>> {
    let mut found: BTreeMap<(i32, i32), Vec<Stain>> = BTreeMap::new();
    let Some(look) = looks.get(DRAGGED) else {
        return found;
    };
    let onto: Arc<[String]> = [DRAGGED_ONTO.to_string()].into();
    for streak in &STREAKS {
        let (row, column) = streak.tiles[0];
        let [x, y] = centre(grid, Tile::new(row, column));
        let [north, east] = streak.from_the_first;
        let bounds = DecalBox {
            centre: [x + north, y + east, 0.0],
            rotation: off_surface([0.0, 0.0, 1.0], streak.turned),
            size: [streak.size[0], streak.size[1], DRAGGED_DEEP_CM],
        };
        let stain = Stain {
            cell: cell_of(look.cells, streak.cell),
            opacity: look.opacity * streak.opacity,
            bumps: look.bumps,
            order: DRAGGED_OVER_OTHERS,
            onto: Some(onto.clone()),
            ..Stain::new(DRAGGED, Paints::Darkens, bounds)
        };
        for tile in streak.tiles {
            found.entry(tile).or_default().push(stain.clone());
        }
    }
    found
}

struct Placed {
    levels: Vec<Arc<Mesh>>,
    at: [f64; 3],
    yaw: f64,
    dye: Option<[f32; 4]>,
}

pub(super) struct Belongings {
    placed: BTreeMap<Tile, Vec<Placed>>,
}

impl Belongings {
    pub(super) fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        let placed = self.placed.values().flatten();
        placed.flat_map(|placed| &placed.levels)
    }
}

pub(super) fn load() -> Belongings {
    let mut placed: BTreeMap<Tile, Vec<Placed>> = BTreeMap::new();
    if let Some(kit) = laid::kit() {
        let grid = Grid::mine();
        for left in LEFT {
            let tile = Tile::new(left.tile.0, left.tile.1);
            if let Some(found) = left.placed(kit, &grid, tile) {
                placed.entry(tile).or_default().push(found);
            }
        }
    }
    Belongings { placed }
}

impl Thing {
    fn levels(self, kit: &laid::Kit) -> Vec<Arc<Mesh>> {
        match self {
            Thing::Cut(cut) => ["", "_mid"]
                .into_iter()
                .filter_map(|level| kit.mesh(&format!("{}{level}", cut.group)))
                .filter_map(|group| cut.of(group))
                .collect(),
            Thing::Dyed(thing, _) => thing.levels(kit),
            Thing::Made(name) => ["", "_far"]
                .into_iter()
                .filter_map(|level| near::near().left.get(&format!("{name}{level}")))
                .cloned()
                .collect(),
        }
    }
}

impl Thing {
    fn dye(self) -> Option<[f32; 4]> {
        match self {
            Thing::Dyed(_, [red, green, blue]) => Some([red, green, blue, 1.0]),
            Thing::Cut(_) | Thing::Made(_) => None,
        }
    }
}

impl Cut {
    fn holds(&self, part: &Primitive, triangle: &[u32]) -> bool {
        let middle = |axis: usize| {
            let corners = triangle.iter().map(|at| part.positions[*at as usize][axis]);
            f64::from(corners.sum::<f32>()) / 3.0
        };
        let within = |[low, high]: [f64; 2], value: f64| low <= value && value <= high;
        within(self.along, middle(1)) && within(self.high, middle(2))
    }

    fn of(&self, group: &Arc<Mesh>) -> Option<Arc<Mesh>> {
        let wanted = |part: &&Primitive| self.material.is_none_or(|name| part.material == name);
        let parts = group.primitives.iter().filter(wanted);
        let primitives: Vec<Primitive> = parts
            .map(|part| {
                let triangles = part.indices.chunks_exact(3);
                let kept: Vec<u32> = triangles
                    .filter(|triangle| self.holds(part, triangle))
                    .flatten()
                    .copied()
                    .collect();
                only(part, &kept)
            })
            .filter(|part| !part.indices.is_empty())
            .collect();
        (!primitives.is_empty()).then(|| {
            Arc::new(Mesh {
                name: format!("{}_{:.0}", group.name, self.along[0]),
                primitives,
            })
        })
    }
}

fn only(part: &Primitive, kept: &[u32]) -> Primitive {
    let mut corners: Vec<u32> = kept.to_vec();
    corners.sort_unstable();
    corners.dedup();
    fn of<T: Copy>(all: &[T], corners: &[u32]) -> Vec<T> {
        let found = corners.iter().filter_map(|at| all.get(*at as usize));
        found.copied().collect()
    }
    let place = |at: &u32| corners.partition_point(|corner| corner < at) as u32;
    let mut made = Primitive {
        positions: of(&part.positions, &corners),
        normals: of(&part.normals, &corners),
        uvs: of(&part.uvs, &corners),
        colors: of(&part.colors, &corners),
        indices: kept.iter().map(place).collect(),
        ..part.clone()
    };
    if let Some(bumps) = &mut made.normal_map {
        bumps.tangents = of(&bumps.tangents, &corners);
    }
    made
}

fn stood_at_its_middle(mesh: &Arc<Mesh>, [x, y]: [f32; 2]) -> Arc<Mesh> {
    let mut mesh = Mesh::clone(mesh);
    for at in mesh.primitives.iter_mut().flat_map(|p| &mut p.positions) {
        at[0] -= x;
        at[1] -= y;
    }
    Arc::new(mesh)
}

fn over(corners: [[f32; 3]; 3], [x, y]: [f64; 2]) -> Option<f64> {
    let [a, b, c] = corners.map(|at| at.map(f64::from));
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if area.abs() < 1e-6 {
        return None;
    }
    let second = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area;
    let third = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area;
    let inside = second >= 0.0 && third >= 0.0 && second + third <= 1.0;
    inside.then(|| a[2] + (b[2] - a[2]) * second + (c[2] - a[2]) * third)
}

fn ground_cm(kit: &laid::Kit, tile: Tile, from_middle: [f64; 2]) -> f64 {
    let pieces = kit.pieces(tile).unwrap_or_default();
    let floors = pieces.iter().filter(|piece| piece.is_called(FLOOR));
    let heights = floors.flat_map(|piece| {
        let away = [0, 1].map(|axis| from_middle[axis] - piece.at[axis]);
        let own = offset([0.0; 2], -piece.yaw, away[0], away[1]);
        let parts = &piece.mesh(0).primitives;
        parts.iter().flat_map(move |part| {
            let triangles = part.indices.chunks_exact(3);
            triangles.filter_map(move |triangle| {
                let corners = [0, 1, 2].map(|at| part.positions[triangle[at] as usize]);
                Some(over(corners, own)? + piece.at[2])
            })
        })
    });
    heights.fold(0.0, f64::max)
}

impl Left {
    fn placed(&self, kit: &laid::Kit, grid: &Grid, tile: Tile) -> Option<Placed> {
        let levels = self.thing.levels(kit);
        let (low, high) = levels.first()?.bounds()?;
        let middle = [0, 1].map(|axis| (low[axis] + high[axis]) / 2.0);
        let deep = f64::from(high[0] - low[0]);
        let away = self.wall as f64 * 90.0;
        let facing = away + 180.0;
        let from_middle = offset(
            offset([0.0; 2], away, TILE / 2.0, 0.0),
            facing,
            self.out + deep / 2.0,
            self.along,
        );
        let ground = || ground_cm(kit, tile, from_middle) - SUNK_CM - f64::from(low[2]);
        let up = match self.rests {
            Rests::Ground => ground(),
            Rests::Above(more) => ground() + more,
            Rests::Nail(top) => top - f64::from(high[2]),
        };
        let [x, y] = centre(grid, tile);
        Some(Placed {
            levels: (levels.iter())
                .map(|mesh| stood_at_its_middle(mesh, middle))
                .collect(),
            at: [x + from_middle[0], y + from_middle[1], up],
            yaw: facing + self.turned,
            dye: self.thing.dye(),
        })
    }
}

impl Goal {
    fn light(&self, grid: &Grid, tile: Tile, part: f32) -> PointLight {
        let away = self.wall as f64 * 90.0;
        let wall = offset([0.0; 2], away, TILE / 2.0, 0.0);
        let [x, y] = centre(grid, tile);
        let [north, east] = offset(wall, away + 180.0, self.out, self.along);
        PointLight {
            location: [x + north, y + east, self.high],
            color: super::places::air(tile).lamp,
            intensity: self.light * part,
            attenuation_radius: self.reach,
            falloff_pow: GOAL_FALLOFF,
            specular_color: None,
            cast_specular: false,
            affected_by_ssao: true,
            kept_in: None,
        }
    }
}

impl Frame<'_> {
    pub(super) fn goals(&mut self, seen: &[Tile]) {
        if laid::kit().is_none() || self.supply <= 0.0 {
            return;
        }
        let faint = Tile::new(FAINT_TILE.0, FAINT_TILE.1);
        if seen.contains(&faint) {
            let [x, y] = centre(self.grid(), faint);
            let at = [x, y + FAINT_ASIDE_CM, FAINT_HIGH_CM];
            self.lights
                .push(super::cold_light(at, self.supply, FAINT_REACH_CM));
        }
        for goal in &GOALS {
            let tile = Tile::new(goal.tile.0, goal.tile.1);
            if seen.contains(&tile) {
                let light = goal.light(self.grid(), tile, self.supply);
                self.lights.push(light);
            }
        }
    }

    pub(super) fn belongings(&mut self, tile: Tile) {
        let (Some(kit), Some(placed)) = (laid::kit(), self.assets.belongings.placed.get(&tile))
        else {
            return;
        };
        for left in placed {
            let away = super::apart(left.at, self.eye.location);
            if away > DRAWN_WITHIN_CM {
                continue;
            }
            let level = kit.level(away).min(left.levels.len() - 1);
            let mut instance = MeshInstance::new(left.levels[level].clone(), left.at);
            instance.rotation = Rotator::new(0.0, left.yaw, 0.0);
            instance.drawn_in = DrawnIn::Picture;
            instance.color = left.dye;
            self.instances.push(instance);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::WEAK_ROOF;
    use crate::look::assets;
    use crate::movement;
    use tickora_core::fx::Fx;

    const OVER_THE_EYE_CM: f64 = 192.9;
    const FLAT_CM: f64 = 3.0;
    const FEWEST_AT_A_PLACE: usize = 3;
    const MOST_AT_A_PLACE: usize = 5;

    fn triangle(at: [f32; 2]) -> Primitive {
        let [x, y] = at;
        Primitive {
            material: "tin".to_string(),
            base_color: [1.0; 4],
            positions: vec![[x, y, 5.0], [x + 3.0, y, 5.0], [x, y + 3.0, 8.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0; 2]; 3],
            colors: Vec::new(),
            indices: vec![0, 1, 2],
            normal_map: None,
        }
    }

    impl Thing {
        fn made(self) -> Option<&'static str> {
            match self {
                Thing::Made(name) => Some(name),
                Thing::Dyed(thing, _) => thing.made(),
                Thing::Cut(_) => None,
            }
        }
    }

    #[test]
    fn a_cut_holds_only_the_thing_it_names() {
        let mut both = triangle([0.0, -40.0]);
        let other = triangle([0.0, 40.0]);
        both.positions.extend(other.positions);
        both.normals.extend(other.normals);
        both.uvs.extend(other.uvs);
        both.indices.extend([3, 4, 5]);
        let group = Arc::new(Mesh {
            name: "group".to_string(),
            primitives: vec![both],
        });
        let cut = Cut {
            group: "group",
            material: Some("tin"),
            along: [30.0, 60.0],
            high: ANY_HEIGHT,
        };
        let one = cut.of(&group).unwrap();
        assert_eq!(one.primitives[0].positions.len(), 3);
        assert_eq!(one.primitives[0].indices, [0, 1, 2]);
        assert_eq!(one.primitives[0].positions[0], [0.0, 40.0, 5.0]);
        let glass = Cut {
            material: Some("glass"),
            ..cut
        };
        assert!(glass.of(&group).is_none());
    }

    #[test]
    fn the_ground_is_found_under_a_point_and_nowhere_beside_it() {
        let corners = triangle([0.0, 0.0]).positions;
        let corners = [corners[0], corners[1], corners[2]];
        assert_eq!(over(corners, [0.0, 1.5]), Some(6.5));
        assert_eq!(over(corners, [5.0, 5.0]), None);
    }

    #[test]
    fn a_place_has_three_to_five_things_and_none_stands_under_a_weak_roof() {
        let grid = Grid::mine();
        let mut places: BTreeMap<((i32, i32), usize), usize> = BTreeMap::new();
        for left in LEFT {
            let tile = Tile::new(left.tile.0, left.tile.1);
            assert!(grid.is_rock(tile.neighbours()[left.wall]), "{tile:?}");
            assert!(!grid.has_mark(tile, WEAK_ROOF), "{tile:?}");
            *places.entry((left.tile, left.wall)).or_default() += 1;
        }
        for (place, count) in places {
            assert!(
                (FEWEST_AT_A_PLACE..=MOST_AT_A_PLACE).contains(&count),
                "{place:?} {count}"
            );
        }
    }

    #[test]
    fn every_goal_lights_a_wall_where_something_was_left_and_reaches_no_further_than_a_tile() {
        let grid = Grid::mine();
        for goal in &GOALS {
            let tile = Tile::new(goal.tile.0, goal.tile.1);
            let left = LEFT
                .iter()
                .any(|left| (left.tile, left.wall) == (goal.tile, goal.wall));
            assert!(left, "{tile:?}");
            assert!(goal.reach <= TILE, "{tile:?}");
            let [x, y, _] = goal.light(&grid, tile, 1.0).location;
            assert_eq!(super::super::tile_under(&grid, x, y), tile);
        }
    }

    #[test]
    fn every_mesh_made_to_be_left_behind_is_left_somewhere() {
        let named = |name: &str| {
            LEFT.iter()
                .filter_map(|left| left.thing.made())
                .any(|made| name.strip_suffix("_far").unwrap_or(name) == made)
        };
        for name in near::LEFT {
            assert!(named(name), "{name}");
            assert!(near::near().left.contains_key(name), "{name}");
        }
        if laid::kit().is_some() {
            let placed = assets().belongings.placed.values().flatten();
            assert_eq!(placed.count(), LEFT.len());
        }
    }

    #[test]
    fn nothing_left_behind_stands_where_the_player_can() {
        let grid = Grid::mine();
        for left in assets().belongings.placed.values().flatten() {
            let mesh = &left.levels[0];
            for p in mesh.primitives.iter().flat_map(|part| &part.positions) {
                let from = [left.at[0], left.at[1]];
                let at = offset(from, left.yaw, p[0].into(), p[1].into());
                let high = left.at[2] + f64::from(p[2]);
                let low = high > FLAT_CM && high < OVER_THE_EYE_CM;
                let [x, y] = at.map(|v| Fx::from_int(v.round() as i32));
                assert!(
                    !low || !movement::free(&grid, x, y),
                    "{} at {at:?} {high}",
                    mesh.name
                );
            }
        }
    }
}
