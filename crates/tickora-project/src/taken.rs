use crate::json::Json;
use crate::kind::Kinds;
use crate::read::Members;

const NEW_KINDS: [&str; 43] = [
    "animated_mesh",
    "arrival",
    "box_shape",
    "cart",
    "creature",
    "cylinder_shape",
    "decal",
    "door",
    "drawer",
    "drips",
    "dust",
    "echo_zone",
    "embers",
    "exit",
    "hiding_spot",
    "item",
    "key",
    "ladder",
    "lamp_oil",
    "ledge",
    "lever",
    "lid",
    "lift",
    "light_box",
    "loose_thing",
    "no_go_area",
    "note",
    "particles",
    "path_node",
    "rail",
    "rope",
    "smoke",
    "sound",
    "sparks",
    "stair_shape",
    "steam",
    "stick_area",
    "trigger",
    "trolley",
    "water",
    "wedge_shape",
    "wheel",
    "zoom_area",
];
const NEW_ON_LIGHTS: [&str; 12] = [
    "enabled",
    "lit",
    "fade",
    "flicker",
    "model",
    "glow",
    "by_hand",
    "light_sound",
    "out_sound",
    "hangs",
    "wire_length",
    "goes_out_in_water",
];
const NEW_SETTINGS: [(&str, &[&str]); 4] = [
    ("point_light", &NEW_ON_LIGHTS),
    ("spot_light", &NEW_ON_LIGHTS),
    ("save_place", &["enabled", "model", "times", "sound"]),
    ("checkpoint", &["enabled", "once"]),
];

pub(crate) fn what_to_rename(kinds: &Kinds, object: &Json) -> Option<String> {
    let mut members = Members::of(object).ok()?;
    let name = members.text("kind").ok()?;
    let kind = kinds.get(name)?;
    if Kinds::engine().get(name) != Some(kind) {
        return None;
    }
    if NEW_KINDS.contains(&name) {
        return Some(format!(
            "{name:?} is a kind of the engine now; if this object is your game's own, rename its kind here and in the game, for example to \"my_{name}\""
        ));
    }
    let (_, new) = NEW_SETTINGS.iter().find(|(kind, _)| *kind == name)?;
    let set = Members::of(members.take("set")?).ok()?.rest();
    let (setting, _) = set
        .iter()
        .filter(|(setting, _)| new.contains(&setting.as_str()))
        .find(|(setting, value)| kind.read(setting, value).is_err())?;
    Some(format!(
        "{setting:?} is a setting of the engine now; if this one is your game's own, rename it here and in the game, for example to \"my_{setting}\""
    ))
}
