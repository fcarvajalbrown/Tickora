use tickora_core::debugging::{Mark, Spot};
use tickora_project::graph::GraphFile;

use crate::lines_that_run;

pub const STOPS_AT_MARKS: bool = cfg!(feature = "live-debugging");

const NO_LINE: &str = "Nothing runs on that line or below it, so the game cannot stop there";
const MISTAKE: &str = "The script has a mistake, so its lines cannot be marked yet";

pub fn has_box(text: &str, function: &str, id: &str) -> bool {
    match GraphFile::read(text) {
        Ok((graph, _)) => {
            let function = graph.functions.get(function);
            function.is_some_and(|function| function.boxes.contains_key(id))
        }
        Err(_) => true,
    }
}

pub fn where_it_stops(mark: &Mark, text: &str) -> Result<Mark, String> {
    match &mark.spot {
        Spot::Line(line) => {
            let lines = lines_that_run(text).ok_or(MISTAKE)?;
            let line = *lines.range(line..).next().ok_or(NO_LINE)?;
            Ok(Mark::line(&mark.file, line))
        }
        Spot::Box { function, id } if has_box(text, function, id) => Ok(mark.clone()),
        Spot::Box { function, id } => Err(format!("{} has no box {id} in {function}", mark.file)),
    }
}
