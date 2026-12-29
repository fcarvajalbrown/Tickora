use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use tickora_render::{Image, Material, Mesh, MeshInstance, Rotator};

use super::events::KIT_WOOD;
use super::gallery::{Back, FRAME_SPACING_CM, Gallery, Normals, faced, offset, pick, timber_set};
use super::laid::StandIn;
use super::{
    Frame, centre, hash, laid, load_texture, material, near, quarter, straight, tunnel_yaw,
};
use crate::grid::{
    CART_WRECK, CEILING_LAMP, GENERATOR, Grid, LANDED_CAGE, LIFT, Start, Tile, WEAK_ROOF, WET_TILES,
};
use crate::hands::smooth_normals;
use crate::shared;

const DEBRIS_CM: f64 = 900.0;
const TIMBER_CM: f64 = 1_800.0;
const ALWAYS_CM: f64 = f64::INFINITY;
const CAP_MIDDLE_CM: f64 = 207.0;
const KIT_CAP_CM: std::ops::Range<f64> = 188.0..220.0;
const KIT_CAP_SPANS_CM: f64 = 100.0;
const KIT_CAP_HALF_CM: f64 = 45.0;
const KIT_FACE_CM: f64 = 4.0;
const SIGN_CM: [f64; 2] = [12.5, 176.0];
const HUNG_SIGNS: [(i32, i32, f64, Notice); 2] =
    [(7, 7, 0.0, Notice::LiftRight), (7, 10, 0.0, Notice::Danger)];
const HUNG_MIDDLE_CM: f64 = 205.5;
const PLAQUE_CM: [f64; 2] = [60.0, 25.0];
const PLAQUES: usize = 4;
const SACK_CM: [f64; 2] = [90.0, 130.0];
const SACK_TOP_CM: f64 = 192.0;
const CHALK_SUNK_CM: f64 = 0.6;
const CHALK_PROUD_CM: f64 = 0.4;
const CHALK_STEP_CM: f64 = 10.5;
const CHALK_ARROW_CM: f64 = 15.0;
const ROW_GALLERIES_FROM: i32 = 20;
const WRECK_SHIFT_CM: [f64; 2] = [-43.0, -4.0];
const NEAR_THE_VAULT_ROW: i32 = 18;
const WRECK_YAW: f64 = 225.0;

const BEHIND_AN_ALCOVE: Back = Back {
    axis: 0,
    level_cm: -120.0,
};

const NORTH: usize = 0;
const EAST: usize = 1;
const SOUTH: usize = 2;
const WEST: usize = 3;

const ALCOVES: [&str; 2] = ["alcove_a", "alcove_b"];
const COAL_FACE: (i32, i32, usize) = (10, 11, NORTH);
const BARRICADE: (i32, i32, usize) = (17, 13, EAST);
const DRAIN: [(i32, i32, usize, &str); 4] = [
    (11, 10, WEST, "pipe"),
    (12, 10, WEST, "pipe_into"),
    (13, 9, NORTH, "pipe_from"),
    (13, 8, NORTH, "pipe_end"),
];
const SACKING: [(i32, i32, usize); 4] = [(14, 7, WEST), (5, 16, EAST), (9, 2, EAST), (2, 13, WEST)];
const SHOVELS: [(i32, i32, usize); 3] = [(16, 7, EAST), (11, 13, SOUTH), (17, 9, NORTH)];
const SIGNS: [(i32, i32, usize, Notice); 4] = [
    (10, 10, NORTH, Notice::Winches),
    (11, 10, WEST, Notice::Winches),
    (17, 3, NORTH, Notice::LiftRight),
    (8, 14, EAST, Notice::LiftLeft),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Notice {
    Winches,
    LiftRight,
    LiftLeft,
    Danger,
}

macro_rules! meshes {
    ($($name:literal,)*) => {
        [$((
            $name,
            include_bytes!(concat!(
                "../../../../assets/gen/mine/meshes/dress_",
                $name,
                ".glb"
            ))
            .as_slice(),
        ),)*]
    };
}

const MESHES: [(&str, &[u8]); 44] = meshes![
    "alcove_a",
    "alcove_b",
    "barricade",
    "brace_a",
    "brace_b",
    "brace_c",
    "cable_inside",
    "cable_lamp",
    "cable_outside",
    "cable_over",
    "cable_source",
    "cable_wall",
    "chalk_0",
    "chalk_1",
    "chalk_2",
    "chalk_3",
    "chalk_4",
    "chalk_5",
    "chalk_6",
    "chalk_7",
    "chalk_8",
    "chalk_9",
    "chalk_ahead",
    "chalk_left",
    "chalk_right",
    "coal_face",
    "logs",
    "pipe",
    "pipe_end",
    "pipe_from",
    "pipe_into",
    "pipe_stub",
    "planks_a",
    "planks_b",
    "planks_c",
    "plaque",
    "puddle_a",
    "puddle_b",
    "rubble_a",
    "rubble_b",
    "rubble_c",
    "sacking_a",
    "sacking_b",
    "shovel",
];

const SOILED_PIECES: [&str; 3] = ["brace_", "planks_", "pipe_stub"];
const SOILED: [f32; 4] = [0.3, 0.31, 0.35, 1.0];
const BOARDS: [&str; 2] = ["dress_brace_", "dress_planks_"];
const BOARDS_TONE: [f32; 4] = [0.41, 0.39, 0.38, 1.0];
const BRACE: &str = "brace_";
const WRECK: &str = "cart_wreck";
const LOGS: &str = "logs";
const CABLE: &str = "cable_";

struct Piece {
    mesh: Arc<Mesh>,
    location: [f64; 3],
    yaw: f64,
    side: Option<usize>,
    drawn_within: f64,
    shades: bool,
    soiled: bool,
    brace: bool,
    cable: bool,
}

pub(super) struct Dressing {
    kit: Kit,
    pieces: BTreeMap<Tile, Vec<Piece>>,
    alcoves: BTreeMap<(Tile, usize), Arc<Mesh>>,
}

struct Kit {
    meshes: BTreeMap<&'static str, Arc<Mesh>>,
    plaques: [Arc<Mesh>; PLAQUES],
    in_kit_wood: BTreeMap<String, Arc<Mesh>>,
}

impl Kit {
    fn load(normals: &Normals) -> Kit {
        let mut meshes: BTreeMap<&'static str, Arc<Mesh>> = MESHES
            .into_iter()
            .map(|(name, bytes)| {
                let mesh = normals.mesh(&format!("dress_{name}"), bytes);
                (name, draped(&sawn(&mesh)))
            })
            .collect();
        for name in ALCOVES {
            let closed = &meshes[name];
            meshes.insert(name, faced(closed, BEHIND_AN_ALCOVE));
        }
        meshes.insert(WRECK, near::near().wagon.close.clone());
        meshes.insert(LOGS, near::near().logs.close.clone());
        let plaques = std::array::from_fn(|row| lettered(&meshes["plaque"], row));
        let boards = meshes
            .values()
            .filter(|mesh| BOARDS.iter().any(|start| mesh.name.starts_with(start)))
            .filter(|_| laid::kit().is_some());
        let in_kit_wood = boards
            .map(|mesh| (mesh.name.clone(), of_kit_wood(mesh)))
            .collect();
        Kit {
            meshes,
            plaques,
            in_kit_wood,
        }
    }

    fn mesh(&self, name: &str) -> &Arc<Mesh> {
        &self.meshes[name]
    }
}

fn of_kit_wood(mesh: &Arc<Mesh>) -> Arc<Mesh> {
    let mut mesh = Mesh::clone(mesh);
    for primitive in &mut mesh.primitives {
        primitive.material = KIT_WOOD.to_string();
    }
    Arc::new(mesh)
}

fn sawn(mesh: &Arc<Mesh>) -> Arc<Mesh> {
    let mut mesh = Mesh::clone(mesh);
    for primitive in &mut mesh.primitives {
        if primitive.material == "plank" {
            primitive.material = "cutwood".to_string();
            primitive.uvs.iter_mut().for_each(|uv| uv.swap(0, 1));
        }
    }
    Arc::new(mesh)
}

fn draped(mesh: &Arc<Mesh>) -> Arc<Mesh> {
    let mut mesh = Mesh::clone(mesh);
    for primitive in &mut mesh.primitives {
        if primitive.material == "sacking" {
            smooth_normals(&primitive.positions, &mut primitive.normals);
            for (uv, p) in primitive.uvs.iter_mut().zip(&primitive.positions) {
                *uv = [
                    (f64::from(p[1]) / SACK_CM[0]) as f32,
                    ((SACK_TOP_CM - f64::from(p[2])) / SACK_CM[1]) as f32,
                ];
            }
        }
    }
    Arc::new(mesh)
}

fn lettered(blank: &Mesh, row: usize) -> Arc<Mesh> {
    let mut mesh = blank.clone();
    mesh.name = format!("{}_{row}", blank.name);
    for primitive in &mut mesh.primitives {
        for (uv, p) in primitive.uvs.iter_mut().zip(&primitive.positions) {
            let across = 0.5 - f64::from(p[1]) / PLAQUE_CM[0];
            let down = 0.5 - f64::from(p[2]) / PLAQUE_CM[1];
            *uv = [
                across as f32,
                ((row as f64 + down.clamp(0.01, 0.99)) / PLAQUES as f64) as f32,
            ];
        }
    }
    Arc::new(mesh)
}

impl Dressing {
    pub(super) fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        let kit = &self.kit;
        (kit.meshes.values())
            .chain(&kit.plaques)
            .chain(kit.in_kit_wood.values())
    }

    pub(super) fn alcove(&self, tile: Tile, side: usize) -> Option<&Arc<Mesh>> {
        self.alcoves.get(&(tile, side))
    }
}

pub(super) fn load(normals: &Normals, gallery: &Gallery) -> Dressing {
    let grid = Grid::mine();
    let mut plan = Plan {
        grid: &grid,
        gallery,
        kit: Kit::load(normals),
        pieces: BTreeMap::new(),
        alcoves: BTreeMap::new(),
        hollow: BTreeSet::new(),
        taken: BTreeMap::new(),
    };
    plan.landmarks();
    plan.walls();
    plan.braces();
    plan.cables();
    plan.notices();
    plan.chalk();
    Dressing {
        kit: plan.kit,
        pieces: plan.pieces,
        alcoves: plan.alcoves,
    }
}

pub(super) fn textures() -> [(String, Arc<Image>); 4] {
    let plaques = include_bytes!("../../../../assets/gen/mine/textures/plaque.png");
    let cloth = include_bytes!("../../../../assets/gen/mine/textures/sacking.png");
    let gravel = include_bytes!("../../../../assets/gen/mine/textures/gravel.png");
    [
        ("plaque".to_string(), shared::png("plaques", plaques)),
        ("sacking".to_string(), shared::png("sacking", cloth)),
        ("wet".to_string(), load_texture("gravel", gravel)),
        ("water".to_string(), load_texture("gravel", gravel)),
    ]
}

pub(super) fn materials() -> [(String, Material); 6] {
    [
        material("cable", 0.05, 0.5),
        material("chalk", 0.0, 0.3),
        material("plaque", 0.06, 0.5),
        material("sacking", 0.0, 0.3),
        material("wet", 0.2, 0.62),
        material("water", 0.6, 0.74),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Cover {
    Landmark,
    Alcove,
    Planks,
    Rubble,
    Stub,
    Bare,
}

struct Plan<'a> {
    grid: &'a Grid,
    gallery: &'a Gallery,
    kit: Kit,
    pieces: BTreeMap<Tile, Vec<Piece>>,
    alcoves: BTreeMap<(Tile, usize), Arc<Mesh>>,
    hollow: BTreeSet<Tile>,
    taken: BTreeMap<(Tile, usize), Cover>,
}

fn salted(tile: Tile, side: usize, salt: u64) -> u64 {
    hash(tile, 100 * salt + side as u64)
}

fn heading(from: Tile, to: Tile) -> f64 {
    from.neighbours()
        .iter()
        .position(|next| *next == to)
        .map_or(0.0, |side| side as f64 * 90.0)
}

impl Plan<'_> {
    fn add(&mut self, tile: Tile, name: &str, location: [f64; 3], yaw: f64, drawn_within: f64) {
        let piece = Piece {
            mesh: self.kit.mesh(name).clone(),
            location,
            yaw,
            side: None,
            drawn_within,
            shades: drawn_within > DEBRIS_CM,
            soiled: SOILED_PIECES.iter().any(|start| name.starts_with(start)),
            brace: name.starts_with(BRACE),
            cable: name.starts_with(CABLE),
        };
        self.pieces.entry(tile).or_default().push(piece);
    }

    fn on_wall(&mut self, tile: Tile, side: usize, name: &str, drawn_within: f64) {
        let away = side as f64 * 90.0;
        let [x, y] = offset(centre(self.grid, tile), away, 150.0, 0.0);
        self.add(tile, name, [x, y, 0.0], away + 180.0, drawn_within);
        let placed = self.pieces.get_mut(&tile).and_then(|all| all.last_mut());
        placed.expect("it was just added").side = Some(side);
    }

    fn walled(&self, tile: Tile, side: usize) -> bool {
        self.grid.is_rock(tile.neighbours()[side])
    }

    fn dressed_tiles(&self) -> Vec<Tile> {
        let grid = self.grid;
        grid.tiles()
            .filter(|&tile| {
                !grid.blocks_walking(tile)
                    && !grid.on_surface(tile)
                    && !grid.has_mark(tile, WEAK_ROOF)
                    && !grid.has_mark(tile, LIFT)
            })
            .collect()
    }

    fn landmarks(&mut self) {
        let mut on_walls = vec![
            (COAL_FACE, "coal_face", TIMBER_CM),
            (COAL_FACE, LOGS, TIMBER_CM),
            (BARRICADE, "barricade", ALWAYS_CM),
        ];
        on_walls
            .extend(DRAIN.map(|(row, column, side, name)| ((row, column, side), name, TIMBER_CM)));
        on_walls.extend(SHOVELS.map(|at| (at, "shovel", DEBRIS_CM)));
        for (index, at) in SACKING.into_iter().enumerate() {
            let name = ["sacking_a", "sacking_b"][index % 2];
            on_walls.push((at, name, TIMBER_CM));
        }
        for ((row, column, side), name, drawn_within) in on_walls {
            let tile = Tile::new(row, column);
            self.on_wall(tile, side, name, drawn_within);
            self.taken.insert((tile, side), Cover::Landmark);
        }
        for (index, (row, column)) in WET_TILES.into_iter().enumerate() {
            let tile = Tile::new(row, column);
            let [x, y] = centre(self.grid, tile);
            let yaw = quarter(hash(tile, 71));
            let name = ["puddle_a", "puddle_b"][index % 2];
            self.add(tile, name, [x, y, 0.0], yaw, TIMBER_CM);
        }
        for tile in self.grid.marked(CART_WRECK) {
            let [x, y] = centre(self.grid, tile);
            let at = [x + WRECK_SHIFT_CM[0], y + WRECK_SHIFT_CM[1], 0.0];
            self.add(tile, WRECK, at, WRECK_YAW, ALWAYS_CM);
        }
    }

    fn walls(&mut self) {
        for tile in self.dressed_tiles() {
            let timbered = straight(self.grid, tile);
            for side in 0..4 {
                if !self.walled(tile, side) || self.taken.contains_key(&(tile, side)) {
                    continue;
                }
                let chance = salted(tile, side, 1);
                let mut cover = match chance % 30 {
                    0..5 if timbered && tile.row < NEAR_THE_VAULT_ROW => Cover::Alcove,
                    5..12 if timbered => Cover::Planks,
                    12..17 => Cover::Rubble,
                    17..19 if timbered => Cover::Stub,
                    _ => Cover::Bare,
                };
                let rock = tile.neighbours()[side];
                let repeats = [NORTH, WEST]
                    .map(|back| self.taken.get(&(tile.neighbours()[back], side)).copied())
                    .contains(&Some(cover));
                if repeats || cover == Cover::Alcove && !self.hollow.insert(rock) {
                    cover = Cover::Bare;
                }
                self.taken.insert((tile, side), cover);
                let variant = chance >> 8;
                match cover {
                    Cover::Alcove => {
                        let name = pick(&ALCOVES, variant);
                        let mesh = self.kit.mesh(name).clone();
                        self.alcoves.insert((tile, side), mesh);
                    }
                    Cover::Planks => {
                        let name = pick(&["planks_a", "planks_b", "planks_c"], variant);
                        self.on_wall(tile, side, name, TIMBER_CM);
                    }
                    Cover::Rubble => {
                        let name = pick(&["rubble_a", "rubble_b", "rubble_c"], variant);
                        self.on_wall(tile, side, name, DEBRIS_CM);
                    }
                    Cover::Stub => self.on_wall(tile, side, "pipe_stub", DEBRIS_CM),
                    Cover::Landmark | Cover::Bare => {}
                }
            }
        }
    }

    fn braces(&mut self) {
        for tile in self.dressed_tiles() {
            if !straight(self.grid, tile) {
                continue;
            }
            for side in 0..4 {
                let run = Tile::new(tile.row / 3, tile.column / 3);
                let covered = self.taken.get(&(tile, side)).copied();
                let clear = matches!(covered, Some(Cover::Bare | Cover::Rubble | Cover::Alcove));
                if !clear || salted(run, side, 2) % 10 >= 6 {
                    continue;
                }
                let name = pick(&["brace_a", "brace_b", "brace_c"], salted(tile, side, 3));
                self.on_wall(tile, side, name, TIMBER_CM);
            }
        }
    }

    fn cables(&mut self) {
        let grid = self.grid;
        let (Some(&source), Some(&lift)) =
            (grid.marked(GENERATOR).first(), grid.marked(LIFT).first())
        else {
            return;
        };
        let mut wired = BTreeSet::new();
        for end in [lift, grid.start_tile(Start::Underground)] {
            let Some(way) = source
                .neighbours()
                .into_iter()
                .filter(|next| !grid.blocks_walking(*next))
                .filter_map(|next| whole_path(grid, next, end))
                .min_by_key(Vec::len)
            else {
                continue;
            };
            let route: Vec<Tile> = std::iter::once(source).chain(way).collect();
            for index in 0..route.len() - 1 {
                if wired.insert(route[index]) {
                    let back = index.checked_sub(1).map(|before| route[before]);
                    self.wire(back, route[index], route[index + 1]);
                }
            }
        }
    }

    fn wire(&mut self, back: Option<Tile>, tile: Tile, ahead: Tile) {
        let [x, y] = centre(self.grid, tile);
        let out = heading(tile, ahead);
        let Some(back) = back else {
            self.add(tile, "cable_source", [x, y, 0.0], out, TIMBER_CM);
            return;
        };
        let into = heading(back, tile);
        match (out - into).rem_euclid(360.0) {
            90.0 => self.add(tile, "cable_inside", [x, y, 0.0], into, TIMBER_CM),
            270.0 => self.add(tile, "cable_outside", [x, y, 0.0], into, TIMBER_CM),
            _ => {
                let right = ((into / 90.0) as usize + 1) % 4;
                let name = if self.walled(tile, right) {
                    "cable_wall"
                } else {
                    "cable_over"
                };
                self.on_wall(tile, right, name, TIMBER_CM);
                if self.grid.has_mark(tile, CEILING_LAMP) {
                    self.on_wall(tile, right, "cable_lamp", TIMBER_CM);
                }
            }
        }
    }

    fn cap_towards(&self, tile: Tile, walking: f64, step: i32) -> Option<([f64; 2], f64)> {
        let along = tunnel_yaw(self.grid, tile)?;
        let (frame, turned) = timber_set(tile, step);
        let at = offset(
            centre(self.grid, tile),
            along,
            f64::from(step) * FRAME_SPACING_CM,
            0.0,
        );
        let facing = walking + 180.0;
        let flipped = (facing - along - turned).rem_euclid(360.0) > 90.0;
        let depth = cap_depth(&self.gallery.near.frames[frame], flipped);
        Some((offset(at, facing, depth, 0.0), facing))
    }

    fn notices(&mut self) {
        for (row, column, side, notice) in SIGNS {
            let tile = Tile::new(row, column);
            let away = side as f64 * 90.0;
            let out = 150.0 - SIGN_CM[0];
            let at = offset(centre(self.grid, tile), away, out, 0.0);
            self.hang(tile, notice, at, SIGN_CM[1], away + 180.0);
        }
        for (row, column, walking, notice) in HUNG_SIGNS {
            let tile = Tile::new(row, column);
            if let Some((at, yaw)) = self.cap_towards(tile, walking, -1) {
                let at = offset(at, yaw, 2.0, 0.0);
                self.hang(tile, notice, at, HUNG_MIDDLE_CM, yaw);
            }
        }
    }

    fn hang(&mut self, tile: Tile, notice: Notice, [x, y]: [f64; 2], height: f64, yaw: f64) {
        self.pieces.entry(tile).or_default().push(Piece {
            mesh: self.kit.plaques[notice as usize].clone(),
            location: [x, y, height],
            yaw,
            side: None,
            drawn_within: ALWAYS_CM,
            shades: false,
            soiled: false,
            brace: false,
            cable: false,
        });
    }

    fn chalk(&mut self) {
        let Some(&lift) = self.grid.marked(LIFT).first() else {
            return;
        };
        let safe = ways_to_the_lift(self.grid, |tile| self.grid.has_mark(tile, WEAK_ROOF));
        let mut chalked = BTreeSet::new();
        for tile in self.dressed_tiles() {
            let chance = hash(tile, 72);
            let noticed = HUNG_SIGNS
                .iter()
                .any(|sign| (sign.0, sign.1) == (tile.row, tile.column));
            if noticed || !straight(self.grid, tile) {
                continue;
            }
            let Some(way) = whole_path(&safe, tile, lift) else {
                continue;
            };
            let walking = heading(tile, way[1]);
            let onward = if walking < 135.0 { 1 } else { -1 };
            let behind = tile.neighbours()[(walking / 90.0) as usize ^ 2];
            let after_a_gap = if self.grid.has_mark(tile, CEILING_LAMP) {
                Some(onward)
            } else {
                (!straight(self.grid, behind)).then_some(-onward)
            };
            if chance % 4 >= if after_a_gap.is_some() { 3 } else { 1 } {
                continue;
            }
            if tile.neighbours().iter().any(|next| chalked.contains(next)) {
                continue;
            }
            chalked.insert(tile);
            let step = after_a_gap.unwrap_or(0);
            let cap = match self.kit_cap(tile, walking, step) {
                Some(cap) => cap,
                None => (self.cap_towards(tile, walking, step))
                    .map(|(at, yaw)| (at, yaw, CAP_MIDDLE_CM)),
            };
            let Some((at, yaw, high)) = cap else {
                continue;
            };
            let number = if walking.rem_euclid(180.0) == 0.0 {
                tile.column
            } else {
                ROW_GALLERIES_FROM + tile.row
            };
            let digits = number.to_string();
            let arrow = turn_ahead(self.grid, &way);
            let wide = CHALK_STEP_CM * digits.len() as f64 + CHALK_ARROW_CM;
            let slip = f64::from(((chance >> 9) % 71) as u32) - 35.0;
            let mut across = slip + wide / 2.0;
            for digit in digits.chars() {
                self.chalk_mark(tile, &format!("chalk_{digit}"), at, yaw, [across, high]);
                across -= CHALK_STEP_CM;
            }
            self.chalk_mark(tile, arrow, at, yaw, [across - CHALK_ARROW_CM / 3.0, high]);
        }
    }

    fn chalk_mark(&mut self, tile: Tile, name: &str, at: [f64; 2], yaw: f64, on: [f64; 2]) {
        let sunk = if on[1] == CAP_MIDDLE_CM {
            CHALK_SUNK_CM
        } else {
            -CHALK_PROUD_CM
        };
        let [x, y] = offset(at, yaw, -sunk, on[0]);
        self.add(tile, name, [x, y, on[1]], yaw, DEBRIS_CM);
    }

    fn kit_cap(&self, tile: Tile, walking: f64, step: i32) -> Option<Cap> {
        let pieces = laid::kit()?.pieces(tile)?;
        let along = tunnel_yaw(self.grid, tile)?;
        let wanted = offset([0.0; 2], along, f64::from(step) * FRAME_SPACING_CM, 0.0);
        let away = |piece: &&laid::Piece| {
            let far = (piece.at[0] - wanted[0]).hypot(piece.at[1] - wanted[1]);
            (far * 10.0) as i64
        };
        let sets = pieces.iter().filter(|piece| piece.is_set());
        let facing = walking + 180.0;
        let middle = centre(self.grid, tile);
        let set = sets.min_by_key(away)?;
        let turned = (facing - set.yaw).rem_euclid(360.0);
        let found = cap_face(set.mesh(0), turned > 90.0 && turned < 270.0);
        Some(found.map(|(depth, high)| {
            let at = [middle[0] + set.at[0], middle[1] + set.at[1]];
            (offset(at, facing, depth, 0.0), facing, high)
        }))
    }
}

fn ways_to_the_lift(grid: &Grid, shut: impl Fn(Tile) -> bool) -> tickora_play::Grid {
    let mut open = grid.closed_off(b'#', shut).expect("rock is in the legend");
    for shaft in grid.marked(LIFT) {
        open.set_cell(shaft, LANDED_CAGE)
            .expect("the landed cage is in the legend");
    }
    open
}

fn whole_path(grid: &tickora_play::Grid, from: Tile, to: Tile) -> Option<Vec<Tile>> {
    let mut way = vec![from];
    way.extend(grid.path(from, to)?);
    Some(way)
}

fn turn_ahead(grid: &Grid, way: &[Tile]) -> &'static str {
    let walking = heading(way[0], way[1]);
    for pair in way[1..].windows(2) {
        if straight(grid, pair[0]) {
            continue;
        }
        return match (heading(pair[0], pair[1]) - walking).rem_euclid(360.0) {
            90.0 => "chalk_right",
            270.0 => "chalk_left",
            _ => "chalk_ahead",
        };
    }
    "chalk_ahead"
}

type Cap = Option<([f64; 2], f64, f64)>;

fn cap_face(set: &Mesh, flipped: bool) -> Option<(f64, f64)> {
    let towards = if flipped { -1.0 } else { 1.0 };
    let mut cap: Vec<[f64; 2]> = Vec::new();
    for part in &set.primitives {
        for triangle in part.indices.chunks_exact(3) {
            let corners = [0, 1, 2].map(|at| part.positions[triangle[at] as usize]);
            let across = corners.map(|p| f64::from(p[1]));
            let wide = across.iter().fold(f64::MIN, |most, at| most.max(*at))
                - across.iter().fold(f64::MAX, |least, at| least.min(*at));
            let in_the_middle = across.iter().all(|at| at.abs() < KIT_CAP_HALF_CM);
            let high_enough = corners
                .iter()
                .all(|p| KIT_CAP_CM.contains(&f64::from(p[2])));
            let of_the_cap = corners.iter().any(|p| f64::from(p[2]) < CAP_MIDDLE_CM);
            if high_enough && of_the_cap && (in_the_middle || wide > KIT_CAP_SPANS_CM) {
                cap.extend(corners.map(|p| [f64::from(p[0]) * towards, f64::from(p[2])]));
            }
        }
    }
    let depth = cap.iter().map(|p| p[0]).reduce(f64::max)?;
    let face = cap.iter().filter(|p| p[0] > depth - KIT_FACE_CM);
    let (low, high) = face.fold((f64::MAX, f64::MIN), |(low, high), p| {
        (low.min(p[1]), high.max(p[1]))
    });
    Some((depth, (low + high) / 2.0))
}

fn cap_depth(frame: &Mesh, flipped: bool) -> f64 {
    let towards = if flipped { -1.0 } else { 1.0 };
    frame
        .primitives
        .iter()
        .flat_map(|part| &part.positions)
        .filter(|p| f64::from(p[2]) > CAP_MIDDLE_CM)
        .map(|p| f64::from(p[0]) * towards)
        .fold(0.0, f64::max)
}

impl Frame<'_> {
    pub(super) fn dressing(&mut self, tile: Tile, in_view: bool) {
        let Some(pieces) = self.assets.dressing.pieces.get(&tile) else {
            return;
        };
        let eye = self.eye.location;
        let [x, y] = centre(self.grid(), tile);
        let distance = (x - eye[0]).hypot(y - eye[1]);
        let above = self
            .grid()
            .on_surface(super::tile_under(self.grid(), eye[0], eye[1]));
        let kit = laid::kit().and_then(|kit| Some((kit, kit.pieces(tile)?)));
        let laid = kit.map(|(_, laid)| laid);
        let in_the_kit = laid.is_some();
        let bare_rock = laid.is_some_and(|laid| !laid.iter().any(laid::Piece::is_timbered));
        for piece in pieces {
            let wanted = in_view || piece.shades && !above;
            let left_to_the_kit = piece.brace && bare_rock || piece.cable && in_the_kit;
            if !wanted || distance > piece.drawn_within || left_to_the_kit {
                continue;
            }
            let instead = kit.map_or(StandIn::Kept, |(kit, _)| {
                kit.instead_of(&piece.mesh.name, tile, piece.side, kit.level(distance))
            });
            let boards = self.assets.dressing.kit.in_kit_wood.get(&piece.mesh.name);
            let boards = boards.filter(|_| in_the_kit);
            let (mesh, color) = match instead {
                StandIn::LeftOut => continue,
                StandIn::Kit(mesh) => (mesh, None),
                StandIn::Kept => match (near::near().level_of(&piece.mesh, distance), boards) {
                    (Some(mesh), _) => (mesh, None),
                    (None, Some(boards)) => (boards, Some(BOARDS_TONE)),
                    (None, None) => (&piece.mesh, (piece.soiled && in_the_kit).then_some(SOILED)),
                },
            };
            let mut instance = MeshInstance::new(mesh.clone(), piece.location);
            instance.rotation = Rotator::new(0.0, piece.yaw, 0.0);
            instance.color = color;
            self.instances.push(instance);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::DRAUGHTS;
    use crate::look::assets;
    use crate::movement;
    use tickora_core::fx::Fx;
    use tickora_render::Primitive;

    const OVER_THE_EYE_CM: f64 = 192.9;
    const FLAT_CM: f64 = 3.0;

    fn upright_board(depth: f32, low: f32, high: f32) -> Primitive {
        Primitive {
            material: "look_timber".to_string(),
            base_color: [1.0; 4],
            positions: vec![
                [depth, -80.0, low],
                [depth, 80.0, low],
                [depth, 80.0, high],
                [depth, -80.0, high],
            ],
            normals: vec![[1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            colors: Vec::new(),
            indices: vec![0, 1, 2, 0, 2, 3],
            normal_map: None,
        }
    }

    #[test]
    fn a_road_number_stands_on_the_cap_and_not_on_the_boards_that_lie_over_it() {
        let set = Mesh {
            name: "set".to_string(),
            primitives: vec![
                upright_board(10.0, 193.0, 209.0),
                upright_board(24.0, 210.0, 216.0),
            ],
        };
        assert_eq!(cap_face(&set, false), Some((10.0, 201.0)));
    }

    fn points(piece: &Piece) -> Vec<[f64; 3]> {
        let positions = piece
            .mesh
            .primitives
            .iter()
            .flat_map(|part| &part.positions);
        positions
            .map(|p| {
                let [x, y] = offset(
                    [piece.location[0], piece.location[1]],
                    piece.yaw,
                    p[0].into(),
                    p[1].into(),
                );
                [x, y, piece.location[2] + f64::from(p[2])]
            })
            .collect()
    }

    fn pieces() -> impl Iterator<Item = (Tile, &'static Piece)> {
        let placed = &assets().dressing.pieces;
        placed
            .iter()
            .flat_map(|(tile, pieces)| pieces.iter().map(|piece| (*tile, piece)))
    }

    #[test]
    fn no_dressing_stands_where_the_player_can() {
        let grid = Grid::mine();
        for (tile, piece) in pieces() {
            for [x, y, z] in points(piece) {
                let low = z > FLAT_CM && z < OVER_THE_EYE_CM;
                let at = [x, y].map(|v| Fx::from_int(v.round() as i32));
                assert!(
                    !low || !movement::free(&grid, at[0], at[1]),
                    "{tile:?} {} at {x:.1} {y:.1} {z:.1}",
                    piece.mesh.name
                );
            }
        }
    }

    #[test]
    fn the_wrecked_cart_lies_inside_its_own_tile() {
        let grid = Grid::mine();
        let wrecks: Vec<(Tile, &Piece)> = pieces()
            .filter(|(_, piece)| piece.mesh.name == "near_wagon_wreck")
            .collect();
        assert_eq!(wrecks.len(), 1);
        let (tile, wreck) = wrecks[0];
        assert!(grid.has_mark(tile, CART_WRECK));
        let [x, y] = centre(&grid, tile);
        for p in points(wreck) {
            let away = [p[0] - x, p[1] - y];
            assert!(away[0].abs().max(away[1].abs()) < 150.0, "{away:?}");
        }
    }

    #[test]
    fn everything_fixed_to_a_wall_has_one() {
        let grid = Grid::mine();
        let mut fixed = vec![COAL_FACE, BARRICADE];
        fixed.extend(SACKING.iter().chain(&SHOVELS).copied());
        fixed.extend(DRAIN.map(|(row, column, side, _)| (row, column, side)));
        fixed.extend(SIGNS.map(|(row, column, side, _)| (row, column, side)));
        for (row, column, side) in fixed {
            let tile = Tile::new(row, column);
            assert!(!grid.is_rock(tile), "{tile:?}");
            assert!(grid.is_rock(tile.neighbours()[side]), "{tile:?} {side}");
        }
        for (row, column) in WET_TILES {
            assert!(!grid.blocks_walking(Tile::new(row, column)));
        }
    }

    #[test]
    fn sacking_hangs_where_the_draught_whistles() {
        assert_eq!(SACKING.map(|(row, column, _)| (row, column)), DRAUGHTS);
    }

    #[test]
    fn two_alcoves_never_share_a_block_of_rock() {
        let alcoves = &assets().dressing.alcoves;
        assert!(alcoves.len() > 5);
        let rocks: BTreeSet<Tile> = alcoves
            .keys()
            .map(|(tile, side)| tile.neighbours()[*side])
            .collect();
        assert_eq!(rocks.len(), alcoves.len());
    }

    #[test]
    fn chalk_arrows_turn_the_way_the_lift_lies() {
        let grid = Grid::mine();
        let lift = grid.marked(LIFT)[0];
        let open = ways_to_the_lift(&grid, |_| false);
        let arrow = |row: i32, column: i32| {
            let way = whole_path(&open, Tile::new(row, column), lift).unwrap();
            turn_ahead(&grid, &way)
        };
        assert_eq!(arrow(20, 3), "chalk_right");
        assert_eq!(arrow(17, 5), "chalk_left");
        assert_eq!(arrow(16, 7), "chalk_ahead");
        let marks = pieces()
            .filter(|(_, piece)| {
                ["ahead", "left", "right"]
                    .iter()
                    .any(|way| piece.mesh.name == format!("dress_chalk_{way}"))
            })
            .count();
        assert!((15..60).contains(&marks), "{marks} arrows");
    }

    #[test]
    fn weak_roofs_are_left_bare_for_their_own_props() {
        let grid = Grid::mine();
        for (tile, piece) in pieces().filter(|(tile, _)| grid.has_mark(*tile, WEAK_ROOF)) {
            assert!(
                piece.mesh.name.starts_with("dress_cable"),
                "{tile:?} {}",
                piece.mesh.name
            );
        }
    }
}
