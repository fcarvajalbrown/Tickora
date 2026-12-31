use std::collections::{BTreeMap, BTreeSet};

use tickora_core::rng::Rng;
use tickora_project::graph::{
    EXITS, FARTHEST_PLACE, FASTEST, Function, Given, GraphBox, GraphFile, Is, LONGEST_BLEND,
    LONGEST_NAME, LONGEST_SAID, MOST_BOXES, Number, START, Step,
};
use tickora_project::{Hundredths, ObjectId};

pub const COLUMN: i64 = 220;
pub const ROW: i64 = 120;
pub const COPIED: &str = "copied";
const OF_ME: &str = "this object";
const OF_ALL: &str = "all objects";
const YES: &str = "yes";
const NO: &str = "no";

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
    Animation,
    Repeats,
    Speed,
    InStep,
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
            Slot::Animation => "plays",
            Slot::Repeats => "repeats",
            Slot::Speed => "speed %",
            Slot::InStep => "in step",
        }
    }
}

pub fn whose_waits() -> [&'static str; 2] {
    [OF_ME, OF_ALL]
}

pub fn yes_or_no() -> [&'static str; 2] {
    [YES, NO]
}

fn flag(text: &str) -> Result<bool, String> {
    match text {
        YES => Ok(true),
        NO => Ok(false),
        _ => Err(format!("{text:?} is neither yes nor no")),
    }
}

fn flag_shown(flag: bool) -> String {
    if flag { YES } else { NO }.to_string()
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
    } else {
        vec![None]
    }
}

pub fn is_a_name(name: &str) -> bool {
    let starts_well = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let known = |c: char| c.is_ascii_alphanumeric() || c == '_';
    starts_well && name.len() <= LONGEST_NAME && name.chars().all(known)
}

pub fn shown_value(given: &Given) -> String {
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
        Step::Wait(_) | Step::Blend(_) => vec![Slot::Seconds],
        Step::Play { .. } => vec![Slot::Animation, Slot::Repeats, Slot::Speed, Slot::InStep],
        Step::Say(_) => vec![Slot::Said],
        Step::Run(_) => vec![Slot::Function],
        Step::Cancel(_) | Step::CancelAll(_) => vec![Slot::Function, Slot::Of],
    }
}

pub fn shown(step: &Step, slot: Slot) -> String {
    match (step, slot) {
        (Step::Wait(seconds) | Step::Blend(seconds), Slot::Seconds) => seconds.to_string(),
        (Step::Play { animation, .. }, Slot::Animation) => animation.clone(),
        (Step::Play { is_loop, .. }, Slot::Repeats) => flag_shown(*is_loop),
        (Step::Play { speed, .. }, Slot::Speed) => speed.to_string(),
        (Step::Play { by_steps, .. }, Slot::InStep) => flag_shown(*by_steps),
        (Step::Say(said), Slot::Said) => said.clone(),
        (Step::Do { object, .. } | Step::Ask { object, .. }, Slot::Object) => object.clone(),
        (Step::Do { action, .. }, Slot::Does) => action.clone(),
        (Step::Ask { reading, .. }, Slot::Asks) => reading.clone(),
        (Step::Cancel(_), Slot::Of) => OF_ME.to_string(),
        (Step::CancelAll(_), Slot::Of) => OF_ALL.to_string(),
        (
            Step::Run(function) | Step::Cancel(function) | Step::CancelAll(function),
            Slot::Function,
        ) => function.clone(),
        (
            Step::Check { name, .. } | Step::Set { name, .. } | Step::Add { name, .. },
            Slot::Name,
        ) => name.clone(),
        (Step::Check { is, .. }, Slot::Is) => way(*is).to_string(),
        (
            Step::Ask {
                compared: Some((is, _)),
                ..
            },
            Slot::Is,
        ) => way(*is).to_string(),
        (Step::Check { to, .. } | Step::Set { to, .. }, Slot::To) => shown_value(to),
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
        (Step::Blend(seconds), Slot::Seconds) => {
            let read = number(text)?;
            if !(Hundredths::ZERO..=LONGEST_BLEND).contains(&read.hundredths()) {
                return Err(format!("A blend lasts from 0 to {LONGEST_BLEND} seconds"));
            }
            *seconds = read;
        }
        (Step::Play { animation, .. }, Slot::Animation) => *animation = kept_name(text)?,
        (Step::Play { is_loop, .. }, Slot::Repeats) => *is_loop = flag(text)?,
        (Step::Play { by_steps, .. }, Slot::InStep) => *by_steps = flag(text)?,
        (Step::Play { speed, .. }, Slot::Speed) => {
            let read = number(text)?;
            if !(Hundredths::whole(1)..=FASTEST).contains(&read.hundredths()) {
                return Err(format!("A speed is from 1 to {FASTEST} percent"));
            }
            *speed = read;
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
        (
            Step::Run(function) | Step::Cancel(function) | Step::CancelAll(function),
            Slot::Function,
        ) => {
            if !is_a_name(text.trim()) {
                return Err(format!(
                    "{text:?} is no name of a function: letters, digits and _"
                ));
            }
            *function = text.trim().to_string();
        }
        (
            Step::Check { name, .. } | Step::Set { name, .. } | Step::Add { name, .. },
            Slot::Name,
        ) => {
            *name = kept_name(text)?;
        }
        (Step::Check { is, to, .. }, Slot::Is) => {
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
        (Step::Check { to, is, .. }, Slot::To) => {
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
            if let Some(to) = to {
                let from = key(&id, exits(Some(step))[0]);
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
        }
        Act::Put { id, step } => {
            let one = function
                .boxes
                .get_mut(id)
                .ok_or("The box is no longer there")?;
            one.step = step.clone();
            drop_stale_wires(function, id);
        }
        Act::NewFunction(_) | Act::RemoveFunction | Act::Paste { .. } => {}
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
