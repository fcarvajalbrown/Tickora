use std::collections::BTreeMap;
use std::fmt;

use crate::id::ObjectId;
use crate::json::Json;
use crate::number::Hundredths;

pub const GRAPH_FOLDER: &str = "graphs/";
pub const GRAPH_ENDING: &str = ".graph.json";
pub const GRAPH_FORMAT: &str = "tickora-graph 0";
pub const START: &str = "start";
pub const EXITS: [&str; 2] = ["yes", "no"];
pub const MOST_BOXES: usize = 500;
pub const MOST_FUNCTIONS: usize = 500;
pub const LONGEST_SAID: usize = 4_000;
pub const LONGEST_NAME: usize = 200;
pub const MOST_INPUTS: usize = 6;
pub const FARTHEST_PLACE: i64 = 100_000;

const OF_ME: &str = "me";
const OF_ALL: &str = "all";
const WITH: &str = "with";
const UNTIL: &str = "until";
const DONE: &str = "done";
const PER_WHOLE: i64 = 100;
const MOST_WHOLE_DIGITS: usize = 9;
const KINDS_OF_BOX: [&str; 10] = [
    "do", "ask", "check", "set", "wait", "say", "run", "cancel", "give", "compare",
];
const SORTS: [(&str, Sort, &str); 4] = [
    ("yes_or_no", Sort::YesOrNo, "yes or no"),
    ("number", Sort::Number, "a number"),
    ("text", Sort::Text, "a text"),
    ("object", Sort::Object, "an object"),
];
const WAYS_TO_COMPARE: [(&str, Is); 6] = [
    ("equal", Is::Equal),
    ("not_equal", Is::NotEqual),
    ("less", Is::Less),
    ("at_most", Is::AtMost),
    ("more", Is::More),
    ("at_least", Is::AtLeast),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    Whole(i64),
    Hundredths(Hundredths),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Given {
    Flag(bool),
    Number(Number),
    Text(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    YesOrNo,
    Number,
    Text,
    Object,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub name: String,
    pub sort: Sort,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub function: String,
    pub with: BTreeMap<String, Given>,
    pub until_done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Equal,
    NotEqual,
    Less,
    AtMost,
    More,
    AtLeast,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Do {
        object: String,
        action: String,
    },
    Ask {
        object: String,
        reading: String,
        compared: Option<(Is, Given)>,
    },
    Check {
        name: String,
        is: Is,
        to: Given,
        missing: Given,
    },
    Set {
        name: String,
        to: Given,
    },
    Add {
        name: String,
        add: Number,
    },
    Wait(Number),
    Say(String),
    Run(Run),
    Cancel(String),
    CancelAll(String),
    Give(Given),
    Compare {
        value: Given,
        is: Is,
        to: Given,
    },
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphBox {
    pub step: Step,
    others: Vec<(String, Json)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Function {
    pub takes: Vec<Input>,
    pub gives: Option<Sort>,
    pub boxes: BTreeMap<String, GraphBox>,
    pub wires: BTreeMap<String, String>,
    pub values: BTreeMap<String, String>,
    others: Vec<(String, Json)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GraphFile {
    pub functions: BTreeMap<String, Function>,
    pub places: BTreeMap<String, BTreeMap<String, [i64; 2]>>,
    others: Vec<(String, Json)>,
}

impl Number {
    pub fn read(text: &str) -> Option<Number> {
        let (sign, digits) = match text.strip_prefix('-') {
            Some(rest) => (-1, rest),
            None => (1, text),
        };
        let (whole, part) = match digits.split_once('.') {
            Some((whole, part)) => (whole, Some(part)),
            None => (digits, None),
        };
        let are_digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        if !are_digits(whole) || whole.len() > MOST_WHOLE_DIGITS {
            return None;
        }
        let whole: i64 = whole.parse().ok()?;
        let Some(part) = part else {
            Hundredths::new(whole * PER_WHOLE)?;
            return Some(Number::Whole(sign * whole));
        };
        if !are_digits(part) || part.len() > 2 {
            return None;
        }
        let mut rest: i64 = part.parse().ok()?;
        if part.len() == 1 {
            rest *= 10;
        }
        Hundredths::new(sign * (whole * PER_WHOLE + rest)).map(Number::Hundredths)
    }

    pub fn hundredths(self) -> Hundredths {
        match self {
            Number::Whole(whole) => Hundredths::new(whole * PER_WHOLE).unwrap_or_default(),
            Number::Hundredths(count) => count,
        }
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Number::Whole(whole) => write!(f, "{whole}"),
            Number::Hundredths(count) if count.count() % PER_WHOLE == 0 => write!(f, "{count}.0"),
            Number::Hundredths(count) => write!(f, "{count}"),
        }
    }
}

impl Is {
    pub fn name(self) -> &'static str {
        let known = WAYS_TO_COMPARE.iter().find(|(_, is)| *is == self);
        known.map_or("", |(name, _)| name)
    }

    pub fn named(name: &str) -> Option<Is> {
        let known = WAYS_TO_COMPARE.iter().find(|(known, _)| *known == name);
        known.map(|(_, is)| *is)
    }

    pub fn is_an_order(self) -> bool {
        !matches!(self, Is::Equal | Is::NotEqual)
    }
}

impl Sort {
    pub const ALL: [Sort; 4] = [Sort::Object, Sort::Number, Sort::YesOrNo, Sort::Text];

    fn row(self) -> (&'static str, Sort, &'static str) {
        let known = SORTS.into_iter().find(|(_, sort, _)| *sort == self);
        known.unwrap_or(SORTS[0])
    }

    pub fn name(self) -> &'static str {
        self.row().0
    }

    pub fn what(self) -> &'static str {
        self.row().2
    }

    pub fn named(name: &str) -> Option<Sort> {
        let known = SORTS.iter().find(|(known, ..)| *known == name);
        known.map(|(_, sort, _)| *sort)
    }

    pub fn first_value(self) -> Given {
        match self {
            Sort::YesOrNo => Given::Flag(false),
            Sort::Number => Given::Number(Number::Whole(0)),
            Sort::Text => Given::Text(String::new()),
            Sort::Object => Given::Text(OF_ME.to_string()),
        }
    }

    fn read(json: Json) -> Result<Sort, String> {
        let name = json.text().unwrap_or_default();
        Sort::named(name).ok_or_else(|| {
            let known: Vec<&str> = SORTS.iter().map(|(name, ..)| *name).collect();
            format!("a kind of value is one of {}", known.join(", "))
        })
    }
}

impl From<String> for Run {
    fn from(function: String) -> Run {
        Run {
            function,
            with: BTreeMap::new(),
            until_done: false,
        }
    }
}

impl Given {
    pub fn what(&self) -> &'static str {
        match self {
            Given::Flag(_) => "yes or no",
            Given::Number(_) => "a number",
            Given::Text(_) => "a text",
        }
    }

    fn read(json: Json) -> Result<Given, String> {
        match json {
            Json::Flag(flag) => Ok(Given::Flag(flag)),
            Json::Number(text) => number(&text).map(Given::Number),
            Json::Text(text) => short(text).map(Given::Text),
            other => Err(format!(
                "a value is true, false, a number or a text, found {}",
                other.what()
            )),
        }
    }

    fn to_json(&self) -> Json {
        match self {
            Given::Flag(flag) => Json::Flag(*flag),
            Given::Number(number) => Json::Number(number.to_string()),
            Given::Text(text) => Json::Text(text.clone()),
        }
    }
}

impl Step {
    pub fn has_two_exits(&self) -> bool {
        matches!(
            self,
            Step::Ask { .. } | Step::Check { .. } | Step::Compare { .. }
        )
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Step::Do { .. } => "do",
            Step::Ask { .. } => "ask",
            Step::Check { .. } => "check",
            Step::Set { .. } | Step::Add { .. } => "set",
            Step::Wait(_) => "wait",
            Step::Say(_) => "say",
            Step::Run(_) => "run",
            Step::Cancel(_) | Step::CancelAll(_) => "cancel",
            Step::Give(_) => "give",
            Step::Compare { .. } => "compare",
            Step::Unknown => "unknown",
        }
    }

    pub fn entries(&self) -> Vec<&str> {
        match self {
            Step::Do { .. } | Step::Ask { compared: None, .. } => vec!["object"],
            Step::Ask { .. } => vec!["object", "to"],
            Step::Check { .. } => vec!["to", "missing"],
            Step::Set { .. } => vec!["to"],
            Step::Add { .. } => vec!["add"],
            Step::Wait(_) => vec!["wait"],
            Step::Say(_) => vec!["say"],
            Step::Run(run) => run.with.keys().map(String::as_str).collect(),
            Step::Give(_) => vec!["give"],
            Step::Compare { .. } => vec!["compare", "to"],
            Step::Cancel(_) | Step::CancelAll(_) | Step::Unknown => Vec::new(),
        }
    }

    fn members(&self) -> Vec<(String, Json)> {
        let text = |text: &str| Json::Text(text.to_string());
        let members = match self {
            Step::Do { object, action } => vec![("do", text(action)), ("object", text(object))],
            Step::Ask {
                object,
                reading,
                compared,
            } => {
                let mut members = vec![("ask", text(reading)), ("object", text(object))];
                if let Some((is, to)) = compared {
                    members.push(("is", text(is.name())));
                    members.push(("to", to.to_json()));
                }
                members
            }
            Step::Check {
                name,
                is,
                to,
                missing,
            } => vec![
                ("check", text(name)),
                ("is", text(is.name())),
                ("to", to.to_json()),
                ("missing", missing.to_json()),
            ],
            Step::Set { name, to } => vec![("set", text(name)), ("to", to.to_json())],
            Step::Add { name, add } => {
                vec![("set", text(name)), ("add", Json::Number(add.to_string()))]
            }
            Step::Wait(seconds) => vec![("wait", Json::Number(seconds.to_string()))],
            Step::Say(said) => vec![("say", text(said))],
            Step::Run(run) => {
                let mut members = vec![("run", text(&run.function))];
                if !run.with.is_empty() {
                    let with = run.with.iter();
                    let with = with.map(|(name, given)| (name.clone(), given.to_json()));
                    members.push((WITH, Json::Object(with.collect())));
                }
                if run.until_done {
                    members.push((UNTIL, text(DONE)));
                }
                members
            }
            Step::Cancel(function) => vec![("cancel", text(function))],
            Step::CancelAll(function) => {
                vec![("cancel", text(function)), ("of", text(OF_ALL))]
            }
            Step::Give(given) => vec![("give", given.to_json())],
            Step::Compare { value, is, to } => vec![
                ("compare", value.to_json()),
                ("is", text(is.name())),
                ("to", to.to_json()),
            ],
            Step::Unknown => Vec::new(),
        };
        let members = members.into_iter();
        members
            .map(|(name, json)| (name.to_string(), json))
            .collect()
    }
}

impl From<Step> for GraphBox {
    fn from(step: Step) -> GraphBox {
        GraphBox {
            step,
            others: Vec::new(),
        }
    }
}

impl Function {
    pub fn next(&self, from: &str, exit: Option<&str>) -> Option<&str> {
        let wire = match exit {
            Some(exit) => self.wires.get(&format!("{from}.{exit}")),
            None => self.wires.get(from),
        };
        wire.map(String::as_str)
    }

    pub fn fed(&self, id: &str, entry: &str) -> Option<&str> {
        let to = format!("{id}.{entry}");
        self.values.get(&to).map(String::as_str)
    }

    pub fn input(&self, source: &str) -> Option<&Input> {
        let name = name_of_an_input(source)?;
        self.takes.iter().find(|input| input.name == name)
    }
}

pub fn of_an_input(name: &str) -> String {
    format!("{START}.{name}")
}

pub fn name_of_an_input(source: &str) -> Option<&str> {
    source.strip_prefix(START)?.strip_prefix('.')
}

fn number(text: &str) -> Result<Number, String> {
    Number::read(text).ok_or_else(|| {
        format!("{text} is no number for a graph: at most two decimals, and up to 10,000,000")
    })
}

fn short(text: String) -> Result<String, String> {
    if text.chars().count() > LONGEST_NAME {
        return Err(format!(
            "a name or a kept text has up to {LONGEST_NAME} letters"
        ));
    }
    Ok(text)
}

fn object(mut members: Vec<(String, Json)>) -> Json {
    members.sort_by(|a, b| a.0.cmp(&b.0));
    Json::Object(members)
}

fn members(json: Json, what: &str) -> Result<Vec<(String, Json)>, String> {
    match json {
        Json::Object(members) => Ok(members),
        other => Err(format!("{what} is {}, not an object", other.what())),
    }
}

fn take(members: &mut Vec<(String, Json)>, name: &str) -> Option<Json> {
    let at = members.iter().position(|(known, _)| known == name)?;
    Some(members.remove(at).1)
}

fn need(members: &mut Vec<(String, Json)>, name: &str) -> Result<Json, String> {
    take(members, name).ok_or_else(|| format!("{name:?} is missing"))
}

fn text(members: &mut Vec<(String, Json)>, name: &str) -> Result<String, String> {
    match need(members, name)? {
        Json::Text(text) if !text.is_empty() => Ok(text),
        Json::Text(_) => Err(format!("{name:?} is empty")),
        other => Err(format!("{name:?} is {}, not a text", other.what())),
    }
}

fn way_to_compare(members: &mut Vec<(String, Json)>) -> Result<Is, String> {
    let name = text(members, "is")?;
    Is::named(&name).ok_or_else(|| {
        let known: Vec<&str> = WAYS_TO_COMPARE.iter().map(|(name, _)| *name).collect();
        format!("\"is\" is one of {}, not {name:?}", known.join(", "))
    })
}

pub fn is_a_name_of_a_function(name: &str) -> bool {
    let starts_well = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let known = |c: char| c.is_ascii_alphanumeric() || c == '_';
    starts_well && name.len() <= LONGEST_NAME && name.chars().all(known)
}

fn read_step(kind: &str, members: &mut Vec<(String, Json)>) -> Result<Step, String> {
    Ok(match kind {
        "do" => Step::Do {
            action: text(members, "do")?,
            object: text(members, "object")?,
        },
        "ask" => {
            let reading = text(members, "ask")?;
            let object = text(members, "object")?;
            let has = |name: &str| members.iter().any(|(known, _)| known == name);
            let compared = match (has("is"), has("to")) {
                (false, false) => None,
                (true, true) => {
                    let is = way_to_compare(members)?;
                    Some((is, Given::read(need(members, "to")?)?))
                }
                _ => return Err("\"is\" and \"to\" go together".to_string()),
            };
            Step::Ask {
                object,
                reading,
                compared,
            }
        }
        "check" => Step::Check {
            name: short(text(members, "check")?)?,
            is: way_to_compare(members)?,
            to: Given::read(need(members, "to")?)?,
            missing: Given::read(need(members, "missing")?)?,
        },
        "set" => {
            let name = short(text(members, "set")?)?;
            match (take(members, "to"), take(members, "add")) {
                (Some(to), None) => Step::Set {
                    name,
                    to: Given::read(to)?,
                },
                (None, Some(Json::Number(add))) => Step::Add {
                    name,
                    add: number(&add)?,
                },
                (None, Some(other)) => {
                    return Err(format!(
                        "only a number can be added, found {}",
                        other.what()
                    ));
                }
                _ => return Err("a set box has either \"to\" or \"add\"".to_string()),
            }
        }
        "wait" => match need(members, "wait")? {
            Json::Number(seconds) => {
                let seconds = number(&seconds)?;
                if seconds.hundredths() < Hundredths::ZERO {
                    return Err(format!("{seconds} is no length of time in seconds"));
                }
                Step::Wait(seconds)
            }
            other => {
                return Err(format!(
                    "\"wait\" is {}, not a number of seconds",
                    other.what()
                ));
            }
        },
        "say" => match need(members, "say")? {
            Json::Text(said) if said.len() <= LONGEST_SAID => Step::Say(said),
            Json::Text(_) => return Err(format!("a text to say has up to {LONGEST_SAID} bytes")),
            other => return Err(format!("\"say\" is {}, not a text", other.what())),
        },
        "run" => Step::Run(read_run(members)?),
        "give" => Step::Give(Given::read(need(members, "give")?)?),
        "compare" => Step::Compare {
            value: Given::read(need(members, "compare")?)?,
            is: way_to_compare(members)?,
            to: Given::read(need(members, "to")?)?,
        },
        _ => read_cancel(members)?,
    })
}

fn read_run(members: &mut Vec<(String, Json)>) -> Result<Run, String> {
    let mut run = Run::from(text(members, "run")?);
    if let Some(with) = take(members, WITH) {
        for (name, json) in self::members(with, "\"with\"")? {
            let given = Given::read(json).map_err(|reason| format!("{name:?}: {reason}"))?;
            run.with.insert(name, given);
        }
    }
    run.until_done = match take(members, UNTIL) {
        None => false,
        Some(Json::Text(until)) if until == DONE => true,
        Some(_) => return Err(format!("{UNTIL:?} is {DONE:?}, or it is left out")),
    };
    Ok(run)
}

fn read_cancel(members: &mut Vec<(String, Json)>) -> Result<Step, String> {
    let function = text(members, "cancel")?;
    match take(members, "of") {
        None => Ok(Step::Cancel(function)),
        Some(Json::Text(of)) if of == OF_ME => Ok(Step::Cancel(function)),
        Some(Json::Text(of)) if of == OF_ALL => Ok(Step::CancelAll(function)),
        Some(_) => Err(format!("\"of\" is {OF_ME:?} or {OF_ALL:?}")),
    }
}

fn read_box(json: Json, warnings: &mut Vec<String>) -> Result<GraphBox, String> {
    let mut members = members(json, "a box")?;
    let kinds = KINDS_OF_BOX.iter();
    let kinds: Vec<&str> = kinds
        .filter(|kind| members.iter().any(|(name, _)| name == *kind))
        .copied()
        .collect();
    let step = match kinds.as_slice() {
        [] => {
            warnings.push(
                "is of a kind this version does not know; it is kept, and running it is a mistake"
                    .to_string(),
            );
            return Ok(GraphBox {
                step: Step::Unknown,
                others: members,
            });
        }
        [kind] => read_step(kind, &mut members)?,
        several => {
            return Err(format!(
                "is {} at once; a box is one of them",
                several.join(" and ")
            ));
        }
    };
    for (name, _) in &members {
        warnings.push(format!(
            "{name:?} is not known to this version; it is kept as it is"
        ));
    }
    Ok(GraphBox {
        step,
        others: members,
    })
}

fn read_inputs(json: Json) -> Result<Vec<Input>, String> {
    let Json::List(items) = json else {
        return Err(format!("\"takes\" is {}, not a list", json.what()));
    };
    if items.len() > MOST_INPUTS {
        return Err(format!(
            "takes {} values; a function takes up to {MOST_INPUTS}",
            items.len()
        ));
    }
    let mut inputs: Vec<Input> = Vec::new();
    for item in items {
        let mut members = members(item, "a value it takes")?;
        let name = text(&mut members, "name")?;
        let kind = need(&mut members, "kind")?;
        let sort = Sort::read(kind).map_err(|reason| format!("takes {name:?}: {reason}"))?;
        if !is_a_name_of_a_function(&name) {
            return Err(format!(
                "takes {name:?}, which is no name; a name holds letters, digits and _"
            ));
        }
        if let Some((other, _)) = members.first() {
            return Err(format!(
                "takes {name:?} with {other:?}; a value it takes has a name and a kind"
            ));
        }
        if inputs.iter().any(|known| known.name == name) {
            return Err(format!("takes {name:?} twice"));
        }
        inputs.push(Input { name, sort });
    }
    Ok(inputs)
}

fn read_function(json: Json, warnings: &mut Vec<String>) -> Result<Function, String> {
    let mut members = members(json, "a function")?;
    let mut function = Function::default();
    let boxes = take(&mut members, "boxes").unwrap_or(Json::Object(Vec::new()));
    let boxes = self::members(boxes, "\"boxes\"")?;
    if boxes.len() > MOST_BOXES {
        return Err(format!(
            "has {} boxes; a function has up to {MOST_BOXES}",
            boxes.len()
        ));
    }
    for (id, json) in boxes {
        if id == START || ObjectId::new(&id).is_err() {
            return Err(format!(
                "{id:?} is no id for a box; an id is like \"do-k3f9\", and \"{START}\" is taken"
            ));
        }
        let mut told = Vec::new();
        let read = read_box(json, &mut told).map_err(|reason| format!("box {id}: {reason}"))?;
        warnings.extend(told.into_iter().map(|told| format!("box {id}: {told}")));
        function.boxes.insert(id, read);
    }
    let wires = take(&mut members, "wires").unwrap_or(Json::Object(Vec::new()));
    for (from, to) in self::members(wires, "\"wires\"")? {
        match to {
            Json::Text(to) => function.wires.insert(from, to),
            other => {
                return Err(format!(
                    "wire {from:?} leads to {}, not to the id of a box",
                    other.what()
                ));
            }
        };
    }
    if let Some(takes) = take(&mut members, "takes") {
        function.takes = read_inputs(takes)?;
    }
    if let Some(gives) = take(&mut members, "gives") {
        let sort = Sort::read(gives).map_err(|reason| format!("\"gives\": {reason}"))?;
        function.gives = Some(sort);
    }
    if let Some(values) = take(&mut members, "values") {
        for (to, from) in self::members(values, "\"values\"")? {
            let Json::Text(from) = from else {
                return Err(format!(
                    "the value of {to:?} comes from {}, not from a name like \"start.lamp\" or the id of a box",
                    from.what()
                ));
            };
            function.values.insert(to, from);
        }
    }
    for (name, _) in &members {
        warnings.push(format!(
            "{name:?} is not known to this version; it is kept as it is"
        ));
    }
    function.others = members;
    Ok(function)
}

fn read_place(json: &Json) -> Option<[i64; 2]> {
    let Json::List(both) = json else {
        return None;
    };
    let whole = |json: &Json| match json {
        Json::Number(text) => text
            .parse::<i64>()
            .ok()
            .filter(|at| at.abs() <= FARTHEST_PLACE),
        _ => None,
    };
    match both.as_slice() {
        [x, y] => Some([whole(x)?, whole(y)?]),
        _ => None,
    }
}

fn read_places(json: Json) -> Result<BTreeMap<String, BTreeMap<String, [i64; 2]>>, String> {
    let mut places = BTreeMap::new();
    for (function, json) in members(json, "\"places\"")? {
        let mut of_function = BTreeMap::new();
        for (id, json) in members(json, "the places of a function")? {
            let place = read_place(&json).ok_or_else(|| {
                format!(
                    "the place of {id:?} in {function:?} is two whole numbers up to {FARTHEST_PLACE}, like [200, 0]"
                )
            })?;
            of_function.insert(id, place);
        }
        places.insert(function, of_function);
    }
    Ok(places)
}

impl GraphFile {
    pub fn read(text: &str) -> Result<(GraphFile, Vec<String>), String> {
        let json = Json::parse(text).map_err(|fault| {
            let line = text[..fault.offset].lines().count().max(1);
            format!("{} (line {line})", fault.reason)
        })?;
        if let Some(name) = json.repeated_name() {
            return Err(format!(
                "{name:?} is there twice (a wire or a box; the file is not used until it is mended)"
            ));
        }
        let mut members = members(json, "a graph file")?;
        match take(&mut members, "format") {
            Some(Json::Text(format)) if format == GRAPH_FORMAT => {}
            Some(Json::Text(other)) => {
                return Err(format!(
                    "has the format {other:?}; this version reads {GRAPH_FORMAT:?}"
                ));
            }
            _ => return Err(format!("has no format; it begins with {GRAPH_FORMAT:?}")),
        }
        let mut warnings = Vec::new();
        let mut file = GraphFile::default();
        let functions = take(&mut members, "functions").unwrap_or(Json::Object(Vec::new()));
        let functions = self::members(functions, "\"functions\"")?;
        if functions.len() > MOST_FUNCTIONS {
            return Err(format!(
                "has {} functions; a graph file has up to {MOST_FUNCTIONS}",
                functions.len()
            ));
        }
        for (name, json) in functions {
            if !is_a_name_of_a_function(&name) {
                return Err(format!(
                    "{name:?} is no name for a function; a name holds letters, digits and _"
                ));
            }
            let mut told = Vec::new();
            let function =
                read_function(json, &mut told).map_err(|reason| format!("{name:?}, {reason}"))?;
            warnings.extend(told.into_iter().map(|told| format!("{name:?}, {told}")));
            file.functions.insert(name, function);
        }
        if let Some(places) = take(&mut members, "places") {
            file.places = read_places(places)?;
        }
        for (name, _) in &members {
            warnings.push(format!(
                "{name:?} is not known to this version; it is kept as it is"
            ));
        }
        file.others = members;
        Ok((file, warnings))
    }

    pub fn write(&self) -> String {
        self.to_json().print()
    }

    pub fn written_without_places(&self) -> String {
        let bare = GraphFile {
            places: BTreeMap::new(),
            ..self.clone()
        };
        bare.write()
    }

    fn to_json(&self) -> Json {
        let text = |text: &String| Json::Text(text.clone());
        let functions = self.functions.iter().map(|(name, function)| {
            let boxes = function.boxes.iter().map(|(id, one)| {
                let mut members = one.others.clone();
                members.extend(one.step.members());
                (id.clone(), object(members))
            });
            let wires = function.wires.iter();
            let wires = wires.map(|(from, to)| (from.clone(), text(to)));
            let mut members = function.others.clone();
            members.push(("boxes".to_string(), Json::Object(boxes.collect())));
            members.push(("wires".to_string(), Json::Object(wires.collect())));
            if !function.takes.is_empty() {
                let takes = function.takes.iter().map(|input| {
                    let kind = Json::Text(input.sort.name().to_string());
                    let name = text(&input.name);
                    Json::Object(vec![("kind".to_string(), kind), ("name".to_string(), name)])
                });
                members.push(("takes".to_string(), Json::List(takes.collect())));
            }
            if let Some(gives) = function.gives {
                let kind = Json::Text(gives.name().to_string());
                members.push(("gives".to_string(), kind));
            }
            if !function.values.is_empty() {
                let values = function.values.iter();
                let values = values.map(|(to, from)| (to.clone(), text(from)));
                members.push(("values".to_string(), Json::Object(values.collect())));
            }
            (name.clone(), object(members))
        });
        let places = self.places.iter().filter(|(_, places)| !places.is_empty());
        let places = places.map(|(function, places)| {
            let places = places.iter().map(|(id, [x, y])| {
                let both = [x, y].map(|at| Json::Number(at.to_string()));
                (id.clone(), Json::List(both.to_vec()))
            });
            (function.clone(), Json::Object(places.collect()))
        });
        let mut members = self.others.clone();
        members.push(("format".to_string(), Json::Text(GRAPH_FORMAT.to_string())));
        members.push(("functions".to_string(), Json::Object(functions.collect())));
        members.push(("places".to_string(), Json::Object(places.collect())));
        object(members)
    }
}

#[cfg(test)]
mod tests {
    use tickora_core::rng::Rng;

    use super::*;

    const OF_THE_DESIGN: &str = r#"{
  "format": "tickora-graph 0",
  "functions": {
    "door_scare": {
      "boxes": {
        "ask-w3np": {
          "ask": "is_hunting",
          "object": "creature-7hqa"
        },
        "do-c8rt": {
          "do": "play",
          "object": "sound-v5kd"
        },
        "do-k3f9": {
          "do": "put_out",
          "object": "spot_light-a2b3"
        },
        "do-m2pq": {
          "do": "shut",
          "object": "door-n7qe"
        },
        "wait-h6xs": {
          "wait": 1.5
        }
      },
      "wires": {
        "ask-w3np.no": "do-c8rt",
        "do-k3f9": "wait-h6xs",
        "do-m2pq": "ask-w3np",
        "start": "do-k3f9",
        "wait-h6xs": "do-m2pq"
      }
    }
  },
  "places": {
    "door_scare": {
      "ask-w3np": [840, 0],
      "do-c8rt": [1080, 60],
      "do-k3f9": [200, 0],
      "do-m2pq": [620, 0],
      "start": [0, 0],
      "wait-h6xs": [420, 0]
    }
  }
}
"#;

    const TEXTS: [&str; 4] = ["", "open", "a \"quoted\" word", "l\u{ed}nea\n2"];

    fn pick<'a>(rng: &mut Rng, of: &[&'a str]) -> &'a str {
        of[rng.below(of.len() as u32) as usize]
    }

    fn a_number(rng: &mut Rng) -> Number {
        let count = i64::from(rng.below(400_000)) - 200_000;
        if rng.chance(1, 2) {
            Number::Whole(count / PER_WHOLE)
        } else {
            Number::Hundredths(Hundredths::new(count).unwrap())
        }
    }

    fn a_value(rng: &mut Rng) -> Given {
        match rng.below(3) {
            0 => Given::Flag(rng.chance(1, 2)),
            1 => Given::Number(a_number(rng)),
            _ => Given::Text(pick(rng, &TEXTS).to_string()),
        }
    }

    fn a_way(rng: &mut Rng) -> Is {
        WAYS_TO_COMPARE[rng.below(6) as usize].1
    }

    fn a_step(rng: &mut Rng) -> Step {
        let object = pick(rng, &["me", "who", "level", "door-n7qe", "lamp_1"]).to_string();
        let name = pick(rng, &["levers", "seen", "a b"]).to_string();
        let function = pick(rng, &["rattle", "door_scare", "f2"]).to_string();
        let seconds = i64::from(rng.below(1_000));
        match rng.below(10) {
            0 => Step::Do {
                object,
                action: pick(rng, &["shut", "open", "play"]).to_string(),
            },
            1 => Step::Ask {
                object,
                reading: pick(rng, &["is_open", "times_used"]).to_string(),
                compared: rng.chance(1, 2).then(|| (a_way(rng), a_value(rng))),
            },
            2 => Step::Check {
                name,
                is: a_way(rng),
                to: a_value(rng),
                missing: a_value(rng),
            },
            3 => Step::Set {
                name,
                to: a_value(rng),
            },
            4 => Step::Add {
                name,
                add: a_number(rng),
            },
            5 => Step::Wait(Number::Hundredths(Hundredths::new(seconds).unwrap())),
            6 => Step::Wait(Number::Whole(i64::from(rng.below(10)))),
            7 => Step::Say(pick(rng, &["", "It is locked.", "\u{1}\\"]).to_string()),
            8 => Step::Run(function.into()),
            _ => Step::Cancel(function),
        }
    }

    fn a_graph(rng: &mut Rng) -> GraphFile {
        let mut file = GraphFile::default();
        for name in ["door_scare", "rattle", "f2"] {
            if rng.chance(1, 3) {
                continue;
            }
            let mut function = Function::default();
            let mut places = BTreeMap::new();
            for _ in 0..rng.below(12) {
                let step = a_step(rng);
                let id = ObjectId::fresh(step.kind(), rng, |id| {
                    function.boxes.contains_key(id.as_str())
                });
                if rng.chance(2, 3) {
                    let at = |rng: &mut Rng| i64::from(rng.below(200_001)) - FARTHEST_PLACE;
                    places.insert(id.to_string(), [at(rng), at(rng)]);
                }
                function.boxes.insert(id.to_string(), step.into());
            }
            let ids: Vec<String> = function.boxes.keys().cloned().collect();
            let mut exits = vec![START.to_string()];
            for (id, one) in &function.boxes {
                if one.step.has_two_exits() {
                    exits.extend(EXITS.map(|exit| format!("{id}.{exit}")));
                } else {
                    exits.push(id.clone());
                }
            }
            for exit in exits {
                if !ids.is_empty() && rng.chance(2, 3) {
                    let to = ids[rng.below(ids.len() as u32) as usize].clone();
                    function.wires.insert(exit, to);
                }
            }
            file.places.insert(name.to_string(), places);
            file.functions.insert(name.to_string(), function);
        }
        file
    }

    #[test]
    fn a_thousand_graphs_are_written_read_and_written_with_the_same_bytes() {
        let mut rng = Rng::from_seed(17);
        for _ in 0..1_000 {
            let graph = a_graph(&mut rng);
            let written = graph.write();
            let (read, warnings) = GraphFile::read(&written).unwrap();
            assert_eq!(warnings, Vec::<String>::new(), "{written}");
            assert_eq!(read.functions, graph.functions, "{written}");
            assert_eq!(read.write(), written);
        }
    }

    #[test]
    fn the_file_of_the_design_reads_without_a_warning_and_is_written_as_it_was() {
        let (graph, warnings) = GraphFile::read(OF_THE_DESIGN).unwrap();
        assert_eq!(warnings, Vec::<String>::new());
        assert_eq!(graph.write(), OF_THE_DESIGN);
        let scare = &graph.functions["door_scare"];
        assert_eq!(scare.next(START, None), Some("do-k3f9"));
        assert_eq!(scare.next("ask-w3np", Some("no")), Some("do-c8rt"));
        assert_eq!(scare.next("ask-w3np", Some("yes")), None);
        let wait = Number::Hundredths(Hundredths::new(150).unwrap());
        assert_eq!(scare.boxes["wait-h6xs"].step, Step::Wait(wait));
    }

    #[test]
    fn moving_one_box_changes_one_line_inside_the_places() {
        let (mut graph, _) = GraphFile::read(OF_THE_DESIGN).unwrap();
        let places = graph.places.get_mut("door_scare").unwrap();
        places.insert("do-m2pq".to_string(), [640, -20]);
        let moved = graph.write();
        let changed: Vec<(&str, &str)> = OF_THE_DESIGN
            .lines()
            .zip(moved.lines())
            .filter(|(before, after)| before != after)
            .collect();
        assert_eq!(
            changed,
            [(
                "      \"do-m2pq\": [620, 0],",
                "      \"do-m2pq\": [640, -20],"
            )]
        );
        let (before, _) = GraphFile::read(OF_THE_DESIGN).unwrap();
        assert_eq!(
            graph.written_without_places(),
            before.written_without_places()
        );
    }

    #[test]
    fn what_this_version_does_not_know_is_kept_and_named() {
        let text = r#"{
  "colour": "red",
  "format": "tickora-graph 0",
  "functions": {
    "f": {
      "boxes": {
        "dice-a2b3": {
          "dice": 6
        },
        "say-k3f9": {
          "note": [1, 2],
          "say": "Hello."
        }
      },
      "remarks": {},
      "wires": {
        "start": "say-k3f9"
      }
    }
  },
  "places": {}
}
"#;
        let (graph, warnings) = GraphFile::read(text).unwrap();
        assert_eq!(graph.write(), text);
        assert_eq!(graph.functions["f"].boxes["dice-a2b3"].step, Step::Unknown);
        assert_eq!(warnings.len(), 4, "{warnings:?}");
        assert!(warnings[0].starts_with("\"f\", box dice-a2b3: is of a kind"));
        assert!(warnings[1].starts_with("\"f\", box say-k3f9: \"note\" is not known"));
        assert!(warnings[2].starts_with("\"f\", \"remarks\" is not known"));
        assert!(warnings[3].starts_with("\"colour\" is not known"));
    }

    const WITH_VALUES: &str = r#"{
  "format": "tickora-graph 0",
  "functions": {
    "flicker": {
      "boxes": {
        "compare-a2b3": {
          "compare": 0,
          "is": "more",
          "to": 1.5
        },
        "do-k3f9": {
          "do": "toggle",
          "object": "me"
        },
        "give-m2pq": {
          "give": true
        },
        "give-n7qe": {
          "give": false
        },
        "run-c8rt": {
          "run": "blink",
          "until": "done",
          "with": {
            "lamp": "me",
            "times": 2
          }
        }
      },
      "gives": "yes_or_no",
      "takes": [
        {
          "kind": "object",
          "name": "lamp"
        },
        {
          "kind": "number",
          "name": "seconds"
        }
      ],
      "values": {
        "compare-a2b3.compare": "run-c8rt",
        "do-k3f9.object": "start.lamp",
        "run-c8rt.lamp": "start.lamp"
      },
      "wires": {
        "compare-a2b3.no": "give-n7qe",
        "compare-a2b3.yes": "give-m2pq",
        "do-k3f9": "run-c8rt",
        "run-c8rt": "compare-a2b3",
        "start": "do-k3f9"
      }
    }
  },
  "places": {}
}
"#;

    #[test]
    fn a_function_with_values_of_its_own_is_written_back_with_the_same_bytes() {
        let (graph, warnings) = GraphFile::read(WITH_VALUES).unwrap();
        assert_eq!(warnings, Vec::<String>::new());
        assert_eq!(graph.write(), WITH_VALUES);
        let flicker = &graph.functions["flicker"];
        let takes: Vec<(&str, Sort)> = flicker
            .takes
            .iter()
            .map(|it| (it.name.as_str(), it.sort))
            .collect();
        assert_eq!(takes, [("lamp", Sort::Object), ("seconds", Sort::Number)]);
        assert_eq!(flicker.gives, Some(Sort::YesOrNo));
        assert_eq!(flicker.fed("do-k3f9", "object"), Some("start.lamp"));
        assert_eq!(flicker.input("start.lamp"), Some(&flicker.takes[0]));
        assert_eq!(flicker.input("run-c8rt"), None);
        let Step::Run(run) = &flicker.boxes["run-c8rt"].step else {
            panic!("no run box");
        };
        assert!(run.until_done);
        assert_eq!(run.with["lamp"], Given::Text("me".to_string()));
        assert_eq!(flicker.boxes["run-c8rt"].step.entries(), ["lamp", "times"]);
    }

    #[test]
    fn values_that_cannot_be_are_refused_in_plain_words() {
        let with = |from: &str, to: &str| {
            let text = WITH_VALUES.replace(from, to);
            assert_ne!(text, WITH_VALUES);
            GraphFile::read(&text).unwrap_err()
        };
        for (from, to, wanted) in [
            (
                "\"name\": \"seconds\"",
                "\"name\": \"lamp\"",
                "takes \"lamp\" twice",
            ),
            (
                "\"name\": \"seconds\"",
                "\"name\": \"a b\"",
                "which is no name",
            ),
            (
                "\"kind\": \"number\"",
                "\"kind\": \"float\"",
                "takes \"seconds\": a kind of value is one of yes_or_no, number, text, object",
            ),
            (
                "\"gives\": \"yes_or_no\"",
                "\"gives\": 2",
                "\"gives\": a kind of value",
            ),
            (
                "\"until\": \"done\"",
                "\"until\": \"noon\"",
                "\"until\" is \"done\"",
            ),
            (
                "\"do-k3f9.object\": \"start.lamp\"",
                "\"do-k3f9.object\": 3",
                "comes from a number",
            ),
        ] {
            let refused = with(from, to);
            assert!(refused.contains(wanted), "{refused}");
        }
    }

    #[test]
    fn a_wire_or_a_box_written_twice_is_refused_with_its_name() {
        let wire = OF_THE_DESIGN.replace(
            "\"start\": \"do-k3f9\",",
            "\"start\": \"do-k3f9\",\n        \"start\": \"do-m2pq\",",
        );
        let refused = GraphFile::read(&wire).unwrap_err();
        assert!(refused.starts_with("\"start\" is there twice"), "{refused}");
        let twice = OF_THE_DESIGN.replace("\"do-c8rt\": {", "\"do-k3f9\": {");
        let refused = GraphFile::read(&twice).unwrap_err();
        assert!(
            refused.starts_with("\"do-k3f9\" is there twice"),
            "{refused}"
        );
    }

    #[test]
    fn a_whole_number_and_one_with_a_point_stay_as_they_were_written() {
        for (written, read, back) in [
            ("2", Number::Whole(2), "2"),
            (
                "2.0",
                Number::Hundredths(Hundredths::new(200).unwrap()),
                "2.0",
            ),
            (
                "-0.05",
                Number::Hundredths(Hundredths::new(-5).unwrap()),
                "-0.05",
            ),
            (
                "1.50",
                Number::Hundredths(Hundredths::new(150).unwrap()),
                "1.5",
            ),
            ("10000000", Number::Whole(10_000_000), "10000000"),
        ] {
            assert_eq!(Number::read(written), Some(read));
            assert_eq!(read.to_string(), back);
        }
        for refused in ["1.234", "1e3", "10000001", ".5", "1.", "--1", "", "0x10"] {
            assert_eq!(Number::read(refused), None, "{refused}");
        }
    }

    #[test]
    fn what_cannot_be_a_graph_is_refused_in_plain_words() {
        let with = |from: &str, to: &str| GraphFile::read(&OF_THE_DESIGN.replace(from, to));
        for (from, to, wanted) in [
            ("tickora-graph 0", "tickora-graph 9", "has the format"),
            ("\"wait\": 1.5", "\"wait\": -1", "no length of time"),
            ("\"wait\": 1.5", "\"wait\": 1.234", "at most two decimals"),
            ("\"wait\": 1.5", "\"wait\": 1, \"say\": \"\"", "at once"),
            ("\"wait-h6xs\": {", "\"start\": {", "no id for a box"),
            (
                "\"do\": \"shut\"",
                "\"do\": 5",
                "\"door_scare\", box do-m2pq: \"do\" is a number, not a text",
            ),
            ("[840, 0]", "[840.5, 0]", "two whole numbers"),
            (
                "\"door_scare\": {\n      \"boxes\"",
                "\"door scare\": {\n      \"boxes\"",
                "no name for a function",
            ),
        ] {
            let refused = with(from, to).unwrap_err();
            assert!(refused.contains(wanted), "{refused}");
        }
        let broken = GraphFile::read("{\n  \"format\": oops\n}").unwrap_err();
        assert!(
            broken.contains("not valid JSON") && broken.ends_with("(line 2)"),
            "{broken}"
        );
    }
}
