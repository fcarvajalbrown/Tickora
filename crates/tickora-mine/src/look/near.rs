use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use tickora_assets::{AssetSet, Embedded};
use tickora_render::{Image, Material, Mesh};

use super::gallery::Normals;
use crate::shared;

const CLOSE_CM: f64 = 420.0;

macro_rules! embedded {
    ($($file:literal,)*) => {
        &[$((
            $file,
            include_bytes!(concat!("../../../../assets/gen/near/", $file)).as_slice(),
        ),)*]
    };
}

const NEAR: Embedded = Embedded {
    label: "the things near the eye",
    files: embedded![
        "materials/near_can.material.json",
        "materials/near_iron.material.json",
        "materials/near_wagon.material.json",
        "meshes/near_cage.glb",
        "meshes/near_cage_far.glb",
        "meshes/near_can.glb",
        "meshes/near_can_far.glb",
        "meshes/near_crank.glb",
        "meshes/near_crank_far.glb",
        "meshes/near_crank_handle.glb",
        "meshes/near_crank_handle_far.glb",
        "meshes/near_gate.glb",
        "meshes/near_gate_far.glb",
        "meshes/near_landing.glb",
        "meshes/near_landing_far.glb",
        "meshes/near_wagon_wreck.glb",
        "meshes/near_wagon_wreck_far.glb",
        "normals/near_can.jpg",
        "normals/near_iron.jpg",
        "normals/near_wagon.jpg",
        "textures/near_can.jpg",
        "textures/near_can_surface.jpg",
        "textures/near_iron.jpg",
        "textures/near_iron_surface.jpg",
        "textures/near_wagon.jpg",
        "textures/near_wagon_surface.jpg",
    ],
};

pub(crate) struct Thing {
    pub close: Arc<Mesh>,
    pub far: Arc<Mesh>,
}

impl Thing {
    pub fn seen_from(&self, away_cm: f64) -> &Arc<Mesh> {
        if away_cm < CLOSE_CM {
            &self.close
        } else {
            &self.far
        }
    }
}

pub(crate) struct Near {
    pub can: Thing,
    pub cage: Thing,
    pub crank: Thing,
    pub crank_handle: Thing,
    pub gate: Thing,
    pub landing: Thing,
    pub wagon: Thing,
    pub textures: BTreeMap<String, Arc<Image>>,
    pub materials: BTreeMap<String, Material>,
}

impl Near {
    pub fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        [
            &self.can,
            &self.cage,
            &self.crank,
            &self.crank_handle,
            &self.gate,
            &self.landing,
            &self.wagon,
        ]
        .into_iter()
        .flat_map(|thing| [&thing.close, &thing.far])
    }
}

pub(crate) fn near() -> &'static Near {
    static NEAR_THINGS: OnceLock<Near> = OnceLock::new();
    NEAR_THINGS.get_or_init(load)
}

fn load() -> Near {
    let normals = Normals::load();
    let set = AssetSet::load_what_works(&NEAR).with_normal_maps();
    let mesh = |name: String| {
        let found = set
            .mesh(&name)
            .unwrap_or_else(|e| panic!("embedded {name}.glb: {e}"));
        let mut mesh = Mesh::clone(found);
        normals.dress(&mut mesh);
        for primitive in &mut mesh.primitives {
            shared::normal_map(primitive);
        }
        Arc::new(mesh)
    };
    let thing = |name: &str| Thing {
        close: mesh(name.to_string()),
        far: mesh(format!("{name}_far")),
    };
    Near {
        can: thing("near_can"),
        cage: thing("near_cage"),
        crank: thing("near_crank"),
        crank_handle: thing("near_crank_handle"),
        gate: thing("near_gate"),
        landing: thing("near_landing"),
        wagon: thing("near_wagon_wreck"),
        textures: (set.textures.iter())
            .map(|(name, texture)| (name.clone(), texture.image.clone()))
            .collect(),
        materials: (set.materials.iter())
            .filter(|(name, _)| set.textures.contains_key(*name))
            .map(|(name, material)| (name.clone(), *material))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::real_surface;

    const CLOSE_TRIANGLES: usize = 13_000;
    const FAR_TRIANGLES: usize = 3_000;

    #[test]
    fn a_far_thing_costs_a_quarter_at_most_and_fills_the_same_space() {
        for pair in near().meshes().collect::<Vec<_>>().chunks(2) {
            let [close, far] = [pair[0], pair[1]];
            let (many, few) = (close.triangle_count(), far.triangle_count());
            assert!(many <= CLOSE_TRIANGLES, "{}: {many}", close.name);
            assert!(
                few <= FAR_TRIANGLES && few * 4 <= many,
                "{}: {few}",
                far.name
            );
            for axis in 0..3 {
                let ends = |mesh: &Mesh| {
                    let along = || {
                        (mesh.primitives.iter())
                            .flat_map(|part| part.positions.iter().map(|at| at[axis]))
                    };
                    let low = along().fold(f32::MAX, f32::min);
                    let high = along().fold(f32::MIN, f32::max);
                    [low, high]
                };
                for (one, other) in ends(close).into_iter().zip(ends(far)) {
                    assert!((one - other).abs() < 3.0, "{} {axis}", close.name);
                }
            }
        }
    }

    #[test]
    fn every_near_material_has_its_own_pictures_and_no_borrowed_surface() {
        assert_eq!(near().materials.len(), 3);
        for name in near().materials.keys() {
            assert!(near().textures.contains_key(name), "{name}");
            assert_eq!(real_surface(name), None, "{name}");
        }
    }
}
