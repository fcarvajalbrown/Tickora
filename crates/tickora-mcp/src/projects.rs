use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Map, Value, json};
use tickora_core::path::AssetPath;
use tickora_link::{PlayOrder, Question, Reply};
use tickora_new::{Engine, Order};
use tickora_project::PROJECT_SETTINGS;

use crate::desk::Desk;
use crate::editing::{to_json, told_project, unsaved};
use crate::packing::Packing;
use crate::tools::{Args, only, required, tool, typed};
use crate::{engine, paths};

const LONGEST_WAIT: u64 = 50;
const USUAL_WAIT: u64 = 20;
const IN_THE_VIEW: &str = "view";
const IN_A_WINDOW: &str = "window";
const ONLY_WITH_AN_EDITOR: &str =
    "no Tickora editor has this project open, so there is nobody to ask";

pub(crate) fn question_number() -> Value {
    json!({ "type": "integer", "minimum": 1, "description": "The number from an earlier result whose answer was \"waiting\", with the same other arguments: hears the answer without asking a second time." })
}

pub(crate) fn wait(about: &str) -> Value {
    json!({ "type": "integer", "minimum": 0, "maximum": LONGEST_WAIT, "default": USUAL_WAIT, "description": about })
}

pub(crate) const ANSWER_WAIT: &str = "How many seconds to wait for the person's answer.";

pub fn definitions() -> Vec<Value> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let question = question_number();
    let answer_wait = wait(ANSWER_WAIT);
    let settings: Vec<String> = PROJECT_SETTINGS
        .iter()
        .map(|(name, about)| format!("{name}: {about}"))
        .collect();
    vec![
        tool(
            "tickora_new_project",
            "Make a whole new game from the engine's starter, as New Project in the editor does, and open it here: a folder that builds, with levels, sounds, models, a window, an editor and its own tool server. It is written to the disk at once. tickora_open_project with create makes only a project of levels, without a game. Needs the folder of the engine on this computer. An editor that is open keeps the project it has.",
            json!({
                "name": text("Lower case words joined by hyphens, such as \"drowned-chapel\"."),
                "path": text("The new folder, which must not be there yet, relative and inside the server's working directory. Default: the name."),
                "discard": { "type": "boolean", "default": false, "description": "Drop the unsaved changes of the project that is open now." },
            }),
            &["name"],
        ),
        tool(
            "tickora_delete_file",
            "Delete a level with the script and graph beside it, or one script, graph, material, item or meter of the open project. The Tickora editor asks the person first, and nothing happens before the answer is yes; with no editor open it is refused. After a yes it is one step that can be undone, and the file leaves the disk with tickora_save_project. answer is yes, no or waiting.",
            json!({
                "file": text("Such as \"items/fuse.item.json\" or \"levels/attic.level.json\"."),
                "question": question.clone(),
                "wait_seconds": answer_wait.clone(),
            }),
            &["file"],
        ),
        tool(
            "tickora_set_project",
            &format!(
                "Change settings of the project, which are in tickora.json. The Tickora editor asks the person first, and nothing happens before the answer is yes; with no editor open it is refused. After a yes it is written at once, and undo does not take it back. answer is yes, no or waiting. tickora_open_project tells how they are set. {}.",
                settings.join("; ")
            ),
            json!({
                "set": { "type": "object", "description": "Settings by name, such as {\"first_level\": \"levels/attic.level.json\"}; null goes back to the usual one." },
                "question": question.clone(),
                "wait_seconds": answer_wait.clone(),
            }),
            &["set"],
        ),
        tool(
            "tickora_play",
            "Play the level that is shown in the open Tickora editor, in its 3D view, as its Play button does; stop it; or look how it goes. The person sees and hears it. With in \"window\" it plays in a window of its own, as Play in Window does, also a level that is not shown: the editor asks the person first, and answer is yes, no or waiting. That window does not take the keyboard, and the game waits in it until the person clicks it. stop ends both. Unsaved changes are in it. Only the editor of the game itself can play it. kept is the folder with the recording session.tkil and a copy of the levels. With no editor open it is refused: a game's own server plays it with tickora_reset and tickora_step.",
            json!({
                "do": { "type": "string", "enum": PlayOrder::ALL.map(PlayOrder::name), "default": "look" },
                "in": { "type": "string", "enum": [IN_THE_VIEW, IN_A_WINDOW], "default": IN_THE_VIEW, "description": "Where start plays it." },
                "level": text("With in \"window\": the level file to play. Default: the one the editor shows."),
                "question": question,
                "wait_seconds": answer_wait,
            }),
            &[],
        ),
        tool(
            "tickora_package",
            "Pack the game of the open project into one archive a player can unpack and open, as tools/package/package.py does. It builds the game, which takes minutes: state is building until it is done, and calling again looks how far it is. Packs what is saved, so save first. Needs the folder of the engine, Rust and Python on this computer.",
            json!({
                "jobs": { "type": "integer", "minimum": 1, "maximum": 256, "description": "How many processes the build may use." },
                "wait_seconds": wait("How many seconds to wait for the end."),
            }),
            &[],
        ),
    ]
}

pub fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Result<Value, String>> {
    Some(match name {
        "tickora_new_project" => new_project(desk, args),
        "tickora_delete_file" => delete_file(desk, args),
        "tickora_set_project" => set_project(desk, args),
        "tickora_play" => play(desk, args),
        "tickora_package" => package(desk, args),
        _ => return None,
    })
}

pub(crate) fn wait_from(args: &Args) -> Result<Duration, String> {
    let seconds: u64 = typed(args, "wait_seconds")?.unwrap_or(USUAL_WAIT);
    if seconds > LONGEST_WAIT {
        return Err(format!("wait_seconds is at most {LONGEST_WAIT}"));
    }
    Ok(Duration::from_secs(seconds))
}

fn new_project(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["name", "path", "discard"])?;
    let name: String = required(args, "name")?;
    tickora_new::check_name(&name)?;
    let path: String = typed(args, "path")?.unwrap_or_else(|| name.clone());
    let discard: bool = typed(args, "discard")?.unwrap_or(false);
    let root: PathBuf = paths::folder(&path)?;
    desk.may_open_another(discard)?;
    let order = Order {
        name: name.clone(),
        path: Some(root.clone()),
        engine: Engine::Here,
    };
    tickora_new::create(&engine::of(&root)?, &order)?;
    let open = desk.open(&path, &root, None, true)?;
    let mut told = told_project(open);
    told["next"] = json!([
        format!(
            "This server edits and packages the game but does not play it. Its own server does: in {path}, cargo build --release --target-dir target/mcp --bin {name}-mcp, then start it as {path}/.mcp.json says"
        ),
        format!(
            "In {path}, cargo editor opens it in its editor, where a person sees each change and tickora_play works"
        ),
    ]);
    Ok(told)
}

pub(crate) fn in_words(reply: Reply) -> (&'static str, Option<String>, Option<u64>) {
    match reply {
        Reply::Yes(done) => ("yes", Some(done), None),
        Reply::No => ("no", None, None),
        Reply::Waiting(number) => ("waiting", None, Some(number)),
    }
}

pub(crate) fn asked(
    desk: &mut Desk,
    args: &Args,
    about: &Question,
    otherwise: &str,
) -> Result<Value, String> {
    let again: Option<u64> = typed(args, "question")?;
    let wait = wait_from(args)?;
    let open = desk.project()?;
    if !open.is_linked() {
        return Err(format!(
            "{ONLY_WITH_AN_EDITOR}, and nothing was changed. {otherwise}"
        ));
    }
    let (answer, done, number) = in_words(open.ask_the_person(about, again, wait)?);
    Ok(json!({
        "answer": answer,
        "done": done,
        "question": number,
        "settings": open.settings(),
        "unsaved": unsaved(open),
    }))
}

fn delete_file(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["file", "question", "wait_seconds"])?;
    let file: String = required(args, "file")?;
    let about = Question::DeleteFile(AssetPath::new(&file)?);
    let mut otherwise = "Without an editor you can still take back your own new file with tickora_undo; to delete one, ask the person to open the project in the editor, or to delete it themselves".to_string();
    let open = desk.project()?;
    let start = open
        .folder
        .start_without(&open.project, &AssetPath::new(&file)?);
    if let Some(start) = start {
        otherwise = format!("{otherwise}. {start}");
    }
    asked(desk, args, &about, &otherwise)
}

fn set_project(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["set", "question", "wait_seconds"])?;
    let set: Map<String, Value> = required(args, "set")?;
    let about = Question::Settings(to_json(&Value::Object(set))?);
    let otherwise = "Without an editor you can still change levels, scripts, materials, items, meters and tables; for tickora.json, ask the person to open the project in the editor, or to change it themselves";
    asked(desk, args, &about, otherwise)
}

fn play(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["do", "in", "level", "question", "wait_seconds"])?;
    let order: String = typed(args, "do")?.unwrap_or_else(|| "look".to_string());
    let order = PlayOrder::named(&order)
        .ok_or_else(|| format!("do is start, stop or look, found {order:?}"))?;
    let place: Option<String> = typed(args, "in")?;
    let in_a_window = match place.as_deref() {
        None | Some(IN_THE_VIEW) => false,
        Some(IN_A_WINDOW) => true,
        Some(other) => return Err(format!("in is view or window, found {other:?}")),
    };
    let asks = order == PlayOrder::Start && in_a_window;
    if order != PlayOrder::Start && place.is_some() {
        return Err("in goes with do \"start\"".to_string());
    }
    if !asks {
        let only_there = ["level", "question", "wait_seconds"];
        if let Some(key) = only_there.iter().find(|key| args.contains_key(**key)) {
            return Err(format!(
                "{key} goes with do \"start\" and in \"window\"; in the view the editor plays the level it shows"
            ));
        }
    }
    let (again, wait) = (typed(args, "question")?, wait_from(args)?);
    let level: Option<String> = typed(args, "level")?;
    let open = desk.project()?;
    if !open.is_linked() {
        return Err("no Tickora editor has this project open, so there is no Play here. Open it in the game's own editor (cargo editor in its folder), or play it without a window: the game's own server does that with tickora_reset, tickora_step and tickora_screenshot, on the files that are saved".to_string());
    }
    let mut told = None;
    let order = if asks {
        let level = level.map(|level| open.file(Some(&level))).transpose()?;
        let reply = open.ask_the_person(&Question::PlayInWindow(level), again, wait)?;
        let (answer, _, number) = in_words(reply);
        told = Some((answer, number));
        PlayOrder::Look
    } else {
        order
    };
    let playing = open.play(order)?;
    let place = if playing.is_in_window {
        IN_A_WINDOW
    } else {
        IN_THE_VIEW
    };
    let mut result = json!({
        "playing": playing.is_playing,
        "in": playing.is_playing.then_some(place),
        "level": playing.level,
        "ticks": playing.ticks,
        "kept": playing.kept,
        "broke": playing.broke,
    });
    if let Some((answer, number)) = told {
        result["answer"] = json!(answer);
        result["question"] = json!(number);
    }
    Ok(result)
}

fn package(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["jobs", "wait_seconds"])?;
    let jobs: Option<u32> = typed(args, "jobs")?;
    if jobs == Some(0) {
        return Err("jobs is at least 1".to_string());
    }
    let wait = wait_from(args)?;
    let open = desk.project()?;
    let root = std::path::absolute(open.folder.root()).map_err(|error| error.to_string())?;
    let left = unsaved(open);
    if !desk.packings.iter().any(|it| it.is_of(&root)) {
        if desk.packings.iter_mut().any(Packing::is_running) {
            return Err("another game is still being packed".to_string());
        }
        if !root.join("Cargo.toml").is_file() {
            return Err("this project has levels but no game around them, so there is nothing to pack; tickora_new_project makes a whole game".to_string());
        }
        if !left.is_empty() {
            return Err(format!(
                "a package holds what is saved, and {} is not; call tickora_save_project first",
                left.join(", ")
            ));
        }
        let started = Packing::start(&engine::of(&root)?, &root, jobs)?;
        desk.packings.push(started);
    }
    let packing = desk.packings.iter_mut().find(|it| it.is_of(&root));
    let told = packing.ok_or("nothing is being packed")?.wait(wait);
    if !matches!(told, Ok(None)) {
        desk.packings.retain(|it| !it.is_of(&root));
    }
    Ok(match told? {
        None => json!({ "state": "building", "archive": null, "told": null }),
        Some((archive, told)) => json!({ "state": "done", "archive": archive, "told": told }),
    })
}
