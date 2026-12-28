use std::collections::HashMap;
use std::sync::Arc;

use tickora_app::settings::RESOLUTION_SCALE;
use tickora_mine::{Language, Words};
use tickora_render::{
    AdapterInfo, Bloom, Fog, Material, Mesh, Relief, Sampling, Scene3, ShadowQuality, Ssao,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Low,
    Medium,
    High,
    Epic,
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::Low, Preset::Medium, Preset::High, Preset::Epic];

    pub fn fitting(card: &AdapterInfo) -> Preset {
        match card.device_type.as_str() {
            "discrete_gpu" => Preset::Epic,
            "integrated_gpu" | "cpu" => Preset::Low,
            _ => Preset::Medium,
        }
    }

    pub fn words(self) -> Words {
        match self {
            Preset::Low => Words::new("Low", "Baja"),
            Preset::Medium => Words::new("Medium", "Media"),
            Preset::High => Words::new("High", "Alta"),
            Preset::Epic => Words::new("Epic", "Épica"),
        }
    }

    pub fn graphics(self) -> Graphics {
        let epic = Graphics::default();
        match self {
            Preset::Epic => epic,
            Preset::High => Graphics {
                filtering: 4,
                contact_shadows: false,
                bloom: false,
                ..epic
            },
            Preset::Medium => Graphics {
                relief: Relief::Simple,
                shadow_filter: ShadowQuality::Low,
                filtering: 2,
                contact_shadows: false,
                haze: false,
                bloom: false,
                ..epic
            },
            Preset::Low => Graphics {
                shadows: false,
                shadow_filter: ShadowQuality::Low,
                normal_maps: false,
                relief: Relief::Off,
                specular: false,
                real_surfaces: false,
                smooth_edges: false,
                filtering: 1,
                contact_shadows: false,
                haze: false,
                bloom: false,
                grain: false,
                ..epic
            },
        }
    }
}

const OLDER_CARDS: &str = "GTX";
const MOST_PIXELS_OF_AN_OLDER_CARD: u64 = 2560 * 1440;
const LOWERED: u32 = 75;

pub fn fitting_scale(card: &AdapterInfo, screen: (u32, u32)) -> u32 {
    let pixels = u64::from(screen.0) * u64::from(screen.1);
    if card.name.contains(OLDER_CARDS) && pixels > MOST_PIXELS_OF_AN_OLDER_CARD {
        LOWERED
    } else {
        RESOLUTION_SCALE.1
    }
}

pub const FILTERING: [u16; 6] = [0, 1, 2, 4, 8, 16];

pub fn filtering_name(filtering: u16, language: Language) -> String {
    match filtering {
        0 => Words::new("Nearest", "Cercano")
            .within(language)
            .to_string(),
        1 => Words::new("Trilinear", "Trilineal")
            .within(language)
            .to_string(),
        samples => format!("Aniso {samples}x"),
    }
}

pub fn shadow_filter_name(filter: ShadowQuality) -> Words {
    match filter {
        ShadowQuality::Low => Words::new("Sharp", "Duros"),
        ShadowQuality::Medium => Words::new("Soft", "Suaves"),
        ShadowQuality::High => Words::new("Softer", "Muy suaves"),
    }
}

pub fn relief_name(relief: Relief) -> Words {
    match relief {
        Relief::Off => Words::new("Off", "No"),
        Relief::Simple => Words::new("Simple", "Simple"),
        Relief::Full => Words::new("Full", "Completa"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Graphics {
    pub shadows: bool,
    pub shadow_filter: ShadowQuality,
    pub contact_shadows: bool,
    pub normal_maps: bool,
    pub relief: Relief,
    pub specular: bool,
    pub real_surfaces: bool,
    pub smooth_edges: bool,
    pub filtering: u16,
    pub fog: bool,
    pub haze: bool,
    pub bloom: bool,
    pub grain: bool,
    pub vignette: bool,
    pub colour_grade: bool,
    pub beam_pattern: bool,
}

impl Default for Graphics {
    fn default() -> Self {
        Graphics {
            shadows: true,
            shadow_filter: ShadowQuality::Medium,
            contact_shadows: true,
            normal_maps: true,
            relief: Relief::Full,
            specular: true,
            real_surfaces: true,
            smooth_edges: true,
            filtering: 8,
            fog: true,
            haze: true,
            bloom: true,
            grain: true,
            vignette: true,
            colour_grade: true,
            beam_pattern: true,
        }
    }
}

impl Graphics {
    pub fn preset(&self) -> Option<Preset> {
        Preset::ALL
            .into_iter()
            .find(|preset| preset.graphics() == *self)
    }

    pub fn with_the_relief_of_its_preset(self) -> Graphics {
        let mut presets = Preset::ALL.into_iter().map(Preset::graphics);
        let is_alike = |preset: &Graphics| {
            let relief = preset.relief;
            Graphics { relief, ..self } == *preset
        };
        presets.find(is_alike).unwrap_or(self)
    }

    pub fn shaders(&self) -> u64 {
        let switches = [
            self.shadows,
            self.contact_shadows,
            self.normal_maps,
            self.specular,
            self.real_surfaces,
            self.smooth_edges,
            self.colour_grade,
        ];
        switches
            .into_iter()
            .fold(self.relief as u64, |sum, is_on| 2 * sum + u64::from(is_on))
    }

    pub fn apply(&self, scene: &mut Scene3, flattened: &mut Flattened) {
        let epic = Graphics::default();
        flattened.forget_the_dropped();
        if !self.normal_maps {
            for instance in &mut scene.instances {
                instance.mesh = flattened.of(&instance.mesh);
            }
        }
        if self.real_surfaces {
            tickora_mine::real_surfaces(&mut scene.materials);
        }
        if !self.specular {
            for material in scene.materials.values_mut() {
                *material = Material {
                    depth: material.depth,
                    ..Material::default()
                };
            }
        }
        scene.post.smooth_edges = self.smooth_edges;
        if self.filtering != epic.filtering {
            scene.sampling = match self.filtering {
                0 => Sampling::Nearest,
                anisotropy => Sampling::Trilinear { anisotropy },
            };
        }
        for spot in &mut scene.spots {
            spot.cast_shadows &= self.shadows;
            if !self.haze {
                spot.haze = 0.0;
            }
            if !self.beam_pattern {
                spot.gobo = None;
            }
        }
        if !self.fog {
            scene.fog = Fog::default();
            scene.fog_areas.clear();
        }
        if !self.contact_shadows {
            scene.ssao = Ssao::default();
        }
        if !self.bloom {
            scene.post.bloom = Bloom::default();
        }
        if !self.grain {
            scene.post.grain = 0.0;
        }
        if !self.vignette {
            scene.post.vignette = 0.0;
        }
        if !self.colour_grade {
            scene.post.saturation = 1.0;
            scene.post.cool_shadows = 0.0;
            scene.effects.grade = None;
        }
    }
}

#[derive(Debug, Default)]
pub struct Flattened(HashMap<usize, (Arc<Mesh>, Arc<Mesh>)>);

impl Flattened {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn forget_the_dropped(&mut self) {
        self.0.retain(|_, (from, _)| Arc::strong_count(from) > 1);
    }

    fn of(&mut self, mesh: &Arc<Mesh>) -> Arc<Mesh> {
        if mesh.primitives.iter().all(|part| part.normal_map.is_none()) {
            return mesh.clone();
        }
        let (_, flat) = self.0.entry(Arc::as_ptr(mesh) as usize).or_insert_with(|| {
            let mut flat = Mesh::clone(mesh);
            for part in &mut flat.primitives {
                part.normal_map = None;
            }
            (mesh.clone(), Arc::new(flat))
        });
        flat.clone()
    }
}

#[cfg(test)]
mod tests {
    use tickora_render::{PerspectiveCamera, Rotator};

    use super::*;

    #[test]
    fn every_preset_is_recognised_and_one_changed_value_is_custom() {
        for preset in Preset::ALL {
            assert_eq!(preset.graphics().preset(), Some(preset));
        }
        for preset in Preset::ALL {
            let mut graphics = preset.graphics();
            graphics.fog = !graphics.fog;
            assert_eq!(graphics.preset(), None, "{preset:?}");
        }
    }

    #[test]
    fn walls_keep_their_depth_without_specular() {
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 80.0).unwrap();
        let mut scene = Scene3::new(camera);
        let mut lining = Material::surface(0.5, 0.5);
        lining.depth = 1.5;
        scene.materials.insert("lining".to_string(), lining);
        let graphics = Graphics {
            specular: false,
            ..Graphics::default()
        };
        graphics.apply(&mut scene, &mut Flattened::default());
        let flat = Material {
            depth: 1.5,
            ..Material::default()
        };
        assert_eq!(scene.material("lining"), flat);
    }

    #[test]
    fn epic_is_the_default() {
        assert_eq!(Graphics::default(), Preset::Epic.graphics());
    }
}
