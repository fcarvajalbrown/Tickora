use std::collections::BTreeMap;

use tickora_core::path::AssetPath;

use crate::command::{Command, Edit, Field};
use crate::id::ObjectId;
use crate::json::Json;
use crate::kind::{Kind, Kinds, Value, vector, vector_json};
use crate::level::Level;
use crate::light_file::{light_text, read_light_text};
use crate::line::{Line, list_json};
use crate::number::Hundredths;
use crate::project::Project;
use crate::read::{Members, read_id, read_object};

fn text(value: &str) -> Json {
    Json::Text(value.to_string())
}

fn object(members: Vec<(&str, Json)>) -> Json {
    let mut members: Vec<(String, Json)> = members
        .into_iter()
        .map(|(name, json)| (name.to_string(), json))
        .collect();
    members.sort_by(|a, b| a.0.cmp(&b.0));
    Json::Object(members)
}

fn value_json(value: &Option<Value>) -> Json {
    value.as_ref().map_or(Json::Null, Value::to_json)
}

fn field_members(field: &Field) -> Vec<(&'static str, Json)> {
    match field {
        Field::Name(name) => vec![("name", text(name))],
        Field::Folder(folder) => vec![("folder", text(folder))],
        Field::At(at) => vec![("at", vector_json(at))],
        Field::Turn(turn) => vec![("turn", vector_json(turn))],
        Field::On(lines) => vec![("on", list_json(lines))],
        Field::Setting(name, value) => {
            vec![("setting", text(name)), ("value", value_json(value))]
        }
    }
}

impl Command {
    pub fn to_json(&self) -> Json {
        let mut members = vec![("file", text(self.file.as_str()))];
        let (word, more) = match &self.edit {
            Edit::CreateFile(level) => ("create_file", vec![("level", text(&level.write()))]),
            Edit::DeleteFile => ("delete_file", Vec::new()),
            Edit::MoveFile(to) => ("move_file", vec![("to", text(to.as_str()))]),
            Edit::Script(script) => {
                let script = script.as_deref().map_or(Json::Null, text);
                ("script", vec![("text", script)])
            }
            Edit::Text(whole) => {
                let whole = whole.as_deref().map_or(Json::Null, text);
                ("text_file", vec![("text", whole)])
            }
            Edit::Light(bytes) => {
                let bytes = bytes.as_deref().map(light_text);
                let bytes = bytes.map_or(Json::Null, Json::Text);
                ("light", vec![("light", bytes)])
            }
            Edit::NameLevel(name) => ("name_level", vec![("name", text(name))]),
            Edit::World(name, value) => (
                "world",
                vec![("setting", text(name)), ("value", value_json(value))],
            ),
            Edit::On(lines) => ("on", vec![("on", list_json(lines))]),
            Edit::Create(object) => ("create", vec![("object", object.to_json())]),
            Edit::Delete(id) => ("delete", vec![("id", text(id.as_str()))]),
            Edit::Change(id, field) => {
                let mut more = field_members(field);
                more.push(("id", text(id.as_str())));
                ("change", more)
            }
        };
        members.push(("do", text(word)));
        members.extend(more);
        object(members)
    }

    pub fn list_to_json(commands: &[Command]) -> Json {
        Json::List(commands.iter().map(Command::to_json).collect())
    }

    pub fn read_list(project: &Project, json: &Json) -> Result<Vec<Command>, String> {
        let Json::List(items) = json else {
            return Err(format!("commands should be a list, found {}", json.what()));
        };
        let mut made: BTreeMap<(AssetPath, ObjectId), String> = BTreeMap::new();
        let mut commands = Vec::with_capacity(items.len());
        for (place, item) in items.iter().enumerate() {
            let command = read_command(project, &made, item)
                .map_err(|reason| format!("command {}: {reason}", place + 1))?;
            if let Edit::Create(object) = &command.edit {
                let key = (command.file.clone(), object.id().clone());
                made.insert(key, object.kind().to_string());
            }
            commands.push(command);
        }
        Ok(commands)
    }
}

fn need_text<'a>(members: &mut Members<'a>, name: &str) -> Result<&'a str, String> {
    let json = members.need(name)?;
    json.text()
        .ok_or_else(|| format!("{name:?} should be text, found {}", json.what()))
}

fn read_value(kind: Option<&Kind>, name: &str, json: &Json) -> Result<Option<Value>, String> {
    if matches!(json, Json::Null) {
        return Ok(None);
    }
    match kind.filter(|kind| kind.setting(name).is_some()) {
        Some(kind) => kind.read(name, json).map(Some),
        None => Ok(Some(Value::Unknown(json.clone()))),
    }
}

fn read_place(name: &str, json: &Json) -> Result<[Hundredths; 3], String> {
    vector(json).ok_or_else(|| format!("{name:?} should be three numbers"))
}

fn kind_of<'a>(
    project: &'a Project,
    made: &'a BTreeMap<(AssetPath, ObjectId), String>,
    file: &AssetPath,
    id: &ObjectId,
) -> Option<&'a Kind> {
    let kinds: &Kinds = project.kinds();
    let name = match made.get(&(file.clone(), id.clone())) {
        Some(name) => Some(name.as_str()),
        None => project
            .level(file)
            .and_then(|level| level.object(id))
            .map(|object| object.kind()),
    };
    kinds.get(name?)
}

fn read_command(
    project: &Project,
    made: &BTreeMap<(AssetPath, ObjectId), String>,
    json: &Json,
) -> Result<Command, String> {
    let mut members = Members::of(json)?;
    let file = AssetPath::new(need_text(&mut members, "file")?)?;
    let word = need_text(&mut members, "do")?;
    let edit = match word {
        "create_file" => {
            let level = need_text(&mut members, "level")?;
            let level = Level::read(project.kinds(), level.as_bytes());
            Edit::CreateFile(level.map_err(|error| error.to_string())?)
        }
        "delete_file" => Edit::DeleteFile,
        "move_file" => Edit::MoveFile(AssetPath::new(need_text(&mut members, "to")?)?),
        "script" | "text_file" => {
            let whole = match members.need("text")? {
                Json::Null => None,
                Json::Text(whole) => Some(whole.clone()),
                other => return Err(format!("\"text\" should be text, found {}", other.what())),
            };
            if word == "script" {
                Edit::Script(whole)
            } else {
                Edit::Text(whole)
            }
        }
        "light" => Edit::Light(match members.need("light")? {
            Json::Null => None,
            Json::Text(bytes) => Some(read_light_text(bytes)?),
            other => return Err(format!("\"light\" should be text, found {}", other.what())),
        }),
        "name_level" => Edit::NameLevel(need_text(&mut members, "name")?.to_string()),
        "world" => {
            let name = need_text(&mut members, "setting")?;
            let value = read_value(Some(project.kinds().world()), name, members.need("value")?)?;
            Edit::World(name.to_string(), value)
        }
        "on" => Edit::On(Line::read_list(members.need("on")?)?),
        "create" => {
            let object = members.need("object")?;
            let id = read_id(object)?;
            Edit::Create(read_object(project.kinds(), id, object)?)
        }
        "delete" => Edit::Delete(ObjectId::new(need_text(&mut members, "id")?)?),
        "change" => {
            let id = ObjectId::new(need_text(&mut members, "id")?)?;
            let field = if let Some(name) = members.take("name") {
                Field::Name(name.text().ok_or("\"name\" should be text")?.to_string())
            } else if let Some(folder) = members.take("folder") {
                Field::Folder(
                    folder
                        .text()
                        .ok_or("\"folder\" should be text")?
                        .to_string(),
                )
            } else if let Some(at) = members.take("at") {
                Field::At(read_place("at", at)?)
            } else if let Some(turn) = members.take("turn") {
                Field::Turn(read_place("turn", turn)?)
            } else if let Some(on) = members.take("on") {
                Field::On(Line::read_list(on)?)
            } else {
                let name = need_text(&mut members, "setting")?;
                let kind = kind_of(project, made, &file, &id);
                let value = read_value(kind, name, members.need("value")?)?;
                Field::Setting(name.to_string(), value)
            };
            Edit::Change(id, field)
        }
        other => return Err(format!("{other:?} is not something a command does")),
    };
    if let Some(name) = members.rest().keys().next() {
        return Err(format!("{word:?} takes no {name:?}"));
    }
    Ok(Command { file, edit })
}
