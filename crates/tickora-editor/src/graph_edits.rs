use std::collections::{BTreeMap, BTreeSet};

use tickora_core::rng::Rng;
use tickora_project::ObjectId;
use tickora_project::graph::{
    EXITS, FARTHEST_PLACE, Function, Given, GraphBox, GraphFile, Is, LONGEST_NAME, LONGEST_SAID,
    MOST_BOXES, Number, START, Step, name_of_an_input,
};
use tickora_script::graph_functions::Reshape;

pub const COLUMN: i64 = 220;
pub const ROW: i64 = 120;
pub const COPIED: &str = "copied";
const OF_ME: &str = "this object";
const OF_ALL: &str = "all objects";
const AT_ONCE: &str = "at once";
const WHEN_DONE: &str = "when it is done";

const WAYS: [(Is, &str); 6] = [
    (Is::Equal, "is"),
    (Is::NotEqual, "is not"),
    (Is::Less, "is less than"),
    (Is::AtMost, "is at most"),
    (Is::More, "is more than"),
    (Is::AtLeast, "is at least"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    NewFunction(String),
    RemoveFunction,
    Add {
        step: Step,
        at: [i64; 2],
        from: Vec<String>,
        to: Option<String>,
    },
    Wire {
        from: String,
        to: String,
    },
    Rewire(Vec<(String, Option<String>)>),
    Move(Vec<(String, [i64; 2])>),
    Delete(Vec<String>),
    Put {
        id: String,
        step: Step,
    },
    Paste {
        text: String,
        at: [i64; 2],
    },
    Feed {
        id: String,
        entry: String,
        from: Option<String>,
    },
    MakeFunction(Vec<String>),
    RenameFunction(String),
    Reshape(Reshape),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Object,
    Does,
    Asks,
    Seconds,
    Said,
    Function,
    Of,
    Name,
    Is,
    To,
    Missing,
    Add,
    Gives,
    Compared,
    With(usize),
    GoesOn,
}

impl Act {
    pub fn name(&self, function: &str) -> String {
        match self {
            Act::NewFunction(name) => format!("New Function {name}"),
            Act::RemoveFunction => format!("Remove Function {function}"),
            Act::Add { .. } => format!("Add a Box to {function}"),
            Act::Wire { .. } => format!("Wire a Box of {function}"),
            Act::Rewire(wires) if wires.iter().any(|(_, to)| to.is_some()) => {
                format!("Wire a Box of {function}")
            }
            Act::Rewire(_) => format!("Take a Wire From {function}"),
            Act::Move(_) => format!("Move Boxes of {function}"),
            Act::Delete(_) => format!("Delete Boxes of {function}"),
            Act::Put { .. } => format!("Change a Box of {function}"),
            Act::Paste { .. } => format!("Paste Boxes Into {function}"),
            Act::Feed { .. } => format!("Lead a Value Into a Box of {function}"),
            Act::MakeFunction(_) => format!("Make a Function of Boxes of {function}"),
            Act::RenameFunction(name) => format!("Rename {function} to {name}"),
            Act::Reshape(_) => format!("Change the Values of {function}"),
        }
    }
}

impl Slot {
    pub fn label(self) -> &'static str {
        match self {
            Slot::Object => "object",
            Slot::Does => "does",
            Slot::Asks => "asks",
            Slot::Seconds => "seconds",
            Slot::Said => "words",
            Slot::Function => "function",
            Slot::Of => "waits of",
            Slot::Name => "name",
            Slot::Is => "how",
            Slot::To => "value",
            Slot::Missing => "if never set",
            Slot::Add => "add",
            Slot::Gives | Slot::Compared | Slot::With(_) => "value",
            Slot::GoesOn => "goes on",
        }
    }

    pub fn entry(self, step: &Step) -> Option<&str> {
        match self {
            Slot::Object => Some("object"),
            Slot::Seconds => Some("wait"),
            Slot::Said => Some("say"),
            Slot::To => Some("to"),
            Slot::Missing => Some("missing"),
            Slot::Add => Some("add"),
            Slot::Gives => Some("give"),
            Slot::Compared => Some("compare"),
            Slot::With(at) => input_at(step, at),
            Slot::Does
            | Slot::Asks
            | Slot::Function
            | Slot::Of
            | Slot::Name
            | Slot::Is
            | Slot::GoesOn => None,
        }
    }
}

pub fn whose_waits() -> [&'static str; 2] {
    [OF_ME, OF_ALL]
}

pub fn when_it_goes_on() -> [&'static str; 2] {
    [AT_ONCE, WHEN_DONE]
}

fn input_at(step: &Step, at: usize) -> Option<&str> {
    match step {
        Step::Run(run) => run.with.keys().nth(at).map(String::as_str),
        _ => None,
    }
}

pub fn label_of(step: &Step, slot: Slot) -> &str {
    match slot {
        Slot::With(at) => input_at(step, at).unwrap_or(slot.label()),
        slot => slot.label(),
    }
}

pub fn ways() -> &'static [(Is, &'static str)] {
    &WAYS
}

pub fn way(is: Is) -> &'static str {
    let known = WAYS.iter().find(|(known, _)| *known == is);
    known.map_or("is", |(_, words)| *words)
}

pub fn source(key: &str) -> &str {
    key.split('.').next().unwrap_or(key)
}

pub fn key(id: &str, exit: Option<&str>) -> String {
    match exit {
        Some(exit) => format!("{id}.{exit}"),
        None => id.to_string(),
    }
}

pub fn exits(step: Option<&Step>) -> Vec<Option<&'static str>> {
    if step.is_some_and(Step::has_two_exits) {
        EXITS.iter().map(|exit| Some(*exit)).collect()
    } else if matches!(step, Some(Step::Give(_))) {
        Vec::new()
    } else {
        vec![None]
    }
}

pub fn is_a_name(name: &str) -> bool {
    let starts_well = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let known = |c: char| c.is_ascii_alphanumeric() || c == '_';
    starts_well && name.len() <= LONGEST_NAME && name.chars().all(known)
}

fn shown_value(given: &Given) -> String {
    match given {
        Given::Flag(true) => "yes".to_string(),
        Given::Flag(false) => "no".to_string(),
        Given::Number(number) => number.to_string(),
        Given::Text(text) => text.clone(),
    }
}

fn value(text: &str) -> Result<Given, String> {
    let text = text.trim();
    if text == "yes" || text == "no" {
        return Ok(Given::Flag(text == "yes"));
    }
    if let Some(number) = Number::read(text) {
        return Ok(Given::Number(number));
    }
    if text.chars().count() > LONGEST_NAME {
        return Err(format!("A kept text has up to {LONGEST_NAME} letters"));
    }
    Ok(Given::Text(text.to_string()))
}

fn number(text: &str) -> Result<Number, String> {
    Number::read(text.trim()).ok_or_else(|| {
        format!("{text:?} is no number: write it like 2 or 1.5, with at most two decimals")
    })
}

fn kept_name(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("A name is needed".to_string());
    }
    if text.chars().count() > LONGEST_NAME {
        return Err(format!("A name has up to {LONGEST_NAME} letters"));
    }
    Ok(text.to_string())
}

pub fn slots(step: &Step) -> Vec<Slot> {
    match step {
        Step::Unknown => Vec::new(),
        Step::Do { .. } => vec![Slot::Object, Slot::Does],
        Step::Ask { compared, .. } => match compared {
            Some(_) => vec![Slot::Object, Slot::Asks, Slot::Is, Slot::To],
            None => vec![Slot::Object, Slot::Asks],
        },
        Step::Check { .. } => vec![Slot::Name, Slot::Is, Slot::To, Slot::Missing],
        Step::Set { .. } => vec![Slot::Name, Slot::To],
        Step::Add { .. } => vec![Slot::Name, Slot::Add],
        Step::Wait(_) => vec![Slot::Seconds],
        Step::Say(_) => vec![Slot::Said],
        Step::Run(run) => {
            let mut slots = vec![Slot::Function];
            slots.extend((0..run.with.len()).map(Slot::With));
            slots.push(Slot::GoesOn);
            slots
        }
        Step::Give(_) => vec![Slot::Gives],
        Step::Compare { .. } => vec![Slot::Compared, Slot::Is, Slot::To],
        Step::Cancel(_) | Step::CancelAll(_) => vec![Slot::Function, Slot::Of],
    }
}

pub fn shown(step: &Step, slot: Slot) -> String {
    match (step, slot) {
        (Step::Wait(seconds), Slot::Seconds) => seconds.to_string(),
        (Step::Say(said), Slot::Said) => said.clone(),
        (Step::Do { object, .. } | Step::Ask { object, .. }, Slot::Object) => object.clone(),
        (Step::Do { action, .. }, Slot::Does) => action.clone(),
        (Step::Ask { reading, .. }, Slot::Asks) => reading.clone(),
        (Step::Cancel(_), Slot::Of) => OF_ME.to_string(),
        (Step::CancelAll(_), Slot::Of) => OF_ALL.to_string(),
        (Step::Run(run), Slot::Function) => run.function.clone(),
        (Step::Run(run), Slot::With(at)) => {
            let given = run.with.values().nth(at);
            given.map(shown_value).unwrap_or_default()
        }
        (Step::Run(run), Slot::GoesOn) => {
            (if run.until_done { WHEN_DONE } else { AT_ONCE }).to_string()
        }
        (Step::Give(given), Slot::Gives) => shown_value(given),
        (Step::Compare { value, .. }, Slot::Compared) => shown_value(value),
        (Step::Cancel(function) | Step::CancelAll(function), Slot::Function) => function.clone(),
        (
            Step::Check { name, .. } | Step::Set { name, .. } | Step::Add { name, .. },
            Slot::Name,
        ) => name.clone(),
        (Step::Check { is, .. } | Step::Compare { is, .. }, Slot::Is) => way(*is).to_string(),
        (
            Step::Ask {
                compared: Some((is, _)),
                ..
            },
            Slot::Is,
        ) => way(*is).to_string(),
        (
            Step::Check { to, .. } | Step::Set { to, .. } | Step::Compare { to, .. },
            Slot::To,
        ) => shown_value(to),
        (
            Step::Ask {
                compared: Some((_, to)),
                ..
            },
            Slot::To,
        ) => shown_value(to),
        (Step::Check { missing, .. }, Slot::Missing) => shown_value(missing),
        (Step::Add { add, .. }, Slot::Add) => add.to_string(),
        _ => String::new(),
    }
}

fn function_named(text: &str) -> Result<String, String> {
    if !is_a_name(text.trim()) {
        return Err(format!(
            "{text:?} is no name of a function: letters, digits and _"
        ));
    }
    Ok(text.trim().to_string())
}

fn of_the_same_sort(before: &Given, text: &str) -> Result<Given, String> {
    match before {
        Given::Number(_) => number(text).map(Given::Number),
        Given::Flag(_) => match value(text)? {
            Given::Flag(flag) => Ok(Given::Flag(flag)),
            _ => Err("Write yes or no".to_string()),
        },
        Given::Text(_) if text.chars().count() > LONGEST_NAME => {
            Err(format!("A text has up to {LONGEST_NAME} letters"))
        }
        Given::Text(_) => Ok(Given::Text(text.to_string())),
    }
}

pub fn put(step: &Step, slot: Slot, text: &str) -> Result<Step, String> {
    let mut step = step.clone();
    let way_named = |text: &str| {
        let known = WAYS.iter().find(|(_, words)| *words == text);
        known
            .map(|(is, _)| *is)
            .ok_or_else(|| format!("{text:?} is no way to compare"))
    };
    match (&mut step, slot) {
        (Step::Wait(seconds), Slot::Seconds) => {
            let read = number(text)?;
            if read.hundredths().count() < 0 {
                return Err(format!("{text} is no length of time in seconds"));
            }
            *seconds = read;
        }
        (Step::Say(said), Slot::Said) => {
            if text.len() > LONGEST_SAID {
                return Err(format!("Words to show have up to {LONGEST_SAID} bytes"));
            }
            *said = text.to_string();
        }
        (Step::Cancel(function) | Step::CancelAll(function), Slot::Of) => {
            let function = function.clone();
            return match text {
                OF_ME => Ok(Step::Cancel(function)),
                OF_ALL => Ok(Step::CancelAll(function)),
                _ => Err(format!("{text:?} does not say whose waits stop")),
            };
        }
        (Step::Run(run), Slot::Function) => run.function = function_named(text)?,
        (Step::Cancel(function) | Step::CancelAll(function), Slot::Function) => {
            *function = function_named(text)?;
        }
        (Step::Run(run), Slot::With(at)) => {
            let given = run.with.values_mut().nth(at);
            let given = given.ok_or("The function takes no such value any more")?;
            *given = of_the_same_sort(given, text)?;
        }
        (Step::Run(run), Slot::GoesOn) => run.until_done = text == WHEN_DONE,
        (Step::Give(given), Slot::Gives) => *given = of_the_same_sort(given, text)?,
        (Step::Compare { value: given, .. }, Slot::Compared) => *given = value(text)?,
        (
            Step::Check { name, .. } | Step::Set { name, .. } | Step::Add { name, .. },
            Slot::Name,
        ) => {
            *name = kept_name(text)?;
        }
        (Step::Check { is, to, .. } | Step::Compare { is, to, .. }, Slot::Is) => {
            let wanted = way_named(text)?;
            if wanted.is_an_order() && !matches!(to, Given::Number(_)) {
                *to = Given::Number(Number::Whole(0));
            }
            *is = wanted;
        }
        (
            Step::Ask {
                compared: Some((is, _)),
                ..
            },
            Slot::Is,
        ) => *is = way_named(text)?,
        (Step::Check { to, is, .. } | Step::Compare { to, is, .. }, Slot::To) => {
            let wanted = value(text)?;
            if is.is_an_order() && !matches!(wanted, Given::Number(_)) {
                return Err(format!(
                    "Only numbers can be {}; write a number",
                    way(*is).trim_start_matches("is ")
                ));
            }
            *to = wanted;
        }
        (Step::Set { to, .. }, Slot::To) => *to = value(text)?,
        (
            Step::Ask {
                compared: Some((_, to)),
                ..
            },
            Slot::To,
        ) => *to = Given::Number(number(text)?),
        (Step::Check { missing, .. }, Slot::Missing) => *missing = value(text)?,
        (Step::Add { add, .. }, Slot::Add) => *add = number(text)?,
        _ => return Err("This box has no such field".to_string()),
    }
    Ok(step)
}

pub fn reached(function: &Function) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut next = vec![START.to_string()];
    while let Some(id) = next.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let wires = function.wires.iter();
        next.extend(
            wires
                .filter(|(from, _)| source(from) == id)
                .map(|(_, to)| to.clone()),
        );
    }
    seen
}

fn depths(function: &Function) -> BTreeMap<String, i64> {
    let mut depths = BTreeMap::new();
    let mut row = vec![START.to_string()];
    let mut depth = 0;
    while !row.is_empty() {
        let mut after = Vec::new();
        for id in row {
            if depths.contains_key(&id) {
                continue;
            }
            depths.insert(id.clone(), depth);
            let wires = function.wires.iter();
            after.extend(
                wires
                    .filter(|(from, _)| source(from) == id)
                    .map(|(_, to)| to.clone()),
            );
        }
        row = after;
        depth += 1;
    }
    depths
}

pub fn placed(file: &GraphFile, name: &str) -> BTreeMap<String, [i64; 2]> {
    let Some(function) = file.functions.get(name) else {
        return BTreeMap::new();
    };
    let given = file.places.get(name);
    let ids = std::iter::once(START).chain(function.boxes.keys().map(String::as_str));
    let mut places = BTreeMap::new();
    let mut unplaced = Vec::new();
    for id in ids {
        match given.and_then(|given| given.get(id)) {
            Some(place) => {
                places.insert(id.to_string(), *place);
            }
            None => unplaced.push(id.to_string()),
        }
    }
    if unplaced.is_empty() {
        return places;
    }
    let depths = depths(function);
    let farthest = depths.values().copied().max().unwrap_or(0);
    let mut taken: BTreeSet<[i64; 2]> = places.values().copied().collect();
    for id in unplaced {
        let depth = depths.get(&id).copied().unwrap_or(farthest + 1);
        let mut place = [depth * COLUMN, 0];
        while taken.contains(&place) {
            place[1] += ROW;
        }
        taken.insert(place);
        places.insert(id, place);
    }
    places
}

fn near(at: [i64; 2]) -> [i64; 2] {
    at.map(|it| it.clamp(-FARTHEST_PLACE, FARTHEST_PLACE))
}

fn fresh(step: &Step, function: &Function, also: &BTreeSet<String>, rng: &mut Rng) -> String {
    let taken =
        |id: &ObjectId| function.boxes.contains_key(id.as_str()) || also.contains(id.as_str());
    ObjectId::fresh(step.kind(), rng, taken)
        .as_str()
        .to_string()
}

fn check_wire(function: &Function, from: &str, to: &str) -> Result<(), String> {
    let id = source(from);
    if to == START {
        return Err("No wire leads into Start".to_string());
    }
    if !function.boxes.contains_key(to) {
        return Err("The box the wire leads to is no longer there".to_string());
    }
    if id == to {
        return Err("A box cannot lead to itself".to_string());
    }
    let step = function.boxes.get(id).map(|it| &it.step);
    if id != START && step.is_none() {
        return Err("The box the wire comes from is no longer there".to_string());
    }
    let exit = from.split_once('.').map(|(_, exit)| exit);
    if !exits(step).contains(&exit) {
        return Err("That box has no such exit".to_string());
    }
    Ok(())
}

fn drop_stale_wires(function: &mut Function, id: &str) {
    let step = function.boxes.get(id).map(|it| it.step.clone());
    let known = exits(step.as_ref());
    function.wires.retain(|from, _| {
        let exit = from.split_once('.').map(|(_, exit)| exit);
        source(from) != id || known.contains(&exit)
    });
}

fn drop_stale_values(function: &mut Function, id: &str) {
    let step = function.boxes.get(id).map(|it| it.step.clone());
    let entries = step.as_ref().map(Step::entries).unwrap_or_default();
    function.values.retain(|to, _| {
        let entry = to.split_once('.').map_or("", |(_, entry)| entry);
        source(to) != id || entries.contains(&entry)
    });
}

pub fn copy(file: &GraphFile, name: &str, ids: &BTreeSet<String>) -> Option<String> {
    let function = file.functions.get(name)?;
    let places = placed(file, name);
    let mut copied = Function::default();
    let mut where_to = BTreeMap::new();
    for id in ids {
        let Some(one) = function.boxes.get(id) else {
            continue;
        };
        copied.boxes.insert(id.clone(), one.clone());
        if let Some(place) = places.get(id) {
            where_to.insert(id.clone(), *place);
        }
    }
    if copied.boxes.is_empty() {
        return None;
    }
    for (from, to) in &function.wires {
        if copied.boxes.contains_key(source(from)) && copied.boxes.contains_key(to) {
            copied.wires.insert(from.clone(), to.clone());
        }
    }
    for (to, from) in &function.values {
        let is_known = name_of_an_input(from).is_some() || copied.boxes.contains_key(from);
        if is_known && copied.boxes.contains_key(source(to)) {
            copied.values.insert(to.clone(), from.clone());
        }
    }
    let mut out = GraphFile::default();
    out.functions.insert(COPIED.to_string(), copied);
    out.places.insert(COPIED.to_string(), where_to);
    Some(out.write())
}

fn paste(
    file: &mut GraphFile,
    name: &str,
    text: &str,
    at: [i64; 2],
    rng: &mut Rng,
) -> Result<Vec<String>, String> {
    let (pasted, _) = GraphFile::read(text).map_err(|_| "That is no copy of boxes".to_string())?;
    let (from_name, copied) = pasted
        .functions
        .iter()
        .next()
        .ok_or("That is no copy of boxes")?;
    if copied.boxes.is_empty() {
        return Err("That is no copy of boxes".to_string());
    }
    let places = placed(&pasted, from_name);
    let function = file
        .functions
        .get_mut(name)
        .ok_or("The function is no longer there")?;
    if function.boxes.len() + copied.boxes.len() > MOST_BOXES {
        return Err(format!("A function has up to {MOST_BOXES} boxes"));
    }
    let of_boxes = |id: &&String| copied.boxes.contains_key(*id);
    let left = places.iter().filter(|(id, _)| of_boxes(id));
    let corner = left.fold([i64::MAX, i64::MAX], |least, (_, place)| {
        [least[0].min(place[0]), least[1].min(place[1])]
    });
    let mut names = BTreeMap::new();
    let mut made = BTreeSet::new();
    for (id, one) in &copied.boxes {
        let new = fresh(&one.step, function, &made, rng);
        made.insert(new.clone());
        names.insert(id.clone(), new);
    }
    let mut where_to = Vec::new();
    for (id, one) in &copied.boxes {
        let new = names[id].clone();
        function.boxes.insert(new.clone(), one.clone());
        let place = places.get(id).copied().unwrap_or(corner);
        let place = [at[0] + place[0] - corner[0], at[1] + place[1] - corner[1]];
        where_to.push((new, near(place)));
    }
    for (from, to) in &copied.wires {
        let (Some(new_from), Some(new_to)) = (names.get(source(from)), names.get(to)) else {
            continue;
        };
        let exit = from.split_once('.').map(|(_, exit)| exit);
        function.wires.insert(key(new_from, exit), new_to.clone());
    }
    for (to, from) in &copied.values {
        let Some((id, entry)) = to.split_once('.') else {
            continue;
        };
        if let Some(new) = names.get(id) {
            let from = names.get(from).unwrap_or(from);
            function.values.insert(key(new, Some(entry)), from.clone());
        }
    }
    let places = file.places.entry(name.to_string()).or_default();
    places.extend(where_to);
    Ok(names.into_values().collect())
}

pub fn apply(
    file: &GraphFile,
    name: &str,
    act: &Act,
    rng: &mut Rng,
) -> Result<(GraphFile, Vec<String>), String> {
    let mut file = file.clone();
    if let Act::NewFunction(new) = act {
        if !is_a_name(new) {
            return Err(format!(
                "{new:?} is no name for a function: letters, digits and _, like door_scare"
            ));
        }
        if file.functions.contains_key(new) {
            return Err(format!("There is a function {new} already"));
        }
        file.functions.insert(new.clone(), Function::default());
        let places = file.places.entry(new.clone()).or_default();
        places.insert(START.to_string(), [0, 0]);
        return Ok((file, Vec::new()));
    }
    if *act == Act::RemoveFunction {
        file.functions
            .remove(name)
            .ok_or("The function is no longer there")?;
        file.places.remove(name);
        return Ok((file, Vec::new()));
    }
    if let Act::Paste { text, at } = act {
        let made = paste(&mut file, name, text, *at, rng)?;
        return Ok((file, made));
    }
    let all = placed(&file, name);
    let function = file
        .functions
        .get_mut(name)
        .ok_or("The function is no longer there")?;
    let mut made = Vec::new();
    let mut moved = Vec::new();
    let mut gone = Vec::new();
    match act {
        Act::Add { step, at, from, to } => {
            if function.boxes.len() >= MOST_BOXES {
                return Err(format!("A function has up to {MOST_BOXES} boxes"));
            }
            let id = fresh(step, function, &BTreeSet::new(), rng);
            function
                .boxes
                .insert(id.clone(), GraphBox::from(step.clone()));
            for from in from {
                check_wire(function, from, &id)?;
                function.wires.insert(from.clone(), id.clone());
            }
            if let (Some(to), Some(exit)) = (to, exits(Some(step)).first()) {
                let from = key(&id, *exit);
                check_wire(function, &from, to)?;
                function.wires.insert(from, to.clone());
            }
            moved.push((id.clone(), near(*at)));
            made.push(id);
        }
        Act::Wire { from, to } => {
            check_wire(function, from, to)?;
            function.wires.insert(from.clone(), to.clone());
        }
        Act::Rewire(wires) => {
            for (from, to) in wires {
                match to {
                    Some(to) => {
                        check_wire(function, from, to)?;
                        function.wires.insert(from.clone(), to.clone());
                    }
                    None => {
                        function.wires.remove(from);
                    }
                }
            }
        }
        Act::Move(places) => {
            let known = |id: &str| id == START || function.boxes.contains_key(id);
            let places = places.iter().filter(|(id, _)| known(id));
            moved.extend(places.map(|(id, at)| (id.clone(), near(*at))));
        }
        Act::Delete(ids) => {
            for id in ids.iter().filter(|id| *id != START) {
                if function.boxes.remove(id).is_some() {
                    gone.push(id.clone());
                }
            }
            function
                .wires
                .retain(|from, to| !gone.iter().any(|id| id == source(from) || id == to));
            function
                .values
                .retain(|to, from| !gone.iter().any(|id| id == source(to) || id == from));
        }
        Act::Put { id, step } => {
            let one = function
                .boxes
                .get_mut(id)
                .ok_or("The box is no longer there")?;
            let runs_the_same = match (&one.step, step) {
                (Step::Run(before), Step::Run(after)) => before.function == after.function,
                _ => false,
            };
            one.step = step.clone();
            drop_stale_wires(function, id);
            if !runs_the_same {
                drop_stale_values(function, id);
            }
        }
        Act::Feed { id, entry, from } => {
            let one = function.boxes.get(id).ok_or("The box is no longer there")?;
            let entry = entry.as_str();
            if !one.step.entries().contains(&entry) {
                return Err("No value can lead into that field".to_string());
            }
            let to = key(id, Some(entry));
            match from {
                Some(from) => function.values.insert(to, from.clone()),
                None => function.values.remove(&to),
            };
        }
        Act::NewFunction(_)
        | Act::RemoveFunction
        | Act::Paste { .. }
        | Act::MakeFunction(_)
        | Act::RenameFunction(_)
        | Act::Reshape(_) => {}
    }
    let places = file.places.entry(name.to_string()).or_default();
    if !moved.is_empty() {
        for (id, place) in all {
            places.entry(id).or_insert(place);
        }
    }
    places.extend(moved);
    for id in gone {
        places.remove(&id);
    }
    Ok((file, made))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCARE: &str = r#"{
  "format": "tickora-graph 0",
  "functions": {
    "door_scare": {
      "boxes": {
        "ask-w3np": {"ask": "is_hunting", "object": "creature-7hqa"},
        "do-c8rt": {"do": "play", "object": "sound-v5kd"},
        "do-k3f9": {"do": "put_out", "object": "spot_light-a2b3"},
        "wait-h6xs": {"wait": 1.5}
      },
      "wires": {
        "ask-w3np.no": "do-c8rt",
        "do-k3f9": "wait-h6xs",
        "start": "do-k3f9",
        "wait-h6xs": "ask-w3np"
      }
    }
  }
}
"#;
    const NAME: &str = "door_scare";

    fn scare() -> GraphFile {
        GraphFile::read(SCARE).unwrap().0
    }

    fn ids(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn done(file: &GraphFile, act: Act, rng: &mut Rng) -> (GraphFile, Vec<String>) {
        apply(file, NAME, &act, rng).unwrap()
    }

    #[test]
    fn a_graph_without_places_puts_no_two_boxes_on_top_of_each_other() {
        let places = placed(&scare(), NAME);
        assert_eq!(places.len(), 5);
        let spots: BTreeSet<[i64; 2]> = places.values().copied().collect();
        assert_eq!(spots.len(), 5);
        assert_eq!(places["start"], [0, 0]);
        assert_eq!(places["do-k3f9"], [COLUMN, 0]);
        assert_eq!(places["do-c8rt"], [4 * COLUMN, 0]);
        let mut file = scare();
        let function = file.functions.get_mut(NAME).unwrap();
        function.wires.remove("ask-w3np.no");
        function
            .wires
            .insert("start".to_string(), "do-c8rt".to_string());
        let places = placed(&file, NAME);
        let spots: BTreeSet<[i64; 2]> = places.values().copied().collect();
        assert_eq!(spots.len(), 5);
    }

    #[test]
    fn pasting_twice_gives_new_ids_and_the_same_wires_and_other_text_changes_nothing() {
        let mut rng = Rng::from_seed(7);
        let file = scare();
        let text = copy(&file, NAME, &ids(&["wait-h6xs", "ask-w3np", "do-c8rt"])).unwrap();
        let paste = Act::Paste {
            text: text.clone(),
            at: [0, 400],
        };
        let (once, first) = done(&file, paste.clone(), &mut rng);
        let (twice, second) = done(&once, paste, &mut rng);
        assert_eq!((first.len(), second.len()), (3, 3));
        assert!(first.iter().all(|id| !second.contains(id)));
        let function = &twice.functions[NAME];
        assert_eq!(function.boxes.len(), 10);
        assert_eq!(function.wires.len(), 8);
        for made in [&first, &second] {
            let wait = made.iter().find(|id| id.starts_with("wait-")).unwrap();
            let ask = made.iter().find(|id| id.starts_with("ask-")).unwrap();
            let play = made.iter().find(|id| id.starts_with("do-")).unwrap();
            assert_eq!(function.wires[wait], *ask);
            assert_eq!(function.wires[&format!("{ask}.no")], *play);
            assert_eq!(twice.places[NAME][wait][1], 400);
        }
        for bad in ["", "It is locked.", "{}", SCARE.trim_end_matches("}\n")] {
            let paste = Act::Paste {
                text: bad.to_string(),
                at: [0, 0],
            };
            assert!(apply(&file, NAME, &paste, &mut rng).is_err(), "{bad}");
        }
        let (read, warnings) = GraphFile::read(&twice.write()).unwrap();
        assert_eq!(read, twice);
        assert!(warnings.is_empty());
    }

    #[test]
    fn a_deleted_box_takes_its_wires_and_a_wire_cannot_lead_into_start_or_itself() {
        let mut rng = Rng::from_seed(3);
        let file = scare();
        let (after, _) = done(&file, Act::Delete(vec!["wait-h6xs".to_string()]), &mut rng);
        let function = &after.functions[NAME];
        assert_eq!(function.boxes.len(), 3);
        assert_eq!(function.wires.len(), 2);
        assert!(!after.places[NAME].contains_key("wait-h6xs"));
        assert_eq!(reached(function), ids(&["start", "do-k3f9"]));
        for (from, to) in [
            ("do-k3f9", "start"),
            ("do-k3f9", "do-k3f9"),
            ("do-k3f9.yes", "do-c8rt"),
            ("ask-w3np", "do-c8rt"),
            ("do-k3f9", "do-gone"),
        ] {
            let wire = Act::Wire {
                from: from.to_string(),
                to: to.to_string(),
            };
            assert!(apply(&file, NAME, &wire, &mut rng).is_err(), "{from} {to}");
        }
        let cut = Act::Rewire(vec![("wait-h6xs".to_string(), None)]);
        let (cut, _) = done(&file, cut, &mut rng);
        assert_eq!(cut.functions[NAME].wires.len(), 3);
    }

    #[test]
    fn a_number_keeps_its_point_and_a_wrong_one_is_told() {
        let wait = Step::Wait(Number::read("1.5").unwrap());
        assert_eq!(shown(&wait, Slot::Seconds), "1.5");
        let half = put(&wait, Slot::Seconds, "0.5").unwrap();
        assert_eq!(shown(&half, Slot::Seconds), "0.5");
        let two = put(&wait, Slot::Seconds, "2.0").unwrap();
        assert_eq!(shown(&two, Slot::Seconds), "2.0");
        assert_ne!(two, put(&wait, Slot::Seconds, "2").unwrap());
        for bad in ["", "soon", "-1", "1.555"] {
            assert!(put(&wait, Slot::Seconds, bad).is_err(), "{bad}");
        }
        let check = Step::Check {
            name: "levers".to_string(),
            is: Is::Equal,
            to: Given::Flag(true),
            missing: Given::Flag(false),
        };
        assert_eq!(shown(&check, Slot::To), "yes");
        let more = put(&check, Slot::Is, "is at least").unwrap();
        assert_eq!(shown(&more, Slot::To), "0");
        assert!(put(&more, Slot::To, "many").is_err());
        assert_eq!(shown(&put(&more, Slot::To, "2").unwrap(), Slot::To), "2");
    }

    #[test]
    fn a_cancel_box_stops_the_waits_of_this_object_or_of_all_and_keeps_its_function() {
        let one = Step::Cancel("rattle".to_string());
        assert_eq!(slots(&one), [Slot::Function, Slot::Of]);
        assert_eq!(shown(&one, Slot::Of), "this object");
        let all = put(&one, Slot::Of, "all objects").unwrap();
        assert_eq!(all, Step::CancelAll("rattle".to_string()));
        assert_eq!(shown(&all, Slot::Of), "all objects");
        let other = put(&all, Slot::Function, "scare").unwrap();
        assert_eq!(other, Step::CancelAll("scare".to_string()));
        assert_eq!(put(&all, Slot::Of, "this object").unwrap(), one);
        assert!(put(&all, Slot::Of, "nobody").is_err());
    }

    #[test]
    fn a_value_led_into_a_box_goes_with_the_box_and_is_copied_with_it() {
        let text = r#"{"format": "tickora-graph 0", "functions": {"door_scare": {
            "takes": [{"name": "lamp", "kind": "object"}],
            "boxes": {"do-aaaa": {"do": "put_out", "object": "me"}, "wait-bbbb": {"wait": 1}},
            "wires": {"start": "do-aaaa", "do-aaaa": "wait-bbbb"}}}}"#;
        let (file, _) = GraphFile::read(text).unwrap();
        let mut rng = Rng::from_seed(2);
        let feed = |entry: &str| Act::Feed {
            id: "do-aaaa".to_string(),
            entry: entry.to_string(),
            from: Some("start.lamp".to_string()),
        };
        assert!(apply(&file, NAME, &feed("seconds"), &mut rng).is_err());
        let (fed, _) = done(&file, feed("object"), &mut rng);
        assert_eq!(fed.functions[NAME].values["do-aaaa.object"], "start.lamp");
        let text = copy(&fed, NAME, &ids(&["do-aaaa"])).unwrap();
        let (twice, made) = done(&fed, Act::Paste { text, at: [0, 0] }, &mut rng);
        let copied = format!("{}.object", made[0]);
        assert_eq!(twice.functions[NAME].values[&copied], "start.lamp");
        let (without, _) = done(&twice, Act::Delete(vec!["do-aaaa".to_string()]), &mut rng);
        let left: Vec<&String> = without.functions[NAME].values.keys().collect();
        assert_eq!(left, [&copied]);
        let changed = Act::Put {
            id: made[0].clone(),
            step: Step::Say("x".to_string()),
        };
        let (changed, _) = done(&without, changed, &mut rng);
        assert!(changed.functions[NAME].values.is_empty());
    }

    #[test]
    fn a_thousand_random_acts_leave_a_file_that_reads_back_the_same() {
        let mut rng = Rng::from_seed(11);
        let mut file = scare();
        for round in 0..1_000 {
            let function = &file.functions[NAME];
            let boxes: Vec<String> = function.boxes.keys().cloned().collect();
            let pick = |rng: &mut Rng| boxes[rng.below(boxes.len() as u32) as usize].clone();
            let at = [i64::from(rng.below(2_000)), i64::from(rng.below(2_000))];
            let act = match rng.below(7) {
                _ if boxes.len() < 2 => Act::Add {
                    step: Step::Wait(Number::Whole(1)),
                    at,
                    from: vec![START.to_string()],
                    to: None,
                },
                0 => Act::Add {
                    step: Step::Say(format!("round {round}")),
                    at,
                    from: Vec::new(),
                    to: Some(pick(&mut rng)),
                },
                1 => Act::Wire {
                    from: pick(&mut rng),
                    to: pick(&mut rng),
                },
                2 => Act::Move(vec![(pick(&mut rng), at), (START.to_string(), at)]),
                3 if boxes.len() > 6 => Act::Delete(vec![pick(&mut rng), pick(&mut rng)]),
                4 => Act::Rewire(vec![(pick(&mut rng), Some(pick(&mut rng)))]),
                5 => Act::Paste {
                    text: copy(&file, NAME, &[pick(&mut rng), pick(&mut rng)].into()).unwrap(),
                    at,
                },
                _ => Act::Rewire(vec![(pick(&mut rng), None)]),
            };
            if function.boxes.len() > 200 {
                let (smaller, _) = done(&file, Act::Delete(boxes[..150].to_vec()), &mut rng);
                file = smaller;
                continue;
            }
            if let Ok((after, _)) = apply(&file, NAME, &act, &mut rng) {
                file = after;
            }
            let written = file.write();
            let (read, _) = GraphFile::read(&written).unwrap();
            assert_eq!(read.write(), written, "round {round}");
            let function = &file.functions[NAME];
            for (from, to) in &function.wires {
                assert!(function.boxes.contains_key(to), "round {round}");
                assert!(source(from) == START || function.boxes.contains_key(source(from)));
            }
        }
    }
}
