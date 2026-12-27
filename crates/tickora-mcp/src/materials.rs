use serde_json::{Map, Value, json};
use tickora_level::materials::{Sheet, new_material, with_whole_value};
use tickora_project::{Command, Edit, material_file, material_name};
use tickora_render::material_members::{Takes, members};

use crate::desk::{Desk, OpenProject};
use crate::editing::{to_json, unsaved};
use crate::tools::{Args, only, required, tool, typed};

pub fn definitions() -> Vec<Value> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    vec![
        tool(
            "tickora_read_material",
            "Read a material, the text file assets/materials/<name>.material.json: its text and its mistakes with their line. Without a name, list the materials of the project and every value a material can hold.",
            json!({ "name": text("The name of the material, such as \"rock\".") }),
            &[],
        ),
        tool(
            "tickora_set_material",
            "Set values of a material as one step that can be undone; the level is drawn with them at once. A material that has no file yet gets one. Everything else in the file stays as it was written. To put it on an object, set the object's setting material to \"materials/<name>.material.json\" with tickora_set_object.",
            json!({
                "name": text("The name of the material, such as \"rock\"."),
                "set": {
                    "type": "object",
                    "description": "Values by name, such as {\"rough\": 0.3, \"color_picture\": \"textures/rock.png\"}; null takes a value out, so it goes back to the usual one.",
                },
                "copy_of": text("Begin as a copy of this material. Only for a name that has no file yet."),
            }),
            &["name"],
        ),
    ]
}

pub fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Result<Value, String>> {
    Some(match name {
        "tickora_read_material" => read_material(desk, args),
        "tickora_set_material" => set_material(desk, args),
        _ => return None,
    })
}

fn text_of<'a>(open: &'a OpenProject, name: &str) -> Result<Option<&'a str>, String> {
    Ok(open.project.text(&material_file(name)?))
}

fn told(text: &str) -> (Vec<String>, Vec<String>) {
    let sheet = Sheet::read(text);
    let lines = |found: Vec<tickora_project::member_text::Mistake>| {
        let lines = found.into_iter();
        lines
            .map(|it| format!("line {}: {}", it.line, it.reason))
            .collect()
    };
    (lines(sheet.mistakes), lines(sheet.notes))
}

fn values() -> Value {
    let mut known = Map::new();
    for member in members().filter(|member| member.part.is_none_or(|part| part == 0)) {
        let several = |what: &str| match member.part {
            Some(_) => format!("a list of {}, each {what}", member.parts()),
            None => what.to_string(),
        };
        let takes = match member.takes {
            Takes::Number { least, most } => several(&format!("a number from {least} to {most}")),
            Takes::Count { least, most } => {
                several(&format!("a whole number from {least} to {most}"))
            }
            Takes::Colour => "three numbers of at least 0: red, green, blue".to_string(),
            Takes::Choice(words) => format!("one of {}", words.join(", ")),
            Takes::Picture => "the path of a picture in the assets folder".to_string(),
            Takes::Material => several("the name of a material"),
        };
        known.insert(
            member.name.to_string(),
            json!(format!("{takes}. {}", member.help)),
        );
    }
    Value::Object(known)
}

fn read_material(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["name"])?;
    let open = desk.project()?;
    let name: Option<String> = typed(args, "name")?;
    let files = open.project.texts().map(|(file, _)| file);
    let names: Vec<&str> = files.filter_map(material_name).collect();
    let Some(name) = name else {
        return Ok(json!({ "materials": names, "values": values() }));
    };
    let text = text_of(open, &name)?.ok_or_else(|| {
        format!(
            "no material {name:?} has a file; there is {}",
            names.join(", ")
        )
    })?;
    let (mistakes, notes) = told(text);
    Ok(json!({
        "file": material_file(&name)?.as_str(),
        "text": text,
        "mistakes": mistakes,
        "notes": notes,
    }))
}

fn set_material(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["name", "set", "copy_of"])?;
    let open = desk.project()?;
    let name: String = required(args, "name")?;
    let file = material_file(&name)?;
    let set: Map<String, Value> = typed(args, "set")?.unwrap_or_default();
    let copy_of: Option<String> = typed(args, "copy_of")?;
    let before = open.project.text(&file).map(str::to_string);
    let is_new = before.is_none();
    let mut text = match (before, copy_of) {
        (Some(_), Some(_)) => return Err(format!("{file} is already there")),
        (Some(text), None) => text,
        (None, None) => new_material(),
        (None, Some(from)) => text_of(open, &from)?
            .ok_or_else(|| format!("no material {from:?} has a file"))?
            .to_string(),
    };
    for (member, value) in &set {
        let value = match value {
            Value::Null => None,
            value => Some(to_json(value)?),
        };
        text = with_whole_value(&text, member, value.as_ref())?;
    }
    let (mistakes, notes) = told(&text);
    if let (Some(mistake), false) = (mistakes.first(), set.is_empty()) {
        return Err(mistake.clone());
    }
    let step = if is_new {
        format!("New material {name}")
    } else {
        format!("Set {name}")
    };
    let commands = vec![Command::new(&file, Edit::Text(Some(text.clone())))];
    let changed = open.run(&step, commands)?;
    Ok(json!({
        "step": changed.then_some(step),
        "file": file.as_str(),
        "text": text,
        "mistakes": mistakes,
        "notes": notes,
        "unsaved": unsaved(open),
    }))
}
