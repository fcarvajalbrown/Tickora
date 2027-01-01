use egui::Color32;
use serde::{Deserialize, Serialize};
use tickora_level::Shading;
use tickora_render::{Effect, EffectCost, PerspectiveCamera, Scene3, ViewMode};

use crate::acts::Act;
use crate::legend::Row;

pub use tickora_level::shading::EDGES;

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

    pub fn shading(self) -> Shading {
        match self {
            Shade::Lit => Shading::Lit,
            Shade::Unlit => Shading::Unlit,
            Shade::Wireframe => Shading::Wireframe,
            Shade::LitWireframe => Shading::LitWireframe,
            Shade::Triangles => Shading::Triangles,
            Shade::LightOnly => Shading::LightOnly,
            Shade::Culling => Shading::Culling,
            Shade::Cost => Shading::Cost,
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
        self.shading().is_offered()
    }

    pub fn or_lit(self) -> Shade {
        if self.is_offered() { self } else { Shade::Lit }
    }

    pub(crate) fn view_mode(self) -> ViewMode {
        self.shading().view_mode()
    }
}

pub(crate) fn altered(
    shade: Shade,
    scene: &Scene3,
    seen_from: &PerspectiveCamera,
    size: (u32, u32),
) -> Option<Scene3> {
    shade.shading().painted(scene, seen_from, size)
}

fn effect_name(effect: Effect) -> &'static str {
    match effect {
        Effect::Shadows => "Shadows",
        Effect::ContactShadows => "Contact shadows",
        Effect::Surfaces => "Surfaces",
        Effect::Fog => "Fog",
        Effect::Particles => "Particles",
        Effect::Glass => "Glass",
        Effect::Water => "Water",
        Effect::Mirror => "Mirror",
        Effect::Bloom => "Bloom",
        Effect::Grade => "Grading",
        Effect::SmoothEdges => "Smooth edges",
        Effect::Text => "Text",
    }
}

pub(crate) fn legend(shade: Shade, measured: Option<EffectCost>) -> Vec<Row> {
    let signs = shade.shading().legend().into_iter();
    let signs = signs.map(|([red, green, blue], words)| {
        let color = Color32::from_rgb(red, green, blue);
        Row::sign(color, words)
    });
    let mut rows: Vec<Row> = signs.collect();
    if shade != Shade::Cost {
        return rows;
    }
    let Some(measured) = measured else {
        rows.push(Row::words("This graphics card does not tell its times"));
        return rows;
    };
    let spent = Effect::ALL.map(|effect| (effect, measured.milliseconds(effect)));
    let whole: f64 = spent.iter().map(|(_, time)| time).sum();
    rows.push(Row::words(format!("Lit picture: {whole:.2} ms")));
    let used = spent.into_iter().filter(|(_, time)| *time >= 0.005);
    rows.extend(
        used.map(|(effect, time)| Row::words(format!("{}: {time:.2} ms", effect_name(effect)))),
    );
    rows
}

#[cfg(test)]
mod tests {
    use tickora_render::CULLS;

    use super::*;

    #[test]
    fn every_view_has_its_own_act_and_reads_back_its_name() {
        for shade in Shade::ALL {
            assert_eq!(Shade::of(shade.act()), Some(shade));
            let name = serde_json::to_value(shade).unwrap();
            assert_eq!(name, shade.shading().name());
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
    fn a_card_that_tells_no_times_is_said_and_not_shown_as_zero() {
        let words = |measured| {
            let rows = legend(Shade::Cost, measured).into_iter();
            rows.map(|row| row.words).collect::<Vec<_>>().join("\n")
        };
        assert!(words(None).contains("does not tell"));
        assert!(words(Some(EffectCost::default())).contains("0.00 ms"));
    }
}
