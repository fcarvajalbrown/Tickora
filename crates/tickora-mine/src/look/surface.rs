use std::sync::Arc;

use tickora_assets::{AssetSet, Embedded};
use tickora_render::{Fog, Image, Mesh, MeshInstance, PointLight, Rotator};

use super::gallery::{Normals, VAULT_CROWN_CM};
use super::{Eye, Frame, tile_under};
use crate::grid::{DOOR, Grid, Tile};
use crate::power::DOOR_TUNING;

pub(super) const SKY: [u8; 4] = [27, 32, 42, 255];
const DOOR_MARGIN_TILES: f64 = 1.5;
const DUSK: [f32; 3] = [0.052, 0.062, 0.080];
const DUSK_FOG: Fog = Fog {
    start: 900.0,
    end: 5_000.0,
    density: 0.5,
    falloff_exp: 1.0,
    height_base: 500.0,
    height_falloff: 0.0,
    color: [0.0105, 0.0135, 0.0205],
};
const ARCH_X_CM: f64 = -600.0;
const ARCH_CROWN_CM: f64 = 400.0;
const LEVEL_VAULT_X_CM: f64 = -300.0;
const LANDING_EDGE_X_CM: f64 = -1_200.0;
const LANDING_CM: f64 = 500.0;
const NEARBY_CM: f64 = 130.0;
const TAKEN_LAMP: &str = "lamp_pickup";
const EMBER_GLOW: [f32; 4] = [6.0, 4.4, 3.2, 1.0];
pub(super) const LIT_LANTERN: [f32; 4] = [2.2, 1.7, 1.1, 1.0];
const LANTERN_LIGHT_AT: [f64; 3] = [-45.0, 0.0, 20.0];
const LEAVES: [(&str, &str); 2] = [
    ("door_leaf_south", "door_south_open"),
    ("door_leaf_north", "door_north_open"),
];

macro_rules! embedded {
    ($($file:literal,)*) => {
        &[$((
            $file,
            include_bytes!(concat!("../../../../assets/gen/surface/", $file)).as_slice(),
        ),)*]
    };
}

const KIT: Embedded = Embedded {
    label: "the surface kit",
    files: embedded![
        "layout.csv",
        "manifest.json",
        "meshes/brace_east_high.glb",
        "meshes/brace_east_low.glb",
        "meshes/brace_west_high.glb",
        "meshes/brace_west_low.glb",
        "meshes/broken_planks.glb",
        "meshes/cart_full.glb",
        "meshes/cart_low.glb",
        "meshes/cutting_wall.glb",
        "meshes/cutting_wall_moss.glb",
        "meshes/door_leaf_north.glb",
        "meshes/door_leaf_south.glb",
        "meshes/facade.glb",
        "meshes/ground_apron.glb",
        "meshes/ground_shed.glb",
        "meshes/handrail_flat.glb",
        "meshes/handrail_slope.glb",
        "meshes/haul_cable.glb",
        "meshes/lamp_board.glb",
        "meshes/lamp_hooks.glb",
        "meshes/landing.glb",
        "meshes/lettered_wall.glb",
        "meshes/log_stack.glb",
        "meshes/rack_lantern.glb",
        "meshes/rails_flat.glb",
        "meshes/rails_shed.glb",
        "meshes/rails_slope_a.glb",
        "meshes/rails_slope_b.glb",
        "meshes/register.glb",
        "meshes/room_shell.glb",
        "meshes/shed_corner_post.glb",
        "meshes/shed_end.glb",
        "meshes/shed_end_wide.glb",
        "meshes/shed_post.glb",
        "meshes/shed_roof_a.glb",
        "meshes/shed_roof_b.glb",
        "meshes/shed_truss.glb",
        "meshes/shed_wall_east.glb",
        "meshes/shed_wall_west.glb",
        "meshes/stair_flight.glb",
        "meshes/stove.glb",
        "meshes/stove_embers.glb",
        "meshes/stretcher.glb",
        "meshes/table.glb",
        "meshes/wall_cables.glb",
        "meshes/winch.glb",
        "meshes/window.glb",
        "normals/cutting_brick.png",
        "textures/beam.png",
        "textures/brick_moss_high.png",
        "textures/brick_moss_low.png",
        "textures/cutting_brick.png",
        "textures/cutwood.png",
        "textures/desk.png",
        "textures/earth.png",
        "textures/ember.png",
        "textures/facade.png",
        "textures/grey_boards.png",
        "textures/lamp_board.png",
        "textures/ledger.png",
        "textures/lettered.png",
        "textures/materials.json",
        "textures/pale_boards.png",
        "textures/pane.png",
        "textures/step.png",
    ],
};

struct Placed {
    piece: String,
    mesh: Arc<Mesh>,
    location: [f64; 3],
    yaw: f64,
    low: [f64; 2],
    high: [f64; 2],
}

struct Leaf {
    piece: &'static str,
    open_at: [f64; 3],
    open_yaw: f64,
}

pub(super) struct Surface {
    set: AssetSet,
    placed: Vec<Placed>,
    leaves: Vec<Leaf>,
    stove: [f64; 3],
    porch: [f64; 3],
    taken_lamp: [f64; 3],
}

pub(super) fn load(normals: &Normals) -> Surface {
    let mut set = AssetSet::load(&KIT).unwrap_or_else(|e| panic!("{e}"));
    for mesh in set.meshes.values_mut() {
        let mesh = Arc::make_mut(mesh);
        super::share_maps(mesh);
        normals.dress(mesh);
    }
    let layout = set.layout.clone().unwrap_or_default();
    let anchor = |name: &str| {
        layout
            .anchors
            .iter()
            .find(|anchor| anchor.piece == name)
            .unwrap_or_else(|| panic!("the surface layout has no anchor {name}"))
            .clone()
    };
    let mut placed = Vec::new();
    for row in &layout.rows {
        for name in &set.pieces[&row.piece] {
            let mesh = set.meshes[name].clone();
            let [low, high] = footprint(&mesh, row.location, row.yaw);
            placed.push(Placed {
                piece: row.piece.clone(),
                mesh,
                location: row.location,
                yaw: row.yaw,
                low,
                high,
            });
        }
    }
    let leaves = LEAVES
        .into_iter()
        .map(|(piece, open)| {
            let open = anchor(open);
            Leaf {
                piece,
                open_at: open.location,
                open_yaw: open.yaw,
            }
        })
        .collect();
    Surface {
        placed,
        leaves,
        stove: anchor("light_stove").location,
        porch: anchor("light_porch_lantern").location,
        taken_lamp: anchor(TAKEN_LAMP).location,
        set,
    }
}

fn footprint(mesh: &Mesh, at: [f64; 3], yaw: f64) -> [[f64; 2]; 2] {
    let (sin, cos) = yaw.to_radians().sin_cos();
    let mut low = [f64::MAX; 2];
    let mut high = [f64::MIN; 2];
    for p in mesh.primitives.iter().flat_map(|part| &part.positions) {
        let (x, y) = (f64::from(p[0]), f64::from(p[1]));
        let turned = [at[0] + x * cos - y * sin, at[1] + x * sin + y * cos];
        for axis in 0..2 {
            low[axis] = low[axis].min(turned[axis]);
            high[axis] = high[axis].max(turned[axis]);
        }
    }
    [low, high]
}

impl Surface {
    pub(super) fn textures(&self) -> impl Iterator<Item = (String, Arc<Image>)> + '_ {
        self.set
            .textures
            .iter()
            .map(|(name, texture)| (name.clone(), texture.image.clone()))
    }

    pub(super) fn materials(
        &self,
    ) -> impl Iterator<Item = (String, tickora_render::Material)> + '_ {
        self.set
            .materials
            .iter()
            .map(|(name, material)| (name.clone(), *material))
    }

    pub(super) fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        self.set.meshes.values()
    }
}

pub(super) fn shed_door(grid: &Grid) -> Option<Tile> {
    grid.marked(DOOR).first().copied()
}

pub(super) fn hidden(grid: &Grid, door: Option<Tile>, eye: Eye, tile: Tile) -> bool {
    if grid.way_down().is_none() {
        return false;
    }
    if door.is_some_and(|door| past_the_shed_door(grid, door, eye, tile)) {
        return true;
    }
    let size = f64::from(grid.tile_cm());
    let near = f64::from(grid.origin_row() - tile.row) * size;
    let far = near + size;
    let [x, _, z] = eye.location;
    if x < LANDING_EDGE_X_CM && near >= LEVEL_VAULT_X_CM {
        let fall = (z - LANDING_CM) / (LANDING_EDGE_X_CM - x);
        let past_the_landing = LANDING_CM - fall * (LEVEL_VAULT_X_CM - LANDING_EDGE_X_CM);
        if past_the_landing >= VAULT_CROWN_CM {
            return true;
        }
    }
    if x < ARCH_X_CM && near >= ARCH_X_CM && z > ARCH_CROWN_CM {
        let fall = (z - ARCH_CROWN_CM) / (ARCH_X_CM - x);
        return near > x + z / fall;
    }
    if x > ARCH_X_CM && far <= LANDING_EDGE_X_CM {
        let over_the_landing = (LANDING_CM - z) / (x - LANDING_EDGE_X_CM);
        let under_the_arch = (ARCH_CROWN_CM - z) / (x - ARCH_X_CM);
        let under_the_vault = if x > LEVEL_VAULT_X_CM {
            (VAULT_CROWN_CM - z) / (x - LEVEL_VAULT_X_CM)
        } else {
            f64::INFINITY
        };
        return over_the_landing >= under_the_arch.min(under_the_vault);
    }
    false
}

fn past_the_shed_door(grid: &Grid, door: Tile, eye: Eye, tile: Tile) -> bool {
    if tile.column <= door.column || !grid.on_surface(tile) {
        return false;
    }
    let size = f64::from(grid.tile_cm());
    let at = grid.centre(door);
    let along = (eye.location[0] - at.x.to_f64()).abs() / size;
    let across = (at.y.to_f64() - eye.location[1]) / size;
    across > 0.0 && along > across + DOOR_MARGIN_TILES
}

pub(super) fn daylight(eye: Eye) -> f32 {
    let foot = eye.location[2] - super::EYE_HEIGHT_CM;
    (foot / LANDING_CM).clamp(0.0, 1.0) as f32
}

pub(super) fn ambient(underground: [f32; 3], daylight: f32) -> [f32; 3] {
    blend(underground, DUSK, daylight)
}

pub(super) fn fog(underground: Fog, daylight: f32) -> Fog {
    let mix = |a: f32, b: f32| a + (b - a) * daylight;
    let long = |a: f64, b: f64| a + (b - a) * f64::from(daylight);
    Fog {
        start: long(underground.start, DUSK_FOG.start),
        end: long(underground.end, DUSK_FOG.end),
        density: mix(underground.density, DUSK_FOG.density),
        falloff_exp: mix(underground.falloff_exp, DUSK_FOG.falloff_exp),
        height_base: long(underground.height_base, DUSK_FOG.height_base),
        height_falloff: mix(underground.height_falloff, DUSK_FOG.height_falloff),
        color: blend(underground.color, DUSK_FOG.color, daylight),
    }
}

fn blend(from: [f32; 3], to: [f32; 3], part: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * part)
}

impl Frame<'_> {
    pub(super) fn surface(&mut self, shown: &[Tile]) {
        let surface = &self.assets.surface;
        let grid = self.grid();
        let size = f64::from(grid.tile_cm());
        let mut near: Vec<[f64; 2]> = Vec::new();
        for &tile in shown.iter().filter(|tile| grid.on_surface(**tile)) {
            let at = grid.centre(tile);
            near.push([at.x.to_f64(), at.y.to_f64()]);
        }
        if near.is_empty() {
            return;
        }
        let swing = self.mine.door().map_or(0.0, |door| {
            let part = f64::from(door.swing) / f64::from(DOOR_TUNING.swing_ticks);
            part * part * (3.0 - 2.0 * part)
        });
        let taken = self.mine.has_lamp();
        let reach = size / 2.0 + NEARBY_CM;
        for placed in &surface.placed {
            let beside = |at: &[f64; 2]| {
                (0..2).all(|axis| {
                    placed.low[axis] < at[axis] + reach && placed.high[axis] > at[axis] - reach
                })
            };
            if !near.iter().any(beside) {
                continue;
            }
            let waiting = placed.piece == "rack_lantern"
                && (0..2).all(|i| (placed.location[i] - surface.taken_lamp[i]).abs() < 1.0)
                && (placed.location[2] - surface.taken_lamp[2]).abs() < 10.0;
            if waiting && taken {
                continue;
            }
            let leaf = surface
                .leaves
                .iter()
                .find(|leaf| leaf.piece == placed.piece);
            let (location, yaw) = leaf.map_or((placed.location, placed.yaw), |leaf| {
                let at = [0, 1, 2]
                    .map(|i| placed.location[i] + (leaf.open_at[i] - placed.location[i]) * swing);
                (at, placed.yaw + (leaf.open_yaw - placed.yaw) * swing)
            });
            let mut instance = MeshInstance::new(placed.mesh.clone(), location);
            instance.rotation = Rotator::new(0.0, yaw, 0.0);
            if placed.mesh.name == "stove_embers" {
                instance.color = Some(EMBER_GLOW);
            }
            if waiting {
                instance.color = Some(LIT_LANTERN);
            }
            self.instances.push(instance);
        }
        let lantern = [0, 1, 2].map(|i| surface.taken_lamp[i] + LANTERN_LIGHT_AT[i]);
        let waiting = (!taken).then_some((lantern, [1.0, 0.68, 0.34], 1.5, 380.0));
        let fixed = [
            (surface.stove, [1.0, 0.45, 0.16], 2.6, 520.0),
            (surface.porch, [1.0, 0.7, 0.38], 2.0, 620.0),
        ];
        for (at, color, intensity, radius) in fixed.into_iter().chain(waiting) {
            let tile = tile_under(self.grid(), at[0], at[1]);
            let lights_the_view = shown.iter().any(|seen| {
                (seen.row - tile.row).abs() <= 2 && (seen.column - tile.column).abs() <= 2
            });
            if lights_the_view {
                self.lights.push(PointLight {
                    location: at,
                    color,
                    intensity,
                    attenuation_radius: radius,
                    falloff_pow: 1.0,
                    specular_color: None,
                    cast_specular: true,
                    affected_by_ssao: true,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::eye_at;

    #[test]
    fn the_lamp_room_is_drawn_only_from_where_its_door_can_show_it() {
        let grid = Grid::mine();
        let room = Tile::new(29, 5);
        let from = |row, column| eye_at(&grid, (row, column), 150.0, 0.0);
        assert!(hidden(&grid, shed_door(&grid), from(24.0, 2.62), room));
        assert!(hidden(&grid, shed_door(&grid), from(26.9, 3.0), room));
        assert!(!hidden(&grid, shed_door(&grid), from(28.0, 3.0), room));
        assert!(!hidden(&grid, shed_door(&grid), from(30.0, 3.0), room));
        assert!(!hidden(&grid, shed_door(&grid), from(30.0, 5.0), room));
        assert!(!hidden(
            &grid,
            shed_door(&grid),
            from(24.0, 2.62),
            Tile::new(29, 3)
        ));
    }

    #[test]
    fn the_shed_and_the_gallery_are_drawn_from_the_stair_and_not_from_each_other() {
        let grid = Grid::mine();
        let shed = Tile::new(28, 3);
        let gallery = Tile::new(20, 3);
        let stair = Tile::new(24, 3);
        let looking_back = |row: f64| eye_at(&grid, (row, 3.0), 180.0, 0.0);
        assert!(!hidden(&grid, shed_door(&grid), looking_back(25.0), shed));
        assert!(!hidden(&grid, shed_door(&grid), looking_back(22.6), shed));
        let looking_down = |row: f64| eye_at(&grid, (row, 3.0), 0.0, 0.0);
        assert!(hidden(&grid, shed_door(&grid), looking_down(30.0), gallery));
        assert!(!hidden(
            &grid,
            shed_door(&grid),
            looking_down(24.0),
            gallery
        ));
        for row in [21.5, 21.0, 20.0, 19.3, 17.0] {
            assert!(
                hidden(&grid, shed_door(&grid), looking_back(row), shed),
                "{row}"
            );
            assert!(
                !hidden(&grid, shed_door(&grid), looking_back(row), stair),
                "{row}"
            );
        }
    }
}
