use std::sync::{Arc, OnceLock};

use tickora_play::collapse::Stage;
use tickora_play::{Collapse, Tile};
use tickora_render::mesh::vertex_tangents;
use tickora_render::{
    Bloom, Encode, Fog, FogArea, GoboRef, Image, Mesh, MeshInstance, PointLight, Post, Rotator,
    Scene3, ShadowResolution, SpotLight,
};

use super::gallery::{Detail, Normals, ROOF_CM, pick, timber_set};
use super::{CONTACT_SHADOWS, Eye, Lantern, SAMPLING, Sight, assets, share_maps};
use crate::component::Outcome;
use crate::creature::{Poses, mare};
use crate::dream::component::{Bell, Gangway};
use crate::dream::place::{
    GALLERY_ROWS, GATE_LEVEL, LEVEL_CM, Link, Node, Pillar, STALL_ROWS, TILE_CM,
};
use crate::dream::{Dream, GATE_TICKS, STOPS};
use crate::hands;
use crate::objects::{self, FRESH_WOOD, Grip};

const TILE: f64 = TILE_CM as f64;
const MIDDLE_CM: f64 = 13.0 * TILE;
const BOTTOM_ROW: f64 = 72.0;
const NEAR_CLIFF_CM: f64 = (BOTTOM_ROW - 39.0) * TILE;
const FAR_CLIFF_CM: f64 = (BOTTOM_ROW - 3.0) * TILE;
const CHASM_CM: f64 = (NEAR_CLIFF_CM + FAR_CLIFF_CM) / 2.0;
const GATE_CM: f64 = (GATE_LEVEL * LEVEL_CM) as f64;
const SEA_CM: f64 = -900.0;
const GIANT: f64 = 12.0;
const GIANT_TILE_CM: f64 = 300.0 * GIANT;
const EVERY_SET_CM: f64 = 1_800.0;
const DETAIL_CM: f64 = 750.0;
const STABLE_SEEN_CM: f64 = 4_200.0;
const REFLECTION_SEEN_CM: f64 = 900.0;
const REFLECTED_HEIGHT: f32 = 1.9;
const REFLECTION: [f32; 4] = [2.2, 2.6, 2.9, 1.0];
const DAYLIGHT: [f32; 4] = [1.5, 1.9, 2.4, 1.0];
const BEHIND_THE_GATE_CM: f64 = 1_300.0;
pub(crate) const FALL_CM_PER_TICK: f64 = 0.272;
const GATE_RISE_CM: f64 = 272.0;
const SEA_COLOUR: [f32; 4] = [1.1, 1.35, 1.55, 1.0];
const SEA_FLOWS: [f32; 2] = [0.045, 0.02];
const WAVES: [[f32; 4]; 3] = [
    [0.0061, 0.0024, 26.0, 1.15],
    [-0.0035, 0.0088, 15.0, 1.7],
    [0.0117, -0.0072, 8.0, 2.4],
];
const GATE_GOBO: &str = "gate";
const GATE_GOBO_SIDE: u32 = 256;
const THROUGH_THE_GATE: [[f64; 2]; 2] = [[-0.2, 0.2], [-0.7, 0.4]];
const GATE_EDGE: f64 = 0.2;
const LEDGE_MIDDLES: [i32; 6] = [5, 8, 11, 14, 17, 20];
const FOG: Fog = Fog {
    start: 500.0,
    end: 9_000.0,
    density: 0.9,
    falloff_exp: 0.8,
    height_base: SEA_CM,
    height_falloff: 0.02,
    color: [0.0016, 0.0024, 0.0035],
};
const AMBIENT: [f32; 3] = [0.0032, 0.0042, 0.0056];
const POST: Post = Post {
    bloom: Bloom {
        strength: 12.0,
        threshold: 11.2,
        width: 1.5,
        tint: [1.0, 0.95, 0.86],
    },
    grain: 0.08,
    vignette: 0.35,
    saturation: 0.75,
    mirrors: tickora_render::Mirrors::SHOWN,
    haze: tickora_render::Haze::PLAIN,
    cool_shadows: 0.0,
    smooth_edges: false,
    encode: Encode::Power,
};
const LANTERN: Lantern = Lantern {
    shut_colour: [1.0, 0.95, 0.86],
    shut_intensity: 8.0,
    shut_radius_cm: 1_300.0,
    shut_round_intensity: 0.08,
    shut_round_radius_cm: 420.0,
    open_colour: [1.0, 0.84, 0.62],
    open_intensity: 2.6,
    open_radius_cm: 900.0,
    open_round_intensity: 1.3,
    open_round_radius_cm: 800.0,
    open_round_falloff: 1.0,
    open_round_shine: 1.0,
    falloff: 1.0,
    round_falloff: 1.0,
    open_falloff: 1.0,
    open_near_soft_cm: 0.0,
    open_cone_falloff: 1.0,
    open_fov: 124.0,
    open_dip: 0.0,
    open_shadow_slope: 1.0,
    open_at_the_flame: false,
    occluded: false,
};

struct Pieces {
    pillars: [Arc<Mesh>; 3],
    spans: [Arc<Mesh>; 2],
    gangways: [Arc<Mesh>; 2],
    trestle: Arc<Mesh>,
    stump: Arc<Mesh>,
    bell: Arc<Mesh>,
    gate: Arc<Mesh>,
    winch_board: Arc<Mesh>,
    halter: Arc<Mesh>,
    hoof_mark: Arc<Mesh>,
    far_cliff: Arc<Mesh>,
    near_cliff: Arc<Mesh>,
    sea: Arc<Mesh>,
    track_bed: Arc<Mesh>,
    stalls: [Arc<Mesh>; 2],
    far_stalls: [Arc<Mesh>; 2],
    far_rail: Arc<Mesh>,
    daylight: Arc<Mesh>,
    giant_frame: Arc<Mesh>,
    giant_wall: Arc<Mesh>,
    giant_roof: Arc<Mesh>,
    reflected: Detail,
    reflected_stalls: [Arc<Mesh>; 2],
}

macro_rules! piece {
    ($normals:expr, $name:literal) => {{
        let mesh = $normals.mesh(
            $name,
            include_bytes!(concat!(
                "../../../../assets/gen/dream/meshes/",
                $name,
                ".glb"
            )),
        );
        let mut mesh = Arc::unwrap_or_clone(mesh);
        share_maps(&mut mesh);
        Arc::new(mesh)
    }};
}

fn rounded(mesh: Arc<Mesh>) -> Arc<Mesh> {
    let mut mesh = Arc::unwrap_or_clone(mesh);
    let positions: Vec<[f32; 3]> = mesh
        .primitives
        .iter()
        .flat_map(|primitive| primitive.positions.iter().copied())
        .collect();
    let mut normals: Vec<[f32; 3]> = mesh
        .primitives
        .iter()
        .flat_map(|primitive| primitive.normals.iter().copied())
        .collect();
    hands::smooth_normals(&positions, &mut normals);
    let mut smoothed = normals.into_iter();
    for primitive in &mut mesh.primitives {
        for (normal, smooth) in primitive.normals.iter_mut().zip(&mut smoothed) {
            *normal = smooth;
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

fn pieces() -> &'static Pieces {
    static PIECES: OnceLock<Pieces> = OnceLock::new();
    PIECES.get_or_init(|| {
        let normals = Normals::load();
        let far = &assets().gallery.far;
        let stalls = [
            piece!(normals, "dream_stall_a"),
            piece!(normals, "dream_stall_b"),
        ];
        let every = |meshes: &[Arc<Mesh>; 3]| [0, 1, 2].map(|i| reflected(&meshes[i]));
        Pieces {
            pillars: [
                piece!(normals, "dream_pillar_a"),
                piece!(normals, "dream_pillar_b"),
                piece!(normals, "dream_pillar_c"),
            ],
            spans: [
                piece!(normals, "dream_span_a"),
                piece!(normals, "dream_span_b"),
            ],
            gangways: [
                piece!(normals, "dream_gangway_a"),
                piece!(normals, "dream_gangway_b"),
            ],
            trestle: piece!(normals, "dream_trestle"),
            stump: piece!(normals, "dream_stump"),
            bell: piece!(normals, "dream_bell"),
            gate: piece!(normals, "dream_gate"),
            winch_board: piece!(normals, "dream_winch_board"),
            halter: piece!(normals, "dream_dropped_halter"),
            hoof_mark: piece!(normals, "dream_hoof_mark"),
            far_cliff: rounded(piece!(normals, "dream_far_cliff")),
            near_cliff: rounded(piece!(normals, "dream_near_cliff")),
            sea: piece!(normals, "dream_sea"),
            track_bed: piece!(normals, "dream_track_bed"),
            daylight: piece!(normals, "dream_daylight"),
            giant_frame: piece!(normals, "dream_giant_frame"),
            giant_wall: rounded(piece!(normals, "dream_giant_wall")),
            giant_roof: piece!(normals, "dream_giant_roof"),
            reflected: Detail {
                walls: [0, 1, 2, 3, 4].map(|i| reflected(&far.walls[i])),
                roofs: every(&far.roofs),
                sagging_roof: reflected(&far.sagging_roof),
                floors: [0, 1].map(|i| far.floors[i].clone()),
                banks: [0, 1].map(|i| reflected(&far.banks[i])),
                frames: every(&far.frames),
            },
            far_stalls: [
                piece!(normals, "dream_stall_a_far"),
                piece!(normals, "dream_stall_b_far"),
            ],
            far_rail: piece!(normals, "dream_rail_far"),
            reflected_stalls: [0, 1].map(|i| reflected(&stalls[i])),
            stalls,
        }
    })
}

fn reflected(mesh: &Mesh) -> Arc<Mesh> {
    let mut mesh = mesh.clone();
    mesh.name.push_str("_reflected");
    for primitive in &mut mesh.primitives {
        for p in &mut primitive.positions {
            p[2] *= -REFLECTED_HEIGHT;
        }
        for n in &mut primitive.normals {
            n[2] /= -REFLECTED_HEIGHT;
            let length = n[0].hypot(n[1]).hypot(n[2]).max(1e-6);
            *n = n.map(|v| v / length);
        }
        for corners in primitive.indices.chunks_exact_mut(3) {
            corners.swap(0, 1);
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

fn rolling(sea: &Mesh, seconds: f32) -> Mesh {
    let mut sea = sea.clone();
    for primitive in &mut sea.primitives {
        for ((p, n), uv) in primitive
            .positions
            .iter_mut()
            .zip(&mut primitive.normals)
            .zip(&mut primitive.uvs)
        {
            let mut slope = [0.0; 2];
            for [along, aside, height, speed] in WAVES {
                let (sin, cos) = (p[0] * along + p[1] * aside + seconds * speed).sin_cos();
                p[2] += height * sin;
                slope[0] += height * along * cos;
                slope[1] += height * aside * cos;
            }
            let length = (1.0 + slope[0] * slope[0] + slope[1] * slope[1]).sqrt();
            *n = [-slope[0] / length, -slope[1] / length, 1.0 / length];
            uv[0] += seconds * SEA_FLOWS[0];
            uv[1] += seconds * SEA_FLOWS[1];
        }
    }
    sea
}

pub(super) fn ending_pieces() -> [Arc<Mesh>; 2] {
    let pieces = pieces();
    [pieces.halter.clone(), pieces.hoof_mark.clone()]
}

pub(super) fn stock(scene: &mut Scene3) {
    let pieces = pieces();
    let meshes = pieces
        .pillars
        .iter()
        .chain(&pieces.spans)
        .chain(&pieces.gangways)
        .chain(&pieces.stalls)
        .chain(&pieces.far_stalls)
        .chain(&pieces.reflected_stalls)
        .chain(pieces.reflected.meshes())
        .chain([
            &pieces.trestle,
            &pieces.stump,
            &pieces.bell,
            &pieces.gate,
            &pieces.winch_board,
            &pieces.halter,
            &pieces.hoof_mark,
            &pieces.far_cliff,
            &pieces.near_cliff,
            &pieces.sea,
            &pieces.track_bed,
            &pieces.far_rail,
            &pieces.daylight,
            &pieces.giant_frame,
            &pieces.giant_wall,
            &pieces.giant_roof,
        ]);
    scene
        .instances
        .extend(meshes.map(|mesh| MeshInstance::new(mesh.clone(), [0.0; 3])));
}

fn middle_of(tile: Tile) -> [f64; 2] {
    [
        (BOTTOM_ROW - f64::from(tile.row) + 0.5) * TILE,
        (f64::from(tile.column) + 0.5) * TILE,
    ]
}

fn noise(a: i32, b: i32) -> u64 {
    super::hash(Tile::new(a, b), 77)
}

pub(crate) fn crank_grip(dream: &Dream) -> Grip {
    let at = dream.crank_anchor();
    let mut grip = objects::crank_grip([at.x.to_f64(), at.y.to_f64()], 180.0, *dream.crank());
    grip.at[2] += at.z.to_f64();
    grip
}

pub fn eye(dream: &Dream) -> Eye {
    let at = dream.location(dream.player());
    let player = hands::Bearer::body(dream);
    Eye {
        location: [
            at.x.to_f64(),
            at.y.to_f64(),
            at.z.to_f64() + super::EYE_HEIGHT_CM,
        ],
        yaw: f64::from(player.yaw) / 100.0,
        pitch: f64::from(player.pitch) / 100.0,
    }
}

fn moved(dream: &Dream, tick: u64, mut eye: Eye) -> Eye {
    let clock = f64::from(dream.sleep().clock);
    let stops = f64::from(STOPS);
    if clock < stops {
        eye.location[2] += 0.7 * (clock * 0.71).sin();
        eye.location[1] += 0.9 * (clock * 0.043).sin();
    } else if clock < stops + 40.0 {
        let left = 1.0 - (clock - stops) / 40.0;
        eye.location[2] += 7.0 * left * left * (clock * 1.3).sin();
        eye.pitch += 2.5 * left * (clock * 0.9).sin();
    }
    let player = hands::Bearer::body(dream);
    if player.outcome == Outcome::Fallen {
        let ticks = (tick + 1).saturating_sub(player.ended) as f64;
        let down = FALL_CM_PER_TICK / 2.0 * ticks * ticks;
        eye.location[2] = (eye.location[2] - down).max(SEA_CM + 20.0);
        eye.pitch = (eye.pitch - ticks * 1.1).max(-75.0);
    }
    eye
}

struct Set<'a> {
    dream: &'a Dream,
    eye: Eye,
    sight: Sight,
    instances: Vec<MeshInstance>,
}

impl Set<'_> {
    fn is_seen(&self, at: [f64; 3], half: [f64; 3]) -> bool {
        self.sight.meets(at, half) && self.is_through_the_mouth(at, half)
    }

    fn is_through_the_mouth(&self, at: [f64; 3], half: [f64; 3]) -> bool {
        let [x, y, _] = self.eye.location;
        let far = at[0] - half[0];
        if x >= NEAR_CLIFF_CM - 1.0 || far <= NEAR_CLIFF_CM {
            return true;
        }
        let part = (NEAR_CLIFF_CM - x) / (far - x);
        let aside = (y + (at[1] - y) * part - MIDDLE_CM).abs();
        aside <= TILE + 20.0 + half[1] * part
    }

    fn shows(&self, body: &mare::Body) -> bool {
        let [x, y, z] = body.at;
        let below = z < SEA_CM - 250.0;
        !below && self.is_seen([x, y, z + 130.0], [260.0, 260.0, 190.0])
    }

    fn away(&self, at: [f64; 2]) -> f64 {
        (at[0] - self.eye.location[0]).hypot(at[1] - self.eye.location[1])
    }

    fn put(&mut self, mesh: &Arc<Mesh>, at: [f64; 3], turn: Rotator) -> &mut MeshInstance {
        let mut instance = MeshInstance::new(mesh.clone(), at);
        instance.rotation = turn;
        self.instances.push(instance);
        self.instances.last_mut().expect("it was just pushed")
    }

    fn stand(&mut self, mesh: &Arc<Mesh>, at: [f64; 3], yaw: f64) -> &mut MeshInstance {
        self.put(mesh, at, Rotator::new(0.0, yaw, 0.0))
    }

    fn stable(&mut self, tick: u64) {
        let pieces = pieces();
        let gallery = &assets().gallery;
        let shimmer = 1.4 * (tick as f64 * 0.045).sin();
        let sway = 0.22 * (tick as f64 * 0.031).sin();
        let mut rows: Vec<i32> = (GALLERY_ROWS[0]..=GALLERY_ROWS[1]).step_by(2).collect();
        rows.push(GALLERY_ROWS[1] + 1);
        for row in rows {
            let x = (BOTTOM_ROW - f64::from(row)) * TILE;
            let at = [x, MIDDLE_CM];
            let apart = self.away(at);
            if apart > STABLE_SEEN_CM || !self.is_seen([x, MIDDLE_CM, -80.0], [160.0, 320.0, 380.0])
            {
                continue;
            }
            let detail = if apart < DETAIL_CM {
                &gallery.near
            } else {
                &gallery.far
            };
            let chance = noise(row, 0);
            let caged = row > GALLERY_ROWS[1];
            let roof = pick(&detail.roofs, chance);
            self.stand(roof, [x, MIDDLE_CM, ROOF_CM], 0.0);
            let mirrored = apart < REFLECTION_SEEN_CM;
            let below = [
                x,
                MIDDLE_CM,
                -ROOF_CM * f64::from(REFLECTED_HEIGHT) + shimmer,
            ];
            if mirrored {
                self.put(
                    pick(&pieces.reflected.roofs, chance),
                    below,
                    Rotator::new(sway, 0.0, 0.0),
                )
                .color = Some(REFLECTION);
            }
            if !caged {
                let rail = if apart < DETAIL_CM {
                    &gallery.rail
                } else {
                    &pieces.far_rail
                };
                self.stand(rail, [x, MIDDLE_CM, 1.0], 0.0);
                let turned = if chance & 4 == 0 { 0.0 } else { 180.0 };
                self.stand(&pieces.track_bed, [x, MIDDLE_CM, 0.0], turned);
            }
            for (side, yaw) in [(-1.0, 90.0), (1.0, 270.0)] {
                let edge = [x, MIDDLE_CM + side * TILE, 0.0];
                let which = noise(row, side as i32);
                if STALL_ROWS.contains(&row) {
                    let stall = (which % 2) as usize;
                    let stalls = if apart < DETAIL_CM {
                        &pieces.stalls
                    } else {
                        &pieces.far_stalls
                    };
                    self.stand(&stalls[stall], edge, yaw);
                    if mirrored {
                        self.put(
                            &pieces.reflected_stalls[stall],
                            [edge[0], edge[1], shimmer],
                            Rotator::new(0.0, yaw, sway),
                        )
                        .color = Some(REFLECTION);
                    }
                    continue;
                }
                self.stand(pick(&detail.walls, which), edge, yaw);
                let under = [edge[0], edge[1], shimmer];
                let turn = Rotator::new(0.0, yaw, sway);
                if mirrored {
                    self.put(pick(&pieces.reflected.walls, which), under, turn)
                        .color = Some(REFLECTION);
                }
                self.stand(pick(&detail.banks, which >> 3), edge, yaw);
                if mirrored {
                    self.put(pick(&pieces.reflected.banks, which >> 3), under, turn)
                        .color = Some(REFLECTION);
                }
            }
            if STALL_ROWS.contains(&row) || caged {
                continue;
            }
            let sets: &[i32] = if apart < EVERY_SET_CM {
                &[-1, 1]
            } else {
                &[-1]
            };
            for &step in sets {
                let (frame, turned) = timber_set(Tile::new(row, 3), step);
                let along = x + f64::from(step) * 75.0;
                self.stand(&detail.frames[frame], [along, MIDDLE_CM, 0.0], turned);
                if mirrored {
                    self.put(
                        &pieces.reflected.frames[frame],
                        [along, MIDDLE_CM, shimmer],
                        Rotator::new(0.0, turned, 0.0),
                    )
                    .color = Some(REFLECTION);
                }
            }
        }
        self.cage();
    }

    fn cage(&mut self) {
        let parts = &assets().objects;
        let at = [(BOTTOM_ROW - 70.0) * TILE, MIDDLE_CM, 0.0];
        if self.away([at[0], at[1]]) > STABLE_SEEN_CM || !self.is_seen(at, [200.0, 200.0, 320.0]) {
            return;
        }
        self.stand(&parts.lift, at, 0.0);
        self.stand(&parts.lift_landing, at, 0.0);
        if self.dream.is_arriving() {
            self.stand(&parts.lift_gate, at, 0.0);
        }
    }

    fn cavern(&mut self, tick: u64) {
        let pieces = pieces();
        let sea = Arc::new(rolling(&pieces.sea, tick as f32 / 60.0));
        self.stand(&sea, [CHASM_CM, MIDDLE_CM, SEA_CM], 0.0).color = Some(SEA_COLOUR);
        self.stand(&pieces.near_cliff, [NEAR_CLIFF_CM, MIDDLE_CM, 0.0], 0.0);
        self.stand(&pieces.far_cliff, [FAR_CLIFF_CM, MIDDLE_CM, 0.0], 180.0);
        for half in [-0.5, 0.5] {
            let x = CHASM_CM + half * GIANT_TILE_CM;
            self.stand(
                &pieces.giant_roof,
                [x, MIDDLE_CM, SEA_CM + ROOF_CM * GIANT],
                0.0,
            );
            for (side, yaw) in [(-1.0, 90.0), (1.0, 270.0)] {
                let y = MIDDLE_CM + side * GIANT_TILE_CM / 2.0;
                self.stand(&pieces.giant_wall, [x, y, SEA_CM], yaw);
            }
        }
        for step in -2..=2 {
            let x = CHASM_CM + f64::from(step) * 1_200.0;
            let turned = if step % 2 == 0 { 0.0 } else { 180.0 };
            self.stand(&pieces.giant_frame, [x, MIDDLE_CM, SEA_CM], turned);
        }
    }

    fn ledges(&mut self) {
        for (row, height) in [(38, 0.0), (5, GATE_CM)] {
            for (index, column) in LEDGE_MIDDLES.into_iter().enumerate() {
                let [x, y] = middle_of(Tile::new(row, column));
                self.pillar([x, y, height], noise(row, index as i32));
            }
        }
        for pillar in &self.dream.place().pillars {
            let [x, y] = middle_of(pillar.middle);
            let height = f64::from(pillar.level * LEVEL_CM);
            self.pillar([x, y, height], noise(pillar.lane, pillar.rank));
        }
    }

    fn pillar(&mut self, at: [f64; 3], chance: u64) {
        let middle = [at[0], at[1], at[2] - 700.0];
        if self.is_seen(middle, [250.0, 250.0, 710.0]) {
            let turn = f64::from((chance >> 4) as u32 % 4) * 90.0;
            self.stand(pick(&pieces().pillars, chance), at, turn);
        }
    }

    fn bells(&mut self) {
        let pieces = pieces();
        let states: Vec<Bell> = self.dream.bells().copied().collect();
        for state in states {
            let pillar: Pillar = self.dream.place().pillars[state.pillar];
            let [x, y] = middle_of(pillar.bell);
            let [to_x, to_y] = middle_of(pillar.middle);
            let height = f64::from(pillar.level * LEVEL_CM);
            if !self.is_seen([x, y, height + 120.0], [110.0, 110.0, 140.0]) {
                continue;
            }
            let yaw = (to_y - y).atan2(to_x - x).to_degrees();
            self.stand(&pieces.stump, [x, y, height], yaw);
            let (sin, cos) = yaw.to_radians().sin_cos();
            let hung = [x + 50.0 * cos, y + 50.0 * sin, height + 219.0];
            let since = f64::from(state.since);
            let swing = if state.rung {
                38.0 * (-since / 130.0).exp() * (since * 0.14).sin()
            } else {
                0.0
            };
            self.put(&pieces.bell, hung, Rotator::new(swing, yaw, 0.0));
        }
    }

    fn links(&mut self, tick: u64) {
        let states: Vec<Gangway> = self.dream.gangways().copied().collect();
        for (index, link) in self.dream.place().links.iter().enumerate() {
            let fall = states
                .iter()
                .find(|state| state.link == index)
                .map(|state| state.fall);
            self.link(link, fall, tick);
        }
    }

    fn height_of(&self, node: Node) -> f64 {
        let level = match node {
            Node::Ledge => 0,
            Node::GateLedge => GATE_LEVEL,
            Node::Pillar(index) => self.dream.place().pillars[index].level,
        };
        f64::from(level * LEVEL_CM)
    }

    fn link(&mut self, link: &Link, fall: Option<Collapse>, tick: u64) {
        let pieces = pieces();
        let yaw = if link.along_x { 0.0 } else { 90.0 };
        let [from, to] = link.ends.map(|end| self.height_of(end));
        let count = link.tiles.len();
        let pitch = (to - from).atan2(count as f64 * TILE).to_degrees();
        let (down, shake, tilt) = match fall {
            Some(fall) if fall.stage == Stage::Fallen => {
                let ticks = f64::from(fall.ticks);
                (FALL_CM_PER_TICK / 2.0 * ticks * ticks, 0.0, ticks)
            }
            Some(fall) if fall.stage == Stage::Cracking => {
                (3.0, 1.6 * (tick as f64 * 1.9).sin(), 0.0)
            }
            _ => (0.0, 0.0, 0.0),
        };
        if down > 1_500.0 {
            return;
        }
        let middle = count / 2;
        for (order, tile) in link.tiles.iter().enumerate() {
            let [x, y] = middle_of(*tile);
            let step = if link.along_x {
                count - 1 - order
            } else {
                order
            };
            let part = (step as f64 + 0.5) / count as f64;
            let height = from + (to - from) * part;
            let loose = 1.0 + 0.12 * ((order * 7) % 5) as f64;
            let at = [x, y, height - down * loose + shake];
            let chance = noise(tile.row, tile.column);
            if fall.is_some()
                && order == middle
                && self.is_seen([x, y, at[2] - 650.0], [160.0, 160.0, 680.0])
            {
                let lean = Rotator::new(tilt * 0.35, yaw, tilt * 0.2);
                self.put(&pieces.trestle, [at[0], at[1], at[2] - 4.0], lean);
            }
            if !self.is_seen(at, [130.0, 130.0, 120.0]) {
                continue;
            }
            if fall.is_none() {
                let turn = if chance.is_multiple_of(2) { 0.0 } else { 180.0 };
                let pitch = if turn == 0.0 { pitch } else { -pitch };
                self.put(
                    pick(&pieces.spans, chance >> 2),
                    at,
                    Rotator::new(pitch, yaw + turn, 0.0),
                );
                continue;
            }
            let spin = if order % 2 == 0 { 1.0 } else { -1.0 };
            let turn = Rotator::new(pitch + tilt * 0.6 * spin, yaw, tilt * 0.9 * spin);
            self.put(pick(&pieces.gangways, chance), at, turn);
            let is_end = order == 0 || order == count - 1;
            if is_end && fall.is_some_and(|fall| fall.is_propped()) {
                self.end_prop(link, *tile, order == 0, height);
            }
        }
    }

    fn end_prop(&mut self, link: &Link, tile: Tile, first: bool, height: f64) {
        let prop = &assets().objects.prop;
        let [x, y] = middle_of(tile);
        let out = if first { 1.0 } else { -1.0 };
        let (along, across) = (out * 82.0, 62.0);
        let foot = if link.along_x {
            [x + along, y + across, height - 25.0]
        } else {
            [x + across, y - along, height - 25.0]
        };
        self.stand(prop, foot, 0.0).color = Some(FRESH_WOOD);
    }

    fn gate(&mut self) {
        let pieces = pieces();
        let gate = self.dream.gate();
        let risen = f64::from(gate.wound) / f64::from(GATE_TICKS) * GATE_RISE_CM;
        self.stand(
            &pieces.gate,
            [FAR_CLIFF_CM + 14.0, MIDDLE_CM, GATE_CM + risen],
            180.0,
        );
        self.stand(
            &pieces.daylight,
            [FAR_CLIFF_CM + 352.0, MIDDLE_CM, 0.0],
            180.0,
        )
        .color = Some(DAYLIGHT);
        let at = self.dream.crank_anchor();
        let place = [at.x.to_f64(), at.y.to_f64()];
        self.stand(
            &pieces.winch_board,
            [FAR_CLIFF_CM + 3.0, place[1] + 122.0, GATE_CM],
            180.0,
        );
        for mut part in assets()
            .objects
            .hand_winch(place, 180.0, *self.dream.crank())
        {
            part.location[2] += at.z.to_f64();
            self.instances.push(part);
        }
    }
}

fn daylight() -> SpotLight {
    let from = [
        FAR_CLIFF_CM + BEHIND_THE_GATE_CM,
        MIDDLE_CM,
        GATE_CM + 440.0,
    ];
    let to = [CHASM_CM, MIDDLE_CM, 150.0];
    let pitch = (to[2] - from[2]).atan2(from[0] - to[0]).to_degrees();
    let mut light = SpotLight::new(from, Rotator::new(pitch, 180.0, 0.0));
    light.color = [0.62, 0.8, 1.0];
    light.intensity = 150.0;
    light.attenuation_radius = 9_000.0;
    light.fov = 60.0;
    light.cast_shadows = true;
    light.falloff_pow = 1.6;
    light.gobo = Some(GoboRef::still(GATE_GOBO));
    light.near_plane = BEHIND_THE_GATE_CM - 300.0;
    light.shadow_resolution = ShadowResolution::High;
    light.haze = 0.00012;
    light
}

fn gate_glow(across: f64, up: f64) -> f64 {
    [across, up]
        .into_iter()
        .zip(THROUGH_THE_GATE)
        .map(|(at, [low, high])| {
            let inside = ((at - low).min(high - at) / GATE_EDGE).clamp(0.0, 1.0);
            inside * inside * (3.0 - 2.0 * inside)
        })
        .product()
}

pub(super) fn gate_gobo() -> (String, Vec<Arc<Image>>) {
    let half = f64::from(GATE_GOBO_SIDE) / 2.0;
    let pixels = (0..GATE_GOBO_SIDE)
        .flat_map(|row| (0..GATE_GOBO_SIDE).map(move |column| (row, column)))
        .flat_map(|(row, column)| {
            let across = (f64::from(column) + 0.5 - half) / half;
            let up = (half - f64::from(row) - 0.5) / half;
            let byte = (gate_glow(across, up).powf(1.0 / 2.2) * 255.0).round() as u8;
            [byte, byte, byte, 255]
        })
        .collect();
    let image = Image {
        width: GATE_GOBO_SIDE,
        height: GATE_GOBO_SIDE,
        pixels,
    };
    (GATE_GOBO.to_string(), vec![Arc::new(image)])
}

fn fill(location: [f64; 3], color: [f32; 3], intensity: f32, radius: f64) -> PointLight {
    PointLight {
        location,
        color,
        intensity,
        attenuation_radius: radius,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
        kept_in: None,
    }
}

fn sea_mist() -> FogArea {
    let half = GIANT_TILE_CM / 2.0;
    let mut mist = FogArea::new(
        [NEAR_CLIFF_CM, MIDDLE_CM - half, SEA_CM - 60.0],
        [FAR_CLIFF_CM, MIDDLE_CM + half, SEA_CM + 420.0],
    );
    mist.end = 1_500.0;
    mist.density = 0.75;
    mist.color = [0.0042, 0.0060, 0.0080];
    mist
}

fn murk() -> FogArea {
    let mut murk = FogArea::new(
        [
            0.0,
            MIDDLE_CM - 300.0,
            -ROOF_CM * f64::from(REFLECTED_HEIGHT) - 40.0,
        ],
        [NEAR_CLIFF_CM, MIDDLE_CM + 300.0, -1.5],
    );
    murk.end = 900.0;
    murk.density = 0.8;
    murk.falloff_exp = 0.6;
    murk.color = [0.0052, 0.0072, 0.0085];
    murk
}

pub fn scene(dream: &Dream, tick: u64, eye: Eye, poses: Poses) -> Scene3 {
    if let Some(since) = dream.shows_the_last_picture(tick) {
        return super::ending::scene(dream.beast_fell(), since, tick);
    }
    let eye = moved(dream, tick, eye);
    let mut set = Set {
        dream,
        eye,
        sight: Sight::of(eye),
        instances: Vec::new(),
    };
    let dark = dream.is_dark() || dream.sleep().clock < STOPS;
    let her = mare::Body::of(dream, tick, eye.location).filter(|body| set.shows(body));
    set.stable(tick);
    if !dark {
        set.cavern(tick);
        set.ledges();
        set.bells();
        set.links(tick);
        set.gate();
    }
    let assets = assets();
    let mut scene = Scene3 {
        background: [0, 0, 0, 255],
        ambient: if dark { [0.0008; 3] } else { AMBIENT },
        exposure: exposure(dream, tick),
        white_point: 11.2,
        instances: set.instances,
        textures: assets.textures.clone(),
        gobos: assets.gobos.clone(),
        materials: assets.materials.clone(),
        sampling: SAMPLING,
        fog: FOG,
        post: POST,
        ssao: CONTACT_SHADOWS,
        tick,
        ..Scene3::new(eye.camera())
    };
    scene.fog_areas.push(murk());
    if !dark {
        scene.spots.push(daylight());
        scene.fog_areas.push(sea_mist());
        scene.lights.push(fill(
            [FAR_CLIFF_CM + 120.0, MIDDLE_CM, GATE_CM + 380.0],
            [0.62, 0.8, 1.0],
            5.0,
            1_300.0,
        ));
        for side in [-1.0, 1.0] {
            scene.lights.push(fill(
                [CHASM_CM + side * 400.0, MIDDLE_CM + side * 1_250.0, 950.0],
                [0.5, 0.68, 1.0],
                10.0,
                3_600.0,
            ));
        }
    }
    if let Some(body) = her {
        match poses {
            Poses::Drawn => mare::appear(&mut scene, &body),
            Poses::LeftToTheCaller => mare::stand_in(&mut scene, &body),
        }
    }
    lantern(&mut scene, dream, tick, eye);
    scene
}

const NEARLY_BLACK: f32 = 1e-8;

fn exposure(dream: &Dream, tick: u64) -> f32 {
    let player = hands::Bearer::body(dream);
    let since = (tick + 1).saturating_sub(player.ended) as f32;
    match player.outcome {
        Outcome::Escaped => 1.0 + since * since * 0.004,
        _ => (dream.sleep().clock as f32 / 60.0).clamp(NEARLY_BLACK, 1.0),
    }
}

fn lantern(scene: &mut Scene3, dream: &Dream, tick: u64, eye: Eye) {
    let lamp = dream.lamp();
    let on = lamp.shines() && !dream.is_dark();
    scene
        .lights
        .push(fill(eye.location, [0.55, 0.65, 0.85], 0.16, 550.0));
    if on {
        let charge = super::lamp_brightness(lamp.charge);
        let (beam, glow) = super::beam(dream, tick, eye, charge, &LANTERN);
        let mut wet = fill(
            [eye.location[0], eye.location[1], -eye.location[2] * 0.8],
            LANTERN.shut_colour,
            0.5 * charge,
            520.0,
        );
        wet.affected_by_ssao = false;
        scene.spots.push(beam);
        scene.lights.push(glow);
        if hands::Bearer::body(dream).outcome == Outcome::Playing
            && dream.grid().has_mark(dream.player_tile(), "water")
        {
            scene.lights.push(wet);
        }
    }
    hands::add(scene, dream, tick, eye, on);
}
