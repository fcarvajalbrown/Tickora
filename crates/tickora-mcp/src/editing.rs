use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use tickora_core::path::AssetPath;
use tickora_level::{BakedLight, Lens, LevelView, Source, start_camera};
use tickora_link::{Client, LinkFile};
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::{
    Answers, COPIED_ASIDE_CM, Command, Conversion, ConversionNote, Edit, Field, Hundredths, Json,
    Kind, Kinds, Level, Line, NewLevel, Object, ObjectId, Reading, Setting, Type, Unit, Warning,
    Word, aside, copied_level, copies, light_of, moved, named,
};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{DEFAULT_SIZE, MAX_SIZE, MIN_SIZE, PerspectiveCamera, Rotator, Viewport};

use crate::desk::{Again, Desk, OpenProject, Saved};
use crate::looking::{self, Looking};
use crate::several::Chosen;
use crate::shot::{self, Shot, View};
use crate::tools::{
    Args, DEFAULT_QUERY_LIMIT, image_block, only, output_file, required, tool, typed,
};
use crate::{
    backups, carried, debugging, materials, paths, projects, renaming, saved, scripts, several,
};

pub type Answer = Result<(Value, Option<Value>), String>;

const WORLD: &str = "world";
const PICTURE_KEYS: [&str; 10] = [
    "level",
    "location",
    "rotation",
    "fov",
    "camera",
    "width",
    "height",
    "view_mode",
    "gamma",
    "shadow_quality",
];

pub fn definitions() -> Vec<Value> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let three = |about: &str| {
        json!({
            "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3,
            "description": about,
        })
    };
    let level = text(
        "A level file such as \"levels/cellar.level.json\". Default: the project's first level.",
    );
    let at = three("Place [x, y, z] in centimetres: X forward, Y right, Z up.");
    let turn = three("[pitch, yaw, roll] in degrees.");
    let on = |of: &str| {
        json!({
            "type": "array",
            "description": format!("What runs when something happens, from top to bottom, instead of what was there. tickora_describe_kind lists the events of {of}. [] clears it."),
            "items": {
                "type": "object",
                "properties": {
                    "when": { "type": "string", "description": "An event, such as \"entered\"." },
                    "run": { "type": "string", "description": "The name of a function: small letters, digits and _." },
                    "once": { "type": "boolean", "default": false, "description": "Only the first time." },
                },
                "required": ["when", "run"],
            },
        })
    };
    let id = text("The id of an object, as tickora_list_objects gives it.");
    let ids = json!({
        "type": "array", "items": { "type": "string" }, "minItems": 1,
        "description": "The ids of several objects.",
    });
    let in_folder = text(
        "Instead of ids: every object in this folder of the list and in the folders inside it.",
    );
    let parts = |about: &str| {
        json!({
            "type": "array", "items": { "type": ["number", "null"] }, "minItems": 3, "maxItems": 3,
            "description": about,
        })
    };
    let size = json!({ "type": "integer", "minimum": MIN_SIZE, "maximum": MAX_SIZE, "default": DEFAULT_SIZE });
    let mut tools = vec![
        tool(
            "tickora_open_project",
            "Open a project folder to edit its levels: tickora.json and every levels/*.level.json. The other editing tools work on the open project, and nothing reaches the disk before tickora_save_project. With create, a name, a folder that has no tickora.json yet becomes a new project of levels without a game (tickora_new_project makes a whole one), with an empty level levels/main.level.json when it has none. A project with unsaved changes is only replaced with discard true, which drops them. A project of an older Tickora is refused with the list of what would change, and is opened with convert true: converted then tells what changed and the backup of the whole project. path must be relative and stay inside the server's working directory.",
            json!({
                "path": text("The project folder. Default: the working directory."),
                "create": text("The name of a new project."),
                "discard": { "type": "boolean", "default": false },
                "convert": { "type": "boolean", "default": false, "description": "Convert a project of an older Tickora, after a backup of all of it." },
            }),
            &[],
        ),
        tool(
            "tickora_list_objects",
            "List the objects of a level as its file holds them, sorted by id, with the settings of its world. on is what an object or the level runs when something happens. A setting that is not shown has its default, which tickora_describe_kind tells. kind and folder keep only the objects that match. Skip the first ones with skip when truncated is true.",
            json!({
                "level": level,
                "kind": text("Only objects of this kind."),
                "folder": text("Only objects in this folder of the list, or in one inside it."),
                "skip": { "type": "integer", "minimum": 0, "default": 0 },
                "limit": { "type": "integer", "minimum": 0, "default": DEFAULT_QUERY_LIMIT },
            }),
            &[],
        ),
        tool(
            "tickora_describe_kind",
            "Say what a kind of object can be set to: each setting with what it takes, its unit, limits, default and one line of help, and the events, actions and readings it has for functions. \"world\" is what holds everywhere in a level. Without kind, list the kinds.",
            json!({ "kind": text("Such as \"point_light\", \"mesh\" or \"world\".") }),
            &[],
        ),
        tool(
            "tickora_place_object",
            "Put a new object in a level, as one step that can be undone. It gets a new id, which comes back with it.",
            json!({
                "level": level,
                "kind": text("Such as \"point_light\" or \"mesh\"."),
                "at": at,
                "turn": turn,
                "name": text("Free text for people."),
                "folder": text("Where it is in the list of objects, such as \"Lights/Upstairs\"."),
                "set": { "type": "object", "description": "Settings of its kind by name, such as {\"intensity\": 4}." },
                "on": on("the kind"),
            }),
            &["kind", "at"],
        ),
        tool(
            "tickora_set_object",
            "Change one object with id, or several at once with ids or in_folder: place, turn, settings, folder; for one object also its name and what it runs. Everything in one call is one step that one tickora_undo takes back; if one part does not fit one object, nothing changes and the object is named. Several objects are moved and turned together, as when a person selects them in the editor: move_by keeps the distances between them, turn_by turns them about one point. Nothing snaps to a grid without snap_to_grid. An object that points to another one, such as a door to its key, still does. A setting given as null goes back to its default.",
            json!({
                "level": level,
                "id": id,
                "ids": ids,
                "in_folder": in_folder,
                "at": parts("Place [x, y, z] in centimetres: X forward, Y right, Z up. null leaves a part as it is: [null, null, 0] puts several objects on one height."),
                "turn": parts("[pitch, yaw, roll] in degrees; null leaves a part as it is."),
                "move_by": three("Move each by [x, y, z] in centimetres."),
                "turn_by": three("Turn all together by [pitch, yaw, roll] in degrees about the axes of the level, only one of them not 0. Their places turn too. Comes before move_by."),
                "about": three("The point [x, y, z] that turn_by turns about. Default: the place of the last object in ids; in_folder needs it."),
                "snap_to_grid": { "type": "number", "minimum": 0.01, "maximum": 100000, "description": "Put each on the nearest step of a grid of this many centimetres, after the other changes and before drop_to_floor, as Snap to Grid does. The grid of the person's own handles stays as it is." },
                "drop_to_floor": { "type": "boolean", "default": false, "description": "Let each down to the surface below it, the lowest first, after the other changes." },
                "name": { "type": "string" },
                "folder": text("Put it in this folder of the list, such as \"Lights/Upstairs\"; \"\" is none. With in_folder, the folders inside that one keep their names below the new one."),
                "set": { "type": "object", "description": "Settings by name. Every object must have them." },
                "on": on("the kind"),
            }),
            &[],
        ),
        tool(
            "tickora_set_level",
            "Change the name of a level, the settings of its world, such as fog, ambient light and exposure, or what the level itself runs, as one step. A setting given as null goes back to its default.",
            json!({
                "level": level,
                "name": { "type": "string" },
                "set": { "type": "object", "description": "Settings of the kind \"world\" by name." },
                "on": on("the kind \"world\""),
            }),
            &[],
        ),
        tool(
            "tickora_new_level",
            "Add a level to the project as one step that can be undone, as New Level in the editor does, or as Save Level As with copy_of: then it begins with everything the other level has, its script and graph too. The file is made from the name: \"Coal store\" becomes levels/coal_store.level.json. A name that is taken is refused. Nothing is on the disk before tickora_save_project. When tickora.json names no first_level, the game starts in the first level by name, which can be the new one: tickora_open_project tells it as first_level. A new level is empty: give it a start, a floor and lamps, and join it to another with an exit there and an arrival here.",
            json!({
                "name": text("The name of the level, for people."),
                "copy_of": text("Begin as a copy of this level file, such as \"levels/cellar.level.json\"."),
            }),
            &["name"],
        ),
        tool(
            "tickora_copy_objects",
            "Copy objects as one step that can be undone, as Duplicate and as Copy and Paste in the editor do. Say which with ids or in_folder. The copies get new ids, and the next number in their names; a door copied together with its key opens with the copy of it. They stand where the first ones are, or 10 cm aside where one stands already. mistakes tells what the check of their level finds afterwards, such as a function that is not in its script.",
            json!({
                "level": level,
                "ids": ids,
                "in_folder": in_folder,
                "to": text("The level file the copies go into. Default: the same level."),
                "move_by": three("[x, y, z] in centimetres from the first ones, instead."),
                "folder": text("The folder the copies go into. Default: that of the first ones. With in_folder, the folders inside that one keep their names below the new one."),
            }),
            &[],
        ),
        tool(
            "tickora_delete_object",
            "Delete one object with id, or several with ids or in_folder, as one step that can be undone. What pointed to a deleted object still names it, as after Delete in the editor, and mistakes tells where. The script of the level stays. The person decides in the Preferences of the editor what happens above a number of objects, usually 50: tickora_open_project tells it as many_deletes, and no tool changes it. Then the editor asks first, answer is yes, no or waiting, and a no holds for two minutes. Smaller deletes within five minutes count together. With no editor open it is refused.",
            json!({ "level": level, "id": id, "ids": ids, "in_folder": in_folder, "question": projects::question_number(), "wait_seconds": projects::wait(projects::ANSWER_WAIT) }),
            &[],
        ),
        tool(
            "tickora_undo",
            "Take back the last step of the open project, if the agent made it.",
            json!({}),
            &[],
        ),
        tool(
            "tickora_redo",
            "Do the step again that was undone last. A new step after an undo drops what was undone. A deletion is not done again; tickora_delete_file asks the person anew.",
            json!({}),
            &[],
        ),
        tool(
            "tickora_save_project",
            "Write the levels, scripts, materials, items and meters that changed to their files. Nothing is written when another program changed one of them since the project was opened. Saving takes away a file that was there before only after the person agreed to tickora_delete_file; a script, material, item or meter that this project saved first and that was undone since is taken away too. The files written over are kept first in work/editor/backups, which File > Backups in the editor lists and brings back. warnings names each level that has less than half the objects it was last saved with, and says when no backup could be made.",
            json!({}),
            &[],
        ),
        tool(
            "tickora_level_picture",
            "Draw a level of the open project as it is now, saved or not, and return it as a PNG image. Location, rotation and fov work as in tickora_screenshot. Without them the picture is taken from the level's start object at eye height, or else from outside so that every object fits; look_at stands before chosen objects. view_mode and outlines give the other views of the editor, and legend says what their colours mean. Lamps light the scene but have no shape: marks gives the pixel of each object in view that draws nothing itself, also when a wall hides it. warnings says what could not be drawn. With path, the PNG is also written there; path must end in .png, be relative and stay inside the server's working directory.",
            json!({
                "level": level,
                "location": three("[x, y, z] in centimetres."),
                "rotation": three("[pitch, yaw, roll] in degrees."),
                "fov": { "type": "number", "minimum": 5, "maximum": 170, "description": "Horizontal field of view in degrees." },
                "camera": text("A perspective camera string from an earlier result, instead of location, rotation and fov."),
                "width": size,
                "height": size,
                "gamma": { "type": "number", "exclusiveMinimum": 0, "default": 2.2 },
                "shadow_quality": { "enum": ["low", "medium", "high"], "default": "medium" },
                "path": { "type": "string" },
            }),
            &[],
        ),
    ];
    if let Some(seen) = tools.last_mut() {
        for (name, about) in looking::properties() {
            seen["inputSchema"]["properties"][name] = about;
        }
    }
    tools.extend(scripts::definitions());
    tools.extend(materials::definitions());
    tools.extend(carried::definitions());
    tools.extend(renaming::definitions());
    tools.extend(backups::definitions());
    tools.extend(projects::definitions());
    tools.extend(debugging::tools());
    tools
}

pub fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Answer> {
    let answer = call_alone(desk, name, args)?;
    let Some((linked, news)) = desk.news() else {
        return Some(answer);
    };
    Some(match answer {
        Ok((mut structured, picture)) => {
            structured["editor"] = json!({ "linked": linked, "news": news });
            Ok((structured, picture))
        }
        Err(reason) if news.is_empty() => Err(reason),
        Err(reason) => Err(format!("{reason}. {}", news.join(". "))),
    })
}

fn call_alone(desk: &mut Desk, name: &str, args: &Args) -> Option<Answer> {
    let plain = |structured: Value| (structured, None);
    Some(match name {
        "tickora_open_project" => open(desk, args).map(plain),
        "tickora_list_objects" => objects(desk, args).map(plain),
        "tickora_describe_kind" => describe(desk, args).map(plain),
        "tickora_place_object" => place(desk, args).map(plain),
        "tickora_set_object" => several::set(desk, args).map(plain),
        "tickora_set_level" => set_level(desk, args).map(plain),
        "tickora_new_level" => new_level(desk, args).map(plain),
        "tickora_copy_objects" => copy_objects(desk, args).map(plain),
        "tickora_delete_object" => several::delete(desk, args).map(plain),
        "tickora_undo" => again(desk, args, OpenProject::undo).map(plain),
        "tickora_redo" => again(desk, args, OpenProject::redo).map(plain),
        "tickora_save_project" => save(desk, args).map(plain),
        "tickora_level_picture" => picture(desk, args),
        _ => {
            let answer = scripts::call(desk, name, args);
            let answer = answer.or_else(|| materials::call(desk, name, args));
            let answer = answer.or_else(|| carried::call(desk, name, args));
            let answer = answer.or_else(|| renaming::call(desk, name, args));
            let answer = answer.or_else(|| backups::call(desk, name, args));
            let answer = answer.or_else(|| projects::call(desk, name, args));
            let answer = answer.or_else(|| debugging::call(desk, name, args));
            return answer.map(|answer| answer.map(plain));
        }
    })
}

pub(crate) fn to_json(value: &Value) -> Result<Json, String> {
    Json::parse(&value.to_string()).map_err(|fault| fault.reason)
}

pub(crate) fn from_json(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Flag(flag) => Value::Bool(*flag),
        Json::Number(text) => {
            serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.clone()))
        }
        Json::Text(text) => Value::String(text.clone()),
        Json::List(items) => items.iter().map(from_json).collect(),
        Json::Object(members) => members
            .iter()
            .map(|(name, item)| (name.clone(), from_json(item)))
            .collect(),
    }
}

pub(crate) fn place_from(args: &Args, key: &str) -> Result<Option<[Hundredths; 3]>, String> {
    let anywhere = Type::Vector {
        min: Hundredths::MIN,
        max: Hundredths::MAX,
    };
    let Some(value) = args.get(key) else {
        return Ok(None);
    };
    match anywhere.read(&to_json(value)?) {
        Ok(tickora_project::Value::Vector(place)) => Ok(Some(place)),
        Ok(_) => Err(format!("{key:?} should be three numbers")),
        Err(reason) => Err(format!("{key:?} {reason}")),
    }
}

pub(crate) fn settings_from(
    args: &Args,
    kind: &Kind,
) -> Result<Vec<(String, Option<tickora_project::Value>)>, String> {
    let settings: Map<String, Value> = typed(args, "set")?.unwrap_or_default();
    settings
        .iter()
        .map(|(name, value)| match value {
            Value::Null => Ok((name.clone(), None)),
            value => Ok((name.clone(), Some(kind.read(name, &to_json(value)?)?))),
        })
        .collect()
}

pub(crate) fn lines_from(args: &Args) -> Result<Option<Vec<Line>>, String> {
    let Some(value) = args.get("on") else {
        return Ok(None);
    };
    Line::read_list(&to_json(value)?).map(Some)
}

pub(crate) fn kind_named<'a>(kinds: &'a Kinds, name: &str) -> Result<&'a Kind, String> {
    kinds.get(name).ok_or_else(|| {
        let known: Vec<&str> = kinds.iter().map(Kind::name).collect();
        format!(
            "the kind {name:?} is not known here; there is {}",
            known.join(", ")
        )
    })
}

fn texts(items: impl IntoIterator<Item = impl ToString>) -> Vec<String> {
    items.into_iter().map(|item| item.to_string()).collect()
}

pub(crate) fn unsaved(open: &OpenProject) -> Vec<String> {
    open.unsaved()
}

fn open(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["path", "create", "discard", "convert"])?;
    let path: String = typed(args, "path")?.unwrap_or_else(|| ".".to_string());
    let create: Option<String> = typed(args, "create")?;
    let discard: bool = typed(args, "discard")?.unwrap_or(false);
    let convert: bool = typed(args, "convert")?.unwrap_or(false);
    if convert && create.is_some() {
        return Err("convert is for a project that is there; create makes a new one".to_string());
    }
    let root = paths::folder(&path)?;
    let converted = if create.is_none() {
        desk.may_open_another(discard)?;
        bring_up_to_date(&root, convert)?
    } else {
        None
    };
    let mut told = told_project(desk.open(&path, &root, create.as_deref(), discard)?);
    if let Some(converted) = converted {
        told["converted"] = converted;
    }
    Ok(told)
}

fn is_in_an_editor(root: &Path) -> bool {
    let link = LinkFile::read(root).ok().flatten();
    link.is_some_and(|link| Client::connect(&link).is_ok())
}

fn bring_up_to_date(root: &Path, convert: bool) -> Result<Option<Value>, String> {
    let found = Conversion::look(root)?;
    if !found.is_needed() {
        return Ok(None);
    }
    if !convert {
        return Err(format!(
            "an older Tickora made this project, so it has to be converted before it opens. Nothing was changed.\n{}Show the person this list. With convert true, tickora_open_project keeps a backup of the whole project, makes these changes and opens it",
            found.text()
        ));
    }
    if is_in_an_editor(root) {
        return Err(
            "an editor has this project open, so it is not converted; close it there first"
                .to_string(),
        );
    }
    let backup = found.convert()?;
    let files: Vec<&str> = found.files().map(AssetPath::as_str).collect();
    let words = |notes: &[ConversionNote]| -> Vec<String> {
        notes.iter().map(ToString::to_string).collect()
    };
    Ok(Some(json!({
        "backup": backup.name(),
        "files": files,
        "changes": words(found.changes()),
        "left": words(found.left()),
    })))
}

pub(crate) fn told_project(open: &OpenProject) -> Value {
    let about = open.folder.about();
    let kinds = open.project.kinds();
    let mut warnings = texts(open.folder.warnings());
    for (file, level) in open.project.levels() {
        let mut found = level.warnings(kinds);
        found.extend(open.project.way_warnings(file));
        warnings.extend(found.iter().map(|warning| format!("{file}: {warning}")));
    }
    let levels: Vec<Value> = open
        .project
        .levels()
        .map(|(file, level)| {
            json!({
                "file": file.as_str(),
                "name": level.name,
                "objects": level.objects().len(),
            })
        })
        .collect();
    json!({
        "path": open.shown,
        "name": about.name,
        "settings": open.settings(),
        "many_deletes": open.many_deletes(),
        "first_level": open.file(None).ok().map(|file| file.to_string()),
        "levels": levels,
        "warnings": warnings,
        "unsaved": unsaved(open),
    })
}

pub(crate) fn chosen(open: &OpenProject, args: &Args) -> Result<AssetPath, String> {
    let wanted: Option<String> = typed(args, "level")?;
    open.file(wanted.as_deref())
}

pub(crate) fn is_in(folder: &str, wanted: &str) -> bool {
    folder
        .strip_prefix(wanted)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn objects(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["level", "kind", "folder", "skip", "limit"])?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let level = open.level(&file)?;
    let kind: Option<String> = typed(args, "kind")?;
    let folder: Option<String> = typed(args, "folder")?;
    let count = |key: &str, default: u64| {
        typed::<u64>(args, key).map(|n| usize::try_from(n.unwrap_or(default)).unwrap_or(usize::MAX))
    };
    let (skip, limit) = (count("skip", 0)?, count("limit", DEFAULT_QUERY_LIMIT)?);
    let matching: Vec<&Object> = level
        .objects()
        .filter(|object| kind.as_deref().is_none_or(|kind| object.kind() == kind))
        .filter(|object| {
            folder
                .as_deref()
                .is_none_or(|folder| is_in(&object.folder, folder))
        })
        .collect();
    let shown: Vec<Value> = matching
        .iter()
        .skip(skip)
        .take(limit)
        .map(|object| from_json(&object.to_json()))
        .collect();
    let mut warnings = level.warnings(open.project.kinds());
    warnings.extend(open.project.way_warnings(&file));
    Ok(json!({
        "level": file.as_str(),
        "name": level.name,
        "world": from_json(&level.world().to_json()),
        "on": level.on().iter().map(|line| from_json(&line.to_json())).collect::<Vec<Value>>(),
        "total": matching.len(),
        "truncated": skip.saturating_add(shown.len()) < matching.len(),
        "objects": shown,
        "warnings": texts(warnings),
        "levels": texts(open.project.levels().map(|(file, _)| file)),
        "unsaved": unsaved(open),
    }))
}

fn limits(takes: &Type) -> (Option<f64>, Option<f64>) {
    match takes {
        Type::Whole { min, max } => (Some(*min as f64), Some(*max as f64)),
        Type::Real { min, max } => (Some(*min), Some(*max)),
        Type::Fixed { min, max } | Type::Vector { min, max } => {
            (Some(min.to_f64()), Some(max.to_f64()))
        }
        Type::Color => (Some(0.0), None),
        _ => (None, None),
    }
}

fn setting_json(setting: &Setting) -> Value {
    let mut told = json!({
        "name": setting.name,
        "takes": setting.takes.wants(),
        "help": setting.help,
        "needed": setting.default.is_none(),
    });
    let (min, max) = limits(&setting.takes);
    for (key, limit) in [("min", min), ("max", max)] {
        if let Some(limit) = limit {
            told[key] = json!(limit);
        }
    }
    if let Some(default) = &setting.default {
        told["default"] = from_json(&default.to_json());
    }
    if setting.unit != Unit::None {
        told["unit"] = json!(setting.unit.name());
    }
    match &setting.takes {
        Type::Choice(names) => told["choices"] = json!(names),
        Type::Asset { endings, .. } => told["endings"] = json!(endings),
        Type::Object { kinds, .. } => told["kinds"] = json!(kinds),
        Type::Lines { most: Some(most) } => told["most_letters"] = json!(most),
        _ => {}
    }
    told
}

fn reading_json(reading: &Reading) -> Value {
    let answers = match reading.answers {
        Answers::YesOrNo => "true or false",
        Answers::Number => "a whole number",
    };
    json!({ "name": reading.name, "answers": answers, "help": reading.help })
}

fn describe(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["kind"])?;
    let open = desk.project().ok();
    let kinds = open.map_or_else(Kinds::engine, |open| open.project.kinds().clone());
    let short = |kind: &Kind| json!({ "name": kind.name(), "help": kind.help() });
    let wanted: Option<String> = typed(args, "kind")?;
    let Some(wanted) = wanted else {
        let all: Vec<Value> = kinds.iter().chain([kinds.world()]).map(short).collect();
        return Ok(json!({ "kinds": all }));
    };
    let kind = if wanted == WORLD {
        kinds.world()
    } else {
        kind_named(&kinds, &wanted)?
    };
    let mut told = short(kind);
    if kind.base() != kind.name() {
        told["from"] = json!(kind.base());
    }
    if !kind.on().is_empty() {
        let lines = kind.on().iter();
        told["on"] = lines.map(|line| from_json(&line.to_json())).collect();
    }
    told["settings"] = kind.settings().map(setting_json).collect();
    let words = |words: &[Word]| -> Value {
        let words = words.iter();
        words
            .map(|word| json!({ "name": word.name, "help": word.help }))
            .collect()
    };
    if kind.is_working() {
        told["events"] = words(kind.events());
        told["actions"] = words(kind.actions());
        let readings = kind.readings().iter();
        told["readings"] = readings.map(reading_json).collect();
    }
    Ok(json!({ "kinds": [told] }))
}

pub(crate) fn step_result(
    open: &OpenProject,
    file: &AssetPath,
    step: Option<&str>,
    id: Option<&ObjectId>,
) -> Value {
    let object = id.and_then(|id| open.project.level(file)?.object(id));
    json!({
        "step": step,
        "level": file.as_str(),
        "object": object.map(|object| from_json(&object.to_json())),
        "unsaved": unsaved(open),
    })
}

fn place(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(
        args,
        &["level", "kind", "at", "turn", "name", "folder", "set", "on"],
    )?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let name: String = required(args, "kind")?;
    let at = place_from(args, "at")?.ok_or("missing argument \"at\"")?;
    let level = open.project.level(&file).ok_or("there is no such level")?;
    let kinds = open.project.kinds();
    let kind = kind_named(kinds, &name)?;
    let id = level.fresh_id(&name, &mut open.rng);
    let mut object = Object::new(id.clone(), &name, at);
    object.turn = place_from(args, "turn")?.unwrap_or_default();
    object.name = typed(args, "name")?.unwrap_or_default();
    object.folder = typed(args, "folder")?.unwrap_or_default();
    for (setting, value) in settings_from(args, kind)? {
        match value {
            Some(value) => object
                .set(kinds, &setting, value)
                .map_err(|error| error.to_string())?,
            None if kind.setting(&setting).is_some() => {}
            None => return Err(format!("the kind {name:?} has no setting {setting:?}")),
        }
    }
    let step = format!("Place {id}");
    let mut commands = vec![Command::new(&file, Edit::Create(object))];
    if let Some(lines) = lines_from(args)? {
        let on = Edit::Change(id.clone(), Field::On(lines));
        commands.push(Command::new(&file, on));
    }
    open.run(&step, commands)?;
    Ok(step_result(open, &file, Some(&step), Some(&id)))
}

pub(crate) fn known_object(level: &Level, args: &Args) -> Result<ObjectId, String> {
    let text: String = required(args, "id")?;
    object_named(level, &text).map(|object| object.id().clone())
}

fn object_named<'a>(level: &'a Level, id: &str) -> Result<&'a Object, String> {
    let object = ObjectId::new(id).ok().and_then(|id| level.object(&id));
    object.ok_or_else(|| format!("there is no object {id:?} in this level"))
}

fn run_changes(
    open: &mut OpenProject,
    file: &AssetPath,
    of: &str,
    changes: Vec<(String, Edit)>,
) -> Result<Value, String> {
    if changes.is_empty() {
        return Err("there is nothing to change: give at least one new value".to_string());
    }
    let (names, edits): (Vec<String>, Vec<Edit>) = changes.into_iter().unzip();
    let step = format!("Set {} of {of}", names.join(", "));
    let commands = edits.into_iter().map(|edit| Command::new(file, edit));
    let changed = open.run(&step, commands.collect())?;
    Ok(step_result(
        open,
        file,
        changed.then_some(step.as_str()),
        None,
    ))
}

fn set_level(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["level", "name", "set", "on"])?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let mut changes: Vec<(String, Edit)> = Vec::new();
    if let Some(name) = typed(args, "name")? {
        changes.push(("name".to_string(), Edit::NameLevel(name)));
    }
    for (name, value) in settings_from(args, open.project.kinds().world())? {
        changes.push((name.clone(), Edit::World(name, value)));
    }
    if let Some(lines) = lines_from(args)? {
        changes.push(("on".to_string(), Edit::On(lines)));
    }
    let of = file.to_string();
    run_changes(open, &file, &of, changes)
}

fn new_level(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["name", "copy_of"])?;
    let open = desk.project()?;
    let name: String = required(args, "name")?;
    let copy_of: Option<String> = typed(args, "copy_of")?;
    let NewLevel {
        file,
        step,
        commands,
    } = match copy_of {
        Some(from) => copied_level(&open.project, &open.file(Some(&from))?, &name)?,
        None => tickora_project::new_level(&open.project, &name)?,
    };
    open.run(&step, commands)?;
    Ok(step_result(open, &file, Some(&step), None))
}

fn copy_objects(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(
        args,
        &["level", "ids", "in_folder", "to", "move_by", "folder"],
    )?;
    let open = desk.project()?;
    let from = chosen(open, args)?;
    let to = match typed::<String>(args, "to")? {
        Some(to) => open.file(Some(&to))?,
        None => from.clone(),
    };
    let chosen = Chosen::from(open.level(&from)?, args)?;
    let folder: Option<String> = typed(args, "folder")?;
    let objects = &chosen.objects;
    let into = open.project.level(&to).ok_or("there is no such level")?;
    let mut made = copies(objects, into, open.project.kinds(), &mut open.rng);
    let had_starts = several::starts(into);
    let by = match place_from(args, "move_by")? {
        Some(by) => by.map(Hundredths::to_f64),
        None => {
            let by = aside(&made, into, COPIED_ASIDE_CM);
            [by, by, 0.0]
        }
    };
    moved(&mut made, by)?;
    if let Some(folder) = folder {
        for copy in &mut made {
            copy.folder = chosen.folder_of(copy, &folder);
        }
    }
    let step = named("Copy", objects);
    let new: Vec<ObjectId> = made.iter().map(|copy| copy.id().clone()).collect();
    let commands = made.into_iter();
    let commands = commands.map(|copy| Command::new(&to, Edit::Create(copy)));
    open.run(&step, commands.collect())?;
    let level = open.level(&to)?;
    let told = new.iter().filter_map(|id| level.object(id));
    let told: Vec<Value> = told.map(|object| from_json(&object.to_json())).collect();
    Ok(json!({
        "step": step,
        "level": to.as_str(),
        "objects": told,
        "mistakes": several::mistakes(open, &to, had_starts),
        "unsaved": unsaved(open),
    }))
}

fn again(
    desk: &mut Desk,
    args: &Args,
    act: fn(&mut OpenProject) -> Result<Again, String>,
) -> Result<Value, String> {
    only(args, &[])?;
    let open = desk.project()?;
    let Again {
        step,
        levels,
        scripts,
        materials,
        items,
        meters,
    } = act(open)?;
    let (done, undone) = open.steps();
    Ok(json!({
        "step": step,
        "levels": levels,
        "scripts": scripts,
        "materials": materials,
        "items": items,
        "meters": meters,
        "steps_to_undo": done,
        "steps_to_redo": undone,
        "unsaved": unsaved(open),
    }))
}

fn save(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &[])?;
    let open = desk.project()?;
    let Saved { written, warnings } = open.save()?;
    Ok(json!({ "path": open.shown, "written": written, "warnings": warnings }))
}

fn viewpoint(source: Source, shot: &Shot, looking: &Looking) -> Result<PerspectiveCamera, String> {
    let corner = PerspectiveCamera::new([0.0; 3], Rotator::new(-45.0, 45.0, 0.0), DEFAULT_FOV)?;
    let asked = shot.view.perspective(&corner)?;
    if let Some(facing) = looking.facing(source, shot, &asked) {
        return facing;
    }
    if let Some(camera) = start_camera(source.level, source.kinds) {
        return Ok(camera);
    }
    let size = [shot.width, shot.height];
    Lens::from_outside(source, asked.rotation, asked.fov, size).map(|lens| lens.camera)
}

fn picture(desk: &mut Desk, args: &Args) -> Answer {
    let mut allowed = PICTURE_KEYS.to_vec();
    allowed.push("path");
    allowed.extend(looking::KEYS);
    only(args, &allowed)?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let (path, target): (Option<String>, Option<PathBuf>) = output_file(args, "path", "png")?;
    let (shading, plain) = looking::plain_args(args)?;
    let shot = shot::from_args(&plain, Viewport::Perspective)?;
    if matches!(shot.view, View::Top(_)) {
        return Err("a level is drawn in perspective; give a perspective camera".to_string());
    }
    let light = light_of(&file).and_then(|light| open.project.light(&light).cloned());
    let light = light.and_then(|bytes| BakedLight::read(&bytes).ok());
    let looking = Looking::from(open.level(&file)?, args, shading)?;
    let assets = open.folder.root().join(ASSET_FOLDER);
    let source = looking.without_hidden(open.source(&file)?);
    let camera = shot
        .view
        .perspective(&viewpoint(source, &shot, &looking)?)?;
    let mut view = LevelView::new(source, Lens::new(camera, shot.width, shot.height));
    if let Some(light) = &light {
        view = view.with_light(light, source);
    }
    let drawn = looking.drawn(source, &assets);
    let looked = looking.capture(&view, &shot, &drawn)?;
    let capture = &looked.capture;
    let png = capture.image.to_png()?;
    if let Some(target) = &target {
        saved::write(target, &png)?;
    }
    let marks: Vec<Value> = view
        .marks()
        .iter()
        .map(|mark| json!({ "id": mark.id.as_str(), "kind": mark.kind, "pixel": mark.centre }))
        .collect();
    let mut warnings: Vec<String> = open.asset_warnings().collect();
    warnings.extend(view.warnings().iter().map(Warning::to_string));
    warnings.extend(drawn.warnings.iter().cloned());
    let mut structured = capture.describe(&shot);
    looking.describe(&looked, &drawn, &mut structured);
    structured["level"] = json!(file.as_str());
    structured["marks"] = json!(marks);
    structured["warnings"] = json!(warnings);
    if let Some(path) = path {
        structured["path"] = json!(path);
    }
    Ok((structured, Some(image_block(&png))))
}
