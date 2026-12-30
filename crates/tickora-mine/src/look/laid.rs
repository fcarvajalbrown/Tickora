use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde_json::Value;
use tickora_assets::{AssetSet, Folder};
use tickora_render::decal::{Marks, Stain};
use tickora_render::surface::bumps_picture_name;
use tickora_render::{Image, Material, Mesh, MeshInstance, Scene3};

use super::belongings;
use super::chalk::{self, RoadNumber};
use super::gallery::{Rail, rail_on};
use super::marks::{self, Spot, Standing};
use super::mended;
use crate::grid::{Grid, Tile};

pub const SWITCH: &str = "TICKORA_MINE_KIT";
const PROJECT: &str = "assets/gen";
const IN_THE_PROJECT: &str = "assets/gen/mine_kit";
const PACKAGE: &str = "package.json";
const TABLE: &str = include_str!("../../../../specs/mine/look/laid.json");
const FORMAT: &str = "tickora-mine-laid";
const RAILS: &str = "look_rail_";
const BEND: &str = "look_rail_curve";
const START: &str = "look_rail_swerve";
const STAND_INS: [(&str, &str); 3] = [
    ("dress_rubble_", "look_litter_stones_"),
    ("dress_planks_", "look_lagging_patch_"),
    ("dress_pipe", "look_litter_pipe"),
];
const GIVES_WAY: [&str; 2] = ["dress_puddle_", "dress_coal_face"];
const CLEARED: [&str; 3] = ["dress_rubble_", "dress_planks_", "dress_pipe_stub"];
const LAGGING: &str = "look_lagging_";
const BOARDS: &str = "look_wall_boards_";
const ALCOVES: [&str; 2] = ["look_litter_alcove_a", "look_litter_alcove_b"];
pub(super) const LOOSE_STONES: &str = "look_litter_weak";
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";
const SET: &str = "look_set_";
const WALLS: [&str; 2] = ["look_wall_", "look_rock_"];
const SIDES: [[f64; 2]; 4] = [[150.0, 0.0], [0.0, 150.0], [-150.0, 0.0], [0.0, -150.0]];
const ON_THE_EDGE_CM: f64 = 1.0;
const NO_SHADOW: [&str; 5] = [
    "look_floor_",
    "look_roof_",
    "look_hung_",
    "look_lagging_",
    "look_line_",
];
const TIMBERED: [&str; 2] = ["look_wall_boards_", "look_lagging_"];

type Levels = Vec<Arc<Mesh>>;
type Place = (i32, i32);

pub(super) struct Piece {
    name: String,
    levels: Levels,
    marks: Option<Arc<Marks>>,
    pub(super) at: [f64; 3],
    pub(super) yaw: f64,
    pub(super) wall_on: Option<usize>,
    pub(super) casts: bool,
}

impl Piece {
    pub(super) fn mesh(&self, level: usize) -> &Arc<Mesh> {
        &self.levels[level.min(self.levels.len() - 1)]
    }

    #[cfg(test)]
    pub(super) fn set_of(mesh: Arc<Mesh>, yaw: f64) -> Piece {
        Piece {
            name: mesh.name.clone(),
            levels: vec![mesh],
            marks: None,
            at: [0.0; 3],
            yaw,
            wall_on: None,
            casts: true,
        }
    }

    pub(super) fn is_called(&self, start: &str) -> bool {
        self.name.starts_with(start)
    }

    pub(super) fn is_set(&self) -> bool {
        self.name.starts_with(SET)
    }

    fn is_at_the_wall(&self, side: usize) -> bool {
        let [x, y] = SIDES[side];
        (self.at[0] - x).abs() < ON_THE_EDGE_CM && (self.at[1] - y).abs() < ON_THE_EDGE_CM
    }

    pub(super) fn is_timbered(&self) -> bool {
        TIMBERED.iter().any(|start| self.name.starts_with(start))
    }

    pub(super) fn marks(&self, level: usize) -> Option<&Arc<Marks>> {
        self.marks
            .as_ref()
            .filter(|_| level < marks::STAINED_LEVELS)
    }
}

#[derive(Default)]
struct Rails {
    straight: Vec<Levels>,
    curve: Levels,
    swerve: Levels,
}

struct Table {
    tiles: BTreeMap<Place, Vec<Piece>>,
    lamps_cm: BTreeMap<Place, f64>,
    cleared: BTreeSet<(Place, usize)>,
    levels_cm: Vec<f64>,
    rails: Rails,
    stand_ins: BTreeMap<String, Levels>,
    meshes: Vec<Arc<Mesh>>,
    numbered: BTreeSet<Place>,
    missing: BTreeSet<String>,
    asked: BTreeSet<String>,
    there: usize,
}

pub(super) struct Kit {
    table: Table,
    textures: BTreeMap<String, Arc<Image>>,
    materials: BTreeMap<String, Material>,
}

fn place_of(key: &str) -> Option<Place> {
    let (row, column) = key.split_once(',')?;
    Some((row.parse().ok()?, column.parse().ok()?))
}

fn wall_side(name: &str, at: [f64; 3]) -> Option<usize> {
    if !WALLS.iter().any(|start| name.starts_with(start)) {
        return None;
    }
    let near = |side: &[f64; 2]| {
        (side[0] - at[0]).abs() < ON_THE_EDGE_CM && (side[1] - at[1]).abs() < ON_THE_EDGE_CM
    };
    SIDES.iter().position(near)
}

struct Shelf<F> {
    mesh: F,
    endings: Vec<String>,
    known: BTreeMap<String, Option<Levels>>,
}

impl<F: Fn(&str) -> Option<Arc<Mesh>>> Shelf<F> {
    fn levels(&mut self, name: &str) -> Option<Levels> {
        if let Some(known) = self.known.get(name) {
            return known.clone();
        }
        let each = self.endings.iter();
        let found: Option<Levels> = each
            .map(|end| (self.mesh)(&format!("{name}{end}")))
            .collect();
        self.known.insert(name.to_string(), found.clone());
        found
    }
}

fn read(text: &str, mesh: impl Fn(&str) -> Option<Arc<Mesh>>) -> Result<Table, String> {
    let told: Value = serde_json::from_str(text).map_err(|e| format!("is not valid JSON: {e}"))?;
    if told["format"].as_str() != Some(FORMAT) || told["version"].as_u64() != Some(0) {
        return Err(format!("is not a {FORMAT} table of version 0"));
    }
    let texts = |member: &str| -> Vec<String> {
        let listed = told[member].as_array().into_iter().flatten();
        listed
            .filter_map(|one| one.as_str().map(str::to_string))
            .collect()
    };
    let levels_cm: Vec<f64> = (told["levels_cm"].as_array().into_iter().flatten())
        .filter_map(Value::as_f64)
        .collect();
    let endings = texts("levels");
    if endings.is_empty() || endings.len() != levels_cm.len() {
        return Err("should name as many levels as distances".to_string());
    }
    let mut shelf = Shelf {
        mesh,
        endings,
        known: BTreeMap::new(),
    };
    let mut tiles = BTreeMap::new();
    let mut missing = BTreeSet::new();
    let mut asked: BTreeSet<String> = stand_in_names().collect();
    asked.extend([BEND, START].map(String::from));
    let listed = told["tiles"].as_object().ok_or("places no tiles")?;
    for (key, pieces) in listed {
        let place = place_of(key).ok_or_else(|| format!("names the tile {key:?}"))?;
        let pieces = pieces.as_array().ok_or_else(|| format!("{key}: no list"))?;
        let mut found = Vec::new();
        let mut whole = true;
        for piece in pieces {
            let name = piece[0].as_str().ok_or_else(|| format!("{key}: no name"))?;
            let number = |at: usize| piece[at].as_f64().ok_or_else(|| format!("{key}: {name}"));
            asked.insert(name.to_string());
            let at = [number(1)?, number(2)?, number(3)?];
            let Some(levels) = shelf.levels(name) else {
                missing.insert(name.to_string());
                whole = false;
                continue;
            };
            found.push(Piece {
                name: name.to_string(),
                levels,
                marks: None,
                at,
                yaw: number(4)?,
                wall_on: wall_side(name, at),
                casts: !NO_SHADOW.iter().any(|start| name.starts_with(start)),
            });
        }
        if whole {
            tiles.insert(place, found);
        }
    }
    let lamps = told["lamps_cm"].as_object().into_iter().flatten();
    let lamps_cm = lamps
        .filter_map(|(key, high)| Some((place_of(key)?, high.as_f64()?)))
        .filter(|(place, _)| tiles.contains_key(place))
        .collect();
    let mut cleared = BTreeSet::new();
    for (key, sides) in told["cleared"].as_object().into_iter().flatten() {
        let place = place_of(key).ok_or_else(|| format!("clears the tile {key:?}"))?;
        let sides = sides.as_array().ok_or_else(|| format!("{key}: no sides"))?;
        for side in sides {
            let side = side.as_u64().map(|side| side as usize);
            let side = side.filter(|side| *side < SIDES.len());
            cleared.insert((place, side.ok_or_else(|| format!("{key}: no such side"))?));
        }
    }
    let straight = LETTERS
        .chars()
        .map_while(|letter| shelf.levels(&format!("{RAILS}{letter}")))
        .collect();
    let rails = Rails {
        straight,
        curve: shelf.levels(BEND).unwrap_or_default(),
        swerve: shelf.levels(START).unwrap_or_default(),
    };
    let mut stand_ins = BTreeMap::new();
    for name in stand_in_names() {
        if let Some(levels) = shelf.levels(&name) {
            stand_ins.insert(name, levels);
        }
    }
    let there = asked.iter().filter(|name| shelf.levels(name).is_some());
    let there = there.count();
    let meshes = shelf.known.into_values().flatten().flatten().collect();
    Ok(Table {
        tiles,
        lamps_cm,
        cleared,
        levels_cm,
        rails,
        stand_ins,
        meshes,
        numbered: BTreeSet::new(),
        missing,
        asked,
        there,
    })
}

fn stand_in_names() -> impl Iterator<Item = String> {
    let lettered = |start: &'static str| ["a", "b", "c"].map(|end| format!("{start}{end}"));
    let [(_, stones), (_, boards), (_, pipe)] = STAND_INS;
    let pipes = ["", "_into", "_from", "_end", "_stub"].map(|end| format!("{pipe}{end}"));
    let loose = [LOOSE_STONES.to_string()];
    (lettered(stones).into_iter())
        .chain(lettered(boards))
        .chain(pipes)
        .chain(loose)
        .chain(ALCOVES.map(String::from))
}

pub(super) enum StandIn<'a> {
    Kept,
    LeftOut,
    Kit(&'a Arc<Mesh>),
}

fn load(folder: &Path) -> Result<Kit, String> {
    let source = Folder::open(folder).map_err(|e| e.to_string())?;
    let set = AssetSet::load_what_works(&source).with_normal_maps();
    for warning in set.warnings() {
        eprintln!("{SWITCH}: {warning}");
    }
    let mut table = read(TABLE, |name| {
        let mesh = set.meshes.get(name)?.clone();
        Some(mended::mesh(name, mesh))
    })?;
    stain(&mut table, &set);
    if table.tiles.is_empty() {
        return Err(format!("{} holds no tile of the kit", folder.display()));
    }
    if !table.missing.is_empty() {
        let names: Vec<&str> = table.missing.iter().map(String::as_str).collect();
        eprintln!(
            "{SWITCH}: {} pieces are not in {}, their tiles are drawn as before: {}",
            names.len(),
            folder.display(),
            names.join(" ")
        );
    }
    eprintln!("kit: {} of {} pieces", table.there, table.asked.len());
    let textures = set.textures.iter();
    let mut textures: BTreeMap<String, Arc<Image>> = textures
        .map(|(name, texture)| (name.clone(), texture.image.clone()))
        .collect();
    for name in set.decals.keys() {
        if let Some(image) = set.normal_maps.get(name) {
            textures.insert(bumps_picture_name(name), image.clone());
        }
    }
    let mut materials = set.materials;
    mended::materials(&mut materials);
    Ok(Kit {
        table,
        textures,
        materials,
    })
}

fn stain(table: &mut Table, set: &AssetSet) {
    if set.decals.is_empty() {
        return;
    }
    let grid = Grid::mine();
    let numbers = road_numbers(table, set, &grid);
    let dragged = belongings::dragged(&grid, &set.decals);
    let spots: Vec<Spot<'_>> = (table.tiles.iter())
        .map(|(&(row, column), pieces)| {
            let tile = Tile::new(row, column);
            let open = tile.neighbours().map(|next| !grid.is_rock(next));
            let rail_yaw = match rail_on(tile) {
                Some(Rail::Straight(yaw)) => Some(yaw),
                _ => None,
            };
            Spot {
                seed: (row as u64) << 16 | column as u64,
                middle: super::centre(&grid, tile),
                open,
                lamp_cm: table.lamps_cm.get(&(row, column)).copied(),
                rail_yaw,
                pieces: (pieces.iter())
                    .map(|piece| Standing {
                        name: &piece.name,
                        levels: &piece.levels,
                        at: piece.at,
                        yaw: piece.yaw,
                    })
                    .collect(),
                by_hand: [&numbers, &dragged]
                    .into_iter()
                    .filter_map(|stains| stains.get(&(row, column)))
                    .flatten()
                    .cloned()
                    .collect(),
            }
        })
        .collect();
    let known = |name: &str| set.materials.contains_key(name);
    let start = std::time::Instant::now();
    let stained = match marks::laid(&spots, &SIDES, &set.decals, &known) {
        Ok(stained) => stained,
        Err(why) => {
            eprintln!("{SWITCH}: {why}; the kit is drawn without stains");
            return;
        }
    };
    for said in &stained.said {
        eprintln!("{SWITCH}: {said}");
    }
    eprintln!(
        "{SWITCH}: {} stains on {} tiles, laid and cut in {:.0} ms",
        stained.stains,
        stained.marks.len(),
        start.elapsed().as_secs_f64() * 1e3
    );
    let found = stained.marks;
    drop(spots);
    table.numbered = numbers.into_keys().collect();
    for (pieces, marks) in table.tiles.values_mut().zip(found) {
        for (piece, marks) in pieces.iter_mut().zip(marks) {
            piece.marks = marks;
        }
    }
}

fn road_numbers(table: &Table, set: &AssetSet, grid: &Grid) -> BTreeMap<Place, Vec<Stain>> {
    let look = set.decals.get(chalk::MATERIAL);
    let Some(look) = look.filter(|_| set.materials.contains_key(chalk::MATERIAL)) else {
        return BTreeMap::new();
    };
    let laid = chalk::road_numbers(grid).into_iter().filter_map(|number| {
        let place = (number.tile.row, number.tile.column);
        let stains = number.stains(grid, &near_the_number(&table.tiles, &number), look)?;
        Some((place, stains))
    });
    laid.collect()
}

pub(super) fn near_the_number<'a>(
    tiles: &'a BTreeMap<Place, Vec<Piece>>,
    number: &RoadNumber,
) -> Vec<(Tile, &'a [Piece])> {
    let pieces = |tile: Tile| Some((tile, tiles.get(&(tile.row, tile.column))?.as_slice()));
    let near = [number.tile, number.tile_before()];
    near.into_iter().filter_map(pieces).collect()
}

#[cfg(test)]
pub(super) fn tiles_of_the_table(
    mesh: impl Fn(&str) -> Option<Arc<Mesh>>,
) -> BTreeMap<Place, Vec<Piece>> {
    read(TABLE, mesh).unwrap().tiles
}

fn starts() -> impl Iterator<Item = PathBuf> {
    let run_by_cargo = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let program = std::env::current_exe().ok();
    let beside = program.and_then(|program| Some(program.parent()?.to_path_buf()));
    run_by_cargo.into_iter().chain(beside)
}

fn folder(named: Option<OsString>, starts: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    if let Some(named) = named.filter(|named| !named.is_empty()) {
        return Some(PathBuf::from(named));
    }
    let is_a_home = |at: &&Path| at.join(PROJECT).is_dir() || at.join(PACKAGE).is_file();
    starts
        .filter_map(|start| Some(start.ancestors().find(is_a_home)?.join(IN_THE_PROJECT)))
        .find(|kit| kit.is_dir())
}

pub(super) fn kit() -> Option<&'static Kit> {
    static KIT: OnceLock<Option<Kit>> = OnceLock::new();
    let found = KIT.get_or_init(|| {
        let folder = folder(std::env::var_os(SWITCH), starts())?;
        load(&folder)
            .map_err(|why| eprintln!("{SWITCH}: {why}; the mine is drawn as before"))
            .ok()
    });
    found.as_ref()
}

impl Kit {
    pub(super) fn pieces(&self, tile: Tile) -> Option<&[Piece]> {
        let pieces = self.table.tiles.get(&(tile.row, tile.column))?;
        Some(pieces)
    }

    pub(super) fn has_material(&self, name: &str) -> bool {
        self.materials.contains_key(name)
    }

    pub(super) fn mesh(&self, name: &str) -> Option<&Arc<Mesh>> {
        self.table.meshes.iter().find(|mesh| mesh.name == name)
    }

    pub(super) fn near_the_number(&self, number: &RoadNumber) -> Vec<(Tile, &[Piece])> {
        near_the_number(&self.table.tiles, number)
    }

    pub(super) fn has_a_laid_number(&self, tile: Tile) -> bool {
        self.table.numbered.contains(&(tile.row, tile.column))
    }

    pub(super) fn stand_in(&self, name: &str, level: usize) -> Option<&Arc<Mesh>> {
        let levels = self.table.stand_ins.get(name)?;
        levels.get(level).or(levels.last())
    }

    pub(super) fn alcove(&self, old: &str, level: usize) -> Option<&Arc<Mesh>> {
        let end = old.strip_prefix("dress_")?;
        let name = ALCOVES.iter().find(|name| name.ends_with(end))?;
        self.stand_in(name, level)
    }

    pub(super) fn instead_of(
        &self,
        name: &str,
        tile: Tile,
        side: Option<usize>,
        level: usize,
    ) -> StandIn<'_> {
        let pieces = self.pieces(tile).unwrap_or_default();
        let covered = |start: &str| {
            let there = |side| {
                let mut of = pieces.iter().filter(|piece| piece.name.starts_with(start));
                of.any(|piece| piece.is_at_the_wall(side))
            };
            side.is_some_and(there)
        };
        let place = (tile.row, tile.column);
        let is_cleared = side.is_some_and(|side| self.table.cleared.contains(&(place, side)));
        let gives_way = is_cleared && CLEARED.iter().any(|start| name.starts_with(start));
        if gives_way || GIVES_WAY.iter().any(|start| name.starts_with(start)) {
            return StandIn::LeftOut;
        }
        let Some((old, new)) = STAND_INS.iter().find(|(old, _)| name.starts_with(old)) else {
            return StandIn::Kept;
        };
        let boarding = *new == STAND_INS[1].1;
        if boarding && covered(BOARDS) {
            return StandIn::Kept;
        }
        if boarding && covered(LAGGING) {
            return StandIn::LeftOut;
        }
        self.stand_in(&name.replacen(old, new, 1), level)
            .map_or(StandIn::Kept, StandIn::Kit)
    }

    pub(super) fn level(&self, away_cm: f64) -> usize {
        let levels = &self.table.levels_cm;
        let found = levels.iter().position(|most| away_cm <= *most);
        found.unwrap_or(levels.len() - 1)
    }

    pub(super) fn far(&self) -> usize {
        self.table.levels_cm.len() - 1
    }

    pub(super) fn rail(
        &self,
        laid: Rail,
        pick: u64,
        level: usize,
    ) -> Option<(&Arc<Mesh>, &Arc<Mesh>, f64)> {
        let rails = &self.table.rails;
        let (levels, turned) = match laid {
            Rail::Straight(_) => {
                let count = rails.straight.len().max(1) as u64;
                let levels = rails.straight.get(((pick >> 1) % count) as usize)?;
                (levels, if pick & 1 == 0 { 0.0 } else { 180.0 })
            }
            Rail::Curve(_) => (&rails.curve, 0.0),
            Rail::Swerve(_) => (&rails.swerve, 0.0),
        };
        let far = levels.last()?;
        Some((levels.get(level).unwrap_or(far), far, turned))
    }
}

pub(super) fn lamp_cm(tile: Tile) -> Option<f64> {
    let high = kit()?.table.lamps_cm.get(&(tile.row, tile.column))?;
    Some(*high)
}

pub(super) fn dress(scene: &mut Scene3) {
    let Some(kit) = kit() else {
        return;
    };
    for (name, image) in &kit.textures {
        scene
            .textures
            .entry(name.clone())
            .or_insert_with(|| image.clone());
    }
    for (name, material) in &kit.materials {
        scene.materials.entry(name.clone()).or_insert(*material);
    }
}

pub(super) fn stock(scene: &mut Scene3) {
    let Some(kit) = kit() else {
        return;
    };
    dress(scene);
    let meshes = kit.table.meshes.iter();
    scene
        .instances
        .extend(meshes.map(|mesh| MeshInstance::new(mesh.clone(), [0.0; 3])));
    for piece in kit.table.tiles.values().flatten() {
        for level in 0..marks::STAINED_LEVELS.min(piece.levels.len()) {
            let mut stained = MeshInstance::new(piece.mesh(level).clone(), [0.0; 3]);
            stained.marks = piece.marks(level).cloned();
            scene
                .instances
                .extend(stained.marks.is_some().then_some(stained));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::grid::Grid;

    const LEFT: &str = "look_things_";

    fn stub(name: &str) -> Option<Arc<Mesh>> {
        Some(Arc::new(Mesh {
            name: name.to_string(),
            primitives: Vec::new(),
        }))
    }

    #[test]
    fn the_table_lays_only_open_tiles_under_ground_and_a_wall_on_every_side_of_rock() {
        let grid = Grid::mine();
        let table = read(TABLE, stub).unwrap();
        assert!(table.missing.is_empty());
        assert!(table.tiles.len() > 150, "{}", table.tiles.len());
        for (&(row, column), pieces) in &table.tiles {
            let tile = Tile::new(row, column);
            assert!(!grid.is_rock(tile) && !grid.on_surface(tile), "{tile:?}");
            let rock: BTreeSet<usize> = (0..4)
                .filter(|side| grid.is_rock(tile.neighbours()[*side]))
                .collect();
            let walls: BTreeSet<usize> = pieces.iter().filter_map(|piece| piece.wall_on).collect();
            assert_eq!(walls, rock, "{tile:?}");
        }
    }

    #[test]
    fn every_piece_has_a_mesh_for_each_distance_and_the_nearest_comes_first() {
        let table = read(TABLE, stub).unwrap();
        let piece = &table.tiles[&(17, 4)][0];
        assert_eq!(piece.levels.len(), table.levels_cm.len());
        assert!(!piece.mesh(0).name.ends_with("_mid"));
        assert!(piece.mesh(1).name.ends_with("_mid"));
        assert!(piece.mesh(7).name.ends_with("_far"));
        let rails = &table.rails;
        assert_eq!(rails.straight.len(), LETTERS.len());
        assert!(rails.straight.iter().all(|levels| levels.len() == 3));
        assert_eq!((rails.curve.len(), rails.swerve.len()), (3, 3));
        let pieces = &table.tiles[&(17, 4)];
        let silent = |piece: &&Piece| !piece.casts;
        assert!(pieces.iter().filter(silent).count() >= 2);
        assert!(pieces.iter().any(|piece| piece.casts));
    }

    #[test]
    fn a_tile_with_a_piece_that_is_not_there_is_left_to_the_old_look_and_named() {
        let gone = "look_rail_curve_far";
        let floor = "look_floor_";
        let table = read(TABLE, |name| {
            let kept = name != gone && !(name.starts_with(floor) && name.ends_with("_a_mid"));
            stub(name).filter(|_| kept)
        })
        .unwrap();
        assert!(table.rails.curve.is_empty());
        assert_eq!(table.rails.swerve.len(), 3);
        assert!(!table.missing.is_empty());
        assert!(table.missing.iter().all(|name| name.starts_with(floor)));
        let whole = read(TABLE, stub).unwrap();
        assert!(table.tiles.len() < whole.tiles.len());
        assert!(table.lamps_cm.len() <= whole.lamps_cm.len());
        for pieces in table.tiles.values() {
            assert!(pieces.iter().all(|piece| piece.levels.len() == 3));
        }
    }

    #[test]
    fn every_bulb_of_the_map_hangs_as_a_shaded_lamp_and_no_lamp_hangs_elsewhere() {
        let table = read(TABLE, stub).unwrap();
        let grid = Grid::mine();
        let dish = |place: &Place| {
            let pieces = table.tiles[place].iter();
            pieces
                .filter(|piece| piece.name == "look_hung_lamp_a")
                .count()
                == 1
        };
        for tile in grid.tiles().filter(|tile| !grid.on_surface(*tile)) {
            let place = (tile.row, tile.column);
            let bulb = grid.cell(tile) == b'o';
            match table.lamps_cm.get(&place) {
                Some(top) => {
                    assert!(bulb, "{place:?}");
                    assert!(dish(&place), "{place:?}");
                    assert!((200.0..=222.0).contains(top), "{place:?} {top}");
                }
                None => assert!(!bulb, "{place:?}"),
            }
        }
    }

    #[test]
    fn old_loose_things_give_way_to_the_kits_and_boards_never_lie_on_boards() {
        let kit = Kit {
            table: read(TABLE, stub).unwrap(),
            textures: BTreeMap::new(),
            materials: BTreeMap::new(),
        };
        let wall = |start: &str| {
            let tiles = kit.table.tiles.iter();
            let found = tiles.map(|(&(row, column), pieces)| {
                let side = (0..4).find(|side| {
                    let mut of = pieces.iter().filter(|piece| piece.name.starts_with(start));
                    let cleared = kit.table.cleared.contains(&((row, column), *side));
                    !cleared && of.any(|piece| piece.is_at_the_wall(*side))
                });
                side.map(|side| (Tile::new(row, column), side))
            });
            found.flatten().next().unwrap()
        };
        let named = |name: &str, (tile, side): (Tile, usize)| match kit.instead_of(
            name,
            tile,
            Some(side),
            0,
        ) {
            StandIn::Kept => "kept".to_string(),
            StandIn::LeftOut => "left out".to_string(),
            StandIn::Kit(mesh) => mesh.name.clone(),
        };
        let lime = wall("look_wall_limewash_");
        assert_eq!(named("dress_rubble_b", lime), "look_litter_stones_b");
        assert_eq!(named("dress_planks_c", lime), "look_lagging_patch_c");
        assert_eq!(named("dress_pipe", lime), "look_litter_pipe");
        assert_eq!(named("dress_pipe_stub", lime), "look_litter_pipe_stub");
        assert_eq!(named("dress_puddle_a", lime), "left out");
        assert_eq!(named("dress_shovel", lime), "kept");
        assert_eq!(named("dress_planks_a", wall(LAGGING)), "left out");
        assert_eq!(named("dress_planks_a", wall(BOARDS)), "kept");
        let &((row, column), side) = kit.table.cleared.first().unwrap();
        let cleared = (Tile::new(row, column), side);
        for old in ["dress_rubble_b", "dress_planks_c", "dress_pipe_stub"] {
            assert_eq!(named(old, cleared), "left out");
        }
        assert_eq!(named("dress_pipe_into", cleared), "look_litter_pipe_into");
        assert_eq!(named("dress_shovel", cleared), "kept");
        assert_eq!(kit.table.stand_ins.len(), stand_in_names().count());
        assert!(kit.stand_in(LOOSE_STONES, 7).is_some());
        assert_eq!(kit.alcove("dress_alcove_b", 0).unwrap().name, ALCOVES[1]);
    }

    #[test]
    fn only_walls_of_rock_are_cleared_and_what_people_left_stands_at_a_cleared_wall() {
        let grid = Grid::mine();
        let table = read(TABLE, stub).unwrap();
        for &((row, column), side) in &table.cleared {
            let beside = Tile::new(row, column).neighbours()[side];
            assert!(grid.is_rock(beside), "{row},{column} {side}");
        }
        for (place, pieces) in &table.tiles {
            for piece in pieces.iter().filter(|piece| piece.name.starts_with(LEFT)) {
                let side = (0..4).find(|side| piece.is_at_the_wall(*side));
                let side = side.unwrap_or_else(|| panic!("{place:?} {} is at no wall", piece.name));
                assert!(table.cleared.contains(&(*place, side)), "{place:?} {side}");
            }
        }
        let wrong = "{\"format\":\"tickora-mine-laid\",\"version\":0,\"levels\":[\"\"],\
                     \"levels_cm\":[1],\"tiles\":{},\"cleared\":{\"8,3\":[4]}}";
        assert!(read(wrong, stub).is_err());
    }

    #[test]
    fn every_group_of_things_left_stands_at_a_whole_wall_and_casts_a_shadow() {
        let table = read(TABLE, stub).unwrap();
        let dressing = &crate::look::assets().dressing;
        let mut groups = 0;
        for (&(row, column), pieces) in &table.tiles {
            for piece in pieces.iter().filter(|piece| piece.name.starts_with(LEFT)) {
                let side = (0..4).find(|side| piece.is_at_the_wall(*side));
                let side = side.unwrap_or_else(|| panic!("{} is at no wall", piece.name));
                let hollow = dressing.alcove(Tile::new(row, column), side);
                assert!(hollow.is_none(), "{} stands in a hollow", piece.name);
                assert!(piece.casts, "{} casts no shadow", piece.name);
                assert_eq!(piece.levels.len(), table.levels_cm.len(), "{}", piece.name);
                groups += 1;
            }
        }
        assert!(groups >= 8, "{groups}");
    }

    #[test]
    fn a_text_that_is_no_table_says_why() {
        assert!(read("{", stub).is_err());
        assert!(read("{\"format\":\"other\",\"version\":0}", stub).is_err());
        let no_levels = "{\"format\":\"tickora-mine-laid\",\"version\":0,\"tiles\":{}}";
        assert!(read(no_levels, stub).is_err());
    }

    #[test]
    fn the_distance_picks_the_level() {
        let kit = Kit {
            table: read(TABLE, stub).unwrap(),
            textures: BTreeMap::new(),
            materials: BTreeMap::new(),
        };
        assert_eq!(kit.level(0.0), 0);
        assert_eq!(kit.level(801.0), 1);
        assert_eq!(kit.level(1_801.0), 2);
        assert_eq!(kit.level(9_000.0), 2);
        assert_eq!(kit.far(), 2);
        assert!(kit.pieces(Tile::new(0, 0)).is_none());
        assert!(kit.pieces(Tile::new(17, 4)).is_some());
    }

    const BLOCK: &[u8] =
        include_bytes!("../../../../assets/gen/mine/meshes/gallery_floor_a_far.glb");

    fn project(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("tickora-kit-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("crates/coal-mine")).unwrap();
        fs::create_dir_all(root.join(PROJECT)).unwrap();
        root
    }

    fn put_a_stand_in_kit(root: &Path) -> PathBuf {
        let kit = root.join(IN_THE_PROJECT);
        fs::create_dir_all(kit.join("meshes")).unwrap();
        for name in &read(TABLE, stub).unwrap().asked {
            for level in ["", "_mid", "_far"] {
                fs::write(kit.join(format!("meshes/{name}{level}.glb")), BLOCK).unwrap();
            }
        }
        kit
    }

    #[test]
    fn a_kit_in_the_project_is_found_and_counted_and_a_lost_piece_is_missed() {
        let root = project("counted");
        let kit = put_a_stand_in_kit(&root);
        let started = [root.join("crates/coal-mine")];
        let found = folder(None, started.into_iter()).unwrap();
        assert_eq!(found, kit);
        let table = load(&found).unwrap().table;
        assert_eq!(table.there, table.asked.len());
        assert_eq!(table.tiles.len(), read(TABLE, stub).unwrap().tiles.len());
        fs::remove_file(kit.join(format!("meshes/{BEND}_far.glb"))).unwrap();
        let table = load(&found).unwrap().table;
        assert_eq!(table.there, table.asked.len() - 1);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_folder_a_maker_names_comes_first_and_a_package_looks_no_further_than_itself() {
        let root = project("found");
        let started = || [root.join("crates/coal-mine")].into_iter();
        assert_eq!(folder(None, started()), None);
        let kit = root.join(IN_THE_PROJECT);
        fs::create_dir_all(&kit).unwrap();
        assert_eq!(folder(Some(OsString::new()), started()), Some(kit));
        let named = Some(OsString::from("elsewhere"));
        assert_eq!(folder(named, started()), Some(PathBuf::from("elsewhere")));
        let unpacked = root.join("work/coal-mine");
        fs::create_dir_all(&unpacked).unwrap();
        fs::write(unpacked.join(PACKAGE), "{}").unwrap();
        let beside = || [unpacked.clone()].into_iter();
        assert_eq!(folder(None, beside()), None);
        let kit = unpacked.join(IN_THE_PROJECT);
        fs::create_dir_all(&kit).unwrap();
        assert_eq!(folder(None, beside()), Some(kit));
        fs::remove_dir_all(&root).unwrap();
    }
}
