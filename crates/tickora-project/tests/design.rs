use std::collections::{BTreeMap, BTreeSet};

use tickora_project::{Hundredths, Kind, Kinds, Setting, Value};

const DESIGN: &str = include_str!("../../../docs/design/objects.md");
const COMMON_ACTIONS: [&str; 2] = ["switch_on", "switch_off"];
const COMMON_READINGS: [&str; 1] = ["is_on"];

fn quoted(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

fn cells(row: &str) -> Vec<&str> {
    row.trim_matches('|').split(" | ").map(str::trim).collect()
}

fn rows_after(heading: &str) -> impl Iterator<Item = Vec<&'static str>> {
    let (_, rest) = DESIGN.split_once(heading).unwrap();
    rest.lines()
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        .skip(2)
        .map(cells)
}

fn kind_named<'a>(kinds: &'a Kinds, name: &str) -> &'a Kind {
    if name == "the level" {
        kinds.world()
    } else {
        kinds.get(name).unwrap()
    }
}

#[test]
fn every_event_action_and_reading_is_in_the_design_word_for_word() {
    let kinds = Kinds::engine();
    let mut told = BTreeSet::new();
    for row in rows_after("### Every event, action and reading\n") {
        let [names, events, actions, readings] = row.as_slice() else {
            panic!("{row:?}");
        };
        let names = match quoted(names) {
            quoted if quoted.is_empty() => vec![*names],
            quoted => quoted,
        };
        for name in names {
            let kind = kind_named(&kinds, name);
            let common = name != "the level";
            let own = |words: Vec<&str>, before: &[&str]| -> Vec<String> {
                let before = before.iter().filter(|_| common).copied();
                before.chain(words).map(str::to_string).collect()
            };
            let has: Vec<String> = kind.events().iter().map(|it| it.name.clone()).collect();
            assert_eq!(has, own(quoted(events), &[]), "{name}");
            let has: Vec<String> = kind.actions().iter().map(|it| it.name.clone()).collect();
            assert_eq!(has, own(quoted(actions), &COMMON_ACTIONS), "{name}");
            let has: Vec<String> = kind.readings().iter().map(|it| it.name.clone()).collect();
            assert_eq!(has, own(quoted(readings), &COMMON_READINGS), "{name}");
            told.insert(kind.name().to_string());
        }
    }
    let working = kinds.iter().chain([kinds.world()]);
    let working = working.filter(|kind| kind.is_working());
    assert_eq!(told, working.map(|kind| kind.name().to_string()).collect());
}

fn number(text: &str) -> Option<Hundredths> {
    Hundredths::nearest(text.replace(',', "").parse().ok()?)
}

fn default_told(text: &str, setting: &Setting) -> Option<Value> {
    let bare = text.strip_suffix(", as built").unwrap_or(text);
    Some(match (bare, setting.default.as_ref()?) {
        ("yes", _) => Value::Flag(true),
        ("no", _) => Value::Flag(false),
        ("none" | "empty" | "the object's name", _) => Value::Text(String::new()),
        (_, Value::Whole(_)) => Value::Whole(bare.parse().ok()?),
        (_, Value::Real(_)) => Value::Real(bare.parse().ok()?),
        (_, Value::Color(_)) => {
            let parts: Option<Vec<f64>> = bare.split(", ").map(|it| it.parse().ok()).collect();
            Value::Color(parts?.try_into().ok()?)
        }
        (_, Value::Fixed(_)) => Value::Fixed(number(bare)?),
        (_, Value::Vector(_)) => {
            let parts: Option<Vec<Hundredths>> = bare.split(", ").map(number).collect();
            Value::Vector(parts?.try_into().ok()?)
        }
        _ => Value::Text(bare.trim_matches('`').to_string()),
    })
}

#[test]
fn every_setting_and_its_default_is_in_the_design() {
    let kinds = Kinds::engine();
    for (heading, names) in [
        ("### Exit\n", vec!["exit"]),
        ("### Door\n", vec!["door"]),
        ("### Key\n", vec!["key"]),
        ("### Note\n", vec!["note"]),
        ("### Sound\n", vec!["sound"]),
        ("### Animated mesh\n", vec!["animated_mesh"]),
        ("### Trigger\n", vec!["trigger"]),
        ("### Echo zone\n", vec!["echo_zone"]),
        ("### Hiding spot\n", vec!["hiding_spot"]),
        ("### No-go area\n", vec!["no_go_area"]),
        ("### Path node\n", vec!["path_node"]),
        ("### Particles\n", vec!["particles"]),
        (
            "### Lights with a state\n",
            vec!["point_light", "spot_light"],
        ),
        ("### Creature\n", vec!["creature"]),
        ("### Lamp oil\n", vec!["lamp_oil"]),
        ("### Item\n", vec!["item"]),
        ("### Loose thing\n", vec!["loose_thing"]),
        ("### Drawer\n", vec!["drawer"]),
        ("### Lid\n", vec!["lid"]),
        ("### Ladder\n", vec!["ladder"]),
        ("### Ledge\n", vec!["ledge"]),
        ("### Lift\n", vec!["lift"]),
        ("### Lever\n", vec!["lever"]),
        ("### Wheel\n", vec!["wheel"]),
        ("### Water\n", vec!["water"]),
        ("### Stick area\n", vec!["stick_area"]),
        ("### Zoom area\n", vec!["zoom_area"]),
        ("#### Rope\n", vec!["rope"]),
        ("#### Rail\n", vec!["rail"]),
        ("#### Cart\n", vec!["cart"]),
        ("#### Trolley\n", vec!["trolley"]),
        ("### Save place\n", vec!["save_place"]),
        ("### Checkpoint\n", vec!["checkpoint"]),
    ] {
        let mut told = BTreeMap::from([("enabled", "yes")]);
        for row in rows_after(heading) {
            let settings = quoted(row[0]);
            let defaults: Vec<&str> = match settings.as_slice() {
                [_, _] => row[2].split(", ").collect(),
                _ => vec![row[2]],
            };
            for (place, setting) in settings.into_iter().enumerate() {
                told.insert(setting, defaults[place.min(defaults.len() - 1)]);
            }
        }
        for name in names {
            let kind = kinds.get(name).unwrap();
            for (setting, default) in &told {
                let has = kind.setting(setting);
                let has = has.unwrap_or_else(|| panic!("{name} has no {setting}"));
                assert_eq!(has.default.is_none(), *default == "needed", "{setting}");
                assert_eq!(has.default, default_told(default, has), "{name} {setting}");
            }
            if !name.ends_with("_light") {
                assert_eq!(kind.settings().count(), told.len(), "{name}");
            }
        }
    }
}
