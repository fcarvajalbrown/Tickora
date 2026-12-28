use tickora_core::path::AssetPath;
use tickora_project::ways::arrivals;
use tickora_project::{Project, Type, Value, level_name};

use crate::fields::{Entry, Section, Slot, shown_name, title};
use crate::items::is_a_name;

const LEADS_TO: &str = "leads_to";
const ARRIVES_AT: &str = "arrives_at";
const WINS: &str = "None, it wins the game";
const START: &str = "The start of that level";
const LAYERS: &str = "layers.";

fn is_setting(entry: &Entry, wanted: &str) -> bool {
    matches!(&entry.slot, Slot::Setting(name) if name == wanted)
}

fn now(entry: &Entry) -> &str {
    match &entry.value {
        Value::Text(text) => text,
        _ => "",
    }
}

fn with_what_is_there(mut names: Vec<String>, now: &str) -> Type {
    names.insert(0, String::new());
    if !names.iter().any(|name| name == now) {
        names.push(now.to_string());
    }
    Type::Choice(names)
}

pub fn offer_lists(sections: &mut [Section], project: &Project) {
    for section in sections {
        let to = section.entries.iter().find(|it| it.takes == Type::Level);
        let Some(to) = to.map(|entry| now(entry).to_string()) else {
            continue;
        };
        let there = AssetPath::new(&to).ok();
        let there = there.and_then(|file| project.level(&file));
        for entry in &mut section.entries {
            let names: Vec<String> = if entry.takes == Type::Level {
                project.levels().map(|(file, _)| file.to_string()).collect()
            } else if is_setting(entry, ARRIVES_AT) {
                let kinds = project.kinds();
                let found = there.into_iter().flat_map(|level| arrivals(level, kinds));
                found.map(|it| shown_name(it).to_string()).collect()
            } else {
                continue;
            };
            entry.takes = with_what_is_there(names, now(entry));
        }
    }
}

pub fn label(entry: &Entry, name: &str) -> String {
    if matches!(&entry.slot, Slot::Setting(key) if key.starts_with(LAYERS) || is_a_name(key)) {
        return name.to_string();
    }
    if is_setting(entry, LEADS_TO) {
        if name.is_empty() {
            return WINS.to_string();
        }
        let file = AssetPath::new(name).ok();
        let short = file.as_ref().and_then(level_name);
        return short.unwrap_or(name).to_string();
    }
    if is_setting(entry, ARRIVES_AT) {
        let start = name.is_empty().then_some(START);
        return start.unwrap_or(name).to_string();
    }
    title(name)
}
