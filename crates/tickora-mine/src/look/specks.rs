use std::sync::{Arc, OnceLock};

use tickora_render::{DrawnIn, Mesh, MeshInstance, Primitive};

pub(super) const REACH_CM: f64 = 1_000.0;
const SPECKS: u32 = 120;
const BOX_CM: [f32; 2] = [240.0, 240.0];
const SIZE_CM: [f32; 2] = [0.15, 0.42];
const COLOUR: [f32; 4] = [0.55, 0.5, 0.42, 1.0];
const FALL_CM_A_TICK: f64 = 0.035;
const SWAY_CM: f64 = 3.0;
const SWAY_TICKS: f64 = 420.0;
const CORNERS: [[f32; 3]; 4] = [
    [1.0, 1.0, 1.0],
    [1.0, -1.0, -1.0],
    [-1.0, 1.0, -1.0],
    [-1.0, -1.0, 1.0],
];
const FACES: [[usize; 3]; 4] = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];

struct Lot(u64);

impl Lot {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
}

fn cloud() -> Mesh {
    let mut lot = Lot(0x5eed_d057);
    let mut primitive = Primitive {
        material: "dust_speck".to_string(),
        base_color: COLOUR,
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        colors: Vec::new(),
        indices: Vec::new(),
        normal_map: None,
    };
    for _ in 0..SPECKS {
        let middle = [
            (lot.next() - 0.5) * BOX_CM[0],
            (lot.next() - 0.5) * BOX_CM[0],
            lot.next() * BOX_CM[1],
        ];
        let size = SIZE_CM[0] + (SIZE_CM[1] - SIZE_CM[0]) * lot.next() * lot.next();
        for face in FACES {
            let corners = face.map(|at| CORNERS[at]);
            let normal = [0, 1, 2].map(|axis| {
                let sum: f32 = corners.iter().map(|corner| corner[axis]).sum();
                sum / 3.0_f32.sqrt()
            });
            for corner in corners {
                primitive.indices.push(primitive.positions.len() as u32);
                primitive
                    .positions
                    .push([0, 1, 2].map(|axis| middle[axis] + size * corner[axis]));
                primitive.normals.push(normal);
                primitive.uvs.push([0.0, 0.0]);
                primitive.colors.push([255; 4]);
            }
        }
    }
    Mesh {
        name: "dust_specks".to_string(),
        primitives: vec![primitive],
    }
}

pub(super) fn under(lamp: [f64; 3], tick: u64) -> [MeshInstance; 2] {
    static CLOUD: OnceLock<Arc<Mesh>> = OnceLock::new();
    let mesh = CLOUD.get_or_init(|| Arc::new(cloud()));
    let high = f64::from(BOX_CM[1]);
    let fallen = (tick as f64 * FALL_CM_A_TICK) % high;
    let sway = SWAY_CM * (tick as f64 / SWAY_TICKS * std::f64::consts::TAU).sin();
    [0.0, high].map(|lift| {
        let mut instance =
            MeshInstance::new(mesh.clone(), [lamp[0] + sway, lamp[1], lift - fallen]);
        instance.drawn_in = DrawnIn::Picture;
        instance
    })
}
