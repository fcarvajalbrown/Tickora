use serde_json::{Value, json};
use tickora_core::path::AssetPath;
use tickora_project::ways::{arrivals, exits_that_stay};
use tickora_project::{Command, Edit, Field, Named, Project, is_shared, level_of};
use tickora_script::renaming::may_name;
use tickora_script::wiring::find;

use crate::desk::{Desk, OpenProject};
use crate::editing::{chosen, unsaved};
use crate::tools::{Args, only, required, tool};

const OBJECT: &str = "object";
const NOT_LOOKED_AT: &str = "Rust code of the game, recorded games, saved games and names a script makes from variables are not looked at and may still have the old name.";

pub fn definitions() -> Vec<Value> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let words = [Named::Item.word(), Named::Meter.word(), OBJECT];
    vec![tool(
        "tickora_rename",
        "Give an item, a meter or an object, such as an arrival, another name, and follow the name where it is used, all as one step that can be undone. An item is followed in other items, in the levels and in the scripts, a meter in the items that change it, an arrival in the exits that lead to it, any object in the script of its level. changed names the files. by_hand names those that may still have the old name, because it could not be followed there, and other objects that have the new name too. not_looked_at says where nobody looked. After an undo, call this again instead of tickora_redo.",
        json!({
            "what": { "type": "string", "enum": words },
            "name": text("The name it has now; for an object its id or its name."),
            "to": text("The new name. For an item or a meter small letters, digits and _."),
            "level": text("For an object: its level file. Default: the project's first level."),
        }),
        &["what", "name", "to"],
    )]
}

pub fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Result<Value, String>> {
    (name == "tickora_rename").then(|| rename(desk, args))
}

fn rename(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["what", "name", "to", "level"])?;
    let what: String = required(args, "what")?;
    let from: String = required(args, "name")?;
    let to: String = required(args, "to")?;
    let named = Named::by_word(&what);
    if named.is_none() && what != OBJECT {
        return Err(format!("what is item, meter or object, found {what:?}"));
    }
    if named.is_some() && args.contains_key("level") {
        return Err("level goes with what \"object\"".to_string());
    }
    let open = desk.project()?;
    let before = open.project.clone();
    let (step, by_hand) = match named {
        Some(named) => {
            let (step, by_hand) = open.rename(named, &from, &to)?;
            (Some(step), by_hand)
        }
        None => rename_object(open, args, &from, &to)?,
    };
    Ok(json!({
        "step": step,
        "changed": changed(&before, &open.project),
        "by_hand": by_hand,
        "not_looked_at": NOT_LOOKED_AT,
        "unsaved": unsaved(open),
    }))
}

fn rename_object(
    open: &mut OpenProject,
    args: &Args,
    from: &str,
    to: &str,
) -> Result<(Option<String>, Vec<String>), String> {
    if to.trim().is_empty() {
        return Err("the new name is empty".to_string());
    }
    let file = chosen(open, args)?;
    let object = find(open.level(&file)?, from).map_err(|lost| lost.tell(from))?;
    let (id, old) = (object.id().clone(), object.name.clone());
    let step = format!(
        "Rename {} to {to}",
        if old.is_empty() { from } else { &old }
    );
    let edit = Edit::Change(id.clone(), Field::Name(to.to_string()));
    let is_new = open.run(&step, vec![Command::new(&file, edit)])?;
    if !is_new {
        return Ok((None, Vec::new()));
    }
    let project = &open.project;
    let level = open.level(&file)?;
    let mut by_hand = Vec::new();
    if !old.is_empty() {
        by_hand.extend(still_named(project, &file, &old));
        if arrivals(level, project.kinds()).any(|arrival| *arrival.id() == id) {
            let stay = exits_that_stay(project, &file, &old).into_iter();
            by_hand.extend(stay.map(|level| level.to_string()));
        }
    }
    let others = level.objects().filter(|it| *it.id() != id && it.name == to);
    let others: Vec<String> = others
        .map(|other| format!("{file}: {} is called {to} too", other.id()))
        .collect();
    if !others.is_empty() {
        by_hand.extend(still_named(project, &file, to));
        by_hand.extend(others);
    }
    by_hand.sort();
    by_hand.dedup();
    Ok((Some(step), by_hand))
}

fn still_named(project: &Project, level: &AssetPath, name: &str) -> Vec<String> {
    let reach_it = |file: &AssetPath| {
        is_shared(file.as_str()) || level_of(file).is_some_and(|own| own == *level)
    };
    let files = project.functions();
    files
        .filter(|(file, text)| reach_it(file) && may_name(text, name))
        .map(|(file, _)| file.to_string())
        .collect()
}

fn changed(before: &Project, after: &Project) -> Vec<String> {
    let mut changed = Vec::new();
    for (one, other) in [(before, after), (after, before)] {
        let levels = one.levels();
        let levels = levels.filter(|(file, level)| other.level(file) != Some(*level));
        changed.extend(levels.map(|(file, _)| file.to_string()));
        let scripts = one.functions();
        let scripts = scripts.filter(|(file, text)| other.script(file) != Some(*text));
        changed.extend(scripts.map(|(file, _)| file.to_string()));
        let texts = one.texts();
        let texts = texts.filter(|(file, text)| other.text(file) != Some(*text));
        changed.extend(texts.map(|(file, _)| file.to_string()));
    }
    changed.sort();
    changed.dedup();
    changed
}
