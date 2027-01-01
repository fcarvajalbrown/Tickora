use tickora_core::path::AssetPath;
use tickora_project::{
    Author, Command, Edit, Json, Named, ObjectId, Project, SCRIPT_ENDING, Step,
    check_takes_no_file_away, is_graph, is_text_file, light_text,
};

use crate::debugging::Debugging;
use crate::many::{Guard, Rule, Stopped, deletes};
use crate::playing::PlayOrder;
use crate::questions::Question;
use crate::wire::{count, member, number, object, refused, text};

pub(crate) const MUST_ASK: &str = "must_ask";
const BY_ASKING: &str = "tickora_delete_object asks the person in the editor";
const BY_THE_PERSON: &str = "Only the person can, in the editor";
const NOT_YOURS: &str = "a person made it, so only a person may";

pub trait Shared {
    fn project(&self) -> &Project;
    fn revision(&self) -> u64;
    fn unsaved(&self) -> Vec<AssetPath>;
    fn run(&mut self, by: Author, name: &str, commands: Vec<Command>) -> Result<bool, String>;
    fn undo(&mut self) -> bool;
    fn redo(&mut self) -> bool;
    fn save(&mut self) -> Result<Vec<AssetPath>, String>;

    fn rename(&mut self, _what: Named, _from: &str, _to: &str) -> Result<Vec<String>, String> {
        Err("nothing can be renamed here".to_string())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    State {
        have: Option<u64>,
    },
    Run {
        name: String,
        commands: Json,
    },
    Rename {
        what: Named,
        from: String,
        to: String,
    },
    Undo,
    Redo,
    Save,
    Ask {
        about: Question,
        again: Option<u64>,
    },
    Play(PlayOrder),
    Debug(Debugging),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Ran,
    Undid,
    Redid,
    Saved,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub what: What,
    pub name: String,
    pub touched: Vec<(AssetPath, Option<ObjectId>)>,
}

impl Request {
    pub fn to_json(&self) -> Json {
        match self {
            Request::State { have } => {
                let have = have.map_or(Json::Null, |have| Json::Number(have.to_string()));
                object(vec![("ask", text("state")), ("have", have)])
            }
            Request::Run { name, commands } => object(vec![
                ("ask", text("run")),
                ("name", text(name)),
                ("commands", commands.clone()),
            ]),
            Request::Rename { what, from, to } => object(vec![
                ("ask", text("rename")),
                ("what", text(what.word())),
                ("from", text(from)),
                ("to", text(to)),
            ]),
            Request::Undo => object(vec![("ask", text("undo"))]),
            Request::Redo => object(vec![("ask", text("redo"))]),
            Request::Save => object(vec![("ask", text("save"))]),
            Request::Ask { about, again } => {
                let again = again.map_or(Json::Null, |again| Json::Number(again.to_string()));
                object(vec![
                    ("ask", text("person")),
                    ("about", about.to_json()),
                    ("again", again),
                ])
            }
            Request::Play(order) => {
                object(vec![("ask", text("play")), ("order", text(order.name()))])
            }
            Request::Debug(asked) => asked.to_json(),
        }
    }

    pub fn read(json: &Json) -> Result<Request, String> {
        let ask = member(json, "ask").and_then(Json::text);
        match ask.ok_or("a request has no \"ask\"")? {
            "state" => Ok(Request::State {
                have: member(json, "have").and_then(number),
            }),
            "run" => {
                let name = member(json, "name").and_then(Json::text);
                let commands = member(json, "commands");
                match (name, commands) {
                    (Some(name), Some(commands)) => Ok(Request::Run {
                        name: name.to_string(),
                        commands: commands.clone(),
                    }),
                    _ => Err("\"run\" needs a name and commands".to_string()),
                }
            }
            "rename" => {
                let said = |name: &str| member(json, name).and_then(Json::text);
                let what = said("what").and_then(Named::by_word);
                match (what, said("from"), said("to")) {
                    (Some(what), Some(from), Some(to)) => Ok(Request::Rename {
                        what,
                        from: from.to_string(),
                        to: to.to_string(),
                    }),
                    _ => Err("\"rename\" needs what, item or meter, and from and to".to_string()),
                }
            }
            "undo" => Ok(Request::Undo),
            "redo" => Ok(Request::Redo),
            "save" => Ok(Request::Save),
            "person" => Ok(Request::Ask {
                about: Question::read(member(json, "about").unwrap_or(&Json::Null))?,
                again: member(json, "again").and_then(number),
            }),
            "play" => {
                let order = member(json, "order").and_then(Json::text);
                let order = order.and_then(PlayOrder::named);
                Ok(Request::Play(
                    order.ok_or("\"play\" needs an order: start, stop or look")?,
                ))
            }
            "debug" => Ok(Request::Debug(Debugging::read(json)?)),
            other => Err(format!("{other:?} is not something a link can ask")),
        }
    }
}

fn files(files: impl IntoIterator<Item = AssetPath>) -> Json {
    Json::List(files.into_iter().map(|file| text(file.as_str())).collect())
}

fn texts<'a>(texts: impl Iterator<Item = (&'a AssetPath, String)>) -> Json {
    let mut members: Vec<(String, Json)> = texts
        .map(|(file, content)| (file.as_str().to_string(), Json::Text(content)))
        .collect();
    members.sort_by(|a, b| a.0.cmp(&b.0));
    Json::Object(members)
}

fn ok(mut members: Vec<(&str, Json)>, shared: &impl Shared) -> Json {
    let project = shared.project();
    members.push(("ok", Json::Flag(true)));
    members.push(("revision", Json::Number(shared.revision().to_string())));
    members.push(("unsaved", files(shared.unsaved())));
    members.push(("done", count(project.done().len())));
    members.push(("undone", count(project.undone().len())));
    object(members)
}

fn stopped(stopped: Stopped) -> Json {
    let must_ask = stopped.many.rule == Rule::Ask;
    let what_to_do = if must_ask { BY_ASKING } else { BY_THE_PERSON };
    object(vec![
        ("ok", Json::Flag(false)),
        ("why", text(&stopped.why(what_to_do))),
        (MUST_ASK, Json::Flag(must_ask)),
    ])
}

fn state(shared: &impl Shared, guard: &Guard, have: Option<u64>) -> Json {
    let many = ("many_deletes", guard.many.to_json());
    if have == Some(shared.revision()) {
        return ok(vec![("same", Json::Flag(true)), many], shared);
    }
    let project = shared.project();
    let levels = project.levels().map(|(file, level)| (file, level.write()));
    let scripts = project
        .functions()
        .map(|(file, script)| (file, script.to_string()));
    let whole = project.texts().map(|(file, text)| (file, text.to_string()));
    let lights = project.lights();
    let lights = lights.map(|(file, bytes)| (file, light_text(bytes)));
    ok(
        vec![
            ("levels", texts(levels)),
            ("scripts", texts(scripts)),
            ("texts", texts(whole)),
            ("lights", texts(lights)),
            many,
        ],
        shared,
    )
}

fn touched(step: &Step, undone: bool) -> Vec<(AssetPath, Option<ObjectId>)> {
    let mut touched = Vec::new();
    for change in step.changes() {
        let command = if undone {
            change.undone()
        } else {
            change.done()
        };
        let id = match &command.edit {
            Edit::Create(object) => Some(object.id().clone()),
            Edit::Change(id, _) => Some(id.clone()),
            _ => None,
        };
        let entry = (command.file.clone(), id);
        if !touched.contains(&entry) {
            touched.push(entry);
        }
    }
    touched
}

fn step_json(step: &Step) -> Vec<(&'static str, Json)> {
    let all = step
        .changes()
        .iter()
        .map(|change| change.done().file.clone());
    let mut all: Vec<AssetPath> = all.collect();
    all.dedup();
    let (whole, all): (Vec<AssetPath>, Vec<AssetPath>) = all.into_iter().partition(is_text_file);
    let (scripts, levels): (Vec<AssetPath>, Vec<AssetPath>) = all
        .into_iter()
        .partition(|file| file.as_str().ends_with(SCRIPT_ENDING) || is_graph(file.as_str()));
    vec![
        ("step", text(step.name())),
        ("levels", files(levels)),
        ("scripts", files(scripts)),
        ("texts", files(whole)),
    ]
}

fn may_take(step: Option<&Step>, what: &str) -> Result<(), String> {
    match step {
        None => Err(format!("there is nothing to {what}")),
        Some(step) if step.by() == Author::Agent => Ok(()),
        Some(step) => Err(format!(
            "the step to {what} is {:?}; {NOT_YOURS} {what} it",
            step.name()
        )),
    }
}

fn may_redo(project: &Project) -> Result<(), String> {
    let step = project.undone().next();
    may_take(step, "redo")?;
    let changes = step.into_iter().flat_map(Step::changes);
    let commands: Vec<Command> = changes.map(|change| change.done().clone()).collect();
    check_takes_no_file_away(project, &commands)
}

fn run(
    shared: &mut impl Shared,
    guard: &mut Guard,
    name: &str,
    commands: &Json,
) -> (Json, Option<Made>) {
    let commands = match Command::read_list(shared.project(), commands) {
        Ok(commands) => commands,
        Err(reason) => return (refused(&reason), None),
    };
    if let Err(reason) = check_takes_no_file_away(shared.project(), &commands) {
        return (refused(&reason), None);
    }
    if let Err(reason) = guard.check_not_held_back(&commands) {
        return (refused(&reason), None);
    }
    let deleted = deletes(&commands);
    if let Err(why) = guard.check(deleted) {
        return (stopped(why), None);
    }
    match shared.run(Author::Agent, name, commands) {
        Err(reason) => (refused(&reason), None),
        Ok(false) => (ok(vec![("step", Json::Null)], shared), None),
        Ok(true) => {
            guard.count(deleted);
            let step = shared.project().done().next_back();
            let made = step.map(|step| Made {
                what: What::Ran,
                name: step.name().to_string(),
                touched: touched(step, false),
            });
            (ok(vec![("step", text(name))], shared), made)
        }
    }
}

fn rename(
    shared: &mut impl Shared,
    guard: &Guard,
    what: Named,
    [from, to]: [&str; 2],
) -> (Json, Option<Made>) {
    let may = what.file(from).and_then(|old| guard.check_may_go(&old));
    let renamed = may.and_then(|()| shared.rename(what, from, to));
    let by_hand = match renamed {
        Ok(by_hand) => by_hand,
        Err(reason) => return (refused(&reason), None),
    };
    let Some(step) = shared.project().done().next_back() else {
        return (refused("nothing was renamed"), None);
    };
    let made = Made {
        what: What::Ran,
        name: step.name().to_string(),
        touched: touched(step, false),
    };
    let mut told = step_json(step);
    let by_hand = by_hand.iter().map(|file| text(file));
    told.push(("by_hand", Json::List(by_hand.collect())));
    (ok(told, shared), Some(made))
}

fn take(shared: &mut impl Shared, guard: &mut Guard, back: bool) -> (Json, Option<Made>) {
    let what = if back { "undo" } else { "redo" };
    let project = shared.project();
    let may = if back {
        may_take(project.done().next_back(), what)
    } else {
        may_redo(project)
    };
    if let Err(reason) = may {
        return (refused(&reason), None);
    }
    let next = if back {
        shared.project().done().next_back()
    } else {
        shared.project().undone().next()
    };
    let changes = next.into_iter().flat_map(Step::changes);
    let commands = changes.map(|it| if back { it.undone() } else { it.done() });
    if let Err(reason) = guard.check_not_held_back(commands) {
        return (refused(&reason), None);
    }
    let next = next.filter(|_| !back);
    let again = next.into_iter().flat_map(Step::changes);
    let deleted = deletes(again.map(|change| change.done()));
    if let Err(why) = guard.check(deleted) {
        return (stopped(why), None);
    }
    let taken = if back { shared.undo() } else { shared.redo() };
    guard.count(deleted);
    let project = shared.project();
    let step = if back {
        project.undone().next()
    } else {
        project.done().next_back()
    };
    match step.filter(|_| taken) {
        None => (refused(&format!("there is nothing to {what}")), None),
        Some(step) => {
            let made = Made {
                what: if back { What::Undid } else { What::Redid },
                name: step.name().to_string(),
                touched: touched(step, back),
            };
            (ok(step_json(step), shared), Some(made))
        }
    }
}

const NO_PERSON: &str = "nobody can be asked here";
const NO_GAME: &str = "no game can be played here";

pub fn answer(
    shared: &mut impl Shared,
    guard: &mut Guard,
    request: &Request,
) -> (Json, Option<Made>) {
    match request {
        Request::State { have } => (state(shared, guard, *have), None),
        Request::Run { name, commands } => run(shared, guard, name, commands),
        Request::Rename { what, from, to } => rename(shared, guard, *what, [from, to]),
        Request::Undo => take(shared, guard, true),
        Request::Redo => take(shared, guard, false),
        Request::Ask { .. } => (refused(NO_PERSON), None),
        Request::Play(_) | Request::Debug(_) => (refused(NO_GAME), None),
        Request::Save => match shared.save() {
            Ok(written) => {
                let made = Made {
                    what: What::Saved,
                    name: String::new(),
                    touched: written.iter().map(|file| (file.clone(), None)).collect(),
                };
                (ok(vec![("written", files(written))], shared), Some(made))
            }
            Err(reason) => (refused(&reason), None),
        },
    }
}
