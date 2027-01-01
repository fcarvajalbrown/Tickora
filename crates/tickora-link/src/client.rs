use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use tickora_core::path::AssetPath;
use tickora_project::{Command, Json, Named};

use crate::VERSION;
use crate::debugging::Debugging;
use crate::file::LinkFile;
use crate::many::ManyDeletes;
use crate::playing::{PlayOrder, Playing};
use crate::questions::{Question, Reply};
use crate::serve::{MUST_ASK, Request};
use crate::wire::{LONGEST_LINE, Line, member, number, object, text};

const CONNECTS_WITHIN: Duration = Duration::from_millis(500);
const GREETS_WITHIN: Duration = Duration::from_secs(2);
pub const ANSWERS_WITHIN: Duration = Duration::from_secs(10);

pub struct Client {
    stream: TcpStream,
    line: Line,
}

pub enum Found {
    Nothing,
    Dead(String),
    Linked(Client),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    Refused(String),
    MustAsk(String),
    Busy(String),
    Lost(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub levels: Vec<(AssetPath, String)>,
    pub scripts: Vec<(AssetPath, String)>,
    pub texts: Vec<(AssetPath, String)>,
    pub lights: Vec<(AssetPath, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub revision: u64,
    pub content: Option<Content>,
    pub unsaved: Vec<AssetPath>,
    pub done: usize,
    pub undone: usize,
    pub many_deletes: Option<ManyDeletes>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub step: String,
    pub levels: Vec<String>,
    pub scripts: Vec<String>,
    pub texts: Vec<String>,
    pub state: State,
}

fn lost(reason: impl ToString) -> Failed {
    Failed::Lost(reason.to_string())
}

fn list(json: &Json, name: &str) -> Vec<String> {
    match member(json, name) {
        Some(Json::List(items)) => items
            .iter()
            .filter_map(|item| item.text().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn paths(json: &Json, name: &str) -> Vec<AssetPath> {
    let all = list(json, name);
    all.iter()
        .filter_map(|file| AssetPath::new(file).ok())
        .collect()
}

fn contents(json: &Json, name: &str) -> Option<Vec<(AssetPath, String)>> {
    let Json::Object(members) = member(json, name)? else {
        return None;
    };
    members
        .iter()
        .map(|(file, content)| Some((AssetPath::new(file).ok()?, content.text()?.to_string())))
        .collect()
}

fn state_of(json: &Json) -> Result<State, Failed> {
    let count = |name: &str| member(json, name).and_then(number);
    let revision = count("revision").ok_or_else(|| lost("the editor's answer has no revision"))?;
    let content = match (contents(json, "levels"), contents(json, "scripts")) {
        (Some(levels), Some(scripts)) => Some(Content {
            levels,
            scripts,
            texts: contents(json, "texts").unwrap_or_default(),
            lights: contents(json, "lights").unwrap_or_default(),
        }),
        _ => None,
    };
    Ok(State {
        revision,
        content,
        unsaved: paths(json, "unsaved"),
        done: count("done").unwrap_or(0) as usize,
        undone: count("undone").unwrap_or(0) as usize,
        many_deletes: member(json, "many_deletes").and_then(ManyDeletes::read),
    })
}

fn taken_from(answer: &Json) -> Result<Taken, Failed> {
    let step = member(answer, "step").and_then(Json::text);
    Ok(Taken {
        step: step.unwrap_or_default().to_string(),
        levels: list(answer, "levels"),
        scripts: list(answer, "scripts"),
        texts: list(answer, "texts"),
        state: state_of(answer)?,
    })
}

impl Client {
    pub fn find(root: &Path) -> Found {
        match LinkFile::read(root) {
            Ok(None) => Found::Nothing,
            Err(reason) => Found::Dead(reason),
            Ok(Some(file)) => match Client::connect(&file) {
                Ok(client) => Found::Linked(client),
                Err(reason) => Found::Dead(reason),
            },
        }
    }

    pub fn is_alive(root: &Path) -> bool {
        matches!(Client::find(root), Found::Linked(_))
    }

    pub fn connect(file: &LinkFile) -> Result<Client, String> {
        let home = SocketAddr::from((Ipv4Addr::LOCALHOST, file.port));
        let failed = |error: std::io::Error| format!("the editor does not answer: {error}");
        let stream = TcpStream::connect_timeout(&home, CONNECTS_WITHIN).map_err(failed)?;
        stream.set_nodelay(true).map_err(failed)?;
        let mut line = Line::on(&stream).map_err(failed)?;
        line.stream()
            .set_write_timeout(Some(ANSWERS_WITHIN))
            .map_err(failed)?;
        let hello = object(vec![
            ("tickora_link", Json::Number(VERSION.to_string())),
            ("secret", text(&file.secret)),
        ]);
        line.write(&hello).map_err(failed)?;
        let greeting = line.read_first(GREETS_WITHIN);
        let greeting =
            greeting.map_err(|reason| format!("the editor does not answer: {reason}"))?;
        let greeting = greeting.ok_or("the editor closed the link")?;
        if member(&greeting, "ok") != Some(&Json::Flag(true)) {
            let why = member(&greeting, "why").and_then(Json::text);
            return Err(why.unwrap_or("the editor refused the link").to_string());
        }
        line.stream()
            .set_read_timeout(Some(ANSWERS_WITHIN))
            .map_err(failed)?;
        Ok(Client { stream, line })
    }

    fn ask(&mut self, request: &Request) -> Result<Json, Failed> {
        self.line.write(&request.to_json()).map_err(lost)?;
        let answer = self.line.read(LONGEST_LINE).map_err(lost)?;
        let answer = answer.ok_or_else(|| lost("the editor closed the link"))?;
        if member(&answer, "ok") == Some(&Json::Flag(true)) {
            Ok(answer)
        } else {
            let why = member(&answer, "why").and_then(Json::text);
            let why = why.unwrap_or("refused").to_string();
            if member(&answer, "busy") == Some(&Json::Flag(true)) {
                Err(Failed::Busy(why))
            } else if member(&answer, MUST_ASK) == Some(&Json::Flag(true)) {
                Err(Failed::MustAsk(why))
            } else {
                Err(Failed::Refused(why))
            }
        }
    }

    pub fn state(&mut self, have: Option<u64>) -> Result<State, Failed> {
        state_of(&self.ask(&Request::State { have })?)
    }

    pub fn run(&mut self, name: &str, commands: &[Command]) -> Result<(bool, State), Failed> {
        let answer = self.ask(&Request::Run {
            name: name.to_string(),
            commands: Command::list_to_json(commands),
        })?;
        let made = member(&answer, "step").is_some_and(|step| step.text().is_some());
        Ok((made, state_of(&answer)?))
    }

    fn take(&mut self, request: &Request) -> Result<Taken, Failed> {
        taken_from(&self.ask(request)?)
    }

    pub fn rename(
        &mut self,
        what: Named,
        from: &str,
        to: &str,
    ) -> Result<(Taken, Vec<String>), Failed> {
        let answer = self.ask(&Request::Rename {
            what,
            from: from.to_string(),
            to: to.to_string(),
        })?;
        Ok((taken_from(&answer)?, list(&answer, "by_hand")))
    }

    pub fn undo(&mut self) -> Result<Taken, Failed> {
        self.take(&Request::Undo)
    }

    pub fn redo(&mut self) -> Result<Taken, Failed> {
        self.take(&Request::Redo)
    }

    pub fn save(&mut self) -> Result<(Vec<String>, State), Failed> {
        let answer = self.ask(&Request::Save)?;
        Ok((list(&answer, "written"), state_of(&answer)?))
    }

    pub fn ask_the_person(
        &mut self,
        about: &Question,
        again: Option<u64>,
    ) -> Result<Reply, Failed> {
        let answer = self.ask(&Request::Ask {
            about: about.clone(),
            again,
        })?;
        Reply::read(&answer).ok_or_else(|| lost("the editor's answer has no answer"))
    }

    pub fn play(&mut self, order: PlayOrder) -> Result<Playing, Failed> {
        Ok(Playing::read(&self.ask(&Request::Play(order))?))
    }

    pub fn debug(&mut self, asked: &Debugging) -> Result<Json, Failed> {
        self.ask(&Request::Debug(asked.clone()))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}
