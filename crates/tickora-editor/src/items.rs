use tickora_project::kind_file::kind_file;
use tickora_project::member_text::{members, with_member};
use tickora_project::ways::NAMES_AN_ITEM;
use tickora_project::{
    Command, Edit, Field, Hundredths, Item, Json, MODELS, MOST_IN_A_PLACE, Project, SOUNDS, Type,
    Value, items_of,
};
use tickora_script::rows::Script;

use crate::carried::{
    ANY, Known, PERCENT, Part, Row, Rows, Thing, entry, needed, object, section, words_of,
};
use crate::fields::Entry;

const LONGEST_TEXT: usize = 400;
const GIVEN_AT_FIRST: i16 = 10;
const LOUDNESS: i16 = 5;
const GIVES: &str = "gives";
const MADE_FROM: &str = "made_from";

pub(crate) struct Followed {
    pub commands: Vec<Command>,
    pub by_hand: Vec<String>,
}

pub(crate) fn new_text(label: &str, model: &str) -> String {
    Item::new(label, model).write()
}

pub(crate) fn is_a_name(key: &str) -> bool {
    let inside = key.rsplit_once('.').map(|(_, inside)| inside);
    matches!(inside, Some("meter" | "first" | "second"))
}

struct Pair {
    of: [String; 2],
    keeps: [bool; 2],
}

impl Pair {
    fn read(row: &Row) -> Pair {
        let names = |member: &str| -> Vec<String> {
            match row.get(member) {
                Some(Json::List(names)) => names.iter().map(words_of).collect(),
                _ => Vec::new(),
            }
        };
        let mut of = names("of").into_iter();
        let of = [(); 2].map(|()| of.next().unwrap_or_default());
        let mut left = names("keeps");
        let keeps = of.each_ref().map(|name| {
            let at = left.iter().position(|kept| kept == name);
            at.map(|at| left.remove(at)).is_some()
        });
        Pair { of, keeps }
    }

    fn write(self, row: &mut Row) {
        let list = |names: Vec<String>| Json::List(names.into_iter().map(Json::Text).collect());
        let kept = self.of.iter().zip(self.keeps);
        let kept: Vec<String> = kept
            .filter(|(_, is_kept)| *is_kept)
            .map(|(name, _)| name.clone())
            .collect();
        row.set("keeps", (!kept.is_empty()).then(|| list(kept)));
        row.set("of", Some(list(self.of.to_vec())));
    }
}

fn gift(at: usize, row: &Row, known: &Known) -> Vec<Entry> {
    vec![
        needed(
            format!("{GIVES}.{at}.meter"),
            "Meter",
            "The meter that using the item changes",
            known.meter_choice(row.get("meter")),
            row.get("meter"),
        ),
        needed(
            format!("{GIVES}.{at}.by"),
            "By",
            "How much is added. Below 0 takes away",
            ANY,
            row.get("by"),
        ),
    ]
}

fn pair(at: usize, row: &Row, known: &Known) -> Vec<Entry> {
    let pair = Pair::read(row);
    let sides = [
        ("first", "First", "keep_first", "Keep First"),
        ("second", "Second", "keep_second", "Keep Second"),
    ];
    let parts = sides.into_iter().zip(pair.of.into_iter().zip(pair.keeps));
    let entries = parts.flat_map(|((name, label, keep, keep_label), (item, is_kept))| {
        let item = Json::Text(item);
        [
            needed(
                format!("{MADE_FROM}.{at}.{name}"),
                label,
                "One of the two items that are put together",
                known.item_choice(Some(&item)),
                Some(&item),
            ),
            entry(
                format!("{MADE_FROM}.{at}.{keep}"),
                keep_label,
                "The player still has it afterwards",
                Type::Flag,
                Some(&Json::Flag(is_kept)),
                Value::Flag(false),
            ),
        ]
    });
    entries.collect()
}

pub(crate) fn parts(whole: &Row, known: &Known) -> Vec<Part> {
    let nothing = || Value::Text(String::new());
    let words = whole.get("text").map(words_of).unwrap_or_default();
    let words = match words.as_str() {
        "" => Vec::new(),
        words => words.split('\n').map(str::to_string).collect(),
    };
    let own = vec![
        needed(
            "label",
            "Name",
            "What the player reads",
            Type::Text,
            whole.get("label"),
        ),
        entry(
            "text",
            "Text",
            "What the pack says about it",
            Type::Lines {
                most: Some(LONGEST_TEXT),
            },
            Some(&Value::Lines(words).to_json()),
            Value::Lines(Vec::new()),
        ),
        needed(
            "model",
            "Model",
            "How it looks when it lies in a level",
            Type::asset(&MODELS),
            whole.get("model"),
        ),
        entry(
            "at_most",
            "Most in One Place",
            "How many fit in one place of the pack",
            Type::Whole {
                min: 1,
                max: MOST_IN_A_PLACE.into(),
            },
            whole.get("at_most"),
            Value::Whole(1),
        ),
        entry(
            "can_drop",
            "Can Be Dropped",
            "Switch it off for what the game cannot be finished without",
            Type::Flag,
            whole.get("can_drop"),
            Value::Flag(true),
        ),
    ];
    let used = vec![
        entry(
            "run",
            "Run",
            "The name of a function in a script that runs when the item is used",
            Type::Text,
            whole.get("run"),
            nothing(),
        ),
        entry(
            "sound",
            "Sound",
            "Played when the item is used",
            Type::asset_or_none(&SOUNDS),
            whole.get("sound"),
            nothing(),
        ),
        entry(
            "loudness",
            "Loudness",
            "How far that sound carries",
            PERCENT,
            whole.get("loudness"),
            Value::Fixed(Hundredths::whole(LOUDNESS)),
        ),
    ];
    let made = vec![entry(
        "on_made",
        "Run When Made",
        "The name of a function in a script that runs when the item was made from others",
        Type::Text,
        whole.get("on_made"),
        nothing(),
    )];
    vec![
        section("Item", "What it is and how it is carried", own),
        section("When Used", "What happens when the player uses it", used),
        Part::Rows(Rows {
            member: GIVES,
            title: "Changes Meters",
            help: "Meters that using it changes. One item is used up",
            noun: "Change",
            rows: whole.rows(GIVES, |at, row| gift(at, row, known)),
            asks_for_words: false,
            why_not: known
                .meters
                .is_empty()
                .then_some("Make a meter first, in the panel Meter"),
            note: None,
        }),
        Part::Rows(Rows {
            member: MADE_FROM,
            title: "Made From",
            help: "Two items that the player puts together to get this one",
            noun: "Pair",
            rows: whole.rows(MADE_FROM, |at, row| pair(at, row, known)),
            asks_for_words: false,
            why_not: (known.items.len() < 2).then_some("Make another item first"),
            note: None,
        }),
        section("When Made", "What happens after it was put together", made),
    ]
}

pub(crate) fn change_row(member: &str, row: &mut Row, inside: &str, value: Option<Json>) {
    if member != MADE_FROM {
        row.set(inside, value);
        return;
    }
    let mut pair = Pair::read(row);
    let is_on = value == Some(Json::Flag(true));
    let name = value.as_ref().map(words_of).unwrap_or_default();
    match inside {
        "first" => pair.of[0] = name,
        "second" => pair.of[1] = name,
        "keep_first" => pair.keeps[0] = is_on,
        _ => pair.keeps[1] = is_on,
    }
    pair.write(row);
}

fn free_pair(project: &Project, own: &str, known: &Known) -> Option<[String; 2]> {
    let (items, _) = items_of(project);
    let is_free = |one: &str, other: &str| {
        let mut pairs = items.iter().flat_map(|(_, item)| &item.made_from);
        !pairs.any(|pair| pair.is_of(one, other))
    };
    let others: Vec<&String> = known.items.iter().filter(|name| *name != own).collect();
    let pairs = others.iter().enumerate().flat_map(|(at, one)| {
        let rest = others[at..].iter();
        rest.map(move |other| [one.to_string(), other.to_string()])
    });
    let mut pairs: Vec<[String; 2]> = pairs.collect();
    pairs.sort_by_key(|[one, other]| (!is_free(one, other), one == other));
    pairs.into_iter().next()
}

pub(crate) fn new_row(
    project: &Project,
    own: &str,
    member: &str,
    known: &Known,
) -> Result<Json, String> {
    if member == GIVES {
        let meter = known.meters.first().ok_or("The project has no meter yet")?;
        let by = Value::Fixed(Hundredths::whole(GIVEN_AT_FIRST)).to_json();
        return Ok(object([("meter", Json::Text(meter.clone())), ("by", by)]));
    }
    let of = free_pair(project, own, known).ok_or("The project has no other item yet")?;
    let of = Json::List(of.map(Json::Text).to_vec());
    Ok(object([("of", of)]))
}

fn renamed(json: &Json, old: &str, new: &str) -> Json {
    match json {
        Json::Text(text) if text == old => Json::Text(new.to_string()),
        Json::List(items) => Json::List(items.iter().map(|it| renamed(it, old, new)).collect()),
        Json::Object(members) => {
            let members = members.iter();
            let members = members.map(|(name, it)| (name.clone(), renamed(it, old, new)));
            Json::Object(members.collect())
        }
        other => other.clone(),
    }
}

fn follow_in_items(project: &Project, member: &str, [old, new]: [&str; 2], found: &mut Followed) {
    let items = project.texts();
    for (file, text) in items.filter(|(file, _)| Thing::of(file) == Some(Thing::Item)) {
        let Ok(held) = members(text) else {
            if text.contains(&format!("{old:?}")) {
                found.by_hand.push(file.to_string());
            }
            continue;
        };
        let Some(before) = held.iter().rev().find(|it| it.name == member) else {
            continue;
        };
        let after = renamed(&before.value, old, new);
        if after == before.value {
            continue;
        }
        if let Ok(text) = with_member(text, member, &after) {
            let edit = Edit::Text(Some(text));
            found.commands.push(Command::new(file, edit));
        }
    }
}

fn follow_in_levels(project: &Project, [old, new]: [&str; 2], found: &mut Followed) {
    let kinds = project.kinds();
    let setting_of = |base: &str| {
        let mut named = NAMES_AN_ITEM.into_iter();
        named.find(|(kind, _)| *kind == base).map(|(_, name)| name)
    };
    let is_old = |value: &Value| matches!(value, Value::Text(text) if text == old);
    for (file, level) in project.levels() {
        let is_kept_as_it_is = level.no_longer_played(kinds).is_some();
        for object in level.objects() {
            let Some(setting) = setting_of(object.base_kind(kinds)) else {
                continue;
            };
            let mut written = object.settings().written();
            if !written.any(|(name, value)| name == setting && is_old(value)) {
                continue;
            }
            if is_kept_as_it_is {
                found.by_hand.push(file.to_string());
                break;
            }
            let value = Some(Value::Text(new.to_string()));
            let field = Field::Setting(setting.to_string(), value);
            let edit = Edit::Change(object.id().clone(), field);
            found.commands.push(Command::new(file, edit));
        }
    }
    for kind in kinds.iter() {
        let usual = setting_of(kind.base()).and_then(|name| kind.setting(name)?.default.as_ref());
        if usual.is_some_and(is_old) {
            found.by_hand.push(kind_file(kind.name()));
        }
    }
}

fn follow_in_scripts(project: &Project, [old, new]: [&str; 2], found: &mut Followed) {
    let quoted = format!("{old:?}");
    for (file, text) in project.scripts() {
        if !text.contains(&quoted) {
            continue;
        }
        let script = Script::read(file.as_str(), text).and_then(|mut script| {
            script.call_items(|name| (name == old).then(|| new.to_string()))?;
            Ok(script.into_text())
        });
        let after = script.unwrap_or_else(|_| text.to_string());
        if after.contains(&quoted) {
            found.by_hand.push(file.to_string());
        }
        if after != text {
            let edit = Edit::Script(Some(after));
            found.commands.push(Command::new(file, edit));
        }
    }
    for (file, text) in project.graphs() {
        if text.contains(&quoted) {
            found.by_hand.push(file.to_string());
        }
    }
}

pub(crate) fn followed(project: &Project, thing: Thing, old: &str, new: &str) -> Followed {
    let mut found = Followed {
        commands: Vec::new(),
        by_hand: Vec::new(),
    };
    let names = [old, new];
    match thing {
        Thing::Meter => follow_in_items(project, GIVES, names, &mut found),
        Thing::Item => {
            follow_in_items(project, MADE_FROM, names, &mut found);
            follow_in_levels(project, names, &mut found);
            follow_in_scripts(project, names, &mut found);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use tickora_core::path::AssetPath;
    use tickora_project::{Kinds, item_file};

    use super::*;

    fn row(text: &str) -> Row {
        Row::of(&Json::parse(text).unwrap())
    }

    fn after(text: &str, changes: &[(&str, Json)]) -> String {
        let mut row = row(text);
        for (inside, value) in changes {
            change_row(MADE_FROM, &mut row, inside, Some(value.clone()));
        }
        row.into_json().compact()
    }

    #[test]
    fn what_a_pair_keeps_follows_the_item_it_stands_for() {
        let name = |name: &str| Json::Text(name.to_string());
        let can = r#"{"of": ["rag", "can"], "keeps": ["can"]}"#;
        assert_eq!(
            after(can, &[("second", name("barrel"))]),
            r#"{"keeps":["barrel"],"of":["rag","barrel"]}"#
        );
        assert_eq!(
            after(can, &[("keep_second", Json::Flag(false))]),
            r#"{"of":["rag","can"]}"#
        );
        let twice = r#"{"of": ["rag", "rag"], "keeps": ["rag"]}"#;
        assert_eq!(
            after(twice, &[("keep_second", Json::Flag(true))]),
            r#"{"keeps":["rag","rag"],"of":["rag","rag"]}"#
        );
    }

    #[test]
    fn a_new_name_is_followed_and_what_cannot_be_read_is_told() {
        let file = |name: &str| AssetPath::new(&item_file(name)).unwrap();
        let torch = "{\"format\": \"tickora-item 0\", \"label\": \"rag\", \"model\": \"a.glb\",\n \"mine\": \"rag\", \"made_from\": [{\"of\": [\"rag\", \"stick\"]}]}";
        let texts = [
            (file("rag"), new_text("rag", "a.glb")),
            (file("torch"), torch.to_string()),
            (file("broken"), "{ \"rag\" ".to_string()),
        ];
        let project = Project::new(Kinds::engine(), []).unwrap();
        let project = project.with_texts(texts).unwrap();
        let found = followed(&project, Thing::Item, "rag", "cloth");
        assert_eq!(found.by_hand, ["items/broken.item.json"]);
        let [command] = &found.commands[..] else {
            panic!("{:?}", found.commands);
        };
        assert_eq!(command.file, file("torch"));
        let written = torch.replace(
            "[{\"of\": [\"rag\", \"stick\"]}]",
            "[{\"of\":[\"cloth\",\"stick\"]}]",
        );
        assert_eq!(command.edit, Edit::Text(Some(written)));
    }
}
