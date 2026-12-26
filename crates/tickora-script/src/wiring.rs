use std::collections::{BTreeMap, BTreeSet};

use tickora_core::path::AssetPath;
use tickora_project::{
    Command, Edit, Field, Hundredths, Kind, Level, Line, Object, ObjectId, Project, RESERVED_WORDS,
    a, script_of,
};

use crate::Language;
use crate::check::scripts_of;
use crate::rows::{Row, Script, Whom};
use crate::uses::{self, Function, Thing, What};
use crate::words::{SETTING, WORDS};

const LONGEST_NAME: usize = 40;
const ROOM_FOR_A_NUMBER: usize = 5;
const FUNCTION: &str = "fn";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    Level,
    Object(ObjectId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Steps {
    Rows(Vec<Row>),
    Text { file: String, line: Option<usize> },
    Missing,
    Unreadable(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Happening {
    pub when: String,
    pub run: String,
    pub once: bool,
    pub place: Option<usize>,
    pub also_run_by: Vec<Owner>,
    pub steps: Steps,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Link {
    pub from: Owner,
    pub when: String,
    pub action: String,
    pub to: ObjectId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Add {
        when: String,
    },
    Remove {
        place: usize,
    },
    Once {
        place: usize,
        once: bool,
    },
    Run {
        place: usize,
        run: String,
    },
    Separate {
        place: usize,
    },
    Start {
        place: usize,
    },
    Steps {
        place: usize,
        rows: Vec<Row>,
    },
    Whole {
        when: String,
        once: bool,
        rows: Vec<Row>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    Nowhere,
    Several(usize),
}

pub struct Wiring<'a> {
    project: &'a Project,
    file: &'a AssetPath,
    level: &'a Level,
    script_file: AssetPath,
    script: Result<Script, String>,
    functions: Vec<Function>,
}

pub fn find<'a>(level: &'a Level, name: &str) -> Result<&'a Object, Lost> {
    let id = ObjectId::new(name).ok();
    if let Some(object) = id.and_then(|id| level.object(&id)) {
        return Ok(object);
    }
    let mut named = level.objects().filter(|object| object.name == name);
    match (named.next(), named.count()) {
        (Some(object), 0) => Ok(object),
        (Some(_), more) => Err(Lost::Several(more + 1)),
        (None, _) => Err(Lost::Nowhere),
    }
}

pub fn called(level: &Level, object: &Object) -> String {
    let is_found = find(level, &object.name).is_ok_and(|it| it.id() == object.id());
    if is_found && !object.name.is_empty() {
        object.name.clone()
    } else {
        object.id().to_string()
    }
}

fn open(script: &mut Result<Script, String>) -> Result<&mut Script, String> {
    script.as_mut().map_err(|reason| reason.clone())
}

fn plain(name: &str) -> String {
    let mut plain = String::new();
    for letter in name.chars() {
        if letter.is_ascii_alphanumeric() {
            plain.push(letter.to_ascii_lowercase());
        } else if !plain.is_empty() && !plain.ends_with('_') {
            plain.push('_');
        }
    }
    let plain = plain.trim_end_matches('_');
    plain
        .trim_start_matches(|letter: char| !letter.is_ascii_lowercase())
        .to_string()
}

impl Lost {
    pub fn tell(self, name: &str) -> String {
        match self {
            Lost::Nowhere => format!("Nothing in this level is called {name:?}. Choose another."),
            Lost::Several(count) => {
                format!("{count} objects are called {name:?}. Choose the one you mean.")
            }
        }
    }
}

impl<'a> Wiring<'a> {
    pub fn of(project: &'a Project, file: &'a AssetPath) -> Option<Wiring<'a>> {
        let level = project.level(file)?;
        let script_file = script_of(file)?;
        let text = project.script(&script_file).unwrap_or_default();
        let script = Script::read(script_file.as_str(), text).map_err(|mistake| {
            let line = mistake.line.map(|line| format!(" line {line}"));
            let line = line.unwrap_or_default();
            format!("{script_file}{line} cannot be read: {}", mistake.reason)
        });
        let language = Language::new(|_| {});
        let functions = scripts_of(project, file)
            .filter_map(|(file, text)| uses::functions(&language, file, text).ok())
            .flatten()
            .collect();
        Some(Wiring {
            project,
            file,
            level,
            script_file,
            script,
            functions,
        })
    }

    fn lines(&self) -> impl Iterator<Item = (Owner, &'a Line)> {
        let (level, kinds) = (self.level, self.project.kinds());
        let own = level.on().iter().map(|line| (Owner::Level, line));
        own.chain(level.objects().flat_map(move |object| {
            let owner = Owner::Object(object.id().clone());
            object.lines(kinds).map(move |line| (owner.clone(), line))
        }))
    }

    fn own_lines(&self, owner: &Owner) -> &'a [Line] {
        match owner {
            Owner::Level => self.level.on(),
            Owner::Object(id) => self.level.object(id).map_or(&[], Object::on),
        }
    }

    fn times_named(&self, function: &str) -> usize {
        let uses = self.functions.iter().flat_map(|function| &function.uses);
        uses.filter(|one| match &one.what {
            What::Named { function: name, .. } => name == function,
            What::Call { word, .. } => word == function,
            _ => false,
        })
        .count()
    }

    fn times_run(&self, function: &str) -> usize {
        self.lines()
            .filter(|(_, line)| line.run() == function)
            .count()
    }

    fn chain(&self, head: &str) -> Option<(Vec<Row>, Vec<String>)> {
        let script = self.script.as_ref().ok()?;
        let mut rows = script.rows(head)?;
        let mut names = vec![head.to_string()];
        while let Some(Row::After { seconds, run }) = rows.last().cloned() {
            let is_only_ours = self.times_named(&run) == 1 && self.times_run(&run) == 0;
            let next = script.rows(&run).filter(|_| is_only_ours);
            let Some(next) = next.filter(|_| !names.contains(&run)) else {
                break;
            };
            rows.pop();
            rows.push(Row::Wait(seconds));
            rows.extend(next);
            names.push(run);
        }
        Some((rows, names))
    }

    fn steps(&self, run: &str) -> Steps {
        if let Some((rows, _)) = self.chain(run) {
            return Steps::Rows(rows);
        }
        let known = self.functions.iter().find(|it| it.name == run);
        match (known, &self.script) {
            (Some(function), _) => Steps::Text {
                file: function.file.clone(),
                line: function.line,
            },
            (None, Err(reason)) => Steps::Unreadable(reason.clone()),
            (None, Ok(_)) => Steps::Missing,
        }
    }

    pub fn happenings(&self, owner: &Owner) -> Vec<Happening> {
        let kind = match owner {
            Owner::Level => None,
            Owner::Object(id) => self
                .level
                .object(id)
                .and_then(|object| self.project.kinds().get(object.kind())),
        };
        let of_the_kind = kind.map_or(&[][..], Kind::on);
        let is_of_the_kind = |line: &Line| {
            let same = |it: &Line| (it.when(), it.run()) == (line.when(), line.run());
            of_the_kind.iter().any(same)
        };
        let happening = |place: Option<usize>, line: &Line| {
            let same = self.lines().filter(|(_, it)| it.run() == line.run());
            let others: BTreeSet<Owner> = same
                .map(|(other, _)| other)
                .filter(|other| other != owner)
                .collect();
            Happening {
                when: line.when().to_string(),
                run: line.run().to_string(),
                once: line.once(),
                place,
                also_run_by: others.into_iter().collect(),
                steps: self.steps(line.run()),
            }
        };
        let of_the_kind = of_the_kind.iter().map(|line| happening(None, line));
        let own = self.own_lines(owner).iter().enumerate();
        let own = own.filter(|(_, line)| !is_of_the_kind(line));
        of_the_kind
            .chain(own.map(|(place, line)| happening(Some(place), line)))
            .collect()
    }

    pub fn to_choose(&self) -> Vec<&str> {
        let functions = self.functions.iter().filter(|it| it.is_for_events());
        let names: BTreeSet<&str> = functions.map(|it| it.name.as_str()).collect();
        names.into_iter().collect()
    }

    pub fn trouble(&self, owner: &Owner, row: &Row) -> Option<String> {
        let (whom, action) = match row {
            Row::Do { whom, action } => (whom, action),
            Row::After { run, .. } => {
                let is_there = self.functions.iter().any(|it| it.name == *run);
                return (!is_there).then(|| format!("There are no steps called {run:?}."));
            }
            Row::Say(_) | Row::Wait(_) => return None,
        };
        let object = match (whom, owner) {
            (Whom::Level, _) | (Whom::Me, Owner::Level) => None,
            (Whom::Me, Owner::Object(id)) => Some(self.level.object(id)?),
            (Whom::Object(name), _) => match find(self.level, name) {
                Ok(object) => Some(object),
                Err(lost) => return Some(lost.tell(name)),
            },
        };
        let kinds = self.project.kinds();
        let kind = object.map_or(Some(kinds.world()), |object| kinds.get(object.kind()))?;
        let can = kind.actions().iter().any(|it| it.name == *action);
        let who = object.map_or("The level".to_string(), |object| {
            let name = called(self.level, object);
            format!("{name:?} is {} and", a(object.kind()))
        });
        (!can).then(|| format!("{who} cannot {}. Choose another.", action.replace('_', " ")))
    }

    fn reached(&self, run: &str, seen: &mut BTreeSet<String>) -> Vec<(ObjectId, String)> {
        if !seen.insert(run.to_string()) {
            return Vec::new();
        }
        let mut reached = Vec::new();
        for function in self.functions.iter().filter(|it| it.name == run) {
            for one in &function.uses {
                match &one.what {
                    What::Member {
                        of: Thing::Object(name),
                        word,
                        given: Some(_),
                    } if word != SETTING => {
                        if let Ok(object) = find(self.level, name) {
                            reached.push((object.id().clone(), word.clone()));
                        }
                    }
                    What::Named { word, function } if word != "cancel" => {
                        reached.extend(self.reached(function, seen));
                    }
                    What::Call { word, .. } => reached.extend(self.reached(word, seen)),
                    _ => {}
                }
            }
        }
        reached
    }

    pub fn links(&self) -> BTreeSet<Link> {
        let mut known: BTreeMap<&str, Vec<(ObjectId, String)>> = BTreeMap::new();
        let mut links = BTreeSet::new();
        for (from, line) in self.lines() {
            let reached = known
                .entry(line.run())
                .or_insert_with(|| self.reached(line.run(), &mut BTreeSet::new()));
            for (to, action) in reached.iter() {
                links.insert(Link {
                    from: from.clone(),
                    when: line.when().to_string(),
                    action: action.clone(),
                    to: to.clone(),
                });
            }
        }
        links
    }

    fn is_free_for(&self, name: &str) -> bool {
        let in_script = |script: &Script| script.names().any(|it| it == name);
        !self.functions.iter().any(|it| it.name == name)
            && !self.script.as_ref().is_ok_and(in_script)
    }

    fn is_free(&self, name: &str) -> bool {
        self.is_free_for(name)
            && !self.lines().any(|(_, line)| line.run() == name)
            && !WORDS.iter().any(|(word, _)| *word == name)
            && !RESERVED_WORDS.contains(&name)
    }

    fn fresh(&self, name: &str, taken: &BTreeSet<String>) -> String {
        let mut end = name.len().min(LONGEST_NAME - ROOM_FOR_A_NUMBER);
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        let short = name[..end].trim_end_matches('_');
        std::iter::once(short.to_string())
            .chain((2..).map(|number| format!("{short}_{number}")))
            .find(|name| self.is_free(name) && !taken.contains(name))
            .expect("numbers do not end")
    }

    fn name_for(&self, owner: &Owner, when: &str) -> String {
        let whose = match owner {
            Owner::Level => "level".to_string(),
            Owner::Object(id) => {
                let object = self.level.object(id);
                let name = object.map(|it| plain(&it.name)).unwrap_or_default();
                let kind = object.map_or("object", Object::kind);
                if name.is_empty() { plain(kind) } else { name }
            }
        };
        let room = (LONGEST_NAME - ROOM_FOR_A_NUMBER).saturating_sub(when.len() + 1);
        let whose = &whose[..whose.len().min(room)];
        self.fresh(&format!("{whose}_{when}"), &BTreeSet::new())
    }

    fn put(&self, script: &mut Script, names: &[String], rows: &[Row]) -> Result<(), String> {
        let mut parts: Vec<(Vec<Row>, Option<Hundredths>)> = vec![(Vec::new(), None)];
        for row in rows {
            let last = parts.last_mut().expect("there is a part");
            match row {
                Row::Wait(seconds) => {
                    last.1 = Some(*seconds);
                    parts.push((Vec::new(), None));
                }
                row => last.0.push(row.clone()),
            }
        }
        let mut names = names.to_vec();
        while names.len() < parts.len() {
            let taken: BTreeSet<String> = names.iter().cloned().collect();
            names.push(self.fresh(&names[0], &taken));
        }
        for name in &names[parts.len()..] {
            script.remove(name).map_err(|it| it.to_string())?;
        }
        for (at, (mut rows, wait)) in parts.into_iter().enumerate() {
            if let Some(seconds) = wait {
                let run = names[at + 1].clone();
                rows.push(Row::After { seconds, run });
            }
            script.put(&names[at], &rows).map_err(|it| it.to_string())?;
        }
        Ok(())
    }

    fn owned_steps(&self, run: &str) -> Result<(Vec<Row>, Vec<String>), String> {
        self.chain(run)
            .ok_or_else(|| format!("The steps of {run:?} are written as text and changed there"))
    }

    pub fn commands(&self, owner: &Owner, change: Change) -> Result<Vec<Command>, String> {
        let mut script = match &self.script {
            Ok(script) => Script::read(self.script_file.as_str(), script.text())
                .map_err(|mistake| mistake.to_string()),
            Err(reason) => Err(reason.clone()),
        };
        let mut lines = self.own_lines(owner).to_vec();
        let line = |place: usize| {
            let line = self.own_lines(owner).get(place);
            line.cloned().ok_or("This event is no longer there")
        };
        match change {
            Change::Add { when } => {
                let name = self.name_for(owner, &when);
                open(&mut script)?
                    .put(&name, &[])
                    .map_err(|it| it.to_string())?;
                lines.push(Line::new(&when, &name, false)?);
            }
            Change::Remove { place } => {
                let run = line(place)?.run().to_string();
                lines.remove(place);
                let is_only_ours = self.times_run(&run) == 1 && self.times_named(&run) == 0;
                if let (true, Some((_, names))) = (is_only_ours, self.chain(&run)) {
                    for name in names {
                        let script = open(&mut script)?;
                        script.remove(&name).map_err(|it| it.to_string())?;
                    }
                }
            }
            Change::Whole { when, once, rows } => {
                if let Some(trouble) = rows.iter().find_map(|row| self.trouble(owner, row)) {
                    return Err(trouble);
                }
                let place = lines.iter().position(|line| line.when() == when);
                let (names, place) = match place {
                    Some(place) => {
                        let run = lines[place].run();
                        let names = match self.steps(run) {
                            Steps::Missing => vec![run.to_string()],
                            _ => self.owned_steps(run)?.1,
                        };
                        (names, place)
                    }
                    None => {
                        let name = self.name_for(owner, &when);
                        lines.push(Line::new(&when, &name, once)?);
                        (vec![name], lines.len() - 1)
                    }
                };
                lines[place] = lines[place].clone().with_once(once);
                self.put(open(&mut script)?, &names, &rows)?;
            }
            Change::Once { place, once } => lines[place] = line(place)?.with_once(once),
            Change::Run { place, run } => {
                let before = line(place)?;
                lines[place] = before.clone().with_run(&run)?;
                let old = before.run();
                let is_only_ours = self.times_run(old) == 1 && self.times_named(old) == 0;
                let is_empty = self.chain(old).is_some_and(|(rows, _)| rows.is_empty());
                if is_only_ours && is_empty && old != run {
                    open(&mut script)?
                        .remove(old)
                        .map_err(|it| it.to_string())?;
                }
            }
            Change::Separate { place } => {
                let before = line(place)?;
                let name = self.name_for(owner, before.when());
                let script = open(&mut script)?;
                match self.chain(before.run()) {
                    Some((rows, _)) => self.put(script, std::slice::from_ref(&name), &rows)?,
                    None => {
                        let text = script.function(before.run());
                        let text = text.ok_or("These steps belong to every level")?;
                        let (word, rest) = text.split_at(FUNCTION.len());
                        let text = format!("{word}{}", rest.replacen(before.run(), &name, 1));
                        script
                            .put_text(&name, &text)
                            .map_err(|mistake| mistake.to_string())?;
                    }
                }
                lines[place] = before.with_run(&name)?;
            }
            Change::Start { place } => {
                let run = line(place)?.run().to_string();
                if !self.is_free_for(&run) {
                    return Err(format!("{run:?} is there already"));
                }
                open(&mut script)?
                    .put(&run, &[])
                    .map_err(|it| it.to_string())?;
            }
            Change::Steps { place, rows } => {
                let (_, names) = self.owned_steps(line(place)?.run())?;
                self.put(open(&mut script)?, &names, &rows)?;
            }
        }
        let mut commands = Vec::new();
        if lines != self.own_lines(owner) {
            let edit = match owner {
                Owner::Level => Edit::On(lines),
                Owner::Object(id) => Edit::Change(id.clone(), Field::On(lines)),
            };
            commands.push(Command::new(self.file, edit));
        }
        if let Ok(script) = script {
            let before = self.project.script(&self.script_file).unwrap_or_default();
            if script.text() != before {
                let edit = Edit::Script(Some(script.into_text()));
                commands.push(Command::new(&self.script_file, edit));
            }
        }
        Ok(commands)
    }
}

fn may_lose_a_name(edit: &Edit) -> bool {
    matches!(
        edit,
        Edit::Create(_) | Edit::Delete(_) | Edit::Change(_, Field::Name(_))
    )
}

fn followed(project: &Project, file: &AssetPath, commands: &[Command]) -> Option<Command> {
    let script_file = script_of(file)?;
    if commands.iter().any(|command| command.file == script_file) {
        return None;
    }
    let mut script = Script::read(script_file.as_str(), project.script(&script_file)?).ok()?;
    let edits = commands.iter().filter(|command| command.file == *file);
    let edits = edits.map(|command| command.edit.clone()).collect();
    let before = project.level(file)?;
    let after = project.preview(file, edits).ok()?;
    let text = script.text().to_string();
    script
        .call_objects(|name| {
            let meant = find(before, name).ok()?.id();
            let still_found = find(&after, name).is_ok_and(|it| it.id() == meant);
            let object = after.object(meant).filter(|_| !still_found)?;
            Some(called(&after, object))
        })
        .ok()?;
    let is_changed = script.text() != text;
    is_changed.then(|| Command::new(&script_file, Edit::Script(Some(script.into_text()))))
}

pub fn keeping_names(project: &Project, mut commands: Vec<Command>) -> Vec<Command> {
    let files: BTreeSet<AssetPath> = commands
        .iter()
        .filter(|command| may_lose_a_name(&command.edit))
        .map(|command| command.file.clone())
        .collect();
    let more: Vec<Command> = files
        .iter()
        .filter_map(|file| followed(project, file, &commands))
        .collect();
    commands.extend(more);
    commands
}
