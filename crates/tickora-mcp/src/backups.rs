use std::collections::BTreeMap;

use serde_json::{Value, json};
use tickora_core::path::AssetPath;
use tickora_link::Question;
use tickora_project::{Backup, Backups, Level};

use crate::desk::{Desk, OpenProject};
use crate::projects;
use crate::tools::{Args, DEFAULT_QUERY_LIMIT, only, required, tool, typed};

const LIST_THEM: &str = "tickora_read_backups without arguments lists them";
const OTHERWISE: &str = "tickora_read_backups still tells what is in it. Ask the person to open the project in the editor";

pub fn definitions() -> Vec<Value> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    vec![
        tool(
            "tickora_read_backups",
            "List the backups of the open project, the newest first: older copies of the files that changed, as File > Backups in the editor shows them. With backup, tell each file in it and whether the project has it the same now; objects counts those of a level. With file too, read that file as it was. Changes nothing.",
            json!({
                "backup": text("The name of a backup from the list."),
                "file": text("A file in that backup, such as \"levels/cellar.level.json\"."),
                "skip": { "type": "integer", "minimum": 0, "default": 0, "description": "Leave out the newest ones of the list." },
                "limit": { "type": "integer", "minimum": 0, "default": DEFAULT_QUERY_LIMIT },
            }),
            &[],
        ),
        tool(
            "tickora_bring_back",
            "Bring back all files of a backup. It writes over what is there now, so the Tickora editor asks the person first and shows what would change; nothing happens before the answer is yes, and with no editor open it is refused. A no holds for every backup for two minutes. A no to deleting objects, and Deny in Preferences, hold for the objects a backup takes away too. After a yes it is one step that can be undone, but tickora.json, own kinds and languages are written at once. What is not in the backup stays, and so does what changed since work that was never saved. What is there now is kept as a backup first. answer is yes, no or waiting.",
            json!({
                "backup": text("The name of a backup from tickora_read_backups."),
                "question": projects::question_number(),
                "wait_seconds": projects::wait(projects::ANSWER_WAIT),
            }),
            &["backup"],
        ),
    ]
}

pub fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Result<Value, String>> {
    Some(match name {
        "tickora_read_backups" => read(desk, args),
        "tickora_bring_back" => bring_back(desk, args),
        _ => return None,
    })
}

fn told(backup: &Backup) -> Value {
    json!({
        "backup": backup.name(),
        "made": backup.why().about(),
        "by": backup.by().word(),
        "seconds_ago": backup.seconds_ago(),
        "files": backup.files().len(),
    })
}

fn named(all: Vec<Backup>, name: &str) -> Result<Backup, String> {
    let mut found = all.into_iter().filter(|backup| backup.name() == name);
    found
        .next()
        .ok_or_else(|| format!("there is no backup {name:?}; {LIST_THEM}"))
}

fn read(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["backup", "file", "skip", "limit"])?;
    let name: Option<String> = typed(args, "backup")?;
    let file: Option<String> = typed(args, "file")?;
    let count = |key: &str, usual: u64| {
        typed::<u64>(args, key).map(|n| usize::try_from(n.unwrap_or(usual)).unwrap_or(usize::MAX))
    };
    let (skip, limit) = (count("skip", 0)?, count("limit", DEFAULT_QUERY_LIMIT)?);
    let open = desk.project()?;
    let all = Backups::listed(open.folder.root())?;
    let Some(name) = name else {
        if file.is_some() {
            return Err("file goes with backup".to_string());
        }
        let shown = all.iter().skip(skip).take(limit);
        return Ok(json!({
            "backups": shown.map(told).collect::<Vec<Value>>(),
            "total": all.len(),
        }));
    };
    let backup = named(all, &name)?;
    let files = backup.read_files()?;
    let mut answer = json!({ "backups": [told(&backup)] });
    match file {
        Some(wanted) => {
            let mut files = files.into_iter();
            let found = files.find(|(file, _)| file.as_str() == wanted);
            let (_, bytes) = found.ok_or_else(|| format!("{name} has no file {wanted:?}"))?;
            let text = String::from_utf8(bytes);
            answer["text"] = json!(text.map_err(|_| format!("{wanted} is not text"))?);
        }
        None => {
            let now = open.folder.as_they_are(&open.project);
            let now: BTreeMap<AssetPath, Vec<u8>> = now.into_iter().collect();
            let files = files.iter();
            let files = files.map(|(file, then)| compared(open, file, then, now.get(file)));
            answer["files"] = files.collect();
        }
    }
    Ok(answer)
}

fn compared(open: &OpenProject, file: &AssetPath, then: &[u8], now: Option<&Vec<u8>>) -> Value {
    let level = open.project.level(file);
    let old = Level::read(open.project.kinds(), then).ok();
    let old = old.filter(|_| {
        file.as_str()
            .ends_with(tickora_project::project::LEVEL_ENDING)
    });
    let is_same = match (&old, level) {
        (Some(old), Some(level)) => old == level,
        _ => now.is_some_and(|now| now.as_slice() == then),
    };
    let word = match now {
        None => "missing",
        Some(_) if is_same => "same",
        Some(_) => "different",
    };
    let mut told = json!({ "file": file.as_str(), "now": word });
    if let Some(old) = old {
        told["objects"] = json!(old.objects().len());
    }
    if let Some(level) = level {
        told["objects_now"] = json!(level.objects().len());
    }
    told
}

fn bring_back(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    only(args, &["backup", "question", "wait_seconds"])?;
    let name: String = required(args, "backup")?;
    projects::asked(desk, args, &Question::BringBack(name), OTHERWISE)
}
