use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use tickora_assets::{AssetSet, Embedded};
use tickora_render::{Image, Material, Mesh};

use super::gallery::Normals;
use super::{kit_wood, laid};
use crate::shared;

pub(super) const LEFT: [&str; 8] = [
    "near_bag",
    "near_bag_far",
    "near_coat",
    "near_coat_far",
    "near_cap",
    "near_cap_far",
    "near_dinner",
    "near_dinner_far",
];
const CLOSE_CM: f64 = 550.0;
const FARTHER_CM: f64 = 900.0;
const OF_KIT_WOOD: [(&str, &str); 2] = [("near_logs", "near_wagon"), ("near_landing", "timber")];
const WAGON_CLOSE_IN_THE_OLD_MINE_CM: f64 = 420.0;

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
        "materials/near_engine.material.json",
        "materials/near_iron.material.json",
        "materials/near_shade.material.json",
        "materials/near_wagon.material.json",
        "meshes/near_bag.glb",
        "meshes/near_bag_far.glb",
        "meshes/near_cage.glb",
        "meshes/near_cage_far.glb",
        "meshes/near_can.glb",
        "meshes/near_can_far.glb",
        "meshes/near_cap.glb",
        "meshes/near_cap_far.glb",
        "meshes/near_coat.glb",
        "meshes/near_coat_far.glb",
        "meshes/near_crank.glb",
        "meshes/near_crank_far.glb",
        "meshes/near_crank_handle.glb",
        "meshes/near_crank_handle_far.glb",
        "meshes/near_dinner.glb",
        "meshes/near_dinner_far.glb",
        "meshes/near_gate.glb",
        "meshes/near_gate_far.glb",
        "meshes/near_generator.glb",
        "meshes/near_generator_far.glb",
        "meshes/near_generator_farther.glb",
        "meshes/near_generator_needle.glb",
        "meshes/near_generator_wheel.glb",
        "meshes/near_generator_wheel_far.glb",
        "meshes/near_landing.glb",
        "meshes/near_landing_far.glb",
        "meshes/near_logs.glb",
        "meshes/near_logs_far.glb",
        "meshes/near_shade.glb",
        "meshes/near_shade_lining.glb",
        "meshes/near_wagon_wreck.glb",
        "meshes/near_wagon_wreck_far.glb",
        "normals/near_can.jpg",
        "normals/near_engine.jpg",
        "normals/near_iron.jpg",
        "normals/near_shade.jpg",
        "normals/near_wagon.jpg",
        "textures/near_can.jpg",
        "textures/near_can_surface.jpg",
        "textures/near_engine.jpg",
        "textures/near_engine_surface.jpg",
        "textures/near_iron.jpg",
        "textures/near_iron_surface.jpg",
        "textures/near_shade.jpg",
        "textures/near_shade_surface.jpg",
        "textures/near_wagon.jpg",
        "textures/near_wagon_surface.jpg",
    ],
};

pub(crate) struct Thing {
    pub close: Arc<Mesh>,
    pub far: Arc<Mesh>,
    pub farther: Option<Arc<Mesh>>,
    pub close_cm: f64,
}

impl Thing {
    pub fn seen_from(&self, away_cm: f64) -> &Arc<Mesh> {
        if away_cm < self.close_cm {
            return &self.close;
        }
        let farther = self.farther.as_ref().filter(|_| away_cm >= FARTHER_CM);
        farther.unwrap_or(&self.far)
    }

    fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        [&self.close, &self.far].into_iter().chain(&self.farther)
    }
}

pub(crate) struct Near {
    pub can: Thing,
    pub cage: Thing,
    pub crank: Thing,
    pub crank_handle: Thing,
    pub gate: Thing,
    pub generator: Thing,
    pub generator_needle: Arc<Mesh>,
    pub generator_wheel: Thing,
    pub landing: Thing,
    pub logs: Thing,
    pub shade: Arc<Mesh>,
    pub shade_lining: Arc<Mesh>,
    pub wagon: Thing,
    pub left: BTreeMap<String, Arc<Mesh>>,
    pub textures: BTreeMap<String, Arc<Image>>,
    pub materials: BTreeMap<String, Material>,
}

impl Near {
    pub fn level_of(&self, close: &Arc<Mesh>, away_cm: f64) -> Option<&Arc<Mesh>> {
        let dressed = [&self.wagon, &self.logs];
        let thing = dressed.into_iter().find(|t| Arc::ptr_eq(&t.close, close))?;
        Some(thing.seen_from(away_cm))
    }

    fn things(&self) -> [&Thing; 10] {
        [
            &self.can,
            &self.cage,
            &self.crank,
            &self.crank_handle,
            &self.gate,
            &self.generator,
            &self.generator_wheel,
            &self.landing,
            &self.logs,
            &self.wagon,
        ]
    }

    pub fn meshes(&self) -> impl Iterator<Item = &Arc<Mesh>> {
        (self.things().into_iter())
            .flat_map(Thing::meshes)
            .chain([&self.generator_needle, &self.shade, &self.shade_lining])
            .chain(self.left.values())
    }
}

pub(crate) fn near() -> &'static Near {
    static NEAR_THINGS: OnceLock<Near> = OnceLock::new();
    NEAR_THINGS.get_or_init(load)
}

fn wagon_close_cm(in_the_kit: bool) -> f64 {
    if in_the_kit {
        CLOSE_CM
    } else {
        WAGON_CLOSE_IN_THE_OLD_MINE_CM
    }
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
        let wooden = OF_KIT_WOOD
            .iter()
            .find(|(thing, _)| name.starts_with(thing))
            .filter(|_| laid::kit().is_some_and(|kit| kit.has_material(kit_wood::MATERIAL)));
        if let Some((_, old)) = wooden {
            kit_wood::worn_by(&mut mesh, old);
        }
        Arc::new(mesh)
    };
    let thing = |name: &str| Thing {
        close: mesh(name.to_string()),
        far: mesh(format!("{name}_far")),
        farther: None,
        close_cm: CLOSE_CM,
    };
    Near {
        can: thing("near_can"),
        cage: thing("near_cage"),
        crank: thing("near_crank"),
        crank_handle: thing("near_crank_handle"),
        gate: thing("near_gate"),
        generator: Thing {
            farther: Some(mesh("near_generator_farther".to_string())),
            ..thing("near_generator")
        },
        generator_needle: mesh("near_generator_needle".to_string()),
        generator_wheel: thing("near_generator_wheel"),
        landing: thing("near_landing"),
        logs: thing("near_logs"),
        shade: mesh("near_shade".to_string()),
        shade_lining: mesh("near_shade_lining".to_string()),
        wagon: Thing {
            close_cm: wagon_close_cm(laid::kit().is_some()),
            ..thing("near_wagon_wreck")
        },
        left: (LEFT.into_iter())
            .map(|name| (name.to_string(), mesh(name.to_string())))
            .collect(),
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
    const GENERATOR_TRIANGLES: usize = 9_000;

    fn fills(mesh: &Mesh) -> [[f32; 2]; 3] {
        [0, 1, 2].map(|axis| {
            let along = || {
                (mesh.primitives.iter())
                    .flat_map(|part| &part.positions)
                    .map(move |at| at[axis])
            };
            let low = along().fold(f32::MAX, f32::min);
            let high = along().fold(f32::MIN, f32::max);
            [low, high]
        })
    }

    fn fill_the_same(one: [[f32; 2]; 3], other: [[f32; 2]; 3], most_cm: f32) -> bool {
        let mut pairs = one.into_iter().flatten().zip(other.into_iter().flatten());
        pairs.all(|(a, b)| (a - b).abs() < most_cm)
    }

    #[test]
    fn a_far_thing_costs_a_quarter_at_most_and_fills_the_same_space() {
        for thing in near().things() {
            let (close, far) = (&thing.close, &thing.far);
            let (many, few) = (close.triangle_count(), far.triangle_count());
            let share = if thing.farther.is_some() { 3 } else { 4 };
            assert!(many <= CLOSE_TRIANGLES, "{}: {many}", close.name);
            assert!(
                few <= FAR_TRIANGLES && few * share <= many,
                "{}: {few}",
                far.name
            );
            for mesh in thing.meshes() {
                let same = fill_the_same(fills(close), fills(mesh), 3.0);
                assert!(same, "{} {:?}", mesh.name, fills(mesh));
            }
        }
    }

    #[test]
    fn the_generator_costs_what_was_agreed_and_has_two_coarser_levels() {
        let near = near();
        let of = |mesh: &Mesh| mesh.triangle_count();
        let whole = of(&near.generator.close)
            + of(&near.generator_wheel.close)
            + of(&near.generator_needle);
        assert!((5_000..=GENERATOR_TRIANGLES).contains(&whole), "{whole}");
        let farther = near.generator.farther.as_ref().unwrap();
        let few = of(farther);
        assert!(few * 8 <= of(&near.generator.close), "{few}");
        let seen = [100.0, 800.0, 1_000.0].map(|away| &near.generator.seen_from(away).name);
        assert_eq!(
            seen,
            [
                "near_generator",
                "near_generator_far",
                "near_generator_farther"
            ]
        );
    }

    #[test]
    fn the_generator_and_the_timbers_fill_the_space_of_the_old_ones() {
        let near = near();
        let body = [[-103.5, 98.0], [-46.6, 42.2], [0.0, 148.5]];
        let wheel = [[-39.3, 39.3], [-8.0, 5.5], [-38.7, 38.7]];
        let needle = [[-1.8, 1.8], [-2.6, -1.2], [-3.0, 10.4]];
        let logs = [[7.9, 34.0], [-143.2, 135.7], [0.1, 161.2]];
        for (mesh, old, most) in [
            (&near.generator.close, body, 2.0),
            (&near.generator_wheel.close, wheel, 1.0),
            (&near.generator_needle, needle, 1.2),
            (&near.logs.close, logs, 3.0),
        ] {
            let now = fills(mesh);
            assert!(fill_the_same(now, old, most), "{} {now:?}", mesh.name);
        }
    }

    #[test]
    fn the_wagon_seen_across_a_corner_is_whole_in_the_kit_and_coarse_in_the_old_mine() {
        let across_a_corner_cm = 300.0_f64.hypot(300.0);
        assert!(across_a_corner_cm < wagon_close_cm(true));
        assert!(across_a_corner_cm > wagon_close_cm(false));
        let near = near();
        let wagon = near.wagon.seen_from(across_a_corner_cm);
        let whole = Arc::ptr_eq(wagon, &near.wagon.close);
        assert_eq!(whole, laid::kit().is_some(), "{}", wagon.name);
        for thing in near.things() {
            let is_the_wagon = Arc::ptr_eq(&thing.close, &near.wagon.close);
            assert!(is_the_wagon || thing.close_cm == CLOSE_CM);
        }
    }

    #[test]
    fn every_near_material_has_its_own_pictures_and_no_borrowed_surface() {
        assert_eq!(near().materials.len(), 5);
        for name in near().materials.keys() {
            assert!(near().textures.contains_key(name), "{name}");
            assert_eq!(real_surface(name), None, "{name}");
        }
    }
}
