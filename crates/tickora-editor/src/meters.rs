use tickora_project::meter_file::{EFFECTS, GOINGS, ON_SCREEN, WHILES};
use tickora_project::{Hundredths, Json, Meter, SOUNDS, Type, Value};

use crate::carried::{
    ANY, PERCENT, Part, Row, Rows, entry, needed, number_of, object, plain_name, section, words_of,
};
use crate::fields::Entry;

const MOVES: &str = "moves";
const MARKS: &str = "marks";
const SHOWS: &str = "shows";
const NEAR: &str = "creature_near";
const SOUND: &str = "sound";
const RUN: &str = "run";
const ENDS: &str = "ends";
const NEAR_AT_FIRST: i16 = 500;
const FULL: i16 = 100;

pub(crate) fn new_text(label: &str) -> String {
    Meter::new(label).write()
}

fn choice<T>(names: &[(&str, T)]) -> Type {
    Type::Choice(names.iter().map(|(name, _)| name.to_string()).collect())
}

fn number(value: i16) -> Value {
    Value::Fixed(Hundredths::whole(value))
}

fn ends(whole: &Row) -> [Hundredths; 2] {
    let end = |name: &str, usual: i16| {
        let written = whole.get(name).and_then(number_of);
        written.unwrap_or(Hundredths::whole(usual))
    };
    [end("from", 0), end("to", FULL)]
}

fn inside(whole: &Row) -> Type {
    let [min, max] = ends(whole);
    if min < max {
        Type::Fixed { min, max }
    } else {
        ANY
    }
}

fn change(at: usize, row: &Row) -> Vec<Entry> {
    let while_now = row.get("while").map(words_of).unwrap_or_default();
    let mut entries = vec![needed(
        format!("{MOVES}.{at}.while"),
        "While",
        "When this change counts. All that count are added up",
        choice(&WHILES),
        row.get("while"),
    )];
    if while_now == NEAR {
        entries.push(needed(
            format!("{MOVES}.{at}.within"),
            "Within",
            "How near the creature is, in cm",
            Type::Fixed {
                min: Hundredths::SMALLEST,
                max: Hundredths::MAX,
            },
            row.get("within"),
        ));
    }
    entries.push(needed(
        format!("{MOVES}.{at}.by"),
        "By",
        "How much is added in a second. Below 0 takes away",
        ANY,
        row.get("by"),
    ));
    entries
}

fn mark(at: usize, row: &Row, whole: &Row) -> Vec<Entry> {
    let is_an_ending = row.get(ENDS).is_some();
    let (then, label, help) = if is_an_ending {
        (ENDS, "Ending", "What the player reads at the end")
    } else {
        (RUN, "Function", "The name of a function in a script")
    };
    vec![
        needed(
            format!("{MARKS}.{at}.at"),
            "At",
            "The number that is passed",
            inside(whole),
            row.get("at"),
        ),
        needed(
            format!("{MARKS}.{at}.going"),
            "Going",
            "The way in which it is passed",
            choice(&GOINGS),
            row.get("going"),
        ),
        needed(
            format!("{MARKS}.{at}.then"),
            "Then",
            "Run a function, or end the game",
            Type::choice(&[RUN, ENDS]),
            Some(&Json::Text(then.to_string())),
        ),
        needed(
            format!("{MARKS}.{at}.words"),
            label,
            help,
            Type::Text,
            row.get(then),
        ),
        entry(
            format!("{MARKS}.{at}.once"),
            "Only Once",
            "Only the first time in a game",
            Type::Flag,
            row.get("once"),
            Value::Flag(false),
        ),
    ]
}

fn effect(at: usize, row: &Row, whole: &Row) -> Vec<Entry> {
    let mut entries = vec![needed(
        format!("{SHOWS}.{at}.effect"),
        "Effect",
        "What grows with the meter",
        choice(&EFFECTS),
        row.get("effect"),
    )];
    if row.get("effect").map(words_of).as_deref() == Some(SOUND) {
        entries.push(needed(
            format!("{SHOWS}.{at}.file"),
            "File",
            "The sound that is played",
            Type::asset(&SOUNDS),
            row.get("file"),
        ));
    }
    entries.push(needed(
        format!("{SHOWS}.{at}.from"),
        "Nothing At",
        "The number at which there is none of it",
        inside(whole),
        row.get("from"),
    ));
    entries.push(needed(
        format!("{SHOWS}.{at}.to"),
        "Full At",
        "The number at which it is strongest",
        inside(whole),
        row.get("to"),
    ));
    entries.push(entry(
        format!("{SHOWS}.{at}.strength"),
        "Strength",
        "How strong it is at most",
        PERCENT,
        row.get("strength"),
        number(FULL),
    ));
    entries
}

pub(crate) fn parts(whole: &Row) -> Vec<Part> {
    let [lowest, _] = ends(whole);
    let own = vec![
        needed(
            "label",
            "Name",
            "What the player reads",
            Type::Text,
            whole.get("label"),
        ),
        entry(
            "from",
            "Lowest",
            "Its lowest number",
            ANY,
            whole.get("from"),
            number(0),
        ),
        entry(
            "to",
            "Highest",
            "Its highest number",
            ANY,
            whole.get("to"),
            number(FULL),
        ),
        entry(
            "starts_at",
            "Starts At",
            "Where it is when a game begins",
            inside(whole),
            whole.get("starts_at"),
            Value::Fixed(lowest),
        ),
        entry(
            "on_screen",
            "On Screen",
            "When the player sees it, as a bar in the top left corner",
            choice(&ON_SCREEN),
            whole.get("on_screen"),
            Value::Text("never".to_string()),
        ),
        entry(
            "is_the_lamp",
            "Is the Lamp",
            "The charge of the player's lamp. One meter at most",
            Type::Flag,
            whole.get("is_the_lamp"),
            Value::Flag(false),
        ),
    ];
    vec![
        section("Meter", "What it counts and where it begins", own),
        Part::Rows(Rows {
            member: MOVES,
            title: "Moves By Itself",
            help: "What moves it while the game goes on",
            noun: "Move",
            rows: whole.rows(MOVES, change),
            asks_for_words: false,
            why_not: None,
            note: None,
        }),
        Part::Rows(Rows {
            member: MARKS,
            title: "Marks",
            help: "What happens when it passes a number",
            noun: "Mark",
            rows: whole.rows(MARKS, |at, row| mark(at, row, whole)),
            asks_for_words: true,
            why_not: None,
            note: None,
        }),
        Part::Rows(Rows {
            member: SHOWS,
            title: "Effects",
            help: "What the player sees and hears of it",
            noun: "Effect",
            rows: whole.rows(SHOWS, |at, row| effect(at, row, whole)),
            asks_for_words: false,
            why_not: None,
            note: None,
        }),
    ]
}

fn change_what_follows(row: &mut Row, then: &str) -> Result<(), String> {
    let words = row.get(RUN).or(row.get(ENDS)).map(words_of);
    let words = words.unwrap_or_default();
    let words = if then == RUN {
        plain_name(&words)?
    } else {
        words
    };
    row.set(RUN, None);
    row.set(ENDS, None);
    row.set(then, Some(Json::Text(words)));
    Ok(())
}

pub(crate) fn change_row(
    row: &mut Row,
    inner: &str,
    value: Option<Json>,
    first_sound: impl Fn() -> Option<String>,
) -> Result<(), String> {
    let words = value.as_ref().map(words_of).unwrap_or_default();
    match inner {
        "while" if words != NEAR => row.set("within", None),
        "while" if row.get("within").is_none() => {
            row.set("within", Some(number(NEAR_AT_FIRST).to_json()));
        }
        "effect" if words != SOUND => row.set("file", None),
        "effect" if row.get("file").is_none() => {
            let sound = first_sound().ok_or("The project has no sound file yet")?;
            row.set("file", Some(Json::Text(sound)));
        }
        "then" => return change_what_follows(row, &words),
        "words" => {
            let then = if row.get(ENDS).is_some() { ENDS } else { RUN };
            row.set(then, value);
            return Ok(());
        }
        _ => {}
    }
    row.set(inner, value);
    Ok(())
}

pub(crate) fn new_row(whole: &Row, member: &str, words: Option<&str>) -> Result<Json, String> {
    let text = |text: &str| Json::Text(text.to_string());
    let [from, to] = ends(whole).map(|end| Value::Fixed(end).to_json());
    Ok(match (member, words) {
        (MOVES, _) => object([("while", text("always")), ("by", number(1).to_json())]),
        (MARKS, words) => {
            let function = plain_name(words.unwrap_or_default())?;
            let run = Json::Text(function);
            object([("at", to), ("going", text("up")), (RUN, run)])
        }
        _ => object([("effect", text("dark_edges")), ("from", from), ("to", to)]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(text: &str) -> Row {
        Row::of(&Json::parse(text).unwrap())
    }

    fn after(text: &str, inner: &str, value: &str) -> Result<String, String> {
        let mut row = row(text);
        let value = Some(Json::Text(value.to_string()));
        let sound = || Some("audio/step.wav".to_string());
        change_row(&mut row, inner, value, sound)?;
        Ok(row.into_json().compact())
    }

    #[test]
    fn a_choice_brings_what_it_needs_and_takes_away_what_goes_only_with_another() {
        let near = after(r#"{"by": 1, "while": "always"}"#, "while", NEAR).unwrap();
        assert_eq!(near, r#"{"by":1,"while":"creature_near","within":500}"#);
        let back = after(&near, "while", "running").unwrap();
        assert_eq!(back, r#"{"by":1,"while":"running"}"#);
        let heard = after(r#"{"effect": "grain"}"#, "effect", SOUND).unwrap();
        assert_eq!(heard, r#"{"effect":"sound","file":"audio/step.wav"}"#);
        let seen = after(&heard, "effect", "grain").unwrap();
        assert_eq!(seen, r#"{"effect":"grain"}"#);
    }

    #[test]
    fn the_words_of_a_mark_stay_when_it_ends_the_game_or_runs_a_function() {
        let ends = after(r#"{"run": "too_dark"}"#, "then", ENDS).unwrap();
        assert_eq!(ends, r#"{"ends":"too_dark"}"#);
        let runs = after(r#"{"ends": "Too dark"}"#, "then", RUN).unwrap();
        assert_eq!(runs, r#"{"run":"too_dark"}"#);
        assert!(after(r#"{"ends": "..."}"#, "then", RUN).is_err());
        let words = after(r#"{"ends": "Too dark"}"#, "words", "Gone.").unwrap();
        assert_eq!(words, r#"{"ends":"Gone."}"#);
    }

    #[test]
    fn a_new_row_of_each_list_is_one_the_file_can_hold() {
        let meter = Row::of(&Json::parse(&new_text("Air")).unwrap());
        for (member, words) in [(MOVES, None), (MARKS, Some("Gasp")), (SHOWS, None)] {
            let mut meter = meter.clone();
            let row = new_row(&meter, member, words).unwrap();
            meter.set(member, Some(Json::List(vec![row])));
            let text = meter.into_json().print();
            Meter::read(text.as_bytes()).unwrap_or_else(|error| panic!("{error}: {text}"));
        }
        assert!(new_row(&meter, MARKS, Some(" ")).is_err());
    }
}

#[cfg(test)]
mod panel_words {
    use super::*;

    #[test]
    fn the_panel_does_not_deny_what_the_game_shows_and_plays() {
        let mut said = Vec::new();
        for part in parts(&Row::of(&Json::parse("{}").unwrap())) {
            match part {
                Part::Section(section) => {
                    said.extend(section.entries.into_iter().map(|it| it.help))
                }
                Part::Rows(rows) => {
                    said.extend(
                        rows.note
                            .into_iter()
                            .chain(rows.why_not)
                            .map(str::to_string),
                    );
                }
            }
        }
        let denials: Vec<&String> = said.iter().filter(|it| it.contains("does not")).collect();
        assert!(denials.is_empty(), "{denials:?}");
    }
}
