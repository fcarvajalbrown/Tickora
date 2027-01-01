use std::collections::{BTreeMap, BTreeSet};

use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_project::graph::{
    EXITS, FARTHEST_PLACE, Function, Given, GraphBox, GraphFile, Input, Is, MOST_BOXES,
    MOST_INPUTS, Run, START, Sort, Step, is_a_name_of_a_function, name_of_an_input, of_an_input,
};
use tickora_project::kind_file::kind_file;
use tickora_project::{
    Command, Edit, Field, Line, ObjectId, Project, is_graph, is_shared, level_of,
};

use crate::renaming::{Followed, may_name};
use crate::rows::Script;
use crate::{Language, uses};

const APART: i64 = 220;
const RESULT: &str = "result";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reshape {
    Take(Input),
    TakeNoMore(String),
    Give(Option<Sort>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadeFunction {
    pub graph: GraphFile,
    pub run: String,
}

struct Cut<'a> {
    from: &'a Function,
    chosen: &'a BTreeSet<String>,
}

fn is_in_reach(file: &AssetPath, other: &AssetPath) -> bool {
    is_shared(file.as_str()) || level_of(file) == level_of(other)
}

fn graph_of_text(text: &str) -> Option<GraphFile> {
    GraphFile::read(text).ok().map(|(graph, _)| graph)
}

fn read(project: &Project, file: &AssetPath) -> Result<GraphFile, String> {
    let text = project.script(file);
    let text = text.ok_or_else(|| format!("there is no graph {file}"))?;
    let (graph, _) = GraphFile::read(text).map_err(|reason| format!("{file}: {reason}"))?;
    Ok(graph)
}

fn gone(file: &AssetPath, function: &str) -> String {
    format!("{file} has no function {function:?}")
}

pub fn names_beside(project: &Project, file: &AssetPath) -> BTreeSet<String> {
    let language = Language::new(|_| {});
    let sees = |other: &AssetPath| is_in_reach(file, other) || is_shared(other.as_str());
    let texts = project.functions().filter(|(other, _)| sees(other));
    let functions = texts.filter_map(|(other, text)| {
        let read = uses::functions(&language, other.as_str(), text);
        read.ok()
    });
    functions.flatten().map(|function| function.name).collect()
}

pub fn free_name(project: &Project, file: &AssetPath, name: &str) -> Result<(), String> {
    if !is_a_name_of_a_function(name) {
        return Err(format!(
            "{name:?} is no name for a function: letters, digits and _, like door_scare"
        ));
    }
    if names_beside(project, file).contains(name) {
        return Err(format!("There is a function {name} already"));
    }
    Ok(())
}

fn with_new_name(graph: &mut GraphFile, [old, new]: [&str; 2]) {
    let boxes = graph.functions.values_mut();
    for one in boxes.flat_map(|function| function.boxes.values_mut()) {
        match &mut one.step {
            Step::Run(Run { function, .. })
            | Step::Cancel(function)
            | Step::CancelAll(function)
                if *function == old =>
            {
                *function = new.to_string();
            }
            _ => {}
        }
    }
}

fn with_new_runs(lines: &[Line], [old, new]: [&str; 2]) -> Result<Option<Vec<Line>>, String> {
    if lines.iter().all(|line| line.run() != old) {
        return Ok(None);
    }
    let lines = lines.iter().cloned().map(|line| {
        if line.run() == old {
            line.with_run(new)
        } else {
            Ok(line)
        }
    });
    lines.collect::<Result<Vec<Line>, String>>().map(Some)
}

fn follow_in_levels(
    project: &Project,
    file: &AssetPath,
    names: [&str; 2],
    found: &mut Followed,
) -> Result<(), String> {
    let kinds = project.kinds();
    let own = level_of(file);
    let is_seen = |level: &AssetPath| is_shared(file.as_str()) || own.as_ref() == Some(level);
    for (place, level) in project.levels().filter(|(place, _)| is_seen(place)) {
        let mut edits = Vec::new();
        if let Some(lines) = with_new_runs(level.on(), names)? {
            edits.push(Edit::On(lines));
        }
        for object in level.objects() {
            if let Some(lines) = with_new_runs(object.on(), names)? {
                edits.push(Edit::Change(object.id().clone(), Field::On(lines)));
            }
        }
        if !edits.is_empty() && level.no_longer_played(kinds).is_some() {
            found.by_hand.push(place.to_string());
            continue;
        }
        let commands = edits.into_iter().map(|edit| Command::new(place, edit));
        found.commands.extend(commands);
    }
    for kind in kinds.iter() {
        if is_shared(file.as_str()) && kind.on().iter().any(|line| line.run() == names[0]) {
            found.by_hand.push(kind_file(kind.name()));
        }
    }
    Ok(())
}

pub fn renaming(
    project: &Project,
    file: &AssetPath,
    old: &str,
    new: &str,
) -> Result<Followed, String> {
    if !read(project, file)?.functions.contains_key(old) {
        return Err(gone(file, old));
    }
    free_name(project, file, new)?;
    let names = [old, new];
    let mut found = Followed::default();
    for (other, text) in project.functions() {
        if !is_in_reach(file, other) {
            if is_shared(other.as_str()) && may_name(text, old) {
                found.by_hand.push(other.to_string());
            }
            continue;
        }
        let after = if is_graph(other.as_str()) {
            graph_of_text(text).map(|before| {
                let mut graph = before.clone();
                with_new_name(&mut graph, names);
                if other == file {
                    if let Some(function) = graph.functions.remove(old) {
                        graph.functions.insert(new.to_string(), function);
                    }
                    if let Some(places) = graph.places.remove(old) {
                        graph.places.insert(new.to_string(), places);
                    }
                }
                if graph == before {
                    text.to_string()
                } else {
                    graph.write()
                }
            })
        } else {
            let script = Script::read(other.as_str(), text).and_then(|mut script| {
                script.call_functions(|name| (name == old).then(|| new.to_string()))?;
                Ok(script.into_text())
            });
            script.ok()
        };
        let after = after.unwrap_or_else(|| text.to_string());
        let is_left = if is_graph(other.as_str()) {
            graph_of_text(&after).is_none() && may_name(&after, old)
        } else {
            may_name(&after, old)
        };
        if is_left {
            found.by_hand.push(other.to_string());
        }
        if after != text {
            found
                .commands
                .push(Command::new(other, Edit::Script(Some(after))));
        }
    }
    follow_in_levels(project, file, names, &mut found)?;
    Ok(found)
}

fn reshape_callers(graph: &mut GraphFile, name: &str, change: &Reshape) {
    for function in graph.functions.values_mut() {
        for (id, one) in &mut function.boxes {
            let Step::Run(run) = &mut one.step else {
                continue;
            };
            if run.function != name {
                continue;
            }
            match change {
                Reshape::Take(input) => {
                    let first = || input.sort.first_value();
                    run.with.entry(input.name.clone()).or_insert_with(first);
                }
                Reshape::TakeNoMore(input) => {
                    run.with.remove(input);
                    function.values.remove(&format!("{id}.{input}"));
                }
                Reshape::Give(_) => {}
            }
        }
    }
}

pub fn reshaped(
    project: &Project,
    file: &AssetPath,
    name: &str,
    change: &Reshape,
) -> Result<Followed, String> {
    let own = read(project, file)?;
    let mut function = own
        .functions
        .get(name)
        .cloned()
        .ok_or_else(|| gone(file, name))?;
    match change {
        Reshape::Take(input) => {
            if !is_a_name_of_a_function(&input.name) {
                return Err(format!(
                    "{:?} is no name for a value: letters, digits and _, like lamp",
                    input.name
                ));
            }
            if function.takes.iter().any(|known| known.name == input.name) {
                return Err(format!("{name} takes {} already", input.name));
            }
            if function.takes.len() == MOST_INPUTS {
                return Err(format!("A function takes up to {MOST_INPUTS} values"));
            }
            function.takes.push(input.clone());
        }
        Reshape::TakeNoMore(input) => {
            let source = of_an_input(input);
            function.takes.retain(|known| known.name != *input);
            function.values.retain(|_, from| *from != source);
        }
        Reshape::Give(sort) => function.gives = *sort,
    }
    let mut found = Followed::default();
    for (other, text) in project.functions() {
        let is_seen = is_in_reach(file, other) || is_shared(other.as_str());
        if !is_seen {
            continue;
        }
        if !is_graph(other.as_str()) {
            if !matches!(change, Reshape::Give(_)) && may_name(text, name) {
                found.by_hand.push(other.to_string());
            }
            continue;
        }
        let Some(before) = graph_of_text(text) else {
            continue;
        };
        let mut graph = before.clone();
        if other == file {
            graph.functions.insert(name.to_string(), function.clone());
        }
        reshape_callers(&mut graph, name, change);
        if graph != before {
            let edit = Edit::Script(Some(graph.write()));
            found.commands.push(Command::new(other, edit));
        }
    }
    Ok(found)
}

pub fn what_it_gives(project: &Project, file: &AssetPath, function: &str) -> Option<Sort> {
    let graphs = project.graphs();
    let seen = graphs.filter(|(other, _)| is_in_reach(file, other) || is_shared(other.as_str()));
    let mut read = seen.filter_map(|(_, text)| graph_of_text(text));
    read.find_map(|graph| graph.functions.get(function)?.gives)
}

fn source(wire: &str) -> &str {
    wire.split('.').next().unwrap_or(wire)
}

fn exits(id: &str, one: &GraphBox) -> Vec<String> {
    if one.step.has_two_exits() {
        EXITS.iter().map(|exit| format!("{id}.{exit}")).collect()
    } else {
        vec![id.to_string()]
    }
}

fn waits(one: &GraphBox) -> bool {
    match &one.step {
        Step::Wait(_) => true,
        Step::Run(run) => run.until_done,
        _ => false,
    }
}

impl Cut<'_> {
    fn has(&self, id: &str) -> bool {
        self.chosen.contains(id)
    }

    fn first(&self) -> Result<String, String> {
        let wires = self.from.wires.iter();
        let led_into: BTreeSet<&str> = wires
            .filter(|(from, to)| !self.has(source(from)) && self.has(to))
            .map(|(_, to)| to.as_str())
            .collect();
        let is_led_into = |id: &str| {
            let mut wires = self.from.wires.iter();
            wires.any(|(from, to)| to == id && self.has(source(from)))
        };
        let firsts: BTreeSet<&str> = if led_into.is_empty() {
            let ids = self.chosen.iter().map(String::as_str);
            ids.filter(|id| !is_led_into(id)).collect()
        } else {
            led_into
        };
        let mut firsts = firsts.into_iter();
        match (firsts.next(), firsts.next()) {
            (Some(first), None) => Ok(first.to_string()),
            (None, _) => Err("These boxes have no first one, so no function begins".to_string()),
            _ => Err(
                "Wires lead into more than one of these boxes; a function begins at one"
                    .to_string(),
            ),
        }
    }

    fn ways_out(&self) -> Result<Vec<Option<String>>, String> {
        let mut ways: BTreeSet<Option<String>> = BTreeSet::new();
        for id in self.chosen {
            for exit in exits(id, &self.from.boxes[id]) {
                let to = self.from.wires.get(&exit);
                if to.is_none_or(|to| !self.has(to)) {
                    ways.insert(to.cloned());
                }
            }
        }
        if ways.len() > 2 {
            return Err(
                "These boxes lead on to more than two places; a function has two at most"
                    .to_string(),
            );
        }
        Ok(ways.into_iter().rev().collect())
    }
}

fn check_the_choice(from: &Function, chosen: &BTreeSet<String>) -> Result<(), String> {
    if chosen.is_empty() {
        return Err("Choose the boxes first".to_string());
    }
    for id in chosen {
        let one = from.boxes.get(id);
        let one = one.ok_or_else(|| format!("There is no box {id}"))?;
        if matches!(one.step, Step::Give(_)) {
            return Err(format!(
                "Box {id} gives the value of this function, so it has to stay here"
            ));
        }
    }
    for (to, by) in &from.values {
        if chosen.contains(by) && !chosen.contains(source(to)) {
            return Err(format!(
                "Box {} needs what box {by} gives; choose both or none",
                source(to)
            ));
        }
    }
    Ok(())
}

fn named_apart(wanted: &str, takes: &[Input]) -> String {
    let is_free = |name: &String| takes.iter().all(|input| input.name != *name);
    let others = (2..).map(|at| format!("{wanted}_{at}"));
    let mut names = std::iter::once(wanted.to_string()).chain(others);
    names.find(is_free).unwrap_or_default()
}

fn hand_over(
    from: &Function,
    chosen: &BTreeSet<String>,
    gives: impl Fn(&str) -> Option<Sort>,
    made: &mut Function,
) -> Result<BTreeMap<String, String>, String> {
    let mut known: BTreeMap<&str, String> = BTreeMap::new();
    for input in &from.takes {
        let source = of_an_input(&input.name);
        if let Some((_, by)) = from
            .values
            .iter()
            .find(|(to, by)| **by == source && chosen.contains(self::source(to)))
        {
            known.insert(by, input.name.clone());
            made.takes.push(input.clone());
        }
    }
    for (to, by) in &from.values {
        if !chosen.contains(source(to)) {
            continue;
        }
        if chosen.contains(by) {
            made.values.insert(to.clone(), by.clone());
            continue;
        }
        let name = match known.get(by.as_str()) {
            Some(name) => name.clone(),
            None if name_of_an_input(by).is_some() => {
                return Err(format!("This function takes no value for {to}"));
            }
            None => {
                let sort = from.boxes.get(by).and_then(|one| match &one.step {
                    Step::Run(run) => gives(&run.function),
                    _ => None,
                });
                let sort = sort.ok_or_else(|| format!("Box {by} gives no value for {to}"))?;
                let name = named_apart(RESULT, &made.takes);
                made.takes.push(Input {
                    name: name.clone(),
                    sort,
                });
                known.insert(by, name.clone());
                name
            }
        };
        made.values.insert(to.clone(), of_an_input(&name));
    }
    if made.takes.len() > MOST_INPUTS {
        return Err(format!(
            "These boxes need {} values from outside; a function takes up to {MOST_INPUTS}",
            made.takes.len()
        ));
    }
    let handed = known.into_iter();
    Ok(handed.map(|(by, name)| (name, by.to_string())).collect())
}

fn fresh(kind: &str, function: &Function, rng: &mut Rng) -> String {
    let taken = |id: &ObjectId| function.boxes.contains_key(id.as_str());
    ObjectId::fresh(kind, rng, taken).to_string()
}

fn moved(place: [i64; 2], by: [i64; 2]) -> [i64; 2] {
    let moved = [place[0] + by[0], place[1] + by[1]];
    moved.map(|at| at.clamp(-FARTHEST_PLACE, FARTHEST_PLACE))
}

pub fn made_of(
    graph: &GraphFile,
    name: &str,
    chosen: &BTreeSet<String>,
    new: &str,
    gives: impl Fn(&str) -> Option<Sort>,
    rng: &mut Rng,
) -> Result<MadeFunction, String> {
    let from = graph.functions.get(name);
    let from = from.ok_or("The function is no longer there")?;
    check_the_choice(from, chosen)?;
    let cut = Cut { from, chosen };
    let first = cut.first()?;
    let ways = cut.ways_out()?;
    let has_two_ways = ways.len() == 2;

    let mut made = Function::default();
    let handed = hand_over(from, chosen, gives, &mut made)?;
    made.wires.insert(START.to_string(), first.clone());
    for id in chosen {
        made.boxes.insert(id.clone(), from.boxes[id].clone());
    }
    for (by, to) in &from.wires {
        if cut.has(source(by)) && cut.has(to) {
            made.wires.insert(by.clone(), to.clone());
        }
    }
    let mut answers = Vec::new();
    if has_two_ways {
        made.gives = Some(Sort::YesOrNo);
        for (way, answer) in ways.iter().zip([true, false]) {
            let give = fresh("give", &made, rng);
            made.boxes
                .insert(give.clone(), Step::Give(Given::Flag(answer)).into());
            for id in chosen {
                for exit in exits(id, &from.boxes[id]) {
                    let to = from.wires.get(&exit);
                    if to == way.as_ref() {
                        made.wires.insert(exit, give.clone());
                    }
                }
            }
            answers.push(give);
        }
    }
    if made.boxes.len() > MOST_BOXES {
        return Err(format!("A function has up to {MOST_BOXES} boxes"));
    }

    let mut left = from.clone();
    left.boxes.retain(|id, _| !cut.has(id));
    left.wires.retain(|by, _| !cut.has(source(by)));
    left.values.retain(|to, _| !cut.has(source(to)));
    let mut run = Run::from(new.to_string());
    run.until_done = chosen.iter().any(|id| waits(&from.boxes[id]));
    for input in &made.takes {
        run.with
            .insert(input.name.clone(), input.sort.first_value());
    }
    let run_id = fresh("run", from, rng);
    for (input, by) in handed {
        left.values.insert(format!("{run_id}.{input}"), by);
    }
    for to in left.wires.values_mut() {
        if *to == first {
            to.clone_from(&run_id);
        }
    }
    left.boxes.insert(run_id.clone(), Step::Run(run).into());
    let mut compare_id = None;
    if has_two_ways {
        let id = fresh("compare", from, rng);
        let asks = Step::Compare {
            value: Given::Flag(true),
            is: Is::Equal,
            to: Given::Flag(true),
        };
        left.boxes.insert(id.clone(), asks.into());
        left.wires.insert(run_id.clone(), id.clone());
        left.values.insert(format!("{id}.compare"), run_id.clone());
        for (way, exit) in ways.iter().zip(EXITS) {
            if let Some(to) = way {
                left.wires.insert(format!("{id}.{exit}"), to.clone());
            }
        }
        compare_id = Some(id);
    } else if let Some(Some(to)) = ways.first() {
        left.wires.insert(run_id.clone(), to.clone());
    }

    let mut graph = graph.clone();
    if let Some(places) = graph.places.get_mut(name) {
        let of_chosen = chosen.iter().filter_map(|id| places.remove(id));
        let of_chosen: Vec<[i64; 2]> = of_chosen.collect();
        let least = |at: usize| of_chosen.iter().map(|place| place[at]).min().unwrap_or(0);
        let most = of_chosen.iter().map(|place| place[0]).max().unwrap_or(0);
        let corner = [least(0), least(1)];
        places.insert(run_id.clone(), corner);
        if let Some(id) = compare_id {
            places.insert(id, moved(corner, [APART, 0]));
        }
        let by = [APART - corner[0], -corner[1]];
        let mut inside: BTreeMap<String, [i64; 2]> = BTreeMap::new();
        if of_chosen.len() == chosen.len() {
            let pairs = chosen.iter().zip(&of_chosen);
            inside.extend(pairs.map(|(id, place)| (id.clone(), moved(*place, by))));
            inside.insert(START.to_string(), [0, 0]);
            for (row, give) in answers.iter().enumerate() {
                let place = [most + APART, corner[1] + row as i64 * APART / 2];
                inside.insert(give.clone(), moved(place, by));
            }
        }
        graph.places.insert(new.to_string(), inside);
    }
    graph.functions.insert(name.to_string(), left);
    graph.functions.insert(new.to_string(), made);
    Ok(MadeFunction { graph, run: run_id })
}
