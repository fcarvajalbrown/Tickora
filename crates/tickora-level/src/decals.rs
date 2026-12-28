use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use tickora_assets::AssetSet;
use tickora_project::ObjectId;
use tickora_render::decal::{Reached, bumps_picture_name, cell_of};
use tickora_render::math::Vec3;
use tickora_render::{DecalBox, Image, Marks, Mesh, MeshInstance, Stain};

use crate::shape::corners_of;

const MOST_KEPT: usize = 4_096;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Decal {
    pub material: String,
    pub bounds: DecalBox,
    pub cell: u32,
    pub order: i16,
    pub opacity: f32,
    pub color: [f32; 3],
    pub onto: Vec<String>,
}

impl Decal {
    fn stain(&self, assets: &AssetSet) -> Result<Stain, String> {
        let name = &self.material;
        if name.is_empty() {
            return Err("is not drawn: it has no material yet".to_string());
        }
        let Some(look) = assets.decals.get(name) else {
            return Err(match assets.materials.contains_key(name) {
                true => format!(
                    "is not drawn: the material {name:?} is not a stain. Give it \"drawn\": \"decal\""
                ),
                false => format!("is not drawn: no material is called {name:?}"),
            });
        };
        let [columns, rows] = look.cells;
        let cells = columns * rows;
        if self.cell >= cells {
            return Err(format!(
                "is not drawn: the sheet {name:?} has the cells 0 to {}, not {}",
                cells - 1,
                self.cell
            ));
        }
        Ok(Stain {
            cell: cell_of(look.cells, self.cell),
            color: self.color,
            opacity: self.opacity * look.opacity,
            bumps: look.bumps,
            order: self.order,
            onto: (!self.onto.is_empty()).then(|| Arc::from(self.onto.as_slice())),
            ..Stain::new(name, look.paints, self.bounds)
        })
    }
}

pub(crate) fn bumps(assets: &AssetSet) -> impl Iterator<Item = (String, Arc<Image>)> {
    assets.decals.keys().filter_map(|name| {
        let image = assets.normal_maps.get(name)?;
        Some((bumps_picture_name(name), image.clone()))
    })
}

type Extent = (Vec3, Vec3);

fn extent(points: impl IntoIterator<Item = Vec3>) -> Extent {
    points.into_iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(low, high), point| {
            (
                [0, 1, 2].map(|axis| f64::min(low[axis], point[axis])),
                [0, 1, 2].map(|axis| f64::max(high[axis], point[axis])),
            )
        },
    )
}

fn box_extent(bounds: &DecalBox) -> Extent {
    let axes = bounds.across_up_off();
    let half = [0, 1, 2].map(|row| {
        (0..3)
            .map(|axis| axes[axis][row].abs() * bounds.size[axis] / 2.0)
            .sum::<f64>()
    });
    let centre = bounds.centre;
    (
        [0, 1, 2].map(|row| centre[row] - half[row]),
        [0, 1, 2].map(|row| centre[row] + half[row]),
    )
}

fn meets(one: &Extent, other: &Extent) -> bool {
    (0..3).all(|axis| one.0[axis] <= other.1[axis] && other.0[axis] <= one.1[axis])
}

type Key = (usize, [u64; 7]);

#[derive(Clone)]
struct Kept {
    mesh: Arc<Mesh>,
    stains: Vec<Stain>,
    marks: Option<Arc<Marks>>,
    reached: Vec<Reached>,
}

fn key(instance: &MeshInstance) -> Key {
    let [x, y, z] = instance.location;
    let turn = instance.rotation;
    let place = [x, y, z, turn.pitch, turn.yaw, turn.roll, instance.scale];
    (
        Arc::as_ptr(&instance.mesh) as usize,
        place.map(f64::to_bits),
    )
}

static KEPT: OnceLock<Mutex<HashMap<Key, Kept>>> = OnceLock::new();

pub(crate) fn let_go() {
    let Some(kept) = KEPT.get() else {
        return;
    };
    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
    let mut own: HashMap<usize, usize> = HashMap::new();
    for (mesh, _) in kept.keys() {
        *own.entry(*mesh).or_default() += 1;
    }
    kept.retain(|(mesh, _), known| Arc::strong_count(&known.mesh) > own[mesh]);
}

fn cut(instance: &MeshInstance, stains: Vec<Stain>) -> Kept {
    let kept = KEPT.get_or_init(Mutex::default);
    let key = key(instance);
    let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
    let same = |known: &&Kept| Arc::ptr_eq(&known.mesh, &instance.mesh) && known.stains == stains;
    if let Some(known) = kept.get(&key).filter(same) {
        return known.clone();
    }
    let (marks, reached) = Marks::cut(
        std::slice::from_ref(&instance.mesh),
        &instance.model(),
        &stains,
    );
    let made = Kept {
        mesh: instance.mesh.clone(),
        stains,
        marks: marks.map(Arc::new),
        reached,
    };
    if kept.len() >= MOST_KEPT {
        kept.clear();
    }
    kept.insert(key, made.clone());
    made
}

pub(crate) fn stick(
    meshes: &mut [(ObjectId, MeshInstance)],
    decals: &[(ObjectId, Decal)],
    assets: &AssetSet,
) -> Vec<(ObjectId, String)> {
    let mut said = Vec::new();
    let mut stains = Vec::new();
    for (id, decal) in decals {
        match decal.stain(assets) {
            Ok(stain) => stains.push((id, box_extent(&decal.bounds), stain)),
            Err(reason) => said.push((id.clone(), reason)),
        }
    }
    if stains.is_empty() {
        return said;
    }
    let mut reached = vec![Reached::default(); stains.len()];
    for (_, instance) in meshes {
        let Some(corners) = corners_of(instance) else {
            continue;
        };
        let around = extent(corners);
        let touching: Vec<usize> = (0..stains.len())
            .filter(|&at| meets(&around, &stains[at].1))
            .collect();
        if touching.is_empty() {
            continue;
        }
        let near = touching.iter().map(|&at| stains[at].2.clone()).collect();
        let made = cut(instance, near);
        instance.marks = made.marks;
        for (&at, found) in touching.iter().zip(made.reached) {
            reached[at] = reached[at].and(found);
        }
    }
    for ((id, _, _), reached) in stains.iter().zip(reached) {
        if reached == Reached::default() {
            let reason = "reaches no surface. Move it closer or make its box deeper";
            said.push(((*id).clone(), reason.to_string()));
        } else if reached.left_out > 0 {
            said.push((
                (*id).clone(),
                format!(
                    "has {} triangles, and {} are drawn. Make it smaller",
                    reached.triangles + reached.left_out,
                    reached.triangles
                ),
            ));
        }
    }
    said
}
