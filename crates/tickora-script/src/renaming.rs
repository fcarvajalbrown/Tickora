use tickora_core::path::AssetPath;
use tickora_project::kind_file::kind_file;
use tickora_project::member_text::{members, with_member};
use tickora_project::ways::NAMES_AN_ITEM;
use tickora_project::{
    Command, Edit, Field, ITEM_ENDING, ITEM_FOLDER, Json, Named, Project, Value,
};

use crate::rows::Script;

const GIVES: &str = "gives";
const MADE_FROM: &str = "made_from";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Followed {
    pub commands: Vec<Command>,
    pub by_hand: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Renaming {
    pub step: String,
    pub old: AssetPath,
    pub new: AssetPath,
    pub commands: Vec<Command>,
    pub by_hand: Vec<String>,
}

fn without_joints(text: &str) -> String {
    let is_quote = |it: Option<char>| matches!(it, Some('"' | '`'));
    let mut joined = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('+') {
        let (before, after) = (rest[..at].trim_end(), rest[at + 1..].trim_start());
        if is_quote(before.chars().next_back()) && is_quote(after.chars().next()) {
            joined.push_str(&before[..before.len() - 1]);
            rest = &after[1..];
        } else {
            joined.push_str(&rest[..=at]);
            rest = &rest[at + 1..];
        }
    }
    joined + rest
}

pub fn may_name(text: &str, name: &str) -> bool {
    let quoted = format!("{name:?}");
    let is_put_together = || {
        let told = without_joints(text).replace('`', "\"");
        told.contains(&quoted)
    };
    text.contains(&quoted) || is_put_together()
}

fn is_an_item(file: &AssetPath) -> bool {
    file.as_str().starts_with(ITEM_FOLDER) && file.as_str().ends_with(ITEM_ENDING)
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
    for (file, text) in items.filter(|(file, _)| is_an_item(file)) {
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
    for (file, text) in project.scripts() {
        if !may_name(text, old) {
            continue;
        }
        let script = Script::read(file.as_str(), text).and_then(|mut script| {
            script.call_items(|name| (name == old).then(|| new.to_string()))?;
            Ok(script.into_text())
        });
        let after = script.unwrap_or_else(|_| text.to_string());
        if may_name(&after, old) {
            found.by_hand.push(file.to_string());
        }
        if after != text {
            let edit = Edit::Script(Some(after));
            found.commands.push(Command::new(file, edit));
        }
    }
    for (file, text) in project.graphs() {
        if may_name(text, old) {
            found.by_hand.push(file.to_string());
        }
    }
}

pub fn followed(project: &Project, named: Named, old: &str, new: &str) -> Followed {
    let mut found = Followed::default();
    let names = [old, new];
    match named {
        Named::Meter => follow_in_items(project, GIVES, names, &mut found),
        Named::Item => {
            follow_in_items(project, MADE_FROM, names, &mut found);
            follow_in_levels(project, names, &mut found);
            follow_in_scripts(project, names, &mut found);
        }
    }
    found
}

pub fn renaming(project: &Project, named: Named, from: &str, to: &str) -> Result<Renaming, String> {
    let (old, new) = (named.file(from)?, named.new_file(to)?);
    if old == new {
        return Err(format!("It is called {to} already"));
    }
    let text = project
        .text(&old)
        .ok_or_else(|| format!("{old} is not in this project"))?;
    if project.text(&new).is_some() {
        return Err(format!("{new} is already there. Choose another name"));
    }
    let Followed { commands, by_hand } = followed(project, named, from, to);
    let (own, others): (Vec<Command>, Vec<Command>) = commands
        .into_iter()
        .partition(|command| command.file == old);
    let own = own.into_iter().next().map(|command| command.edit);
    let own = own.unwrap_or_else(|| Edit::Text(Some(text.to_string())));
    let mut commands = vec![
        Command::new(&new, own),
        Command::new(&old, Edit::Text(None)),
    ];
    commands.extend(others);
    Ok(Renaming {
        step: format!("Rename {from} to {to}"),
        old,
        new,
        commands,
        by_hand,
    })
}

#[cfg(test)]
mod tests {
    use tickora_project::{Item, Kinds};

    use super::*;

    const TORCH: &str = "{\"format\": \"tickora-item 0\", \"label\": \"rag\", \"model\": \"a.glb\",\n \"mine\": \"rag\", \"made_from\": [{\"of\": [\"rag\", \"stick\"]}]}";

    fn file(name: &str) -> AssetPath {
        Named::Item.file(name).unwrap()
    }

    fn project() -> Project {
        let texts = [
            (file("rag"), Item::new("rag", "a.glb").write()),
            (file("torch"), TORCH.to_string()),
            (file("broken"), "{ \"rag\" ".to_string()),
        ];
        let project = Project::new(Kinds::engine(), []).unwrap();
        project.with_texts(texts).unwrap()
    }

    #[test]
    fn a_name_is_seen_in_every_kind_of_quotes_and_in_pieces() {
        for told in [
            "give(\"rag\", 1);",
            "give(`rag`, 1);",
            "give(\"ra\" + \"g\", 1);",
            "give(\"r\"\n    + `a`+\"g\", 1 + 2);",
            "say(\"rag\" + \" is wet\");",
        ] {
            assert!(may_name(told, "rag"), "{told}");
        }
        for other in [
            "give(\"rags\", 1 + 1);",
            "let rag = 1; rag += 2;",
            "give(\"ra\", \"g\");",
            "+",
        ] {
            assert!(!may_name(other, "rag"), "{other}");
        }
    }

    #[test]
    fn a_new_name_is_followed_and_what_cannot_be_read_is_told() {
        let found = followed(&project(), Named::Item, "rag", "cloth");
        assert_eq!(found.by_hand, ["items/broken.item.json"]);
        let [command] = &found.commands[..] else {
            panic!("{:?}", found.commands);
        };
        assert_eq!(command.file, file("torch"));
        let written = TORCH.replace(
            "[{\"of\": [\"rag\", \"stick\"]}]",
            "[{\"of\":[\"cloth\",\"stick\"]}]",
        );
        assert_eq!(command.edit, Edit::Text(Some(written)));
    }

    #[test]
    fn the_file_moves_as_it_is_and_a_taken_name_is_refused() {
        let project = project();
        let made = renaming(&project, Named::Item, "rag", "cloth").unwrap();
        let whole = Edit::Text(project.text(&file("rag")).map(str::to_string));
        assert_eq!(made.commands[0], Command::new(&file("cloth"), whole));
        let gone = Command::new(&file("rag"), Edit::Text(None));
        assert_eq!(made.commands[1], gone);
        assert_eq!(made.commands.len(), 3);
        for (from, to) in [("rag", "torch"), ("rag", "rag"), ("wood", "log")] {
            assert!(renaming(&project, Named::Item, from, to).is_err());
        }
    }
}
