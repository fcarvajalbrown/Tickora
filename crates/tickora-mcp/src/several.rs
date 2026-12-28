use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde_json::{Value, json};
use tickora_core::path::AssetPath;
use tickora_level::turning::{WORLD_AXES, turned};
use tickora_link::Question;
use tickora_project::{
    Command, Edit, Field, Hundredths, Level, Object, ObjectId, deletion_of_objects,
    on_the_grid,
};

use crate::desk::{Asked, Deleted, Desk, OpenProject};
use crate::editing::{
    from_json, is_in, kind_named, lines_from, place_from, settings_from, step_result,
};
use crate::projects::{in_words, wait_from};
use crate::scripts;
use crate::tools::{Args, DEFAULT_QUERY_LIMIT, only, typed};

const PICK_ONE_WAY: &str =
    "say which objects with one of id, ids or in_folder: a folder with all that is inside it";
const START: &str = "start";
const FAR_AWAY: &str = "That is too far away";
const SNAP: &str = "snap_to_grid";
const WIDEST_GRID_CM: f64 = 100_000.0;
const FOR_ONE_OBJECT: [(&str, &str); 2] = [
    ("name", "each object has a name of its own"),
    ("on", "each object runs its own functions"),
];

pub(crate) struct Chosen {
    pub objects: Vec<Object>,
    in_folder: Option<String>,
    is_a_list: bool,
}

impl Chosen {
    pub fn from(level: &Level, args: &Args) -> Result<Chosen, String> {
        let id: Option<String> = typed(args, "id")?;
        let ids: Option<Vec<String>> = typed(args, "ids")?;
        let in_folder: Option<String> = typed(args, "in_folder")?;
        let is_a_list = id.is_none();
        let (objects, in_folder) = match (id, ids, in_folder) {
            (Some(id), None, None) => (named_in(level, &[id])?, None),
            (None, Some(ids), None) => (named_in(level, &ids)?, None),
            (None, None, Some(folder)) => {
                let folder = folder.trim_end_matches('/').to_string();
                (all_in(level, &folder)?, Some(folder))
            }
            _ => return Err(PICK_ONE_WAY.to_string()),
        };
        Ok(Chosen {
            objects,
            in_folder,
            is_a_list,
        })
    }

    pub fn shown(&self) -> String {
        match &self.objects[..] {
            [object] => object.id().to_string(),
            objects => format!("{} objects", objects.len()),
        }
    }

    pub fn folder_of(&self, object: &Object, wanted: &str) -> String {
        let inside = self.in_folder.as_deref();
        let inside = inside.and_then(|folder| object.folder.strip_prefix(folder));
        let whole = format!(
            "{}{}",
            wanted.trim_end_matches('/'),
            inside.unwrap_or_default()
        );
        whole.trim_start_matches('/').to_string()
    }

    fn is_several(&self) -> bool {
        self.objects.len() > 1
    }
}

pub(crate) fn starts(level: &Level) -> usize {
    level.objects().filter(|it| it.kind() == START).count()
}

pub(crate) fn mistakes(open: &OpenProject, file: &AssetPath, had_starts: usize) -> Vec<String> {
    let mut mistakes = scripts::mistakes(open, file);
    let starts = open.project.level(file).map_or(had_starts, starts);
    if starts != had_starts && starts != 1 {
        mistakes.push(match starts {
            0 => {
                "the level has no start any more, and a game cannot open it without one".to_string()
            }
            starts => format!("the level has {starts} starts, and a game opens it only with one"),
        });
    }
    mistakes
}

pub(crate) fn named_in(level: &Level, ids: &[String]) -> Result<Vec<Object>, String> {
    let find = |id: &String| ObjectId::new(id).ok().and_then(|id| level.object(&id));
    let gone: Vec<String> = ids
        .iter()
        .filter(|id| find(id).is_none())
        .map(|id| format!("{id:?}"))
        .collect();
    if !gone.is_empty() {
        return Err(format!(
            "there is no object {} in this level",
            gone.join(", ")
        ));
    }
    let mut known = BTreeSet::new();
    let objects = ids.iter().filter_map(find);
    let objects = objects.filter(|object| known.insert(object.id()));
    let objects: Vec<Object> = objects.cloned().collect();
    if objects.is_empty() {
        return Err("ids names no object".to_string());
    }
    Ok(objects)
}

fn all_in(level: &Level, folder: &str) -> Result<Vec<Object>, String> {
    if folder.is_empty() {
        return Err("in_folder names no folder".to_string());
    }
    let inside = level.objects().filter(|it| is_in(&it.folder, folder));
    let inside: Vec<Object> = inside.cloned().collect();
    if inside.is_empty() {
        return Err(format!("there is no folder {folder:?} in this level"));
    }
    Ok(inside)
}

fn parts_from(args: &Args, key: &str) -> Result<Option<[Option<Hundredths>; 3]>, String> {
    let Some(Value::Array(parts)) = args.get(key) else {
        return Ok(place_from(args, key)?.map(|place| place.map(Some)));
    };
    let is_left = |part: usize| parts.get(part).is_some_and(Value::is_null);
    let filled = parts.iter().map(|part| match part {
        Value::Null => json!(0),
        part => part.clone(),
    });
    let filled = Args::from_iter([(key.to_string(), filled.collect())]);
    let Some(place) = place_from(&filled, key)? else {
        return Ok(None);
    };
    let part = |part: usize| (!is_left(part)).then_some(place[part]);
    Ok(Some([part(0), part(1), part(2)]))
}

fn over(own: [Hundredths; 3], new: [Option<Hundredths>; 3]) -> [Hundredths; 3] {
    [0, 1, 2].map(|part| new[part].unwrap_or(own[part]))
}

fn stored(numbers: [f64; 3]) -> Result<[Hundredths; 3], String> {
    let [x, y, z] = numbers.map(|number| Hundredths::nearest(number).ok_or(FAR_AWAY));
    Ok([x?, y?, z?])
}

struct Shift {
    turn: Option<(usize, f64)>,
    about: [f64; 3],
    by: [f64; 3],
}

impl Shift {
    fn from(args: &Args, chosen: &Chosen) -> Result<Option<Shift>, String> {
        let by = place_from(args, "move_by")?;
        let turn_by = place_from(args, "turn_by")?;
        let about = place_from(args, "about")?;
        if by.is_none() && turn_by.is_none() {
            return match about {
                Some(_) => Err("about goes with turn_by".to_string()),
                None => Ok(None),
            };
        }
        if by.is_some() && args.contains_key("at") {
            return Err("give at or move_by, not both".to_string());
        }
        if turn_by.is_some() && (args.contains_key("at") || args.contains_key("turn")) {
            return Err(
                "turn_by changes places and turns, so at and turn cannot go with it".into(),
            );
        }
        if about.is_some() && turn_by.is_none() {
            return Err("about goes with turn_by".to_string());
        }
        if turn_by.is_some() && about.is_none() && chosen.in_folder.is_some() {
            return Err(
                "a folder has no last object to turn about: give the point in about".into(),
            );
        }
        let last = chosen.objects.last().map(|object| object.at);
        Ok(Some(Shift {
            turn: turn_by.map(one_ring).transpose()?,
            about: about.or(last).unwrap_or_default().map(Hundredths::to_f64),
            by: by.unwrap_or_default().map(Hundredths::to_f64),
        }))
    }

    fn fields(&self, object: &Object) -> Result<Vec<Field>, String> {
        let mut at = object.at.map(Hundredths::to_f64);
        let mut fields = Vec::new();
        if let Some((ring, degrees)) = self.turn {
            let [place, turn] = turned(object, self.about, WORLD_AXES, ring, degrees);
            at = place;
            fields.push(Field::Turn(stored(turn)?));
        }
        let at = [0, 1, 2].map(|axis| at[axis] + self.by[axis]);
        fields.push(Field::At(stored(at)?));
        Ok(fields)
    }
}

fn one_ring([pitch, yaw, roll]: [Hundredths; 3]) -> Result<(usize, f64), String> {
    let rings = [roll, pitch, yaw].map(Hundredths::to_f64);
    let mut moving = rings
        .into_iter()
        .enumerate()
        .filter(|(_, degrees)| *degrees != 0.0);
    match (moving.next(), moving.next()) {
        (Some(ring), None) => Ok(ring),
        _ => Err("turn_by turns one way at a time: one of [pitch, yaw, roll], the others 0".into()),
    }
}

fn check_fits_several(args: &Args, chosen: &Chosen) -> Result<(), String> {
    if !chosen.is_several() {
        return Ok(());
    }
    let own = FOR_ONE_OBJECT
        .iter()
        .find(|(key, _)| args.contains_key(*key));
    if let Some((key, why)) = own {
        return Err(format!("{key:?} is for one object: {why}"));
    }
    if parts_from(args, "at")?.is_some_and(|at| at.iter().all(Option::is_some)) {
        return Err(
            "\"at\" would put all of them in one place; use move_by, or null for each part that stays"
                .to_string(),
        );
    }
    Ok(())
}

fn fields_of(
    open: &OpenProject,
    args: &Args,
    chosen: &Chosen,
    shift: Option<&Shift>,
    object: &Object,
) -> Result<Vec<Field>, String> {
    let mut fields = Vec::new();
    if let Some(name) = typed(args, "name")? {
        fields.push(Field::Name(name));
    }
    if let Some(folder) = typed::<String>(args, "folder")? {
        fields.push(Field::Folder(chosen.folder_of(object, &folder)));
    }
    if let Some(at) = parts_from(args, "at")? {
        fields.push(Field::At(over(object.at, at)));
    }
    if let Some(turn) = parts_from(args, "turn")? {
        fields.push(Field::Turn(over(object.turn, turn)));
    }
    if let Some(shift) = shift {
        fields.extend(shift.fields(object)?);
    }
    if args.contains_key("set") {
        let kind = kind_named(open.project.kinds(), object.kind())?;
        let settings = settings_from(args, kind)?.into_iter();
        fields.extend(settings.map(|(name, value)| Field::Setting(name, value)));
    }
    if let Some(lines) = lines_from(args)? {
        fields.push(Field::On(lines));
    }
    Ok(fields)
}

fn step_name(args: &Args, chosen: &Chosen) -> Result<String, String> {
    let shown = chosen.shown();
    let mut names: Vec<String> = Vec::new();
    for key in ["name", "folder", "at", "turn", "move_by", "turn_by"] {
        if args.contains_key(key) {
            names.push(key.to_string());
        }
    }
    names.extend(typed::<Args>(args, "set")?.into_iter().flat_map(|set| {
        let names: Vec<String> = set.keys().cloned().collect();
        names
    }));
    if args.contains_key("on") {
        names.push("on".to_string());
    }
    if args.contains_key(SNAP) {
        names.push(SNAP.to_string());
    }
    if typed(args, "drop_to_floor")?.unwrap_or(false) {
        names.push("drop_to_floor".to_string());
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    Ok(match names[..] {
        ["move_by"] => format!("Move {shown}"),
        ["turn_by"] => format!("Turn {shown}"),
        [SNAP] => format!("Snap {shown}"),
        [] => return Err("there is nothing to change: give at least one new value".to_string()),
        _ => format!("Set {} of {shown}", names.join(", ")),
    })
}

fn grid_from(args: &Args) -> Result<Option<f64>, String> {
    let step: Option<f64> = typed(args, SNAP)?;
    let fits = |step: &f64| (Hundredths::SMALLEST.to_f64()..=WIDEST_GRID_CM).contains(step);
    match step {
        Some(step) if !fits(&step) => Err(format!(
            "{SNAP} is the size of the grid in centimetres, from 0.01 to {WIDEST_GRID_CM}, found {step}"
        )),
        step => Ok(step),
    }
}

fn snapped(
    open: &OpenProject,
    file: &AssetPath,
    edits: &[Edit],
    chosen: &Chosen,
    step: f64,
) -> Result<Vec<Edit>, String> {
    let level = open.project.preview(file, edits.to_vec());
    let level = level.map_err(|error| error.to_string())?;
    let objects = chosen.objects.iter();
    let moved = objects.filter_map(|object| level.object(object.id()));
    let edits = moved.map(|object| -> Result<Edit, String> {
        let at = on_the_grid(object.at, step).ok_or(FAR_AWAY)?;
        Ok(Edit::Change(object.id().clone(), Field::At(at)))
    });
    edits.collect()
}

fn dropped(
    open: &mut OpenProject,
    file: &AssetPath,
    edits: &[Edit],
    chosen: &Chosen,
) -> Result<Vec<Edit>, String> {
    let ids: Vec<ObjectId> = chosen.objects.iter().map(|it| it.id().clone()).collect();
    let mut places: BTreeMap<ObjectId, [Hundredths; 3]> = open
        .dropped(file, edits.to_vec(), &ids)?
        .into_iter()
        .collect();
    let without: Vec<&str> = ids
        .iter()
        .filter(|id| !places.contains_key(*id))
        .map(ObjectId::as_str)
        .collect();
    if !without.is_empty() {
        return Err(format!("there is no surface below {}", without.join(", ")));
    }
    let places = ids.into_iter().filter_map(|id| places.remove_entry(&id));
    Ok(places
        .map(|(id, at)| Edit::Change(id, Field::At(at)))
        .collect())
}

fn told(open: &OpenProject, file: &AssetPath, step: Option<&str>, chosen: &Chosen) -> Value {
    if !chosen.is_a_list {
        let id = chosen.objects.first().map(Object::id);
        return step_result(open, file, step, id);
    }
    let mut told = step_result(open, file, step, None);
    let level = open.project.level(file);
    let limit = usize::try_from(DEFAULT_QUERY_LIMIT).unwrap_or(usize::MAX);
    let shown = chosen.objects.iter().take(limit);
    let shown = shown.filter_map(|object| level?.object(object.id()));
    told["objects"] = shown.map(|object| from_json(&object.to_json())).collect();
    told["total"] = json!(chosen.objects.len());
    told["truncated"] = json!(chosen.objects.len() > limit);
    told["mistakes"] = json!(scripts::mistakes(open, file));
    told
}

pub(crate) fn set(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(
        args,
        &[
            "level",
            "id",
            "ids",
            "in_folder",
            "at",
            "turn",
            "move_by",
            "turn_by",
            "about",
            SNAP,
            "drop_to_floor",
            "name",
            "folder",
            "set",
            "on",
        ],
    )?;
    let open = desk.project()?;
    let file = crate::editing::chosen(open, args)?;
    let chosen = Chosen::from(open.level(&file)?, args)?;
    check_fits_several(args, &chosen)?;
    let shift = Shift::from(args, &chosen)?;
    let grid = grid_from(args)?;
    let step = step_name(args, &chosen)?;
    let mut edits = Vec::new();
    for object in &chosen.objects {
        let fields = fields_of(open, args, &chosen, shift.as_ref(), object);
        let fields = fields.map_err(|reason| {
            if chosen.is_a_list {
                format!("{}: {reason}", object.id())
            } else {
                reason
            }
        })?;
        let changes = fields.into_iter();
        edits.extend(changes.map(|field| Edit::Change(object.id().clone(), field)));
    }
    if let Some(grid) = grid {
        edits.extend(snapped(open, &file, &edits, &chosen, grid)?);
    }
    if typed(args, "drop_to_floor")?.unwrap_or(false) {
        edits.extend(dropped(open, &file, &edits, &chosen)?);
    }
    let commands = edits.into_iter().map(|edit| Command::new(&file, edit));
    let changed = open.run(&step, commands.collect())?;
    Ok(told(open, &file, changed.then_some(step.as_str()), &chosen))
}

pub(crate) fn delete(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(
        args,
        &[
            "level",
            "id",
            "ids",
            "in_folder",
            "question",
            "wait_seconds",
        ],
    )?;
    let (again, wait) = (typed(args, "question")?, wait_from(args)?);
    let open = desk.project()?;
    if let Some(number) = again {
        let asked = open.asked(number).cloned();
        let asked = asked.ok_or_else(|| {
            format!("no question {number} about objects was asked here; ask without a number")
        })?;
        return ask_to_delete(open, asked.about, Some(number), asked.had_starts, wait);
    }
    let file = crate::editing::chosen(open, args)?;
    let level = open.level(&file)?;
    let chosen = Chosen::from(level, args)?;
    let had_starts = starts(level);
    let ids: Vec<ObjectId> = chosen.objects.iter().map(|it| it.id().clone()).collect();
    let (step, commands) = deletion_of_objects(&open.project, &file, &ids)?;
    match open.delete(&step, commands)? {
        Deleted::Done => Ok(told_deleted(
            open,
            &file,
            Some(&step),
            ids.len(),
            had_starts,
        )),
        Deleted::MustAsk => {
            let about = Question::DeleteObjects { level: file, ids };
            ask_to_delete(open, about, None, had_starts, wait)
        }
    }
}

fn ask_to_delete(
    open: &mut OpenProject,
    about: Question,
    again: Option<u64>,
    had_starts: usize,
    wait: Duration,
) -> Result<Value, String> {
    let Question::DeleteObjects { level, ids } = &about else {
        return Err("that question is not about objects".to_string());
    };
    let (file, count) = (level.clone(), ids.len());
    let (answer, done, number) = in_words(open.ask_the_person(&about, again, wait)?);
    if let Some(number) = number {
        open.remember(Asked {
            number,
            about,
            had_starts,
        });
    }
    let mut told = told_deleted(open, &file, done.as_deref(), count, had_starts);
    told["answer"] = json!(answer);
    told["question"] = json!(number);
    Ok(told)
}

fn told_deleted(
    open: &OpenProject,
    file: &AssetPath,
    step: Option<&str>,
    count: usize,
    had_starts: usize,
) -> Value {
    let mut told = step_result(open, file, step, None);
    told["total"] = json!(count);
    told["mistakes"] = json!(mistakes(open, file, had_starts));
    told
}
