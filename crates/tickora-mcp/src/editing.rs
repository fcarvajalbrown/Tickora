use std::path::PathBuf;

use serde_json::{Map, Value, json};
use tickora_core::path::AssetPath;
use tickora_level::Lens;
use tickora_project::{
    Command, Edit, Field, Hundredths, Json, Kind, Kinds, Level, Object, ObjectId, Setting, Step,
    Type, Unit, Warning,
};
use tickora_render::camera::DEFAULT_FOV;
use tickora_render::{DEFAULT_SIZE, MAX_SIZE, MIN_SIZE, PerspectiveCamera, Rotator, Viewport};

use crate::desk::{Desk, OpenProject};
use crate::shot::{self, View};
use crate::tools::{
    Args, DEFAULT_QUERY_LIMIT, image_block, only, output_file, required, tool, typed,
};
use crate::{paths, saved};

pub type Answer = Result<(Value, Option<Value>), String>;

const WORLD: &str = "world";
const EYE_HEIGHT_CM: f64 = 170.0;
const LEAST_DISTANCE_CM: f64 = 300.0;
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
    let id = text("The id of an object, as tickora_list_objects gives it.");
    let size = json!({ "type": "integer", "minimum": MIN_SIZE, "maximum": MAX_SIZE, "default": DEFAULT_SIZE });
    vec![
        tool(
            "tickora_open_project",
            "Open a project folder to edit its levels: tickora.json and every levels/*.level.json. The other editing tools work on the open project, and nothing reaches the disk before tickora_save_project. With create, a name, a folder that has no tickora.json yet becomes a new project, with an empty level levels/main.level.json when it has none. A project with unsaved changes is only replaced with discard true, which drops them. path must be relative and stay inside the server's working directory.",
            json!({
                "path": text("The project folder. Default: the working directory."),
                "create": text("The name of a new project."),
                "discard": { "type": "boolean", "default": false },
            }),
            &[],
        ),
        tool(
            "tickora_list_objects",
            "List the objects of a level as its file holds them, sorted by id, with the settings of its world. A setting that is not shown has its default, which tickora_describe_kind tells. kind and folder keep only the objects that match. Skip the first ones with skip when truncated is true.",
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
            "Say what a kind of object can be set to: each setting with what it takes, its unit, limits, default and one line of help. \"world\" is what holds everywhere in a level. Without kind, list the kinds.",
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
            }),
            &["kind", "at"],
        ),
        tool(
            "tickora_set_object",
            "Change an object: its name, folder, place, turn or settings. Everything in one call is one step; if one part is refused, nothing changes. A setting given as null goes back to its default.",
            json!({
                "level": level,
                "id": id,
                "at": at,
                "turn": turn,
                "name": { "type": "string" },
                "folder": { "type": "string" },
                "set": { "type": "object", "description": "Settings of its kind by name." },
            }),
            &["id"],
        ),
        tool(
            "tickora_set_level",
            "Change the name of a level or the settings of its world, such as fog, ambient light and exposure, as one step. A setting given as null goes back to its default.",
            json!({
                "level": level,
                "name": { "type": "string" },
                "set": { "type": "object", "description": "Settings of the kind \"world\" by name." },
            }),
            &[],
        ),
        tool(
            "tickora_delete_object",
            "Delete an object from a level, as one step that can be undone.",
            json!({ "level": level, "id": id }),
            &["id"],
        ),
        tool(
            "tickora_undo",
            "Take back the last step of the open project, if the agent made it.",
            json!({}),
            &[],
        ),
        tool(
            "tickora_redo",
            "Do the step again that was undone last. A new step after an undo drops what was undone.",
            json!({}),
            &[],
        ),
        tool(
            "tickora_save_project",
            "Write the levels that changed to their files. Nothing is written when another program changed one of them since the project was opened. Saving never deletes a file.",
            json!({}),
            &[],
        ),
        tool(
            "tickora_level_picture",
            "Draw a level of the open project as it is now, saved or not, and return it as a PNG image. Location, rotation and fov work as in tickora_screenshot. Without them the picture is taken from the level's start object at eye height, or else from outside so that every object fits. Lamps light the scene but have no shape: marks gives the pixel of each object in view that draws nothing itself, also when a wall hides it. warnings says what could not be drawn. With path, the PNG is also written there; path must be relative and stay inside the server's working directory.",
            json!({
                "level": level,
                "location": three("[x, y, z] in centimetres."),
                "rotation": three("[pitch, yaw, roll] in degrees."),
                "fov": { "type": "number", "minimum": 5, "maximum": 170, "description": "Horizontal field of view in degrees." },
                "camera": text("A perspective camera string from an earlier result, instead of location, rotation and fov."),
                "width": size,
                "height": size,
                "view_mode": { "type": "string", "enum": ["lit", "unlit", "wireframe"], "default": "lit" },
                "gamma": { "type": "number", "exclusiveMinimum": 0, "default": 2.2 },
                "shadow_quality": { "enum": ["low", "medium", "high"], "default": "medium" },
                "path": { "type": "string" },
            }),
            &[],
        ),
    ]
}

pub fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Answer> {
    let plain = |structured: Value| (structured, None);
    Some(match name {
        "tickora_open_project" => open(desk, args).map(plain),
        "tickora_list_objects" => objects(desk, args).map(plain),
        "tickora_describe_kind" => describe(args).map(plain),
        "tickora_place_object" => place(desk, args).map(plain),
        "tickora_set_object" => set_object(desk, args).map(plain),
        "tickora_set_level" => set_level(desk, args).map(plain),
        "tickora_delete_object" => delete(desk, args).map(plain),
        "tickora_undo" => again(desk, args, OpenProject::undo).map(plain),
        "tickora_redo" => again(desk, args, OpenProject::redo).map(plain),
        "tickora_save_project" => save(desk, args).map(plain),
        "tickora_level_picture" => picture(desk, args),
        _ => return None,
    })
}

fn to_json(value: &Value) -> Result<Json, String> {
    Json::parse(&value.to_string()).map_err(|fault| fault.reason)
}

fn from_json(json: &Json) -> Result<Value, String> {
    serde_json::from_str(&json.print()).map_err(|error| error.to_string())
}

fn place_from(args: &Args, key: &str) -> Result<Option<[Hundredths; 3]>, String> {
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

fn settings_from(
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

fn kind_named<'a>(kinds: &'a Kinds, name: &str) -> Result<&'a Kind, String> {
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

fn unsaved(open: &OpenProject) -> Vec<String> {
    texts(open.folder.unsaved(&open.project))
}

fn open(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["path", "create", "discard"])?;
    let path: String = typed(args, "path")?.unwrap_or_else(|| ".".to_string());
    let create: Option<String> = typed(args, "create")?;
    let discard: bool = typed(args, "discard")?.unwrap_or(false);
    let root = paths::folder(&path)?;
    let open = desk.open(&path, &root, create.as_deref(), discard)?;
    let about = open.folder.about();
    let kinds = open.project.kinds();
    let mut warnings = texts(open.folder.warnings());
    for (file, level) in open.project.levels() {
        let found = level.warnings(kinds);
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
    Ok(json!({
        "path": path,
        "name": about.name,
        "first_level": open.file(None).ok().map(|file| file.to_string()),
        "levels": levels,
        "warnings": warnings,
        "unsaved": unsaved(open),
    }))
}

fn chosen(open: &OpenProject, args: &Args) -> Result<AssetPath, String> {
    let wanted: Option<String> = typed(args, "level")?;
    open.file(wanted.as_deref())
}

fn is_in(folder: &str, wanted: &str) -> bool {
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
    let shown = matching
        .iter()
        .skip(skip)
        .take(limit)
        .map(|object| from_json(&object.to_json()))
        .collect::<Result<Vec<Value>, String>>()?;
    Ok(json!({
        "level": file.as_str(),
        "name": level.name,
        "world": from_json(&level.world().to_json())?,
        "total": matching.len(),
        "truncated": skip.saturating_add(shown.len()) < matching.len(),
        "objects": shown,
        "warnings": texts(level.warnings(open.project.kinds())),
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

fn setting_json(setting: &Setting) -> Result<Value, String> {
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
        told["default"] = from_json(&default.to_json())?;
    }
    match setting.unit {
        Unit::None => {}
        Unit::Centimetres => told["unit"] = json!("centimetres"),
        Unit::Degrees => told["unit"] = json!("degrees"),
    }
    match &setting.takes {
        Type::Choice(names) => told["choices"] = json!(names),
        Type::Asset { ending } => told["ending"] = json!(ending),
        _ => {}
    }
    Ok(told)
}

fn describe(args: &Args) -> Result<Value, String> {
    only(args, &["kind"])?;
    let kinds = Kinds::engine();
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
    told["settings"] = kind
        .settings()
        .map(setting_json)
        .collect::<Result<_, _>>()?;
    Ok(json!({ "kinds": [told] }))
}

fn step_result(
    open: &OpenProject,
    file: &AssetPath,
    step: Option<&str>,
    id: Option<&ObjectId>,
) -> Result<Value, String> {
    let object = id.and_then(|id| open.project.level(file)?.object(id));
    Ok(json!({
        "step": step,
        "level": file.as_str(),
        "object": object.map(|object| from_json(&object.to_json())).transpose()?,
        "unsaved": unsaved(open),
    }))
}

fn place(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(
        args,
        &["level", "kind", "at", "turn", "name", "folder", "set"],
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
    open.run(&step, vec![Command::new(&file, Edit::Create(object))])?;
    step_result(open, &file, Some(&step), Some(&id))
}

fn known_object(level: &Level, args: &Args) -> Result<ObjectId, String> {
    let text: String = required(args, "id")?;
    ObjectId::new(&text)
        .ok()
        .filter(|id| level.object(id).is_some())
        .ok_or_else(|| format!("there is no object {text:?} in this level"))
}

fn run_changes(
    open: &mut OpenProject,
    file: &AssetPath,
    of: &str,
    changes: Vec<(String, Edit)>,
    id: Option<&ObjectId>,
) -> Result<Value, String> {
    if changes.is_empty() {
        return Err("there is nothing to change: give at least one new value".to_string());
    }
    let (names, edits): (Vec<String>, Vec<Edit>) = changes.into_iter().unzip();
    let step = format!("Set {} of {of}", names.join(", "));
    let commands = edits.into_iter().map(|edit| Command::new(file, edit));
    let changed = open.run(&step, commands.collect())?;
    step_result(open, file, changed.then_some(step.as_str()), id)
}

fn set_object(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(
        args,
        &["level", "id", "at", "turn", "name", "folder", "set"],
    )?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let level = open.level(&file)?;
    let id = known_object(level, args)?;
    let kind = level.object(&id).map(Object::kind).unwrap_or_default();
    let mut fields: Vec<(String, Field)> = Vec::new();
    if let Some(name) = typed(args, "name")? {
        fields.push(("name".to_string(), Field::Name(name)));
    }
    if let Some(folder) = typed(args, "folder")? {
        fields.push(("folder".to_string(), Field::Folder(folder)));
    }
    if let Some(at) = place_from(args, "at")? {
        fields.push(("at".to_string(), Field::At(at)));
    }
    if let Some(turn) = place_from(args, "turn")? {
        fields.push(("turn".to_string(), Field::Turn(turn)));
    }
    if args.contains_key("set") {
        let settings = settings_from(args, kind_named(open.project.kinds(), kind)?)?;
        fields.extend(
            settings
                .into_iter()
                .map(|(name, value)| (name.clone(), Field::Setting(name, value))),
        );
    }
    let changes = fields
        .into_iter()
        .map(|(name, field)| (name, Edit::Change(id.clone(), field)))
        .collect();
    run_changes(open, &file, id.as_str(), changes, Some(&id))
}

fn set_level(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["level", "name", "set"])?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let mut changes: Vec<(String, Edit)> = Vec::new();
    if let Some(name) = typed(args, "name")? {
        changes.push(("name".to_string(), Edit::NameLevel(name)));
    }
    for (name, value) in settings_from(args, open.project.kinds().world())? {
        changes.push((name.clone(), Edit::World(name, value)));
    }
    let of = file.to_string();
    run_changes(open, &file, &of, changes, None)
}

fn delete(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["level", "id"])?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let id = known_object(open.level(&file)?, args)?;
    let step = format!("Delete {id}");
    open.run(&step, vec![Command::new(&file, Edit::Delete(id))])?;
    step_result(open, &file, Some(&step), None)
}

fn again(
    desk: &mut Desk,
    args: &Args,
    act: fn(&mut OpenProject) -> Result<&Step, String>,
) -> Result<Value, String> {
    only(args, &[])?;
    let open = desk.project()?;
    let step = act(open)?;
    let name = step.name().to_string();
    let mut levels = texts(step.changes().iter().map(|change| &change.done().file));
    levels.dedup();
    Ok(json!({
        "step": name,
        "levels": levels,
        "steps_to_undo": open.project.done().len(),
        "steps_to_redo": open.project.undone().len(),
        "unsaved": unsaved(open),
    }))
}

fn save(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &[])?;
    let open = desk.project()?;
    let written = texts(open.save()?);
    Ok(json!({ "path": open.shown, "written": written }))
}

fn viewpoint(level: &Level) -> Result<PerspectiveCamera, String> {
    let numbers = |place: [Hundredths; 3]| place.map(Hundredths::to_f64);
    if let Some(start) = level.objects().find(|object| object.kind() == "start") {
        let [x, y, z] = numbers(start.at);
        let [pitch, yaw, roll] = numbers(start.turn);
        let turn = Rotator::new(pitch, yaw, roll);
        return PerspectiveCamera::new([x, y, z + EYE_HEIGHT_CM], turn, DEFAULT_FOV);
    }
    let places: Vec<[f64; 3]> = level.objects().map(|object| numbers(object.at)).collect();
    let edge = |i: usize, pick: fn(f64, f64) -> f64| {
        places
            .iter()
            .map(|place| place[i])
            .reduce(pick)
            .unwrap_or(0.0)
    };
    let low = [0, 1, 2].map(|i| edge(i, f64::min));
    let high = [0, 1, 2].map(|i| edge(i, f64::max));
    let across = (0..3)
        .map(|i| (high[i] - low[i]).powi(2))
        .sum::<f64>()
        .sqrt();
    let away = across.max(LEAST_DISTANCE_CM);
    let step = [-0.5, -0.5, 0.5f64.sqrt()];
    let from = [0, 1, 2].map(|i| (low[i] + high[i]) / 2.0 + step[i] * away);
    PerspectiveCamera::new(from, Rotator::new(-45.0, 45.0, 0.0), DEFAULT_FOV)
}

fn picture(desk: &mut Desk, args: &Args) -> Answer {
    let mut allowed = PICTURE_KEYS.to_vec();
    allowed.push("path");
    only(args, &allowed)?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let (path, target): (Option<String>, Option<PathBuf>) = output_file(args, "path")?;
    let shot = shot::from_args(args, Viewport::Perspective)?;
    if matches!(shot.view, View::Top(_)) {
        return Err("a level is drawn in perspective; give a perspective camera".to_string());
    }
    let camera = shot.view.perspective(&viewpoint(open.level(&file)?)?)?;
    let view = open.view(&file, Lens::new(camera, shot.width, shot.height))?;
    let capture = shot::capture_scene(view.scene(), &shot)?;
    let png = capture.image.to_png()?;
    if let Some(target) = &target {
        saved::write(target, &png)?;
    }
    let marks: Vec<Value> = view
        .marks()
        .iter()
        .map(|mark| json!({ "id": mark.id.as_str(), "kind": mark.kind, "pixel": mark.centre }))
        .collect();
    let mut warnings: Vec<String> = open
        .asset_problem()
        .map(str::to_string)
        .into_iter()
        .collect();
    warnings.extend(view.warnings().iter().map(Warning::to_string));
    let mut structured = capture.describe(&shot);
    structured["level"] = json!(file.as_str());
    structured["marks"] = json!(marks);
    structured["warnings"] = json!(warnings);
    if let Some(path) = path {
        structured["path"] = json!(path);
    }
    Ok((structured, Some(image_block(&png))))
}
