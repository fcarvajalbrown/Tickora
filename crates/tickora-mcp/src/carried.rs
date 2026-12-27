use serde_json::{Map, Value, json};
use tickora_core::path::AssetPath;
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::member_text::{with_member, without_member};
use tickora_project::{
    Command, Edit, ITEM_ENDING, ITEM_FOLDER, ITEM_MEMBERS, Item, METER_ENDING, METER_FOLDER,
    METER_MEMBERS, Meter, item_file, items_of, meter_file, meters_of,
};

use crate::desk::{Desk, OpenProject};
use crate::editing::{to_json, unsaved};
use crate::tools::{Args, only, required, tool, typed};

#[derive(Clone, Copy, PartialEq)]
enum Carried {
    Item,
    Meter,
}

impl Carried {
    fn word(self) -> &'static str {
        match self {
            Carried::Item => "item",
            Carried::Meter => "meter",
        }
    }

    fn members(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Carried::Item => &ITEM_MEMBERS,
            Carried::Meter => &METER_MEMBERS,
        }
    }

    fn file(self, name: &str) -> Result<AssetPath, String> {
        AssetPath::new(&match self {
            Carried::Item => item_file(name),
            Carried::Meter => meter_file(name),
        })
    }

    fn names(self, open: &OpenProject) -> Vec<String> {
        let (folder, ending) = match self {
            Carried::Item => (ITEM_FOLDER, ITEM_ENDING),
            Carried::Meter => (METER_FOLDER, METER_ENDING),
        };
        let files = open.project.texts();
        let names = files.filter_map(|(file, _)| {
            let name = file.as_str().strip_prefix(folder)?;
            name.strip_suffix(ending).map(str::to_string)
        });
        names.collect()
    }

    fn empty(self) -> String {
        format!("{{\n  \"format\": \"tickora-{} 0\"\n}}\n", self.word())
    }

    fn checked(self, open: &OpenProject, name: &str, text: &str) -> Result<String, String> {
        let read = |why: tickora_project::LevelError| why.to_string();
        match self {
            Carried::Item => {
                let item = Item::read(text.as_bytes()).map_err(read)?;
                let whole = item.write();
                items_of(&open.project).0.add(name, item)?;
                Ok(whole)
            }
            Carried::Meter => {
                let meter = Meter::read(text.as_bytes()).map_err(read)?;
                let whole = meter.write();
                meters_of(&open.project).0.add(name, meter)?;
                Ok(whole)
            }
        }
    }

    fn told(self, open: &OpenProject, name: &str) -> Result<Vec<String>, String> {
        let file = self.file(name)?;
        let (items, unread_items) = items_of(&open.project);
        let (meters, unread_meters) = meters_of(&open.project);
        let (all, files): (_, Vec<String>) = match self {
            Carried::Item => {
                let files = items.get(name).map(|item| vec![&item.model, &item.sound]);
                let files = files.into_iter().flatten().cloned().collect();
                ([unread_items, items.warnings(&meters)].concat(), files)
            }
            Carried::Meter => {
                let shows = meters.get(name).into_iter().flat_map(|meter| &meter.shows);
                (unread_meters, shows.map(|show| show.file.clone()).collect())
            }
        };
        let own = all.into_iter().map(|it| it.reason);
        let mut told: Vec<String> = own.filter(|it| it.starts_with(file.as_str())).collect();
        let assets = open.folder.root().join(ASSET_FOLDER);
        for missing in files.iter().filter(|it| !it.is_empty()) {
            if !assets.join(missing).is_file() {
                told.push(format!(
                    "{file}: names {missing:?}, which is not in the assets folder"
                ));
            }
        }
        Ok(told)
    }
}

pub fn definitions() -> Vec<Value> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let set = |example: &str| {
        json!({
            "type": "object",
            "description": format!("Values by name, such as {example}; null takes a value out, so it goes back to the usual one."),
        })
    };
    vec![
        tool(
            "tickora_read_item",
            "Read an item, a thing the player carries in the pack: the text file items/<name>.item.json and what is wrong with it. Without a name, list the items of the project and every value an item can hold.",
            json!({ "name": text("The name of the item, such as \"fuse\".") }),
            &[],
        ),
        tool(
            "tickora_set_item",
            "Set values of an item as one step that can be undone. An item that has no file yet gets one; it needs a label and a model. To put it in a level, place an object of the kind \"item\" whose setting item is its name.",
            json!({
                "name": text("The name of the item: small letters, digits and _."),
                "set": set("{\"label\": \"old fuse\", \"model\": \"meshes/fuse.glb\", \"at_most\": 3}"),
            }),
            &["name", "set"],
        ),
        tool(
            "tickora_read_meter",
            "Read a meter, a number of the whole game such as health, fear or air: the text file meters/<name>.meter.json and what is wrong with it. Without a name, list the meters of the project and every value a meter can hold.",
            json!({ "name": text("The name of the meter, such as \"fear\".") }),
            &[],
        ),
        tool(
            "tickora_set_meter",
            "Set values of a meter as one step that can be undone. A meter that has no file yet gets one; it needs a label.",
            json!({
                "name": text("The name of the meter: small letters, digits and _."),
                "set": set("{\"label\": \"Fear\", \"moves\": [{\"while\": \"in_the_dark\", \"by\": 0.5}]}"),
            }),
            &["name", "set"],
        ),
    ]
}

pub fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Result<Value, String>> {
    Some(match name {
        "tickora_read_item" => read(desk, args, Carried::Item),
        "tickora_set_item" => set(desk, args, Carried::Item),
        "tickora_read_meter" => read(desk, args, Carried::Meter),
        "tickora_set_meter" => set(desk, args, Carried::Meter),
        _ => return None,
    })
}

fn read(desk: &mut Desk, args: &Args, sort: Carried) -> Result<Value, String> {
    only(args, &["name"])?;
    let open = desk.project()?;
    let name: Option<String> = typed(args, "name")?;
    let names = sort.names(open);
    let Some(name) = name else {
        let values = sort.members().iter();
        let values: Map<String, Value> = values
            .map(|(name, takes)| (name.to_string(), json!(takes)))
            .collect();
        return Ok(match sort {
            Carried::Item => json!({ "items": names, "values": values }),
            Carried::Meter => json!({ "meters": names, "values": values }),
        });
    };
    let file = sort.file(&name)?;
    let text = open.project.text(&file).ok_or_else(|| {
        let word = sort.word();
        format!("there is no {word} {name:?}; there is {}", names.join(", "))
    })?;
    Ok(json!({
        "file": file.as_str(),
        "text": text,
        "warnings": sort.told(open, &name)?,
    }))
}

fn set(desk: &mut Desk, args: &Args, sort: Carried) -> Result<Value, String> {
    only(args, &["name", "set"])?;
    let open = desk.project()?;
    let name: String = required(args, "name")?;
    let set: Map<String, Value> = required(args, "set")?;
    let word = sort.word();
    let file = sort.file(&name)?;
    let before = open.project.text(&file).map(str::to_string);
    let is_new = before.is_none();
    let mut text = before.unwrap_or_else(|| sort.empty());
    for (member, value) in &set {
        if !sort.members().iter().any(|(known, _)| known == member) {
            let known: Vec<&str> = sort.members().iter().map(|(known, _)| *known).collect();
            return Err(
                format!("an {word} has no {member:?}; it has {}", known.join(", "))
                    .replacen("an meter", "a meter", 1),
            );
        }
        let changed = match value {
            Value::Null => without_member(&text, member),
            value => with_member(&text, member, &to_json(value)?),
        };
        text = changed
            .map_err(|mistake| format!("{file} line {}: {}", mistake.line, mistake.reason))?;
    }
    let whole = sort.checked(open, &name, &text)?;
    if is_new {
        text = whole;
    }
    let step = if is_new {
        format!("New {word} {name}")
    } else {
        format!("Set {word} {name}")
    };
    let commands = vec![Command::new(&file, Edit::Text(Some(text.clone())))];
    let changed = open.run(&step, commands)?;
    Ok(json!({
        "step": changed.then_some(step),
        "file": file.as_str(),
        "text": text,
        "warnings": sort.told(open, &name)?,
        "unsaved": unsaved(open),
    }))
}
