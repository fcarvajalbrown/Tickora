use std::sync::Arc;

use tickora_play::collapse::Stage;
use tickora_render::{FogArea, Mesh, MeshInstance, Rotator};

use super::{Eye, Frame, TILE, centre, gallery, hash, in_view, objects, opening_yaw, tunnel_yaw};
use crate::component::{Collapse, Outcome};
use crate::grid::{Grid, Tile, WEAK_ROOF};
use crate::objects::FRESH_WOOD;
use crate::power::HOIST_TUNING;
use crate::sim::Mine;

const DROP_TICKS: f64 = 22.0;
const HEAP_TICKS: f64 = 30.0;
const HEAP_BURIED_CM: f64 = 260.0;
const DUST_TICKS: f64 = 600.0;
const DUST_RISE_TICKS: f64 = 12.0;
const DUST_DENSITY: f64 = 0.93;
const DUST_COLOUR: [f32; 3] = [0.012, 0.011, 0.009];
const DUST_HEIGHT_CM: f64 = 260.0;
const SHAKE_TICKS: f64 = 50.0;
const SHAKE_REACH_CM: f64 = 2_400.0;
const SHAKE_DEGREES: f64 = 1.1;
const CRACK_SHAKE: f64 = 0.16;
const CAGE_DROP_CM: f64 = 900.0;
const CAGE_HIDDEN_CM: f64 = 260.0;
const SLABS: [([f64; 2], f64, f64); 5] = [
    ([-70.0, -60.0], 0.0, 20.0),
    ([40.0, 50.0], 3.0, 130.0),
    ([85.0, -35.0], 6.0, 75.0),
    ([-30.0, 80.0], 9.0, 200.0),
    ([0.0, -10.0], 5.0, 310.0),
];

pub(super) struct Events {
    rubble: [Arc<Mesh>; 2],
    rubble_vault: Arc<Mesh>,
    slab: Arc<Mesh>,
    weak_roof: Arc<Mesh>,
    weak_wall: [Arc<Mesh>; 2],
    pub(super) coal_lump: Arc<Mesh>,
    pub(super) coal_pile: Arc<Mesh>,
}

macro_rules! mesh_file {
    ($normals:ident, $name:literal) => {
        $normals.mesh(
            $name,
            include_bytes!(concat!(
                "../../../../assets/gen/mine/meshes/",
                $name,
                ".glb"
            )),
        )
    };
}

impl Events {
    pub(super) fn load(normals: &gallery::Normals) -> Events {
        Events {
            rubble: [
                mesh_file!(normals, "rubble_a"),
                mesh_file!(normals, "rubble_b"),
            ],
            rubble_vault: mesh_file!(normals, "rubble_vault"),
            slab: mesh_file!(normals, "rubble_slab"),
            weak_roof: mesh_file!(normals, "weak_roof"),
            weak_wall: [
                mesh_file!(normals, "weak_wall_open"),
                mesh_file!(normals, "weak_wall"),
            ],
            coal_lump: mesh_file!(normals, "coal_lump"),
            coal_pile: mesh_file!(normals, "coal_pile"),
        }
    }

    pub(super) fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        self.rubble
            .iter()
            .chain([
                &self.rubble_vault,
                &self.slab,
                &self.weak_roof,
                &self.coal_lump,
                &self.coal_pile,
            ])
            .chain(&self.weak_wall)
    }

    pub(super) fn weak_wall(&self, whole: bool) -> &Arc<Mesh> {
        &self.weak_wall[usize::from(whole)]
    }
}

pub(super) fn beside_seen(seen: &[Tile], tile: Tile) -> bool {
    seen.contains(&tile) || tile.neighbours().iter().any(|next| seen.contains(next))
}

fn heap_depth(ticks: u32) -> f64 {
    let left = 1.0 - (f64::from(ticks) / HEAP_TICKS).min(1.0);
    HEAP_BURIED_CM * left * left
}

fn slab_height(ticks: u32, delay: f64, roof: f64) -> f64 {
    let fallen = ((f64::from(ticks) - delay) / DROP_TICKS).clamp(0.0, 1.0);
    roof * (1.0 - fallen * fallen)
}

pub(super) fn cage_height(mine: &Mine) -> Option<f64> {
    let travelled = f64::from(mine.hoist().travelled);
    let left = 1.0 - travelled / f64::from(HOIST_TUNING.travel_ticks);
    let height = CAGE_DROP_CM * left.max(0.0);
    (height < CAGE_HIDDEN_CM).then_some(height)
}

pub(super) fn shaken(mine: &Mine, tick: u64, mut eye: Eye) -> Eye {
    let playing = mine.outcome() == Outcome::Playing;
    let force: f64 = mine
        .roofs()
        .map(|roof| {
            let strength = match roof.stage {
                Stage::Standing | Stage::Propped => 0.0,
                Stage::Cracking if playing => CRACK_SHAKE,
                Stage::Cracking => 0.0,
                Stage::Fallen => (1.0 - f64::from(roof.ticks) / SHAKE_TICKS).max(0.0),
            };
            let [x, y] = centre(mine.grid(), roof.tile);
            let apart = (x - eye.location[0]).hypot(y - eye.location[1]);
            strength * (1.0 - apart / SHAKE_REACH_CM).max(0.0)
        })
        .fold(0.0, f64::max);
    if force > 0.0 {
        let time = tick as f64;
        eye.pitch += SHAKE_DEGREES * force * (time * 1.9).sin();
        eye.yaw += SHAKE_DEGREES * force * 0.6 * (time * 2.7 + 1.0).sin();
        eye.pitch = eye.pitch.clamp(-89.0, 89.0);
    }
    eye
}

fn dust_over(grid: &Grid, roof: &Collapse) -> Option<FogArea> {
    if roof.stage != Stage::Fallen {
        return None;
    }
    let age = f64::from(roof.ticks);
    let left = (1.0 - age / DUST_TICKS).max(0.0) * (age / DUST_RISE_TICKS).min(1.0);
    if left <= 0.0 {
        return None;
    }
    let [x, y] = centre(grid, roof.tile);
    let floor = grid.floor_height(grid.centre(roof.tile).x, grid.centre(roof.tile).y);
    let floor = floor.to_f64();
    let along = tunnel_yaw(grid, roof.tile).unwrap_or(0.0).to_radians();
    let reach = TILE * (0.8 + 0.7 * (age / 90.0).min(1.0));
    let (sin, cos) = along.sin_cos();
    let half = [
        cos.abs() * reach + sin.abs() * TILE / 2.0,
        sin.abs() * reach + cos.abs() * TILE / 2.0,
    ];
    let mut dust = FogArea::new(
        [x - half[0], y - half[1], floor - 120.0],
        [x + half[0], y + half[1], floor + DUST_HEIGHT_CM],
    );
    dust.end = 420.0;
    dust.density = (DUST_DENSITY * left) as f32;
    dust.color = DUST_COLOUR;
    Some(dust)
}

pub(super) fn dust(mine: &Mine, seen: &[Tile]) -> Vec<FogArea> {
    mine.roofs()
        .filter(|roof| beside_seen(seen, roof.tile))
        .filter_map(|roof| dust_over(mine.grid(), roof))
        .collect()
}

impl Frame<'_> {
    pub(super) fn roofs(&mut self, seen: &[Tile], shown: &[Tile]) {
        let mine = self.mine;
        for roof in mine.roofs() {
            if !beside_seen(seen, roof.tile) {
                continue;
            }
            let entrance = mine.grid().arch() == Some(roof.tile);
            if roof.is_fallen() {
                if !entrance && in_view(self.grid(), &self.sight, roof.tile) {
                    self.tunnel(roof.tile);
                }
                self.heap(roof, entrance);
            } else if self.grid().has_mark(roof.tile, WEAK_ROOF) && shown.contains(&roof.tile) {
                let [x, y] = centre(self.grid(), roof.tile);
                let yaw = tunnel_yaw(self.grid(), roof.tile).unwrap_or(0.0);
                let mesh = &self.assets.events.weak_roof;
                self.place(mesh, [x, y, 0.0], yaw);
                if roof.is_propped() {
                    let mesh = self.assets.objects.prop_set.clone();
                    let mut held = MeshInstance::new(mesh, [x, y, 0.0]);
                    held.rotation = Rotator::new(0.0, yaw, 0.0);
                    held.color = Some(FRESH_WOOD);
                    self.instances.push(held);
                }
            }
        }
    }

    fn heap(&mut self, roof: &Collapse, entrance: bool) {
        let events = &self.assets.events;
        let [x, y] = centre(self.grid(), roof.tile);
        let yaw = if entrance {
            0.0
        } else {
            tunnel_yaw(self.grid(), roof.tile).unwrap_or(0.0)
        };
        let mesh = if entrance {
            &events.rubble_vault
        } else {
            &events.rubble[(hash(roof.tile, 3) % 2) as usize]
        };
        let mut heap = MeshInstance::new(mesh.clone(), [x, y, -heap_depth(roof.ticks)]);
        heap.rotation = Rotator::new(0.0, yaw, 0.0);
        self.instances.push(heap);
        let top = gallery::roof_cm(self.grid(), roof.tile);
        for ([along, across], delay, turn) in SLABS {
            let height = slab_height(roof.ticks, delay, top);
            if height <= 0.0 {
                continue;
            }
            let [sx, sy] = gallery::offset([x, y], yaw, along, across);
            let mut slab = MeshInstance::new(events.slab.clone(), [sx, sy, height]);
            slab.rotation = Rotator::new(height * 0.3, turn, height * 0.2);
            self.instances.push(slab);
        }
    }

    pub(super) fn lift(&mut self, seen: &[Tile]) {
        let at = self.mine.location(self.mine.lift());
        let tile = self.grid().tile_at(at.x, at.y);
        if !beside_seen(seen, tile) {
            return;
        }
        let [x, y] = [at.x.to_f64(), at.y.to_f64()];
        let yaw = opening_yaw(self.grid(), tile);
        let parts: &objects::Objects = &self.assets.objects;
        self.place(&parts.lift_landing, [x, y, 0.0], yaw);
        self.instances
            .extend(parts.hand_winch([x, y], yaw, *self.mine.crank()));
        if !self.mine.cage_is_here() {
            self.place(&parts.lift_gate, [x, y, 0.0], yaw);
        }
        if let Some(height) = cage_height(self.mine) {
            self.place(&parts.lift, [x, y, height], yaw);
        }
        self.point([x, y, 195.0], [0.5, 0.72, 1.0], 2.2, 420.0);
    }
}
