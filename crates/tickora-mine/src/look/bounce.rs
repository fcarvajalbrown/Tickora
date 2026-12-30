use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use tickora_render::ambient::MAX_PROBES;
use tickora_render::bake::{Bake, LightSet};
use tickora_render::{Indirect, MeshInstance, PointLight, ProbeBox, ProbeField, Scene3, SpotLight};

use super::{
    Eye, Frame, Sight, TILE, apart, assets, centre, gallery, hung_lamp, laid, places, tile_under,
};
use crate::grid::{Grid, Tile, VAULT};
use crate::sim::Mine;

pub const BAKE: Bake = Bake {
    rays: 1_024,
    passes: 3,
    threads: 1,
};
pub const FAINT: f32 = 0.000_02;
pub const BOX_HALF_CM: [f32; 3] = [187.5, 187.5, 275.0];
pub const BOX_BEVEL_CM: f32 = 75.0;
pub const BOX_MIDDLE_CM: f64 = 125.0;
pub const BRIGHTNESS: f32 = 0.5;
const CARRIED_CM: f64 = 1_200.0;
const CARRIED_ENDS_OVER_CM: f64 = 450.0;
const CARRIED_FROM_CM: f64 = 500.0;
const CARRIED_WHOLE_CM: f64 = 1_100.0;
const GLASS_FILL: f64 = 0.1;
const GLASS_DROP_CM: f64 = 30.0;

const FILE: &[u8] = include_bytes!("../../../../assets/gen/mine/light/mine.tkp");
const KIT_FILE: &[u8] = include_bytes!("../../../../assets/gen/mine/light/kit.tkp");
const FAR_EYE: Eye = Eye {
    location: [10_000_000.0, 10_000_000.0, 0.0],
    yaw: 0.0,
    pitch: 0.0,
};

fn carried(by_a_tile: f64, from_the_lamp: f64, from_the_eye: f64) -> f32 {
    let near = (from_the_eye - CARRIED_FROM_CM) / (CARRIED_WHOLE_CM - CARRIED_FROM_CM);
    let left = (CARRIED_CM - from_the_lamp) / CARRIED_ENDS_OVER_CM;
    let share = near.clamp(0.0, 1.0) * left.clamp(0.0, 1.0);
    let whole = by_a_tile.powf(from_the_lamp / TILE);
    (1.0 + (whole - 1.0) * share) as f32
}

struct Bulb {
    name: String,
    spot: Option<SpotLight>,
    glow: PointLight,
}

impl Bulb {
    fn place(&self) -> [f64; 3] {
        self.spot
            .as_ref()
            .map_or(self.glow.location, |spot| spot.location)
    }

    fn full(&self) -> f32 {
        self.spot
            .as_ref()
            .map_or(self.glow.intensity, |spot| spot.intensity)
    }
}

fn vault_run(grid: &Grid) -> Option<([f64; 2], Vec<[f64; 2]>)> {
    grid.way_down()?;
    let mut run: Vec<[f64; 2]> = grid
        .marked(VAULT)
        .iter()
        .rev()
        .map(|&tile| centre(grid, tile))
        .collect();
    if run.is_empty() {
        return None;
    }
    let mouth = run.remove(0);
    Some((mouth, run))
}

fn bulbs(grid: &Grid) -> Vec<Bulb> {
    let lamps = grid.tiles().filter(|tile| grid.cell(*tile) == b'o');
    let mut bulbs: Vec<Bulb> = lamps
        .map(|tile| {
            let (spot, glow) = hung_lamp(grid, tile, 1.0);
            Bulb {
                name: format!("lamp {} {}", tile.row, tile.column),
                spot: Some(spot),
                glow,
            }
        })
        .collect();
    if let Some((mouth, run)) = vault_run(grid) {
        let vault = gallery::vault(mouth, &run, 0.0, 1.0, 0);
        bulbs.extend(vault.lights.into_iter().enumerate().map(|(at, glow)| Bulb {
            name: format!("vault {at}"),
            spot: None,
            glow,
        }));
    }
    bulbs
}

pub fn lit_tiles(grid: &Grid) -> Vec<Tile> {
    grid.tiles()
        .filter(|tile| !grid.is_rock(*tile) && !grid.on_surface(*tile))
        .collect()
}

pub fn light_box(grid: &Grid, tile: Tile) -> ProbeBox {
    let at = grid.centre(tile);
    let floor = grid.floor_height(at.x, at.y).to_f64();
    let middle = [at.x.to_f64(), at.y.to_f64(), floor + BOX_MIDDLE_CM];
    ProbeBox::new(middle.map(|v| v as f32), BOX_HALF_CM, BOX_BEVEL_CM)
}

pub fn bake_scene(mine: &Mine) -> (Scene3, Vec<ProbeBox>, Vec<LightSet>) {
    let assets = assets();
    let grid = mine.grid();
    let tiles = lit_tiles(grid);
    let mut frame = Frame {
        assets,
        mine,
        eye: FAR_EYE,
        sight: Sight::of(FAR_EYE),
        supply: 1.0,
        instances: Vec::new(),
        lights: Vec::new(),
        spots: Vec::new(),
    };
    for &tile in &tiles {
        frame.eye = FAR_EYE;
        frame.tunnel(tile);
        let [x, y] = centre(grid, tile);
        frame.eye.location = [x, y, super::EYE_HEIGHT_CM];
        frame.dressing(tile, true);
    }
    frame.eye = FAR_EYE;
    frame.roofs(&tiles, &tiles);
    let mut instances = frame.instances;
    if let Some((mouth, run)) = vault_run(grid) {
        instances.extend(gallery::vault(mouth, &run, 0.0, 0.0, 0).instances);
    }
    let fittings = [&assets.gallery.lamp, &assets.gallery.lamp_bulb];
    instances.retain(|instance| {
        !fittings
            .iter()
            .any(|mesh| Arc::ptr_eq(mesh, &instance.mesh))
    });
    let mut scene = Scene3 {
        ambient: [0.0; 3],
        instances,
        textures: assets.textures.clone(),
        materials: assets.materials.clone(),
        ..Scene3::new(FAR_EYE.camera())
    };
    laid::dress(&mut scene);
    let mut sets = Vec::new();
    for bulb in bulbs(grid) {
        let mut set = LightSet {
            name: bulb.name,
            lights: vec![scene.lights.len()],
            spots: Vec::new(),
            open: false,
        };
        scene.lights.push(bulb.glow);
        if let Some(spot) = bulb.spot {
            set.spots.push(scene.spots.len());
            scene.spots.push(spot);
        }
        sets.push(set);
    }
    let boxes = tiles.iter().map(|tile| light_box(grid, *tile)).collect();
    (scene, boxes, sets)
}

pub struct Bounce {
    field: ProbeField,
    probes: BTreeMap<Tile, usize>,
    bulbs: Vec<([f64; 3], bool, f32)>,
}

impl Bounce {
    pub fn read(grid: &Grid, bytes: &[u8]) -> Result<Bounce, String> {
        let field = ProbeField::read(bytes)?;
        let tiles = lit_tiles(grid);
        let bulbs = bulbs(grid);
        if field.len() != tiles.len() {
            return Err(format!(
                "the light file has {} boxes for {} tiles",
                field.len(),
                tiles.len()
            ));
        }
        let names: Vec<&str> = field.set_names().collect();
        if names
            != bulbs
                .iter()
                .map(|bulb| bulb.name.as_str())
                .collect::<Vec<_>>()
        {
            return Err("the light file has other lamps than the mine".to_string());
        }
        let probes = tiles.into_iter().enumerate().map(|(at, tile)| (tile, at));
        Ok(Bounce {
            probes: probes.collect(),
            bulbs: bulbs
                .iter()
                .map(|bulb| (bulb.place(), bulb.spot.is_some(), bulb.full()))
                .collect(),
            field,
        })
    }

    pub fn input_hash(&self) -> u64 {
        self.field.input_hash()
    }

    pub fn most_boxes_from(&self, grid: &Grid, eye: Eye) -> usize {
        self.near(grid, &super::tiles_shown_from(grid, eye), eye).1
    }

    fn near(&self, grid: &Grid, seen: &[Tile], eye: Eye) -> (Vec<usize>, usize) {
        let mut near: Vec<(f64, Tile, usize)> = Vec::new();
        for tile in seen
            .iter()
            .flat_map(|tile| tile.neighbours().into_iter().chain([*tile]))
        {
            if let Some(&probe) = self.probes.get(&tile)
                && !near.iter().any(|(_, other, _)| *other == tile)
            {
                let [x, y] = centre(grid, tile);
                let away = (x - eye.location[0]).hypot(y - eye.location[1]);
                near.push((away, tile, probe));
            }
        }
        let wanted = near.len();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        near.truncate(MAX_PROBES);
        let mut probes: Vec<usize> = near.into_iter().map(|(_, _, probe)| probe).collect();
        probes.sort_unstable();
        (probes, wanted)
    }

    fn levels(&self, grid: &Grid, spots: &[SpotLight], lights: &[PointLight]) -> Vec<(usize, f32)> {
        let mut levels = Vec::new();
        for (set, &(place, spot, full)) in self.bulbs.iter().enumerate() {
            let drawn = if spot {
                let found = spots.iter().find(|spot| spot.location[..2] == place[..2]);
                found.map(|spot| spot.intensity)
            } else {
                let found = lights.iter().find(|light| light.location == place);
                found.map(|light| light.intensity)
            };
            if let Some(drawn) = drawn.filter(|drawn| *drawn > 0.0) {
                let share = places::air(tile_under(grid, place[0], place[1])).bounce;
                levels.push((set, BRIGHTNESS * share * drawn / full));
            }
        }
        levels
    }

    fn carried_to(
        &self,
        grid: &Grid,
        probe: usize,
        eye: Eye,
        levels: &[(usize, f32)],
    ) -> Vec<(usize, f32)> {
        let level = |from: [f64; 3]| [from[0], from[1], 0.0];
        let middle = level(self.field.boxes()[probe].centre.map(f64::from));
        let from_the_eye = apart(level(eye.location), middle);
        let to_the_probe = |&(set, strength): &(usize, f32)| {
            let place = self.bulbs[set].0;
            let by_a_tile = places::air(tile_under(grid, place[0], place[1])).carried;
            let from_the_lamp = apart(level(place), middle);
            (
                set,
                strength * carried(by_a_tile, from_the_lamp, from_the_eye),
            )
        };
        levels.iter().map(to_the_probe).collect()
    }

    pub(super) fn indirect(
        &self,
        grid: &Grid,
        seen: &[Tile],
        eye: Eye,
        spots: &[SpotLight],
        lights: &[PointLight],
    ) -> Indirect {
        let levels = self.levels(grid, spots, lights);
        if levels.is_empty() {
            return Indirect::default();
        }
        let (near, _) = self.near(grid, seen, eye);
        Indirect {
            probes: near
                .into_iter()
                .map(|probe| {
                    self.field
                        .lit(probe, &self.carried_to(grid, probe, eye, &levels))
                })
                .collect(),
            ..Indirect::default()
        }
    }
}

pub(super) fn keep_the_glass(instances: &mut [MeshInstance], indirect: &Indirect) {
    if !indirect.active() {
        return;
    }
    let gallery = &assets().gallery;
    let glass = [&gallery.lamp_bulb, &gallery.hung.bulb];
    for instance in instances
        .iter_mut()
        .filter(|instance| glass.iter().any(|of| Arc::ptr_eq(of, &instance.mesh)))
    {
        let [x, y, top] = instance.location;
        let came_back = indirect.light_at([x, y, top - GLASS_DROP_CM], [0.0, 0.0, -1.0]);
        let most = came_back.into_iter().fold(0.0, f64::max);
        let kept = (GLASS_FILL / (GLASS_FILL + most)) as f32;
        if let Some([red, green, blue, _]) = &mut instance.color {
            for part in [red, green, blue] {
                *part *= kept;
            }
        }
    }
}

pub fn file_name() -> &'static str {
    if laid::kit().is_some() {
        "kit.tkp"
    } else {
        "mine.tkp"
    }
}

pub fn baked(grid: &Grid) -> Option<&'static Bounce> {
    static BOUNCE: OnceLock<Option<Bounce>> = OnceLock::new();
    BOUNCE
        .get_or_init(|| {
            let file = if laid::kit().is_some() {
                KIT_FILE
            } else {
                FILE
            };
            Bounce::read(&Grid::mine(), file).ok()
        })
        .as_ref()
        .filter(|bounce| bounce.probes.keys().all(|tile| !grid.is_rock(*tile)))
}

pub const SUPPLY_TICKS: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supply {
    level: u32,
}

impl Supply {
    pub fn of(running: bool) -> Self {
        Supply {
            level: if running { SUPPLY_TICKS } else { 0 },
        }
    }

    pub fn step(&mut self, running: bool) {
        self.level = if running {
            (self.level + 1).min(SUPPLY_TICKS)
        } else {
            self.level.saturating_sub(1)
        };
    }

    pub fn part(self) -> f32 {
        let part = self.level as f32 / SUPPLY_TICKS as f32;
        part * part * (3.0 - 2.0 * part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BY_A_TILE: f64 = 6.0;
    const STEP_CM: usize = 20;
    const MOST_A_STEP: f32 = 0.15;

    #[test]
    fn light_is_carried_along_far_roads_only_and_ends_softly() {
        let far = CARRIED_WHOLE_CM;
        assert_eq!(carried(BY_A_TILE, 2.0 * TILE, CARRIED_FROM_CM), 1.0);
        assert_eq!(carried(1.0, 2.0 * TILE, far), 1.0);
        assert_eq!(carried(BY_A_TILE, CARRIED_CM, far), 1.0);
        assert_eq!(carried(BY_A_TILE, 0.0, far), 1.0);
        assert!((carried(BY_A_TILE, 2.0 * TILE, far) - 36.0).abs() < 0.01);
    }

    #[test]
    fn walking_towards_a_far_lamp_changes_the_carried_light_by_small_steps() {
        for tiles in 0..4 {
            let from_the_lamp = f64::from(tiles) * TILE;
            let whole = carried(BY_A_TILE, from_the_lamp, CARRIED_WHOLE_CM);
            let walked = (0..3_000)
                .step_by(STEP_CM)
                .map(|away| carried(BY_A_TILE, from_the_lamp, away as f64));
            let walked: Vec<f32> = walked.collect();
            for pair in walked.windows(2) {
                assert!((pair[1] - pair[0]).abs() <= MOST_A_STEP * whole);
            }
        }
    }
}
