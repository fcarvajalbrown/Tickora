use egui::Color32;
use serde::{Deserialize, Serialize};
use tickora_render::tone::decode_byte;
use tickora_render::{
    CULLS, Effect, EffectCost, Material, MeshInstance, PerspectiveCamera, Scene3, ViewMode,
    layer_color, skipped,
};

use crate::acts::Act;
use crate::legend::Row;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shade {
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

impl Shade {
    pub const ALL: [Shade; 8] = [
        Shade::Lit,
        Shade::Unlit,
        Shade::Wireframe,
        Shade::LitWireframe,
        Shade::Triangles,
        Shade::LightOnly,
        Shade::Culling,
        Shade::Cost,
    ];

    pub fn act(self) -> Act {
        match self {
            Shade::Lit => Act::Lit,
            Shade::Unlit => Act::Unlit,
            Shade::Wireframe => Act::Wireframe,
            Shade::LitWireframe => Act::LitWireframe,
            Shade::Triangles => Act::Triangles,
            Shade::LightOnly => Act::LightOnly,
            Shade::Culling => Act::Culling,
            Shade::Cost => Act::Cost,
        }
    }

    pub fn of(act: Act) -> Option<Shade> {
        Shade::ALL.into_iter().find(|shade| shade.act() == act)
    }

    pub fn named(name: &str) -> Option<Shade> {
        serde_json::from_value(serde_json::Value::from(name))
            .ok()
            .filter(|shade: &Shade| shade.is_offered())
    }

    pub fn is_offered(self) -> bool {
        self != Shade::Culling || CULLS
    }

    pub fn or_lit(self) -> Shade {
        if self.is_offered() { self } else { Shade::Lit }
    }

    pub(crate) fn view_mode(self) -> ViewMode {
        match self {
            Shade::Lit | Shade::LitWireframe | Shade::LightOnly | Shade::Cost => ViewMode::Lit,
            Shade::Unlit | Shade::Triangles | Shade::Culling => ViewMode::Unlit,
            Shade::Wireframe => ViewMode::Wireframe,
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

pub(crate) fn altered(
    shade: Shade,
    scene: &Scene3,
    seen_from: &PerspectiveCamera,
    size: (u32, u32),
) -> Option<Scene3> {
    match shade {
        Shade::Lit | Shade::Unlit | Shade::Wireframe | Shade::LitWireframe | Shade::Cost => None,
        Shade::LightOnly => Some(painted(scene, |_, _| GREY)),
        Shade::Triangles => Some(painted(scene, |_, instance| {
            band(instance.mesh.triangle_count())
        })),
        Shade::Culling => {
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

fn opaque([red, green, blue]: [u8; 3]) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

fn effect_name(effect: Effect) -> &'static str {
    match effect {
        Effect::Shadows => "Shadows",
        Effect::ContactShadows => "Contact shadows",
        Effect::Surfaces => "Surfaces",
        Effect::Mirrors => "Mirrors",
        Effect::Fog => "Fog",
        Effect::Bloom => "Bloom",
        Effect::Grade => "Grading",
        Effect::SmoothEdges => "Smooth edges",
        Effect::Stretch => "Stretching",
        Effect::Text => "Text",
    }
}

pub(crate) fn legend(shade: Shade, measured: Option<EffectCost>) -> Vec<Row> {
    match shade {
        Shade::Triangles => BANDS
            .iter()
            .map(|(_, color, words)| Row::sign(opaque(*color), *words))
            .collect(),
        Shade::Culling => vec![
            Row::sign(opaque(KEPT), "Drawn from where this view was chosen"),
            Row::sign(opaque(LEFT_OUT), "Skipped"),
        ],
        Shade::Cost => {
            let layers = LAYERS_SHOWN.iter().map(|layers| {
                let words = match layers {
                    1 => "Drawn once".to_string(),
                    times => format!("{times} times"),
                };
                Row::sign(opaque(layer_color(*layers)), words)
            });
            let mut rows: Vec<Row> = layers.collect();
            let Some(measured) = measured else {
                rows.push(Row::words("This graphics card does not tell its times"));
                return rows;
            };
            let spent = Effect::ALL.map(|effect| (effect, measured.milliseconds(effect)));
            let whole: f64 = spent.iter().map(|(_, time)| time).sum();
            rows.push(Row::words(format!("Lit picture: {whole:.2} ms")));
            let used = spent.into_iter().filter(|(_, time)| *time >= 0.005);
            rows.extend(used.map(|(effect, time)| {
                Row::words(format!("{}: {time:.2} ms", effect_name(effect)))
            }));
            rows
        }
        Shade::Lit | Shade::Unlit | Shade::Wireframe | Shade::LitWireframe | Shade::LightOnly => {
            Vec::new()
        }
    }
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
    fn every_view_has_its_own_act_and_reads_back_its_name() {
        for shade in Shade::ALL {
            assert_eq!(Shade::of(shade.act()), Some(shade));
            let name = serde_json::to_value(shade).unwrap();
            let named = Shade::named(name.as_str().unwrap());
            assert_eq!(named, shade.is_offered().then_some(shade));
        }
        assert_eq!(Shade::of(Act::Grid), None);
        assert_eq!(Shade::named("shaded"), None);
    }

    #[test]
    fn culling_is_offered_only_when_the_engine_skips_something() {
        assert_eq!(Shade::Culling.is_offered(), CULLS);
        let shown = if CULLS { Shade::Culling } else { Shade::Lit };
        assert_eq!(Shade::Culling.or_lit(), shown);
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
        let look = |shade| altered(shade, &scene, &scene.camera, (64, 64));
        assert!(look(Shade::Lit).is_none() && look(Shade::Cost).is_none());
        let grey = look(Shade::LightOnly).unwrap();
        assert_eq!(grey.instances.len(), 2);
        assert_eq!(grey.instances[1].color, Some(linear(GREY)));
        assert_eq!(grey.instances[1].location, scene.instances[1].location);
    }

    #[test]
    fn a_painted_level_keeps_which_light_a_surface_takes_and_nothing_else_of_it() {
        let mut scene = scene();
        let iron = Material::surface(0.8, 0.6).glowing([1.0; 3]);
        scene.materials.insert("iron".to_string(), iron);
        scene.materials.insert("rag".to_string(), Material::MATTE);
        let grey = altered(Shade::LightOnly, &scene, &scene.camera, (64, 64)).unwrap();
        assert_eq!(
            grey.materials["iron"],
            Material::surface(Material::MATTE.metal, Material::MATTE.rough)
        );
        assert_eq!(grey.materials["rag"], Material::MATTE);
    }

    #[test]
    fn a_card_that_tells_no_times_is_said_and_not_shown_as_zero() {
        let words = |measured| {
            let rows = legend(Shade::Cost, measured).into_iter();
            rows.map(|row| row.words).collect::<Vec<_>>().join("\n")
        };
        assert!(words(None).contains("does not tell"));
        assert!(words(Some(EffectCost::default())).contains("0.00 ms"));
    }
}
