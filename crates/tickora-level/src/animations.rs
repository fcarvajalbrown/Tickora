use tickora_assets::AssetPath;
use tickora_project::{ANIMATED_MESH, ANIMATIONS, Object};
use tickora_render::SkinnedMesh;

use crate::objects::Table;
use crate::view::Source;

fn in_quotes<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let quoted: Vec<String> = names.map(|name| format!("{name:?}")).collect();
    quoted.join(", ")
}

fn about_its_animations(table: Table, file: &str, model: &SkinnedMesh) -> Vec<String> {
    let mut reasons = Vec::new();
    for (place, words) in ANIMATIONS.iter().enumerate() {
        let name = table.text(words.animation).unwrap_or_default();
        if name.is_empty() && place > 0 {
            continue;
        }
        let Some(clip) = model.clip_or_first(name) else {
            reasons.push(format!(
                "{file} has no animation {name:?}; it has {}",
                in_quotes(model.clip_names())
            ));
            continue;
        };
        let lasts = f64::from(model.seconds(clip));
        let mark = table.fixed(words.mark).unwrap_or_default();
        if mark > lasts {
            reasons.push(format!(
                "its {:?} is at {mark} seconds, but the animation ends after {lasts:.2}, so {:?} never happens",
                words.mark, words.marked
            ));
        }
    }
    reasons
}

pub(crate) fn about(object: &Object, source: Source) -> Vec<String> {
    let Some(kind) = source.kinds.get(object.kind()) else {
        return Vec::new();
    };
    let table = Table {
        kind,
        settings: object.settings(),
    };
    let is_animated = kind.base() == ANIMATED_MESH;
    if !is_animated && kind.base() != "mesh" {
        return Vec::new();
    }
    let file = table.text("mesh").unwrap_or_default();
    let Ok(path) = AssetPath::new(file) else {
        return Vec::new();
    };
    match (is_animated, source.assets.moving_in(&path)) {
        (true, Some(model)) => about_its_animations(table, file, model),
        (true, None) if source.assets.mesh_in(&path).is_ok() => {
            vec![format!("{file} has no animation, so it stands still")]
        }
        (false, Some(_)) => vec![format!(
            "{file} has animations, but a mesh stands still; add it as an animated mesh to see it move"
        )],
        _ => Vec::new(),
    }
}
