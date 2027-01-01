use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tickora_core::debugging::{Debugger, Mark, Order};
use tickora_link::{Debug, Debugged, Debugging};
use tickora_script::{STOPS_AT_MARKS, where_it_stops};

use crate::desk::Desk;
use crate::editing::from_json;
use crate::session::Session;
use crate::tools::{Args, only, tool, typed};

const LOOK: &str = "look";
const MARK: &str = "mark";
const TAKE_AWAY: &str = "take_away";
const SAY: &str = "say";
const GAME: &str = "game";
const IN_THE_EDITOR: &str = "editor";
const ALONE: &str = "alone";
const KEYS: [&str; 9] = [
    "do", GAME, "file", "line", "function", "box", "say", "object", "rows",
];
const NO_MARKS: &str = "this server was built without marks: build it with --features live-debugging, as the .mcp.json of a new game does";
const MOVED_BY_STEPS: &str = "the game you play alone moves only with tickora_step: give its ticks there, and a line of the console as one of its inputs";
const MOST_ROWS_TOLD: u64 = 500;
const USUAL_ROWS: u64 = 50;
const ARRIVES_WITHIN: Duration = Duration::from_secs(2);
const A_TICK_ARRIVES_WITHIN: Duration = Duration::from_secs(30);
const LOOKS_EVERY: Duration = Duration::from_millis(50);
const NO_EDITOR: &str = "no Tickora editor has this project open, so there is no running game to look into. Open it in the game's own editor (cargo editor in its folder) and start it with tickora_play";

pub(crate) fn tools() -> Vec<Value> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let all: Vec<&str> = [LOOK, MARK, TAKE_AWAY, SAY]
        .into_iter()
        .chain(Order::names())
        .collect();
    vec![tool(
        "tickora_debug",
        "Look into the game that plays in the 3D view of the open Tickora editor, as its Debugger panel does. look tells ran, the events and functions that ran, newest first, with object, tick and how often; values, what scripts keep, the items, the meters and with object its readings; marks; and now, where the game stands. mark makes the game stand still when a line of a script (file and line) or a box of a graph (file, function and box) is reached; take_away takes the mark back. A line where nothing runs gives the mark to the next one that does. While it stands: step_into, or next_line, its older name, goes to the next line or box, also into a function that is called; step_over goes to the next one with no more callers than now, past what is called, unless a mark is in there; line_before goes back by one, next_tick lets one sixtieth of a second pass, go_on runs to the next mark. stand_still stops it at once. The tick in which a mark is reached is finished before the game stands, so now has the values at that line, and values those at the end of the tick. say gives a line of the developer console, such as \"value bangs 3\" or \"act door-n7qe open\"; it is recorded, and done in the next tick. Marks are kept for the person too, outside the levels. With game \"alone\" all this is about the game you play yourself with tickora_step, without an editor: mark and take_away change its marks, which stay through tickora_reset, tickora_step ends at them, step_into, step_over, line_before and go_on walk through the tick in which it stands, and past its end the next tickora_step goes on to where they lead. There ran is listed only while it has a mark, and stand_still, next_tick and say are not needed.",
        json!({
            "do": { "type": "string", "enum": all, "default": LOOK },
            "game": { "type": "string", "enum": [IN_THE_EDITOR, ALONE], "default": IN_THE_EDITOR, "description": "Which game: the one that plays in the editor, or the one you play alone with tickora_step." },
            "file": text("With mark and take_away: the script or graph, such as levels/cellar.rhai."),
            "line": { "type": "integer", "minimum": 1, "description": "With mark and take_away: the line of the script, from 1." },
            "function": text("With a box: the function of the graph."),
            "box": text("With mark and take_away: the id of the box in the graph."),
            "say": text("With say: the line for the console."),
            "object": text("The id of an object: its readings are told, and only what ran for it."),
            "rows": { "type": "integer", "minimum": 1, "maximum": MOST_ROWS_TOLD, "default": USUAL_ROWS, "description": "How many rows of ran are told at most." },
        }),
        &[],
    )]
}

pub(crate) fn call(desk: &mut Desk, name: &str, args: &Args) -> Option<Result<Value, String>> {
    (name == "tickora_debug").then(|| debug(desk, args))
}

fn asked(args: &Args) -> Result<Debug, String> {
    let name: Option<String> = typed(args, "do")?;
    let name = name.as_deref().unwrap_or(LOOK);
    let of_a_mark = ["file", "line", "function", "box"];
    let is_about_a_mark = [MARK, TAKE_AWAY].contains(&name);
    let strange = of_a_mark.iter().find(|key| args.contains_key(**key));
    if let Some(key) = strange.filter(|_| !is_about_a_mark) {
        return Err(format!("{key} goes with do \"mark\" or \"take_away\""));
    }
    if name != SAY && args.contains_key("say") {
        return Err("say goes with do \"say\"".to_string());
    }
    if is_about_a_mark {
        let file: String = typed(args, "file")?.ok_or("a mark needs a file")?;
        let (line, function, id): (Option<usize>, Option<String>, Option<String>) = (
            typed(args, "line")?,
            typed(args, "function")?,
            typed(args, "box")?,
        );
        let mark = match (line, function, id) {
            (Some(line), None, None) => Mark::line(&file, line),
            (None, Some(function), Some(id)) => Mark::of_a_box(&file, &function, &id),
            _ => return Err("a mark needs a line, or a function and a box".to_string()),
        };
        return Ok(if name == MARK {
            Debug::Mark(mark)
        } else {
            Debug::TakeAway(mark)
        });
    }
    match name {
        LOOK => Ok(Debug::Look),
        SAY => {
            let said: Option<String> = typed(args, "say")?;
            Ok(Debug::Say(said.ok_or("say needs a line in say")?))
        }
        other => Order::named(other)
            .map(Debug::Order)
            .ok_or_else(|| format!("{other:?} is not something tickora_debug does")),
    }
}

fn patience(what: &Debug) -> Duration {
    match what {
        Debug::Order(Order::NextTick) => A_TICK_ARRIVES_WITHIN,
        _ => ARRIVES_WITHIN,
    }
}

fn is_still_going(told: &Value, what: &Debug) -> bool {
    match what {
        Debug::Order(_) => told["on_its_way"] == true,
        Debug::Say(_) => told["said"].is_null() && told["refused"].is_null(),
        _ => false,
    }
}

struct Wanted {
    what: Debug,
    about: Option<String>,
    rows: usize,
}

fn wanted(args: &Args) -> Result<Wanted, String> {
    only(args, &KEYS)?;
    let game: Option<String> = typed(args, GAME)?;
    let game = game.as_deref().unwrap_or(IN_THE_EDITOR);
    if ![IN_THE_EDITOR, ALONE].contains(&game) {
        return Err(format!("game is {IN_THE_EDITOR:?} or {ALONE:?}"));
    }
    let what = asked(args)?;
    let rows: u64 = typed(args, "rows")?.unwrap_or(USUAL_ROWS);
    if !(1..=MOST_ROWS_TOLD).contains(&rows) {
        return Err(format!("rows is from 1 to {MOST_ROWS_TOLD}"));
    }
    Ok(Wanted {
        what,
        about: typed(args, "object")?,
        rows: usize::try_from(rows).unwrap_or(usize::MAX),
    })
}

fn shown(mut told: Value, about: Option<&str>, rows: usize) -> Value {
    if let Some(told) = told.as_object_mut() {
        told.remove("ok");
    }
    if let Some(ran) = told["ran"].as_array_mut() {
        if let Some(about) = about {
            ran.retain(|row| row["object"] == about);
        }
        ran.truncate(rows);
    }
    told
}

pub(crate) fn is_alone(args: &Args) -> bool {
    args.get(GAME).is_some_and(|game| game == ALONE)
}

pub(crate) fn stands_at(debugger: &Debugger) -> Option<Value> {
    let told = Debugged {
        now: Some(debugger.now()?),
        ..Debugged::default()
    };
    Some(from_json(&told.to_json())["now"].take())
}

pub(crate) fn alone(session: &Session, args: &Args) -> Result<Value, String> {
    let Wanted { what, about, rows } = wanted(args)?;
    let host = session.live()?;
    let mut debugger = session.debugger().borrow_mut();
    match what {
        Debug::Look => {}
        Debug::Order(Order::Stand | Order::NextTick) | Debug::Say(_) => {
            return Err(MOVED_BY_STEPS.to_string());
        }
        Debug::Mark(_) | Debug::Order(_) if !STOPS_AT_MARKS => {
            return Err(NO_MARKS.to_string());
        }
        Debug::Mark(mark) => {
            let text = host.script(&mark.file);
            let text = text.ok_or_else(|| {
                format!("{} is no script or graph of the game you play", mark.file)
            })?;
            debugger.mark(where_it_stops(&mark, &text)?);
        }
        Debug::TakeAway(mark) if debugger.take_away(&mark) => {}
        Debug::TakeAway(_) => return Err("there is no such mark".to_string()),
        Debug::Order(order) => debugger.follow(order),
    }
    let told = Debugged {
        is_playing: true,
        stands: debugger.stands(),
        is_on_its_way: debugger.is_on_its_way(),
        ticks: host.tick(),
        now: debugger.now(),
        ran: debugger.rows(),
        marks: debugger.marks().iter().cloned().collect(),
        values: host.values(about.as_deref()),
        answer: None,
    };
    Ok(shown(from_json(&told.to_json()), about.as_deref(), rows))
}

fn debug(desk: &mut Desk, args: &Args) -> Result<Value, String> {
    let Wanted { what, about, rows } = wanted(args)?;
    let open = desk.project()?;
    if !open.is_linked() {
        return Err(NO_EDITOR.to_string());
    }
    let mut asked = Debugging {
        what: what.clone(),
        about: about.clone(),
    };
    let until = Instant::now() + patience(&what);
    let mut told = from_json(&open.debug(&asked)?);
    asked.what = Debug::Look;
    while is_still_going(&told, &what) && told["stands"] == false && Instant::now() < until {
        std::thread::sleep(LOOKS_EVERY);
        told = from_json(&open.debug(&asked)?);
    }
    Ok(shown(told, about.as_deref(), rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(args: &Value) -> Result<Debug, String> {
        asked(args.as_object().unwrap())
    }

    #[test]
    fn an_agent_names_a_line_or_a_box_and_nothing_between() {
        let line = json!({ "do": "mark", "file": "levels/a.rhai", "line": 3 });
        assert_eq!(of(&line), Ok(Debug::Mark(Mark::line("levels/a.rhai", 3))));
        let drawn =
            json!({ "do": "take_away", "file": "a.graph.json", "function": "f", "box": "say-a" });
        let mark = Mark::of_a_box("a.graph.json", "f", "say-a");
        assert_eq!(of(&drawn), Ok(Debug::TakeAway(mark)));
        assert_eq!(of(&json!({})), Ok(Debug::Look));
        let next = json!({ "do": "next_line" });
        assert_eq!(of(&next), Ok(Debug::Order(Order::NextLine)));
        let over = json!({ "do": "step_over" });
        assert_eq!(of(&over), Ok(Debug::Order(Order::StepOver)));
        for wrong in [
            json!({ "do": "mark", "file": "a" }),
            json!({ "do": "mark", "line": 3 }),
            json!({ "do": "mark", "file": "a", "line": 3, "box": "b" }),
            json!({ "do": "look", "line": 3 }),
            json!({ "do": "say" }),
            json!({ "say": "value a 1" }),
            json!({ "do": "dance" }),
        ] {
            assert!(of(&wrong).is_err(), "{wrong}");
        }
    }
}
