use tickora_render::tone::decode_byte;
use tickora_render::{
    CULLS, Drawn, Material, MeshInstance, PerspectiveCamera, Scene3, ViewMode, layer_color, skipped,
};

pub const EDGES: [u8; 4] = [150, 215, 255, 170];
const GREY: [u8; 3] = [188, 188, 188];
const KEPT: [u8; 3] = [90, 160, 110];
const LEFT_OUT: [u8; 3] = [200, 60, 50];
const LAYERS_SHOWN: [u32; 5] = [1, 2, 4, 8, 16];
const BANDS: [(usize, [u8; 3], &str); 6] = [
    (100, [70, 110, 200], "Up to 100 triangles"),
    (1_000, [60, 170, 100], "Up to 1,000"),
    (5_000, [215, 200, 70], "Up to 5,000"),
    (25_000, [225, 135, 45], "Up to 25,000"),
    (100_000, [200, 50, 45], "Up to 100,000"),
    (usize::MAX, [205, 70, 195], "More than 100,000"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shading {
    #[default]
    Lit,
    Unlit,
    Wireframe,
    LitWireframe,
    Triangles,
    LightOnly,
    Culling,
    Cost,
}

impl Shading {
    pub const ALL: [Shading; 8] = [
        Shading::Lit,
        Shading::Unlit,
        Shading::Wireframe,
        Shading::LitWireframe,
        Shading::Triangles,
        Shading::LightOnly,
        Shading::Culling,
        Shading::Cost,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Shading::Lit => "lit",
            Shading::Unlit => "unlit",
            Shading::Wireframe => "wireframe",
            Shading::LitWireframe => "lit_wireframe",
            Shading::Triangles => "triangles",
            Shading::LightOnly => "light_only",
            Shading::Culling => "culling",
            Shading::Cost => "cost",
        }
    }

    pub fn is_offered(self) -> bool {
        self != Shading::Culling || CULLS
    }

    pub fn offered() -> impl Iterator<Item = Shading> {
        Shading::ALL.into_iter().filter(|it| it.is_offered())
    }

    pub fn named(name: &str) -> Option<Shading> {
        Shading::offered().find(|it| it.name() == name)
    }

    pub fn view_mode(self) -> ViewMode {
        match self {
            Shading::Lit | Shading::LitWireframe | Shading::LightOnly | Shading::Cost => {
                ViewMode::Lit
            }
            Shading::Unlit | Shading::Triangles | Shading::Culling => ViewMode::Unlit,
            Shading::Wireframe => ViewMode::Wireframe,
        }
    }

    pub fn painted(
        self,
        scene: &Scene3,
        seen_from: &PerspectiveCamera,
        size: (u32, u32),
    ) -> Option<Scene3> {
        match self {
            Shading::Lit
            | Shading::Unlit
            | Shading::Wireframe
            | Shading::LitWireframe
            | Shading::Cost => None,
            Shading::LightOnly => {
                let mut grey = painted(scene, |_, _| GREY);
                for (name, material) in &scene.materials {
                    let kept = match material.drawn {
                        Drawn::Glass => Material {
                            rough: Material::MATTE.rough,
                            ..Material::glass(material.clear)
                        },
                        Drawn::Mirror => Material::mirror(material.clear),
                        Drawn::Solid | Drawn::CutOut | Drawn::Layers => continue,
                    };
                    grey.materials.insert(name.clone(), kept);
                }
                Some(grey)
            }
            Shading::Triangles => Some(painted(scene, |_, instance| {
                band(instance.mesh.triangle_count())
            })),
            Shading::Culling => {
                let skipped = skipped(scene, seen_from, size);
                Some(painted(scene, |at, _| {
                    if skipped.get(at) == Some(&true) {
                        LEFT_OUT
                    } else {
                        KEPT
                    }
                }))
            }
        }
    }

    pub fn legend(self) -> Vec<([u8; 3], String)> {
        match self {
            Shading::Triangles => {
                let bands = BANDS.iter();
                bands
                    .map(|(_, color, words)| (*color, words.to_string()))
                    .collect()
            }
            Shading::Culling => vec![
                (KEPT, "Drawn from where this view was chosen".to_string()),
                (LEFT_OUT, "Skipped".to_string()),
            ],
            Shading::Cost => {
                let layers = LAYERS_SHOWN.iter().map(|layers| {
                    let words = match layers {
                        1 => "Drawn once".to_string(),
                        times => format!("{times} times"),
                    };
                    (layer_color(*layers), words)
                });
                layers.collect()
            }
            Shading::Lit
            | Shading::Unlit
            | Shading::Wireframe
            | Shading::LitWireframe
            | Shading::LightOnly => Vec::new(),
        }
    }
}

fn linear(color: [u8; 3]) -> [f32; 4] {
    let [red, green, blue] = color.map(|part| decode_byte(part) as f32);
    [red, green, blue, 1.0]
}

fn band(triangles: usize) -> [u8; 3] {
    let found = BANDS.iter().find(|(most, _, _)| triangles <= *most);
    found.map_or(GREY, |(_, color, _)| *color)
}

fn painted(scene: &Scene3, color_of: impl Fn(usize, &MeshInstance) -> [u8; 3]) -> Scene3 {
    let mut painted = scene.clone();
    painted.textures.clear();
    for material in painted.materials.values_mut() {
        *material = Material {
            shading: material.shading,
            ..Material::MATTE
        };
    }
    for part in (scene.instances.iter()).flat_map(|instance| &instance.mesh.primitives) {
        if part.is_painted() {
            let material = painted.materials.entry(part.material.clone()).or_default();
            material.paint = 0.0;
        }
    }
    for (at, instance) in painted.instances.iter_mut().enumerate() {
        instance.color = Some(linear(color_of(at, instance)));
    }
    painted
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use tickora_render::{Mesh, Rotator};

    use super::*;

    fn scene() -> Scene3 {
        let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
        let mesh = Arc::new(Mesh {
            name: "nothing".to_string(),
            primitives: Vec::new(),
        });
        let mut scene = Scene3::new(camera);
        scene.instances = vec![MeshInstance::new(mesh, [0.0; 3]); 2];
        scene
    }

    #[test]
    fn every_view_reads_back_its_name() {
        for shading in Shading::ALL {
            let named = Shading::named(shading.name());
            assert_eq!(named, shading.is_offered().then_some(shading));
        }
        assert_eq!(Shading::named("shaded"), None);
    }

    #[test]
    fn more_triangles_never_get_the_colour_of_fewer() {
        let counts = [1, 100, 101, 1_000, 5_000, 25_000, 100_000, 100_001];
        let colors = counts.map(band);
        assert_eq!(colors[0], colors[1]);
        assert_ne!(colors[1], colors[2]);
        let different: BTreeSet<[u8; 3]> = colors.into_iter().collect();
        assert_eq!(different.len(), BANDS.len());
    }

    #[test]
    fn a_painted_level_keeps_its_places_and_the_plain_views_are_not_painted() {
        let scene = scene();
        let look = |shading: Shading| shading.painted(&scene, &scene.camera, (64, 64));
        assert!(look(Shading::Lit).is_none() && look(Shading::Cost).is_none());
        let grey = look(Shading::LightOnly).unwrap();
        assert_eq!(grey.instances.len(), 2);
        assert_eq!(grey.instances[1].color, Some(linear(GREY)));
        assert_eq!(grey.instances[1].location, scene.instances[1].location);
    }

    #[test]
    fn glass_stays_clear_and_a_mirror_a_mirror_where_only_the_light_is_shown() {
        let mut scene = scene();
        let glass = Material::glass(0.9);
        scene.materials.insert("pane".to_string(), glass);
        let mirror = Material::mirror(0.9);
        scene.materials.insert("mirror".to_string(), mirror);
        let painted = |shading: Shading, name: &str| {
            let painted = shading.painted(&scene, &scene.camera, (64, 64)).unwrap();
            painted.materials[name].drawn
        };
        assert_eq!(painted(Shading::LightOnly, "pane"), Drawn::Glass);
        assert_eq!(painted(Shading::LightOnly, "mirror"), Drawn::Mirror);
        assert_eq!(painted(Shading::Triangles, "pane"), Drawn::Solid);
        assert_eq!(painted(Shading::Triangles, "mirror"), Drawn::Solid);
    }

    #[test]
    fn a_painted_level_keeps_which_light_a_surface_takes_and_nothing_else_of_it() {
        let mut scene = scene();
        let iron = Material::surface(0.8, 0.6).glowing([1.0; 3]);
        scene.materials.insert("iron".to_string(), iron);
        scene.materials.insert("rag".to_string(), Material::MATTE);
        let grey = Shading::LightOnly.painted(&scene, &scene.camera, (64, 64));
        let grey = grey.unwrap();
        assert_eq!(
            grey.materials["iron"],
            Material::surface(Material::MATTE.metal, Material::MATTE.rough)
        );
        assert_eq!(grey.materials["rag"], Material::MATTE);
    }
}
