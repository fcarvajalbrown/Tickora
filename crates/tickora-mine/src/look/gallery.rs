use std::sync::Arc;

use tickora_render::mesh::{NormalMap, vertex_tangents};
use tickora_render::{Image, Material, Mesh, MeshInstance, PointLight, Rotator};

use super::hung::{self, Hung};
use super::{
    Frame, MAX_LIT_LAMPS, assets, centre, hash, laid, load_texture, material, quarter, straight,
    tunnel_yaw,
};
use crate::grid::{Grid, LIFT, RUBBLE, Tile, WEAK_ROOF};
use crate::shared;

pub const ROOF_CM: f64 = 220.0;
pub const HIGH_ROOF_CM: f64 = 250.0;
pub const VAULT_CROWN_CM: f64 = 235.0;
const VAULT_RAIL_CM: f64 = -190.0;
const VAULT_BULB_DROP_CM: f64 = 31.0;
pub(super) const FRAME_SPACING_CM: f64 = 100.0;
const NEAR_CM: f64 = 800.0;
const HALF_TILE_CM: f64 = 150.0;
const WALL_TEXTURE_STEP: f32 = 0.37;
const BEHIND_A_WALL: Back = Back {
    axis: 0,
    level_cm: -50.0,
};
const ABOVE_A_ROOF: Back = Back {
    axis: 2,
    level_cm: 40.0,
};
const UNDER_A_FLOOR: Back = Back {
    axis: 2,
    level_cm: -20.0,
};
const STAIR_SLOPE: f32 = 5.0 / 9.0;

const HAULAGE: [(i32, i32); 40] = [
    (20, 3),
    (19, 3),
    (18, 3),
    (17, 3),
    (17, 4),
    (17, 5),
    (17, 6),
    (17, 7),
    (16, 7),
    (15, 7),
    (14, 7),
    (13, 7),
    (12, 7),
    (11, 7),
    (10, 7),
    (9, 7),
    (8, 7),
    (8, 8),
    (8, 9),
    (8, 10),
    (7, 10),
    (6, 10),
    (5, 10),
    (5, 11),
    (5, 12),
    (4, 12),
    (3, 12),
    (3, 13),
    (3, 14),
    (3, 15),
    (3, 16),
    (3, 17),
    (3, 18),
    (3, 19),
    (3, 20),
    (3, 21),
    (3, 22),
    (3, 23),
    (2, 23),
    (1, 23),
];

pub(super) struct Detail {
    pub(super) walls: [Arc<Mesh>; 5],
    pub(super) roofs: [Arc<Mesh>; 3],
    pub(super) sagging_roof: Arc<Mesh>,
    pub(super) floors: [Arc<Mesh>; 2],
    pub(super) banks: [Arc<Mesh>; 2],
    pub(super) frames: [Arc<Mesh>; 3],
}

pub(super) struct Gallery {
    pub(super) near: Detail,
    pub(super) far: Detail,
    pub(super) roof_step: Arc<Mesh>,
    pub(super) rail: Arc<Mesh>,
    pub(super) rail_swerve: Arc<Mesh>,
    pub(super) rail_curve: Arc<Mesh>,
    pub(super) lamp: Arc<Mesh>,
    pub(super) lamp_bulb: Arc<Mesh>,
    pub(super) hung: Hung,
    pub(super) vault_shell: Arc<Mesh>,
    pub(super) vault_floor: Arc<Mesh>,
    pub(super) vault_fittings: Arc<Mesh>,
    pub(super) vault_end: Arc<Mesh>,
    pub(super) vault_mouth: [Arc<Mesh>; 2],
    pub(super) vault_lintel: Arc<Mesh>,
}

macro_rules! png {
    ($folder:literal, $name:literal) => {
        include_bytes!(concat!(
            "../../../../assets/gen/mine/",
            $folder,
            "/",
            $name,
            ".png"
        ))
    };
}

macro_rules! mesh_file {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../../assets/gen/mine/meshes/",
            $name,
            ".glb"
        ))
    };
}

macro_rules! normal {
    ($name:literal) => {
        shared::png($name, png!("normals", $name))
    };
}

macro_rules! texture {
    ($name:literal) => {
        (
            $name.to_string(),
            load_texture($name, png!("textures", $name)),
        )
    };
}

pub(super) struct Normals {
    rock: Arc<Image>,
    gravel: Arc<Image>,
    timber: Arc<Image>,
    rust: Arc<Image>,
    slate: Arc<Image>,
    tread: Arc<Image>,
    brick: Arc<Image>,
    paint: Arc<Image>,
}

impl Normals {
    pub(super) fn load() -> Normals {
        Normals {
            rock: normal!("rock"),
            gravel: normal!("gravel"),
            timber: normal!("timber"),
            rust: normal!("rust"),
            slate: normal!("slate"),
            tread: normal!("tread"),
            brick: normal!("brick"),
            paint: normal!("paint"),
        }
    }

    pub(super) fn dress(&self, mesh: &mut Mesh) {
        for primitive in &mut mesh.primitives {
            if primitive.normal_map.is_some() {
                shared::normal_map(primitive);
                continue;
            }
            primitive.normal_map = self.of(&primitive.material).map(|image| NormalMap {
                image: image.clone(),
                scale: 1.0,
                tangents: vertex_tangents(
                    &primitive.positions,
                    &primitive.normals,
                    &primitive.uvs,
                    &primitive.indices,
                ),
            });
        }
    }

    fn of(&self, material: &str) -> Option<&Arc<Image>> {
        match material {
            "rock" | "coal" | "culm" | "pale" | "olive" | "ochre" => Some(&self.rock),
            "gravel" | "wet" | "water" => Some(&self.gravel),
            "timber" => Some(&self.timber),
            "rust" | "iron" => Some(&self.rust),
            "slate" => Some(&self.slate),
            "tread" => Some(&self.tread),
            "brick" => Some(&self.brick),
            "yellow" => Some(&self.paint),
            _ => None,
        }
    }

    pub(super) fn mesh(&self, name: &str, bytes: &[u8]) -> Arc<Mesh> {
        self.slid(name, bytes, 0.0)
    }

    fn slid(&self, name: &str, bytes: &[u8], texture_offset: f32) -> Arc<Mesh> {
        let mut mesh =
            Mesh::from_glb(name, bytes).unwrap_or_else(|e| panic!("embedded {name}.glb: {e}"));
        for primitive in &mut mesh.primitives {
            if primitive.material == "beam" {
                primitive.material = "timber".to_string();
                primitive.uvs.iter_mut().for_each(|uv| uv.swap(0, 1));
            }
            primitive
                .uvs
                .iter_mut()
                .for_each(|uv| uv[0] += texture_offset);
        }
        self.dress(&mut mesh);
        Arc::new(mesh)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Back {
    pub(super) axis: usize,
    pub(super) level_cm: f32,
}

impl Back {
    fn holds(self, corner: [f32; 3]) -> bool {
        (corner[self.axis] - self.level_cm).abs() < 0.1
    }
}

pub(super) fn faced(mesh: &Mesh, back: Back) -> Arc<Mesh> {
    let mut mesh = mesh.clone();
    for primitive in &mut mesh.primitives {
        let positions = &primitive.positions;
        let hidden = |corner: &u32| back.holds(positions[*corner as usize]);
        primitive.indices = primitive
            .indices
            .chunks_exact(3)
            .filter(|corners| !corners.iter().any(hidden))
            .flatten()
            .copied()
            .collect();
    }
    Arc::new(mesh)
}

impl Detail {
    fn without_backs(self) -> Detail {
        Detail {
            walls: self.walls.map(|mesh| faced(&mesh, BEHIND_A_WALL)),
            roofs: self.roofs.map(|mesh| faced(&mesh, ABOVE_A_ROOF)),
            sagging_roof: faced(&self.sagging_roof, ABOVE_A_ROOF),
            floors: self.floors.map(|mesh| faced(&mesh, UNDER_A_FLOOR)),
            ..self
        }
    }

    pub(super) fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        self.walls
            .iter()
            .chain(&self.roofs)
            .chain([&self.sagging_roof])
            .chain(&self.floors)
            .chain(&self.banks)
            .chain(&self.frames)
    }
}

impl Gallery {
    pub(super) fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        self.near.meshes().chain(self.far.meshes()).chain([
            &self.roof_step,
            &self.rail,
            &self.rail_swerve,
            &self.rail_curve,
            &self.lamp,
            &self.lamp_bulb,
            &self.hung.shade,
            &self.hung.lining,
            &self.hung.bulb,
            &self.vault_shell,
            &self.vault_floor,
            &self.vault_fittings,
            &self.vault_end,
            &self.vault_mouth[0],
            &self.vault_mouth[1],
            &self.vault_lintel,
        ])
    }
}

pub(super) fn load(normals: &Normals) -> Gallery {
    let shell = normals.mesh("vault_shell", mesh_file!("vault_shell"));
    let fittings = normals.mesh("vault_fittings", mesh_file!("vault_fittings"));
    macro_rules! piece {
        ($name:literal) => {
            normals.mesh($name, mesh_file!($name))
        };
        ($name:literal, $texture_offset:expr) => {
            normals.slid($name, mesh_file!($name), $texture_offset)
        };
    }
    let lamp = piece!("gallery_lamp");
    let lamp_bulb = piece!("gallery_lamp_bulb");
    Gallery {
        near: Detail {
            walls: [
                piece!("gallery_wall_a", 0.0 * WALL_TEXTURE_STEP),
                piece!("gallery_wall_b", 1.0 * WALL_TEXTURE_STEP),
                piece!("gallery_wall_c", 2.0 * WALL_TEXTURE_STEP),
                piece!("gallery_wall_d", 3.0 * WALL_TEXTURE_STEP),
                piece!("gallery_wall_e", 4.0 * WALL_TEXTURE_STEP),
            ],
            roofs: [
                piece!("gallery_roof_a"),
                piece!("gallery_roof_b"),
                piece!("gallery_roof_c"),
            ],
            sagging_roof: piece!("gallery_roof_sag"),
            floors: [piece!("gallery_floor_a"), piece!("gallery_floor_b")],
            banks: [piece!("gallery_bank_a"), piece!("gallery_bank_b")],
            frames: [
                piece!("gallery_frame_a"),
                piece!("gallery_frame_b"),
                piece!("gallery_frame_c"),
            ],
        }
        .without_backs(),
        far: Detail {
            walls: [
                piece!("gallery_wall_a_far", 0.0 * WALL_TEXTURE_STEP),
                piece!("gallery_wall_b_far", 1.0 * WALL_TEXTURE_STEP),
                piece!("gallery_wall_c_far", 2.0 * WALL_TEXTURE_STEP),
                piece!("gallery_wall_d_far", 3.0 * WALL_TEXTURE_STEP),
                piece!("gallery_wall_e_far", 4.0 * WALL_TEXTURE_STEP),
            ],
            roofs: [
                piece!("gallery_roof_a_far"),
                piece!("gallery_roof_b_far"),
                piece!("gallery_roof_c_far"),
            ],
            sagging_roof: piece!("gallery_roof_sag_far"),
            floors: [piece!("gallery_floor_a_far"), piece!("gallery_floor_b_far")],
            banks: [piece!("gallery_bank_a_far"), piece!("gallery_bank_b_far")],
            frames: [
                piece!("gallery_frame_a_far"),
                piece!("gallery_frame_b_far"),
                piece!("gallery_frame_c_far"),
            ],
        }
        .without_backs(),
        roof_step: piece!("gallery_step"),
        rail: piece!("gallery_rail"),
        rail_swerve: piece!("gallery_rail_swerve"),
        rail_curve: piece!("gallery_rail_curve"),
        hung: hung::round(&lamp, &lamp_bulb, normals),
        lamp,
        lamp_bulb,
        vault_mouth: [
            sloped(&shell, |_| true),
            sloped(&fittings, |material| material == "iron"),
        ],
        vault_shell: shell,
        vault_floor: piece!("vault_floor"),
        vault_fittings: fittings,
        vault_end: piece!("vault_end"),
        vault_lintel: piece!("vault_lintel"),
    }
}

fn sloped(mesh: &Mesh, kept: impl Fn(&str) -> bool) -> Arc<Mesh> {
    let mut mesh = mesh.clone();
    mesh.name.push_str("_mouth");
    mesh.primitives.retain(|part| kept(&part.material));
    for primitive in &mut mesh.primitives {
        for p in &mut primitive.positions {
            p[2] += (HALF_TILE_CM as f32 - p[0]) * STAIR_SLOPE;
        }
        for n in &mut primitive.normals {
            n[0] += STAIR_SLOPE * n[2];
            let length = n[0].hypot(n[1]).hypot(n[2]);
            *n = n.map(|v| v / length);
        }
        if let Some(map) = &mut primitive.normal_map {
            map.tangents = vertex_tangents(
                &primitive.positions,
                &primitive.normals,
                &primitive.uvs,
                &primitive.indices,
            );
        }
    }
    Arc::new(mesh)
}

pub(super) fn textures() -> [(String, Arc<Image>); 11] {
    [
        (
            "culm".to_string(),
            load_texture("coal", png!("textures", "coal")),
        ),
        texture!("steel"),
        texture!("brick"),
        texture!("coal"),
        texture!("gravel"),
        texture!("ochre"),
        texture!("olive"),
        texture!("pale"),
        texture!("rock"),
        texture!("slate"),
        texture!("timber"),
    ]
}

pub(super) fn materials() -> [(String, Material); 11] {
    [
        material("culm", 0.02, 0.4),
        material("steel", 0.2, 0.55),
        material("brick", 0.03, 0.4),
        material("coal", 0.2, 0.62),
        material("gravel", 0.015, 0.35),
        material("ochre", 0.02, 0.35),
        material("olive", 0.04, 0.4),
        material("pale", 0.04, 0.4),
        material("rock", 0.05, 0.45),
        material("slate", 0.08, 0.45),
        material("timber", 0.01, 0.3),
    ]
}

pub fn roof_cm(grid: &Grid, tile: Tile) -> f64 {
    if grid.has_mark(tile, LIFT) {
        HIGH_ROOF_CM
    } else {
        ROOF_CM
    }
}

pub(crate) fn sags(grid: &Grid, tile: Tile) -> bool {
    straight(grid, tile) && grid.cell(tile) != b'o' && (hash(tile, 0) >> 11).is_multiple_of(4)
}

pub(super) fn pick<T>(choices: &[T], value: u64) -> &T {
    &choices[(value % choices.len() as u64) as usize]
}

pub(super) fn offset(from: [f64; 2], yaw: f64, along: f64, across: f64) -> [f64; 2] {
    let (sin, cos) = yaw.to_radians().sin_cos();
    [
        from[0] + along * cos - across * sin,
        from[1] + along * sin + across * cos,
    ]
}

fn side_towards(from: Tile, to: (i32, i32)) -> Option<f64> {
    from.neighbours()
        .iter()
        .position(|next| (next.row, next.column) == to)
        .map(|side| side as f64 * 90.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Rail {
    Straight(f64),
    Swerve(f64),
    Curve(f64),
}

impl Rail {
    pub(super) fn yaw(self) -> f64 {
        match self {
            Rail::Straight(yaw) | Rail::Swerve(yaw) | Rail::Curve(yaw) => yaw,
        }
    }
}

pub(super) fn rail_on(tile: Tile) -> Option<Rail> {
    let index = HAULAGE
        .iter()
        .position(|&at| at == (tile.row, tile.column))?;
    let back = index
        .checked_sub(1)
        .and_then(|before| side_towards(tile, HAULAGE[before]));
    let ahead = HAULAGE
        .get(index + 1)
        .and_then(|&after| side_towards(tile, after))?;
    Some(match back {
        None => Rail::Swerve(ahead),
        Some(back) => match (back - ahead).rem_euclid(360.0) {
            90.0 => Rail::Curve((ahead - 90.0).rem_euclid(360.0)),
            270.0 => Rail::Curve((back - 90.0).rem_euclid(360.0)),
            _ => Rail::Straight(ahead),
        },
    })
}

pub(super) fn timber_set(tile: Tile, step: i32) -> (usize, f64) {
    let chance = hash(tile, 20 + (step + 1) as u64);
    let turned = if chance & 4 == 0 { 0.0 } else { 180.0 };
    (((chance >> 3) % 3) as usize, turned)
}

impl Frame<'_> {
    pub(super) fn tunnel(&mut self, tile: Tile) {
        if self.grid().on_surface(tile) {
            return;
        }
        let gallery = &self.assets.gallery;
        let at @ [x, y] = centre(self.grid(), tile);
        let noise = hash(tile, 0);
        let along = tunnel_yaw(self.grid(), tile);
        let roof = roof_cm(self.grid(), tile);
        let distance = (x - self.eye.location[0]).hypot(y - self.eye.location[1]);
        let detail = if distance < NEAR_CM {
            &gallery.near
        } else {
            &gallery.far
        };
        let lamp = self.grid().cell(tile) == b'o';
        let straight = straight(self.grid(), tile);
        let flip = if noise & 2 == 0 { 0.0 } else { 180.0 };
        let spin = along.map_or_else(|| quarter(noise >> 3), |yaw| yaw + flip);
        let kit = laid::kit().and_then(|kit| Some((kit, kit.pieces(tile)?)));
        if let Some((kit, pieces)) = kit {
            let level = kit.level(distance);
            for piece in pieces {
                let side = piece.wall_on;
                if side.is_some_and(|side| self.assets.dressing.alcove(tile, side).is_some()) {
                    continue;
                }
                let [ahead, right, up] = piece.at;
                let at = [x + ahead, y + right, up];
                let casting = piece.casts.then(|| piece.mesh(kit.far()));
                let seen = self.instances.len();
                self.place_with_shadow(piece.mesh(level), casting, at, piece.yaw);
                self.instances[seen].marks = piece.marks(level).cloned();
            }
        } else {
            self.place(pick(&detail.floors, noise >> 5), [x, y, 0.0], spin);
            let ceiling = if sags(self.grid(), tile) {
                &detail.sagging_roof
            } else {
                pick(&detail.roofs, noise >> 7)
            };
            self.place(ceiling, [x, y, roof], spin);
        }
        for (side, neighbour) in tile.neighbours().into_iter().enumerate() {
            let [nx, ny] = centre(self.grid(), neighbour);
            let edge = [(x + nx) / 2.0, (y + ny) / 2.0];
            let inward = (y - ny).atan2(x - nx).to_degrees();
            if !self.grid().is_rock(neighbour) {
                if kit.is_none() && roof > roof_cm(self.grid(), neighbour) {
                    self.place(&gallery.roof_step, [edge[0], edge[1], ROOF_CM], inward);
                }
                continue;
            }
            if let Some(alcove) = self.assets.dressing.alcove(tile, side) {
                let stand_in =
                    kit.and_then(|(kit, _)| kit.alcove(&alcove.name, kit.level(distance)));
                let alcove = stand_in.unwrap_or(alcove);
                self.place(alcove, [edge[0], edge[1], 0.0], inward);
                continue;
            }
            if kit.is_some() {
                continue;
            }
            let order = (tile.row + 3 * tile.column) as u64 + 2 * side as u64;
            self.place(pick(&detail.walls, order), [edge[0], edge[1], 0.0], inward);
            if !self.grid().has_mark(tile, LIFT) {
                let bank = pick(&detail.banks, hash(tile, 1 + side as u64));
                self.place(bank, [edge[0], edge[1], 0.0], inward);
            }
        }
        if let Some(rail) = rail_on(tile) {
            let yaw = rail.yaw();
            let sunk = kit.and_then(|(kit, _)| kit.rail(rail, noise >> 9, kit.level(distance)));
            match sunk {
                Some((seen, casting, turned)) => {
                    self.place_with_shadow(seen, Some(casting), [x, y, 0.0], yaw + turned);
                }
                None => {
                    let lying = match rail {
                        Rail::Straight(_) => &gallery.rail,
                        Rail::Swerve(_) => &gallery.rail_swerve,
                        Rail::Curve(_) => &gallery.rail_curve,
                    };
                    self.place(lying, [x, y, 0.0], yaw);
                }
            }
        }
        let Some(yaw) = along.filter(|_| straight && kit.is_none()) else {
            return;
        };
        let broken = self.grid().has_mark(tile, WEAK_ROOF) || self.grid().has_mark(tile, RUBBLE);
        for step in [-1i32, 0, 1] {
            if (lamp || broken) && step == 0 {
                continue;
            }
            let [fx, fy] = offset(at, yaw, f64::from(step) * FRAME_SPACING_CM, 0.0);
            let (frame, turned) = timber_set(tile, step);
            self.place(&detail.frames[frame], [fx, fy, 0.0], yaw + turned);
        }
    }
}

pub struct Vault {
    pub instances: Vec<MeshInstance>,
    pub lights: Vec<PointLight>,
}

fn instance(mesh: &Arc<Mesh>, at: [f64; 3], yaw: f64) -> MeshInstance {
    let mut instance = MeshInstance::new(mesh.clone(), at);
    instance.rotation = Rotator::new(0.0, yaw, 0.0);
    instance
}

pub fn vault(mouth: [f64; 2], run: &[[f64; 2]], yaw: f64, power: f32, lamps_lit: usize) -> Vault {
    let gallery = &assets().gallery;
    let mut vault = Vault {
        instances: Vec::new(),
        lights: Vec::new(),
    };
    let (Some(&first), Some(&last)) = (run.first(), run.last()) else {
        return vault;
    };
    for mesh in gallery.vault_mouth.iter().chain([&gallery.vault_lintel]) {
        let at = [mouth[0], mouth[1], 0.0];
        vault.instances.push(instance(mesh, at, yaw));
    }
    for &[x, y] in run {
        for mesh in [
            &gallery.vault_shell,
            &gallery.vault_floor,
            &gallery.vault_fittings,
        ] {
            vault.instances.push(instance(mesh, [x, y, 0.0], yaw));
        }
        let [rx, ry] = offset([x, y], yaw, 0.0, VAULT_RAIL_CM);
        vault
            .instances
            .push(instance(&gallery.rail, [rx, ry, 0.0], yaw));
    }
    let [x, y] = offset(last, yaw, HALF_TILE_CM, 0.0);
    vault
        .instances
        .push(instance(&gallery.vault_end, [x, y, 0.0], yaw));
    let bulbs = if run.len() > 1 {
        vec![first, last]
    } else {
        vec![first]
    };
    let mut free = MAX_LIT_LAMPS.saturating_sub(lamps_lit);
    for [x, y] in bulbs {
        let top = [x, y, VAULT_CROWN_CM];
        vault.instances.push(instance(&gallery.lamp, top, 0.0));
        let lit = power > 0.0 && free > 0;
        let mut bulb = instance(&gallery.lamp_bulb, top, 0.0);
        bulb.color = Some(if lit {
            [30.0 * power, 20.0 * power, 9.0 * power, 1.0]
        } else {
            [0.25, 0.25, 0.25, 1.0]
        });
        vault.instances.push(bulb);
        if !lit {
            continue;
        }
        free -= 1;
        vault.lights.push(PointLight {
            location: [x, y, VAULT_CROWN_CM - VAULT_BULB_DROP_CM],
            color: [1.0, 0.72, 0.4],
            intensity: 2.0 * power,
            attenuation_radius: 560.0,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: true,
            affected_by_ssao: true,
            kept_in: None,
        });
    }
    vault
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Start;
    use std::collections::BTreeSet;
    use tickora_core::fx::Fx;

    fn points(mesh: &Mesh) -> impl Iterator<Item = [f32; 3]> + '_ {
        mesh.primitives
            .iter()
            .flat_map(|primitive| primitive.positions.iter().copied())
    }

    #[test]
    fn the_haulage_way_runs_over_open_floor_from_the_vault_to_the_lift() {
        let grid = Grid::mine();
        let tiles: Vec<Tile> = HAULAGE.iter().map(|&(r, c)| Tile::new(r, c)).collect();
        assert_eq!(tiles[0], grid.start_tile(Start::Underground));
        assert!(tiles[0].neighbours().contains(&grid.way_down().unwrap()));
        assert_eq!(grid.cell(tiles[tiles.len() - 1]), b'L');
        for pair in tiles.windows(2) {
            assert!(pair[0].neighbours().contains(&pair[1]), "{pair:?}");
            let open = !grid.blocks_walking(pair[1]) || grid.has_mark(pair[1], LIFT);
            assert!(open, "{pair:?}");
        }
        let distinct: BTreeSet<Tile> = tiles.iter().copied().collect();
        assert_eq!(distinct.len(), tiles.len());
    }

    #[test]
    fn a_turning_rail_joins_the_two_sides_the_way_takes() {
        for (index, &(row, column)) in HAULAGE.iter().enumerate() {
            let tile = Tile::new(row, column);
            let Some(Rail::Curve(yaw)) = rail_on(tile) else {
                continue;
            };
            let sides: BTreeSet<u32> = [HAULAGE[index - 1], HAULAGE[index + 1]]
                .into_iter()
                .filter_map(|next| side_towards(tile, next))
                .map(|side| side as u32)
                .collect();
            let ends: BTreeSet<u32> = [(yaw + 180.0) % 360.0, (yaw + 90.0) % 360.0]
                .map(|side| side as u32)
                .into();
            assert_eq!(sides, ends, "{tile:?}");
        }
    }

    #[test]
    fn the_curved_rail_mesh_leaves_by_the_back_and_right_edges() {
        let curve = &assets().gallery.rail_curve;
        assert!(points(curve).any(|p| p[0] < -149.0));
        assert!(points(curve).any(|p| p[1] > 149.0));
        assert!(points(curve).all(|p| p[0] < 100.0 && p[1] > -100.0));
    }

    #[test]
    fn walls_stay_behind_the_player_and_meet_on_one_edge_profile() {
        let gallery = &assets().gallery;
        let edge = |mesh: &Mesh| -> BTreeSet<[i32; 3]> {
            points(mesh)
                .filter(|p| p[0] >= -0.5 && (p[1].abs() - 150.0).abs() < 0.1)
                .map(|p| p.map(|v| v.round() as i32))
                .collect()
        };
        for walls in [&gallery.near.walls, &gallery.far.walls] {
            let first = edge(&walls[0]);
            assert!(!first.is_empty());
            for wall in walls {
                assert_eq!(edge(wall), first, "{}", wall.name);
                let deepest = points(wall).map(|p| p[0]).fold(f32::MIN, f32::max);
                assert!(deepest <= 10.1, "{} reaches {deepest}", wall.name);
            }
        }
    }

    #[test]
    fn walls_roofs_and_floors_have_no_faces_inside_the_rock() {
        let gallery = &assets().gallery;
        for detail in [&gallery.near, &gallery.far] {
            let backs = detail
                .walls
                .iter()
                .map(|mesh| (mesh, BEHIND_A_WALL))
                .chain(detail.roofs.iter().map(|mesh| (mesh, ABOVE_A_ROOF)))
                .chain(detail.floors.iter().map(|mesh| (mesh, UNDER_A_FLOOR)));
            for (mesh, back) in backs {
                assert!(points(mesh).any(|p| back.holds(p)));
                for part in &mesh.primitives {
                    for &corner in &part.indices {
                        assert!(!back.holds(part.positions[corner as usize]));
                    }
                }
            }
        }
    }

    #[test]
    fn frames_and_the_roof_stay_above_the_walking_eye() {
        let gallery = &assets().gallery;
        for frame in gallery.near.frames.iter().chain(&gallery.far.frames) {
            for p in points(frame) {
                assert!(p[1].abs() > 115.0 || p[2] > 192.9, "{} {p:?}", frame.name);
            }
        }
        let roof = ROOF_CM as f32;
        for p in points(&gallery.near.sagging_roof) {
            assert!(roof + p[2] > 194.9, "{p:?}");
            assert!(p[1].abs() > 80.0 || roof + p[2] > 208.0, "{p:?}");
        }
        for p in points(&gallery.lamp).chain(points(&gallery.lamp_bulb)) {
            assert!(roof + p[2] >= 195.0, "{p:?}");
        }
    }

    #[test]
    fn the_vault_clears_the_player_and_lights_two_bulbs_within_the_lamp_limit() {
        let gallery = &assets().gallery;
        for p in points(&gallery.vault_shell) {
            let inside = p[1] > -150.0 && p[1] < 115.0;
            assert!(!inside || p[2] > 180.0 || p[2] < 0.0, "{p:?}");
        }
        let run = [[0.0, 0.0], [300.0, 0.0], [600.0, 0.0]];
        let built = |power, lit| vault([-300.0, 0.0], &run, 0.0, power, lit);
        assert_eq!(built(1.0, 0).lights.len(), 2);
        assert_eq!(built(1.0, MAX_LIT_LAMPS - 1).lights.len(), 1);
        assert_eq!(built(1.0, MAX_LIT_LAMPS).lights.len(), 0);
        assert_eq!(built(0.0, 0).lights.len(), 0);
        assert_eq!(built(1.0, 0).instances.len(), 3 + 3 * 4 + 1 + 4);
        let none = vault([-300.0, 0.0], &[], 0.0, 1.0, 0);
        assert!(none.instances.is_empty());
    }

    #[test]
    fn the_vault_mouth_climbs_with_the_stair_and_meets_the_level_vault() {
        let gallery = &assets().gallery;
        let edge = |mesh: &Mesh, x: f32, drop: f32| -> BTreeSet<[i32; 2]> {
            points(mesh)
                .filter(|p| (p[0] - x).abs() < 0.1)
                .map(|p| [p[1].round() as i32, (p[2] - drop).round() as i32])
                .collect()
        };
        let mouth = &gallery.vault_mouth[0];
        let level = edge(&gallery.vault_shell, -150.0, 0.0);
        assert!(!level.is_empty());
        assert_eq!(edge(mouth, 150.0, 0.0), level);
        assert_eq!(edge(mouth, -150.0, 500.0 / 3.0), level);
        let grid = Grid::mine();
        let arch = grid.centre(Tile::new(23, 3));
        for p in points(mouth).filter(|p| p[2] > 0.0 && p[1] > -150.0 && p[1] < 115.0) {
            let along = Fx::from_int((p[0] as i32).clamp(-150, 149));
            let floor = grid.floor_height(arch.x + along, arch.y).to_f64() as f32;
            assert!(p[2] - floor > 175.0 || p[2] < floor, "{p:?}");
        }
    }

    #[test]
    fn brick_fills_the_gap_between_the_painted_front_and_the_vault() {
        const FRONT_CROWN_CM: f32 = 436.7;
        let gallery = &assets().gallery;
        let front = |mesh: &Mesh| -> Vec<[f32; 3]> {
            points(mesh)
                .filter(|p| (p[0] + 150.0).abs() < 0.5 && (p[1] + 42.5).abs() < 50.0)
                .collect()
        };
        let lowest = |mesh: &Mesh| front(mesh).iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        let shell = front(&gallery.vault_mouth[0]);
        let shell_top = shell.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
        assert!(lowest(&gallery.vault_lintel) < shell_top);
        let top = points(&gallery.vault_lintel)
            .map(|p| p[2])
            .fold(f32::MIN, f32::max);
        assert!(top > FRONT_CROWN_CM + 20.0, "{top}");
    }

    #[test]
    fn the_last_vault_ring_follows_the_vault_and_hangs_below_the_gallery_roof() {
        let gallery = &assets().gallery;
        let whole = |p: [f32; 3]| [p[1].round() as i32, p[2].round() as i32];
        let ring: BTreeSet<[i32; 2]> = points(&gallery.vault_end).map(whole).collect();
        let mut shared = 0;
        for p in points(&gallery.vault_shell) {
            let inner = p[1] > -150.0 && p[1] < 146.0 && p[2] > 0.0 && p[2] < 217.0;
            if inner {
                assert!(ring.contains(&whole(p)), "{p:?}");
                shared += 1;
            }
        }
        assert!(shared > 0);
        let lintel = points(&gallery.vault_end)
            .filter(|p| p[1].abs() < 57.0)
            .map(|p| p[2])
            .fold(f32::MAX, f32::min);
        assert!(lintel > 200.0 && f64::from(lintel) < ROOF_CM, "{lintel}");
    }

    #[test]
    fn the_swerving_rail_joins_the_vault_rails_to_the_gallery_rails() {
        let swerve = &assets().gallery.rail_swerve;
        let middle = |x: f32| {
            let across: Vec<f32> = swerve
                .primitives
                .iter()
                .filter(|part| part.material == "steel")
                .flat_map(|part| &part.positions)
                .filter(|p| (p[0] - x).abs() < 0.1)
                .map(|p| p[1])
                .collect();
            let (low, high) = across
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, h), &y| (l.min(y), h.max(y)));
            (low + high) / 2.0
        };
        assert!((middle(-150.0) - VAULT_RAIL_CM as f32).abs() < 0.1);
        assert!(middle(150.0).abs() < 0.1);
    }
}
