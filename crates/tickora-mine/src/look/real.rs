use std::collections::BTreeMap;

use tickora_render::Material;

const SOILED_CUTWOOD: [f32; 3] = [0.3, 0.3, 0.33];

const BY_NAME: [(&str, Material); 33] = [
    ("brass", Material::surface(1.0, 0.32)),
    ("brick", Material::surface(0.0, 0.8).shining(0.45)),
    ("cable", Material::surface(0.0, 0.5)),
    ("chalk", Material::surface(0.0, 0.95).shining(0.3)),
    ("coal", Material::surface(0.0, 0.46).shining(0.22)),
    ("culm", Material::surface(0.0, 0.75).shining(0.45)),
    (
        "cutwood",
        Material {
            color: SOILED_CUTWOOD,
            ..Material::surface(0.0, 0.92).shining(0.3)
        },
    ),
    ("dial", Material::surface(0.0, 0.6)),
    ("enamel", Material::surface(0.0, 0.25).shining(0.6)),
    ("flesh", Material::surface(0.0, 0.6).shining(0.45)),
    ("gravel", Material::surface(0.0, 0.85).shining(0.45)),
    ("iron", Material::surface(0.8, 0.6)),
    ("nail", Material::surface(1.0, 0.45)),
    ("ochre", Material::surface(0.0, 0.85).shining(0.4)),
    ("olive", Material::surface(0.0, 0.7).shining(0.45)),
    ("paint", Material::surface(0.0, 0.45)),
    ("pale", Material::surface(0.0, 0.7).shining(0.45)),
    ("plaque", Material::surface(0.0, 0.45)),
    ("rock", Material::surface(0.0, 0.62)),
    ("rust", Material::surface(0.3, 0.8)),
    ("sacking", Material::surface(0.0, 0.95).shining(0.3)),
    ("slate", Material::surface(0.0, 0.45)),
    ("sleeve", Material::surface(0.0, 0.95).shining(0.2)),
    ("steel", Material::surface(1.0, 0.42)),
    ("timber", Material::surface(0.0, 0.72).shining(0.4)),
    ("tread", Material::surface(0.9, 0.5)),
    ("water", Material::surface(0.0, 0.06).shining(0.35)),
    ("wet", Material::surface(0.0, 0.18)),
    ("wrap", Material::surface(0.0, 0.95).shining(0.2)),
    ("yellow", Material::surface(0.0, 0.5)),
    ("hide_wet", Material::surface(0.0, 0.15).shining(1.0)),
    ("stooper_skin", Material::surface(0.0, 0.55).shining(0.45)),
    ("stooper_wet", Material::surface(0.0, 0.2).shining(0.55)),
];

const BY_PART: [(&str, Material); 4] = [
    ("_skin", Material::surface(0.0, 0.55).shining(0.45)),
    ("_belly", Material::surface(0.0, 0.6).shining(0.45)),
    ("mare_wet", Material::surface(0.0, 0.2).shining(0.55)),
    ("_eye", Material::surface(0.0, 0.1).shining(0.6)),
];

pub fn real_surface(name: &str) -> Option<Material> {
    let named = BY_NAME.iter().find(|(known, _)| *known == name);
    let part = || BY_PART.iter().find(|(ending, _)| name.ends_with(ending));
    named.or_else(part).map(|(_, material)| *material)
}

pub fn real_surfaces(materials: &mut BTreeMap<String, Material>) {
    for (name, material) in materials {
        if let Some(real) = real_surface(name) {
            *material = real;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_render::Shading;

    #[test]
    fn every_real_surface_is_within_its_limits_and_named_once() {
        for (name, material) in BY_NAME.iter().chain(&BY_PART) {
            assert_eq!(material.check(name), Ok(()));
            assert_eq!(material.shading, Shading::New);
        }
        let mut names: Vec<&str> = BY_NAME.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), BY_NAME.len());
    }

    #[test]
    fn iron_is_metal_rock_is_not_and_creature_parts_go_by_their_ending() {
        assert!(real_surface("iron").unwrap().metal > 0.5);
        assert_eq!(real_surface("rock").unwrap().metal, 0.0);
        assert!(real_surface("mare_wet").unwrap().rough < real_surface("mare_skin").unwrap().rough);
        assert_eq!(real_surface("hide_eye").unwrap().rough, 0.1);
        assert_eq!(real_surface("void"), None);
        assert_eq!(real_surface("brick_red_wet"), None);
        let mut materials = BTreeMap::from([
            ("rock".to_string(), Material::MATTE),
            ("void".to_string(), Material::MATTE),
        ]);
        real_surfaces(&mut materials);
        assert_eq!(materials["rock"].shading, Shading::New);
        assert_eq!(materials["void"], Material::MATTE);
    }
}
