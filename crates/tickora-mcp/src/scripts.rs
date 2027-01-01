use std::collections::BTreeSet;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use serde_json::{Value, json};
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_project::graph::{Input, Sort};
use tickora_project::{
    Command, Edit, GraphFile, Hundredths, Type, is_graph, item_file, items_of, missing_item,
    project_items, script_of,
};
use tickora_script::check;
use tickora_script::graph_functions::{self, Reshape};
use tickora_script::renaming::Followed;
use tickora_script::rows::{Fact, Row, Script, Test, Whom};
use tickora_script::wiring::{Change, Owner, Steps, Wiring, called};

use crate::desk::{Desk, OpenProject};
use crate::editing::{chosen, known_object, to_json, unsaved};
use crate::tools::{Args, only, required, tool, typed};

const LONGEST_WAIT: Hundredths = Hundredths::whole(3_600);
const NOTHING: &str = "nothing";
const CHANGES: [&str; 5] = ["rename_to", "boxes", "take", "take_no_more", "gives"];

pub fn definitions() -> Vec<Value> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let level = text(
        "A level file such as \"levels/cellar.level.json\". Default: the project's first level.",
    );
    let file = text(
        "A script or graph instead of the level's own script, such as \"scripts/doors.rhai\" or \"levels/cellar.graph.json\".",
    );
    let step = json!({
        "type": "object",
        "description": "One of: {\"object\": \"door-n7qe\", \"action\": \"shut\"}, where object is an id, a name, \"me\" for the object itself or \"level\" with the action win or lose; {\"say\": \"It is locked.\"}; {\"wait\": 1.5}, in seconds, for all that stands below it; {\"only_if\": {\"object\": \"Lamp\", \"reads\": \"is_lit\"}, \"otherwise\": [{\"say\": \"Too dark.\"}]}, which ends here, after the steps in otherwise, when it is not so, and with \"not\": true when it is so; {\"remember\": \"the bang\"}, which a later {\"only_if\": {\"remembered\": \"the bang\"}} asks about; {\"only_if\": {\"has\": \"fuse\", \"least\": 2}} asks for items in the player's pack. Steps in otherwise are actions, say and remember.",
        "properties": {
            "object": { "type": "string" },
            "action": { "type": "string" },
            "say": { "type": "string" },
            "wait": { "type": "number", "minimum": 0, "maximum": 3600 },
            "remember": { "type": "string" },
            "only_if": {
                "type": "object",
                "properties": {
                    "object": { "type": "string" },
                    "reads": { "type": "string", "description": "A reading of its kind that answers yes or no, such as is_lit; tickora_describe_kind lists them." },
                    "remembered": { "type": "string" },
                    "has": { "type": "string", "description": "An item in the player's pack, by the name of its file in items/." },
                    "least": { "type": "integer", "minimum": 1, "default": 1, "description": "How many of it, with has." },
                    "not": { "type": "boolean", "default": false },
                },
            },
            "otherwise": { "type": "array", "items": { "type": "object" } },
        },
    });
    let kinds = Sort::ALL.map(Sort::name);
    let gives: Vec<&str> = kinds.into_iter().chain([NOTHING]).collect();
    vec![
        tool(
            "tickora_set_event",
            "Say what is done when something happens to an object, or to the level when id is left out, as one step that can be undone. The function and the line under on are written for you, and a person sees the same steps in the Details panel. The steps replace those the event had. A step that names nothing in the level, or an action its kind does not have, is refused. With remove true, the event goes and its steps with it.",
            json!({
                "level": level,
                "id": text("The object it happens to."),
                "when": text("One of its events, such as \"entered\"; tickora_describe_kind lists them."),
                "do": { "type": "array", "items": step, "description": "The steps, from first to last." },
                "once": { "type": "boolean", "default": false, "description": "Only the first time." },
                "remove": { "type": "boolean", "default": false },
            }),
            &["when"],
        ),
        tool(
            "tickora_read_script",
            "Read the script of a level, the text file beside it with the functions its objects run. text is null while there is none. files lists every script and graph of the project; with file, read one of them.",
            json!({ "level": level, "file": file }),
            &[],
        ),
        tool(
            "tickora_write_script",
            "Replace the script of a level, or only one of its functions, as one step that can be undone. Use it for what tickora_set_event cannot say, such as a loop or a condition inside a condition. Text that cannot be read is refused with its line. With file it writes a script that all levels share, or a graph. mistakes tells what the check of the level finds afterwards.",
            json!({
                "level": level,
                "file": file,
                "text": text("The whole script, or the function from its fn to its closing brace."),
                "function": text("Replace or add only this function, which takes me and who."),
            }),
            &["text"],
        ),
        tool(
            "tickora_change_function",
            "Change a function of a graph together with all that runs it, as one step that can be undone. Give one of: rename_to, boxes, take, take_no_more, gives. rename_to follows the name in graphs, scripts and events. boxes makes a new function, called name, of those boxes, and puts a box that runs it in their place; values they need from outside become values it takes, and when they lead on to two places it gives yes or no. take adds a value to what it takes, and every box that runs it gives a first value, to be changed after. by_hand names the files that still name the function and were not changed. Inside a graph, {\"run\": \"scare\", \"with\": {\"lamp\": \"me\", \"times\": 2}} hands values over, with \"until\": \"done\" it goes on only when that function has ended, {\"give\": true} ends a function with a value, {\"compare\": 0, \"is\": \"more\", \"to\": 2} goes yes or no, and the list \"values\" of a function leads a value into a field: {\"do-k3f9.object\": \"start.lamp\", \"compare-m2pq.compare\": \"run-c8rt\"}.",
            json!({
                "level": level,
                "file": text("The graph it is in, such as \"levels/cellar.graph.json\", or one in graphs/ that every level can use."),
                "function": text("The function it is about."),
                "rename_to": text("Its new name: small letters, digits and _."),
                "boxes": { "type": "array", "items": { "type": "string" }, "description": "The ids of the boxes to make a new function of." },
                "name": text("With boxes: the name of the new function."),
                "take": {
                    "type": "object",
                    "description": "A value it takes from now on.",
                    "properties": {
                        "name": { "type": "string" },
                        "kind": { "type": "string", "enum": kinds },
                    },
                },
                "take_no_more": text("The name of a value it no longer takes."),
                "gives": { "type": "string", "enum": gives, "description": "The kind of value it gives." },
            }),
            &["file", "function"],
        ),
        tool(
            "tickora_check",
            "Check a level without playing it: every mistake in its scripts and in what its objects run, with file, line and object, and for each function who runs it.",
            json!({ "level": level }),
            &[],
        ),
    ]
}

pub fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Result<Value, String>> {
    Some(match name {
        "tickora_set_event" => set_event(desk, args),
        "tickora_read_script" => read_script(desk, args),
        "tickora_write_script" => write_script(desk, args),
        "tickora_change_function" => change_function(desk, args),
        "tickora_check" => check_level(desk, args),
        _ => return None,
    })
}

fn step_from(open: &OpenProject, file: &AssetPath, step: &Args) -> Result<Row, String> {
    let is_only = |allowed: &[&str]| only(step, allowed);
    if step.contains_key("say") {
        is_only(&["say"])?;
        return Ok(Row::Say(required(step, "say")?));
    }
    if let Some(wait) = step.get("wait") {
        is_only(&["wait"])?;
        let seconds = Type::Fixed {
            min: Hundredths::ZERO,
            max: LONGEST_WAIT,
        };
        return match seconds.read(&to_json(wait)?) {
            Ok(tickora_project::Value::Fixed(seconds)) => Ok(Row::Wait(seconds)),
            Ok(_) => Err("\"wait\" should be a number of seconds".to_string()),
            Err(reason) => Err(format!("\"wait\" {reason}")),
        };
    }
    if step.contains_key("remember") {
        is_only(&["remember"])?;
        return Ok(Row::Remember(required(step, "remember")?));
    }
    if step.contains_key("only_if") {
        is_only(&["only_if", "otherwise"])?;
        let test = test_from(open, file, &required(step, "only_if")?)?;
        let otherwise: Vec<Args> = typed(step, "otherwise")?.unwrap_or_default();
        let otherwise = otherwise
            .iter()
            .map(|step| match step_from(open, file, step)? {
                Row::Wait(_) | Row::OnlyIf { .. } => {
                    Err("otherwise can hold no wait and no other only_if".to_string())
                }
                row => Ok(row),
            });
        let otherwise = otherwise.collect::<Result<Vec<Row>, String>>()?;
        return Ok(Row::OnlyIf { test, otherwise });
    }
    is_only(&["object", "action"])?;
    let action: String = required(step, "action")?;
    let whom = whom_from(open, file, step)?;
    Ok(Row::Do { whom, action })
}

fn whom_from(open: &OpenProject, file: &AssetPath, step: &Args) -> Result<Whom, String> {
    let name: String = required(step, "object")?;
    let level = open.level(file)?;
    Ok(match name.as_str() {
        "me" => Whom::Me,
        "level" => Whom::Level,
        name => {
            let object = tickora_script::wiring::find(level, name).map_err(|it| it.tell(name))?;
            Whom::Object(called(level, object))
        }
    })
}

fn no_such_item(open: &OpenProject, item: &str) -> Option<String> {
    let (items, _) = items_of(&open.project);
    if items.get(item).is_some() {
        return None;
    }
    let (on_disk, warnings) = project_items(open.folder.root());
    let is_deleted = || {
        let mut gone = open.folder.texts_gone(&open.project).into_iter();
        gone.any(|file| file.as_str() == item_file(item))
    };
    if on_disk.get(item).is_some() && is_deleted() {
        return missing_item(&items, &[], item);
    }
    missing_item(&on_disk, &warnings, item)
}

fn test_from(open: &OpenProject, file: &AssetPath, test: &Args) -> Result<Test, String> {
    let is = !typed(test, "not")?.unwrap_or(false);
    let fact = if test.contains_key("remembered") {
        only(test, &["remembered", "not"])?;
        Fact::Remembered(required(test, "remembered")?)
    } else if test.contains_key("has") {
        only(test, &["has", "least", "not"])?;
        let item: String = required(test, "has")?;
        if let Some(reason) = no_such_item(open, &item) {
            return Err(reason);
        }
        let least = typed(test, "least")?.unwrap_or(1).max(1);
        Fact::Carries { item, least }
    } else {
        only(test, &["object", "reads", "not"])?;
        Fact::Reads {
            whom: whom_from(open, file, test)?,
            reading: required(test, "reads")?,
        }
    };
    Ok(Test { fact, is })
}

fn whom_json(whom: &Whom) -> &str {
    match whom {
        Whom::Me => "me",
        Whom::Level => "level",
        Whom::Object(name) => name,
    }
}

fn step_json(row: &Row) -> Value {
    match row {
        Row::Do { whom, action } => {
            json!({ "object": whom_json(whom), "action": action })
        }
        Row::Remember(name) => json!({ "remember": name }),
        Row::OnlyIf { test, otherwise } => {
            let mut asked = match &test.fact {
                Fact::Remembered(name) => json!({ "remembered": name }),
                Fact::Carries { item, least: 0..=1 } => json!({ "has": item }),
                Fact::Carries { item, least } => json!({ "has": item, "least": least }),
                Fact::Reads { whom, reading } => {
                    json!({ "object": whom_json(whom), "reads": reading })
                }
            };
            if !test.is {
                asked["not"] = json!(true);
            }
            let otherwise: Vec<Value> = otherwise.iter().map(step_json).collect();
            let mut step = json!({ "only_if": asked });
            if !otherwise.is_empty() {
                step["otherwise"] = json!(otherwise);
            }
            step
        }
        Row::Say(text) => json!({ "say": text }),
        Row::Wait(seconds) => json!({ "wait": seconds.to_f64() }),
        Row::After { seconds, run } => json!({ "wait": seconds.to_f64(), "then": run }),
    }
}

fn told(open: &OpenProject, file: &AssetPath, owner: &Owner) -> Vec<Value> {
    let Some(wiring) = Wiring::of(&open.project, file) else {
        return Vec::new();
    };
    let happenings = wiring.happenings(owner).into_iter();
    happenings
        .map(|it| {
            let mut told = json!({ "when": it.when, "once": it.once, "function": it.run });
            if let Steps::Rows(rows) = &it.steps {
                told["do"] = rows.iter().map(step_json).collect();
            }
            told
        })
        .collect()
}

pub(crate) fn mistakes(open: &OpenProject, file: &AssetPath) -> Vec<String> {
    let saving = open.folder.about().saving.unwrap_or_default();
    let checked = check(&open.project, file, saving);
    checked.found.iter().map(ToString::to_string).collect()
}

fn set_event(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["level", "id", "when", "do", "once", "remove"])?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let owner = if args.contains_key("id") {
        Owner::Object(known_object(open.level(&file)?, args)?)
    } else {
        Owner::Level
    };
    let when: String = required(args, "when")?;
    let steps: Option<Vec<Args>> = typed(args, "do")?;
    let remove = typed(args, "remove")?.unwrap_or(false);
    let once = typed(args, "once")?.unwrap_or(false);
    let wiring = Wiring::of(&open.project, &file).ok_or("there is no such level")?;
    let change = if remove {
        if steps.is_some() {
            return Err("give the steps in do, or remove true, not both".to_string());
        }
        let happenings = wiring.happenings(&owner).into_iter();
        let mut own = happenings.filter(|it| it.when == when);
        let place = own.find_map(|it| it.place);
        let place = place.ok_or_else(|| format!("nothing is done here when {when:?}"))?;
        Change::Remove { place }
    } else {
        let steps = steps.ok_or("missing argument \"do\"")?;
        let rows = steps.iter().enumerate().map(|(at, step)| {
            step_from(open, &file, step).map_err(|reason| format!("step {}: {reason}", at + 1))
        });
        let rows = rows.collect::<Result<Vec<Row>, String>>()?;
        Change::Whole { when, once, rows }
    };
    let commands = wiring.commands(&owner, change)?;
    let whose = match &owner {
        Owner::Level => file.to_string(),
        Owner::Object(id) => id.to_string(),
    };
    let step = format!("Set what happens to {whose}");
    let changed = open.run(&step, commands)?;
    Ok(json!({
        "step": changed.then_some(step),
        "level": file.as_str(),
        "events": told(open, &file, &owner),
        "mistakes": mistakes(open, &file),
        "unsaved": unsaved(open),
    }))
}

fn script_file(level: &AssetPath) -> Result<AssetPath, String> {
    script_of(level).ok_or_else(|| format!("{level} can have no script"))
}

fn script_from(args: &Args, level: &AssetPath) -> Result<AssetPath, String> {
    match typed::<String>(args, "file")? {
        Some(file) => AssetPath::new(&file),
        None => script_file(level),
    }
}

fn read_script(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["level", "file"])?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let script = script_from(args, &file)?;
    let text = open.project.script(&script);
    let files: Vec<&str> = open
        .project
        .functions()
        .map(|(it, _)| it.as_str())
        .collect();
    if text.is_none() && args.contains_key("file") {
        return Err(format!(
            "there is no script or graph {script}; there is {}",
            files.join(", ")
        ));
    }
    Ok(json!({ "level": file.as_str(), "file": script.as_str(), "text": text, "files": files }))
}

fn write_script(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["level", "file", "text", "function"])?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let script = script_from(args, &file)?;
    let text: String = required(args, "text")?;
    let function: Option<String> = typed(args, "function")?;
    let before = open.project.script(&script).unwrap_or_default();
    let read = |text: &str| {
        Script::read(script.as_str(), text).map_err(|mistake| {
            let line = mistake.line.map(|line| format!(" line {line}"));
            let line = line.unwrap_or_default();
            format!("{script}{line}: {}", mistake.reason)
        })
    };
    let text = match &function {
        _ if is_graph(script.as_str()) => {
            if function.is_some() {
                return Err("a graph is written whole, without function".to_string());
            }
            GraphFile::read(&text).map_err(|reason| format!("{script}: {reason}"))?;
            text
        }
        Some(name) => {
            let alone = read(&text)?;
            if !alone.holds(name) || alone.names().count() != 1 {
                return Err(format!(
                    "text should be the one function {name:?}, which takes me and who"
                ));
            }
            let mut whole = read(before)?;
            whole
                .put_text(name, text.trim())
                .map_err(|mistake| mistake.to_string())?;
            whole.into_text()
        }
        None => read(&text)?.into_text(),
    };
    let step = match &function {
        Some(name) => format!("Write {name} in {script}"),
        None => format!("Write {script}"),
    };
    let commands = vec![Command::new(&script, Edit::Script(Some(text)))];
    let changed = open.run(&step, commands)?;
    Ok(json!({
        "step": changed.then_some(step),
        "level": file.as_str(),
        "file": script.as_str(),
        "mistakes": mistakes(open, &file),
        "unsaved": unsaved(open),
    }))
}

fn reshape_from(args: &Args) -> Result<Reshape, String> {
    let sort_named = |name: &str| {
        Sort::named(name).ok_or_else(|| {
            let known = Sort::ALL.map(Sort::name).join(", ");
            format!("{name:?} is no kind of value; it is one of {known}")
        })
    };
    if let Some(take) = typed::<Args>(args, "take")? {
        only(&take, &["name", "kind"])?;
        let kind: String = required(&take, "kind")?;
        return Ok(Reshape::Take(Input {
            name: required(&take, "name")?,
            sort: sort_named(&kind)?,
        }));
    }
    if let Some(name) = typed(args, "take_no_more")? {
        return Ok(Reshape::TakeNoMore(name));
    }
    let gives: String = required(args, "gives")?;
    if gives == NOTHING {
        return Ok(Reshape::Give(None));
    }
    sort_named(&gives).map(|sort| Reshape::Give(Some(sort)))
}

fn make_a_function(
    open: &OpenProject,
    (file, function): (&AssetPath, &str),
    boxes: Vec<String>,
    name: &str,
) -> Result<(Followed, String), String> {
    let project = &open.project;
    graph_functions::free_name(project, file, name)?;
    let text = project.script(file);
    let text = text.ok_or_else(|| format!("there is no graph {file}"))?;
    let (graph, _) = GraphFile::read(text).map_err(|reason| format!("{file}: {reason}"))?;
    let chosen: BTreeSet<String> = boxes.into_iter().collect();
    let gives = |name: &str| graph_functions::what_it_gives(project, file, name);
    let mut rng = Rng::from_seed(RandomState::new().build_hasher().finish());
    let made = graph_functions::made_of(&graph, function, &chosen, name, gives, &mut rng)?;
    let edit = Edit::Script(Some(made.graph.write()));
    let followed = Followed {
        commands: vec![Command::new(file, edit)],
        by_hand: Vec::new(),
    };
    Ok((followed, made.run))
}

fn change_function(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(
        args,
        &[
            "level",
            "file",
            "function",
            "rename_to",
            "boxes",
            "name",
            "take",
            "take_no_more",
            "gives",
        ],
    )?;
    let wanted = CHANGES.iter().filter(|name| args.contains_key(**name));
    if wanted.count() != 1 {
        return Err(format!("give exactly one of {}", CHANGES.join(", ")));
    }
    let open = desk.project()?;
    let level = chosen(open, args)?;
    let file = AssetPath::new(&required::<String>(args, "file")?)?;
    let function: String = required(args, "function")?;
    let mut now = function.clone();
    let mut run_box = None;
    let (step, followed) = if let Some(new) = typed::<String>(args, "rename_to")? {
        let followed = graph_functions::renaming(&open.project, &file, &function, &new)?;
        now.clone_from(&new);
        (format!("Rename {function} to {new}"), followed)
    } else if let Some(boxes) = typed::<Vec<String>>(args, "boxes")? {
        let name: String = required(args, "name")?;
        let (followed, run) = make_a_function(open, (&file, function.as_str()), boxes, &name)?;
        run_box = Some(run);
        now.clone_from(&name);
        (format!("Make {name} of boxes of {function}"), followed)
    } else {
        let change = reshape_from(args)?;
        let followed = graph_functions::reshaped(&open.project, &file, &function, &change)?;
        (format!("Change the values of {function}"), followed)
    };
    let changed = open.run(&step, followed.commands)?;
    Ok(json!({
        "step": changed.then_some(step),
        "level": level.as_str(),
        "file": file.as_str(),
        "function": now,
        "run_box": run_box,
        "by_hand": followed.by_hand,
        "mistakes": mistakes(open, &level),
        "unsaved": unsaved(open),
    }))
}

fn check_level(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["level"])?;
    let open = desk.project()?;
    let file = chosen(open, args)?;
    let saving = open.folder.about().saving.unwrap_or_default();
    let checked = check(&open.project, &file, saving);
    let functions = checked.functions.iter().map(|it| {
        let takes = it.takes.iter();
        let takes = takes.map(|it| json!({ "name": it.name, "kind": it.sort.name() }));
        let takes: Vec<Value> = takes.collect();
        let mut told =
            json!({ "name": it.name, "file": it.file, "line": it.line, "run_by": it.run_by });
        if !takes.is_empty() {
            told["takes"] = json!(takes);
        }
        if let Some(gives) = it.gives {
            told["gives"] = json!(gives.name());
        }
        told
    });
    let functions: Vec<Value> = functions.collect();
    let mistakes: Vec<String> = checked.found.iter().map(ToString::to_string).collect();
    Ok(json!({ "level": file.as_str(), "mistakes": mistakes, "functions": functions }))
}
