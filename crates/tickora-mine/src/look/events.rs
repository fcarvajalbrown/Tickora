use std::sync::Arc;

use tickora_play::collapse::Stage;
use tickora_render::{FogArea, Mesh, MeshInstance, Primitive, Rotator};

use super::{
    Eye, Frame, TILE, centre, dressing, gallery, hash, in_view, laid, near, objects, opening_yaw,
    tunnel_yaw,
};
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

pub(super) const KIT_WOOD: &str = "wood_brown";
const KIT_TIMBER: &str = "look_timber";
const OLD_WOOD: &str = "timber";
const SAWN_END_M: f32 = 0.3;
const SAWN_END: [u8; 4] = [44, 42, 40, 255];
const SAWN_FACE: [u8; 4] = [104, 100, 96, 255];
const COAL_TO_M: f32 = 0.9;
const COAL_DUST: f32 = 0.5;

fn aged(mesh: &Arc<Mesh>) -> Arc<Mesh> {
    let mut mesh = Mesh::clone(mesh);
    let stand_in = laid::kit().and_then(|kit| kit.stand_in(laid::LOOSE_STONES, 0));
    let boards = stand_in.is_some_and(|made| {
        let mut parts = made.primitives.iter();
        parts.any(|part| part.material == KIT_TIMBER)
    });
    let wood = |primitive: &Primitive| primitive.material == OLD_WOOD;
    mesh.primitives.retain(|part| {
        if wood(part) {
            !boards
        } else {
            stand_in.is_none()
        }
    });
    for primitive in mesh.primitives.iter_mut().filter(|part| wood(part)) {
        primitive.material = KIT_WOOD.to_string();
        let mut colors = vec![SAWN_FACE; primitive.positions.len()];
        for corners in primitive.indices.chunks_exact(3) {
            let at = [0, 1, 2].map(|corner| primitive.positions[corners[corner] as usize]);
            let side = |a: usize, b: usize| {
                let apart: [f32; 3] = std::array::from_fn(|axis| at[a][axis] - at[b][axis]);
                apart.iter().map(|part| part * part).sum::<f32>().sqrt()
            };
            let longest = side(0, 1).max(side(1, 2)).max(side(2, 0));
            let tone = if longest < SAWN_END_M {
                SAWN_END
            } else {
                SAWN_FACE
            };
            for (corner, point) in corners.iter().zip(at) {
                let coal = 1.0 - COAL_DUST * (1.0 - point[2] / COAL_TO_M).clamp(0.0, 1.0);
                let dusted = tone.map(|part| (f32::from(part) * coal) as u8);
                colors[*corner as usize] = [dusted[0], dusted[1], dusted[2], tone[3]];
            }
        }
        primitive.colors = colors;
    }
    Arc::new(mesh)
}

pub(super) struct Events {
    rubble: [Arc<Mesh>; 2],
    rubble_vault: Arc<Mesh>,
    slab: Arc<Mesh>,
    weak_roof: Arc<Mesh>,
    weak_roof_aged: Arc<Mesh>,
    prop_aged: Arc<Mesh>,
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
            weak_roof_aged: aged(&mesh_file!(normals, "weak_roof")),
            prop_aged: dressing::of_kit_wood(&mesh_file!(normals, "prop_set")),
        }
    }

    pub(super) fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        self.rubble
            .iter()
            .chain([&self.rubble_vault, &self.slab, &self.weak_roof])
            .chain(laid::kit().map(|_| &self.prop_aged))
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
                let in_the_kit = laid::kit().is_some_and(|kit| kit.pieces(roof.tile).is_some());
                let mesh = if in_the_kit {
                    &self.assets.events.weak_roof_aged
                } else {
                    &self.assets.events.weak_roof
                };
                if !mesh.primitives.is_empty() {
                    self.place(mesh, [x, y, 0.0], yaw);
                }
                let eye = self.eye.location;
                let stones = laid::kit().filter(|_| in_the_kit).and_then(|kit| {
                    let away = (x - eye[0]).hypot(y - eye[1]);
                    kit.stand_in(laid::LOOSE_STONES, kit.level(away))
                });
                if let Some(stones) = stones {
                    self.place(stones, [x, y, 0.0], yaw);
                }
                if roof.is_propped() {
                    let (mesh, tone) = if in_the_kit {
                        (&self.assets.events.prop_aged, dressing::BOARDS_TONE)
                    } else {
                        (&self.assets.objects.prop_set, FRESH_WOOD)
                    };
                    let mut held = MeshInstance::new(mesh.clone(), [x, y, 0.0]);
                    held.rotation = Rotator::new(0.0, yaw, 0.0);
                    held.color = Some(tone);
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
        let away = (x - self.eye.location[0]).hypot(y - self.eye.location[1]);
        let near = near::near();
        self.place(near.landing.seen_from(away), [x, y, 0.0], yaw);
        self.place(near.crank.seen_from(away), [x, y, 0.0], yaw);
        let [_, mut handle] = parts.hand_winch([x, y], yaw, *self.mine.crank());
        handle.mesh = near.crank_handle.seen_from(away).clone();
        self.instances.push(handle);
        if !self.mine.cage_is_here() {
            self.place(near.gate.seen_from(away), [x, y, 0.0], yaw);
        }
        if let Some(height) = cage_height(self.mine) {
            self.place(near.cage.seen_from(away), [x, y, height], yaw);
        }
        self.point([x, y, 195.0], [0.5, 0.72, 1.0], 1.0, 420.0);
        if let Some(from_the_shaft) = self.lights.last_mut() {
            from_the_shaft.cast_specular = false;
        }
    }
}
