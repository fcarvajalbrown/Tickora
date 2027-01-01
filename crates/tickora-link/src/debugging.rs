use tickora_core::debugging::{Mark, Moment, Named, Order, Ran, Spot, Values};
use tickora_project::Json;

use crate::wire::{count, member, number, object, text};

const NO_MARK: &str = "a mark is a file with a line, or a file with a function and a box";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Debug {
    Look,
    Mark(Mark),
    TakeAway(Mark),
    Order(Order),
    Say(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Debugging {
    pub what: Debug,
    pub about: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Debugged<'a> {
    pub is_playing: bool,
    pub stands: bool,
    pub is_on_its_way: bool,
    pub ticks: u64,
    pub now: Option<&'a Moment>,
    pub ran: &'a [Ran],
    pub marks: Vec<Mark>,
    pub values: Option<Values>,
    pub answer: Option<Result<String, String>>,
}

fn maybe(value: Option<&str>) -> Json {
    value.map_or(Json::Null, text)
}

fn whole(value: u64) -> Json {
    count(usize::try_from(value).unwrap_or(usize::MAX))
}

fn members_of(spot: Option<&Spot>) -> Vec<(&'static str, Json)> {
    let (line, function, id) = match spot {
        Some(Spot::Line(line)) => (count(*line), Json::Null, Json::Null),
        Some(Spot::Box { function, id }) => (Json::Null, text(function), text(id)),
        None => (Json::Null, Json::Null, Json::Null),
    };
    vec![("line", line), ("function", function), ("box", id)]
}

pub fn mark_to_json(mark: &Mark) -> Json {
    let mut members = members_of(Some(&mark.spot));
    members.push(("file", text(&mark.file)));
    object(members)
}

pub fn read_mark(json: &Json) -> Result<Mark, String> {
    let said = |name: &str| member(json, name).and_then(Json::text);
    let line = member(json, "line").and_then(number);
    let line = line.and_then(|line| usize::try_from(line).ok());
    match (said("file"), line, said("function"), said("box")) {
        (Some(file), Some(line), _, None) => Ok(Mark::line(file, line)),
        (Some(file), None, Some(function), Some(id)) => Ok(Mark::of_a_box(file, function, id)),
        _ => Err(NO_MARK.to_string()),
    }
}

fn all_named(named: &[Named]) -> Json {
    let members = named.iter();
    Json::Object(
        members
            .map(|(name, value)| (name.clone(), text(value)))
            .collect(),
    )
}

fn moment(now: &Moment) -> Json {
    let callers = now.callers.iter().map(|caller| {
        let mut members = members_of(caller.spot.as_ref());
        members.retain(|(name, _)| *name != "function");
        members.push(("file", text(&caller.file)));
        members.push(("function", text(&caller.function)));
        object(members)
    });
    let mut members = members_of(Some(&now.mark.spot));
    members.retain(|(name, _)| *name != "function");
    members.extend([
        ("file", text(&now.mark.file)),
        ("function", text(&now.function)),
        ("tick", whole(now.tick)),
        ("object", text(&now.cause.object)),
        ("event", maybe(now.cause.event.as_deref())),
        ("who", maybe(now.cause.who.as_deref())),
        ("called_by", Json::List(callers.rev().collect())),
        ("locals", all_named(&now.locals)),
        ("kept", all_named(&now.kept)),
    ]);
    object(members)
}

fn row(ran: &Ran) -> Json {
    object(vec![
        ("tick", whole(ran.tick)),
        ("object", text(&ran.object)),
        ("event", maybe(ran.event.as_deref())),
        ("function", maybe(ran.function.as_deref())),
        ("what", text(&ran.what)),
        ("mistake", Json::Flag(ran.is_mistake)),
        ("times", whole(ran.times)),
    ])
}

fn values(values: &Values) -> Json {
    object(vec![
        ("kept", all_named(&values.kept)),
        ("readings", all_named(&values.readings)),
        ("items", all_named(&values.items)),
        ("meters", all_named(&values.meters)),
    ])
}

impl Debugging {
    pub(crate) fn to_json(&self) -> Json {
        let (name, more) = match &self.what {
            Debug::Look => ("look", Json::Null),
            Debug::Mark(mark) => ("mark", mark_to_json(mark)),
            Debug::TakeAway(mark) => ("take_away", mark_to_json(mark)),
            Debug::Order(order) => (order.name(), Json::Null),
            Debug::Say(said) => ("say", text(said)),
        };
        object(vec![
            ("ask", text("debug")),
            ("do", text(name)),
            ("with", more),
            ("about", maybe(self.about.as_deref())),
        ])
    }

    pub(crate) fn read(json: &Json) -> Result<Debugging, String> {
        let name = member(json, "do").and_then(Json::text);
        let with = member(json, "with").unwrap_or(&Json::Null);
        let what = match name.ok_or("\"debug\" needs a \"do\"")? {
            "look" => Debug::Look,
            "mark" => Debug::Mark(read_mark(with)?),
            "take_away" => Debug::TakeAway(read_mark(with)?),
            "say" => Debug::Say(with.text().ok_or("\"say\" needs a line")?.to_string()),
            other => match Order::named(other) {
                Some(order) => Debug::Order(order),
                None => return Err(format!("{other:?} is not something a debugger does")),
            },
        };
        let about = member(json, "about").and_then(Json::text);
        Ok(Debugging {
            what,
            about: about.map(str::to_string),
        })
    }
}

impl Debugged<'_> {
    pub fn to_json(&self) -> Json {
        let (said, wrong) = match &self.answer {
            Some(Ok(said)) => (Some(said.as_str()), None),
            Some(Err(why)) => (None, Some(why.as_str())),
            None => (None, None),
        };
        object(vec![
            ("ok", Json::Flag(true)),
            ("playing", Json::Flag(self.is_playing)),
            ("stands", Json::Flag(self.stands)),
            ("on_its_way", Json::Flag(self.is_on_its_way)),
            ("ticks", whole(self.ticks)),
            ("now", self.now.map_or(Json::Null, moment)),
            ("ran", Json::List(self.ran.iter().rev().map(row).collect())),
            (
                "marks",
                Json::List(self.marks.iter().map(mark_to_json).collect()),
            ),
            ("values", self.values.as_ref().map_or(Json::Null, values)),
            ("said", maybe(said)),
            ("refused", maybe(wrong)),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_order_of_the_debugger_comes_through_the_link_as_it_was() {
        let line = Mark::line("levels/a.rhai", 4);
        let drawn = Mark::of_a_box("levels/a.graph.json", "f", "say-aaaa");
        let mut all = vec![
            Debug::Look,
            Debug::Mark(line.clone()),
            Debug::Mark(drawn.clone()),
            Debug::TakeAway(line),
            Debug::TakeAway(drawn),
            Debug::Say("value bangs 3".to_string()),
        ];
        all.extend(Order::ALL.map(Debug::Order));
        for what in all {
            for about in [None, Some("door-a".to_string())] {
                let asked = Debugging {
                    what: what.clone(),
                    about,
                };
                assert_eq!(Debugging::read(&asked.to_json()), Ok(asked));
            }
        }
        let wrong = object(vec![("do", text("mark")), ("with", Json::Null)]);
        assert!(Debugging::read(&wrong).is_err());
    }
}
