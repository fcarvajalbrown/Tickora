use tickora_project::graph::{FULL_SPEED, Given, Is, Number, Step, USUAL_BLEND};
use tickora_project::{Answers, Kind, Kinds, Level, ObjectId, Reading, Word};
use tickora_script::machine::readings_of_a_machine;
use tickora_script::wiring;

use crate::fields::{shown_name, title};
use crate::graph_edits;

pub const ME: &str = "me";
pub const WHO: &str = "who";
pub const LEVEL: &str = "level";

const OF_WHO: [&str; 2] = ["is_player", "is_creature"];
const ASKS_WHO: &str = "Asks who made this happen";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub title: String,
    pub about: String,
    pub step: Step,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    pub id: String,
    pub name: String,
    pub label: String,
    pub kind: String,
    pub actions: Vec<Word>,
    pub readings: Vec<Reading>,
}

pub fn name_of(level: Option<&Level>, object: &str) -> String {
    match object {
        ME => "This object".to_string(),
        WHO => "Whoever did it".to_string(),
        LEVEL => "The level".to_string(),
        id => {
            let found = ObjectId::new(id)
                .ok()
                .and_then(|id| level.and_then(|level| level.object(&id)));
            found.map_or_else(|| id.to_string(), |object| shown_name(object).to_string())
        }
    }
}

pub fn object_of(step: &Step) -> Option<&str> {
    match step {
        Step::Do { object, .. } | Step::Ask { object, .. } => Some(object),
        _ => None,
    }
}

pub fn is_an_object(id: &str) -> bool {
    ![ME, WHO, LEVEL].contains(&id)
}

pub fn title_of(level: Option<&Level>, step: &Step) -> String {
    match step {
        Step::Ask {
            object,
            reading,
            compared: Some((is, to)),
        } => {
            let of = match object.as_str() {
                ME => String::new(),
                object => format!("{}: ", name_of(level, object)),
            };
            let (asked, way) = (title(reading), graph_edits::way(*is));
            format!("{of}{asked} {way} {}?", graph_edits::shown_value(to))
        }
        Step::Blend(seconds) => format!("Blend for {seconds} s"),
        Step::Do { object, .. } | Step::Ask { object, .. } => {
            title_with(&name_of(level, object), step)
        }
        step => title_with("", step),
    }
}

fn title_with(name: &str, step: &Step) -> String {
    match step {
        Step::Do { action, .. } => format!("{name}: {}", title(action)),
        Step::Ask { reading, .. } => format!("{name}: {}?", title(reading)),
        Step::Check { .. } => "Check Something Remembered".to_string(),
        Step::Set { .. } => "Remember".to_string(),
        Step::Add { .. } => "Add to Something Remembered".to_string(),
        Step::Wait(_) => "Wait".to_string(),
        Step::Say(_) => "Show Words".to_string(),
        Step::Run(_) => "Run a Function".to_string(),
        Step::Cancel(_) | Step::CancelAll(_) => "Cancel the Waits of a Function".to_string(),
        Step::Play { animation, .. } => format!("State: {animation}"),
        Step::Blend(_) => "Blend Into the Next State".to_string(),
        Step::Unknown => "A box this version does not know".to_string(),
    }
}

fn special(id: &str, actions: Vec<Word>, readings: Vec<Reading>) -> Actor {
    let name = name_of(None, id);
    Actor {
        id: id.to_string(),
        label: name.clone(),
        kind: name.clone(),
        name,
        actions,
        readings,
    }
}

fn this_object(kinds: &Kinds) -> Actor {
    let (mut actions, mut readings) = (Vec::new(), Vec::new());
    for kind in kinds.iter() {
        actions.extend_from_slice(kind.actions());
        readings.extend_from_slice(kind.readings());
    }
    actions.sort_by(|a: &Word, b| a.name.cmp(&b.name));
    actions.dedup_by(|a, b| a.name == b.name);
    readings.sort_by(|a: &Reading, b| a.name.cmp(&b.name));
    readings.dedup_by(|a, b| a.name == b.name);
    readings.extend(readings_of_a_machine());
    special(ME, actions, readings)
}

fn who_did_it() -> Actor {
    let readings = OF_WHO.map(|name| Reading {
        name: name.to_string(),
        answers: Answers::YesOrNo,
        help: ASKS_WHO.to_string(),
    });
    special(WHO, Vec::new(), readings.into())
}

fn the_level(world: &Kind) -> Actor {
    let (actions, readings) = (world.actions().to_vec(), world.readings().to_vec());
    special(LEVEL, actions, readings)
}

pub fn actors(kinds: &Kinds, level: Option<&Level>) -> Vec<Actor> {
    let objects = level.into_iter().flat_map(|level| {
        level.objects().filter_map(move |object| {
            let kind = kinds.get(object.kind())?;
            let name = shown_name(object).to_string();
            let called = wiring::called(level, object);
            let label = if called == name {
                name.clone()
            } else {
                format!("{name} ({called})")
            };
            Some(Actor {
                id: object.id().to_string(),
                name,
                label,
                kind: object.kind().to_string(),
                actions: kind.actions().to_vec(),
                readings: kind.readings().to_vec(),
            })
        })
    });
    let mut actors: Vec<Actor> = objects.collect();
    actors.extend([who_did_it(), the_level(kinds.world()), this_object(kinds)]);
    actors
}

pub fn told_to(actor: &Actor, action: &Word) -> Step {
    Step::Do {
        object: actor.id.clone(),
        action: action.name.clone(),
    }
}

pub fn asked(actor: &Actor, reading: &Reading) -> Step {
    Step::Ask {
        object: actor.id.clone(),
        reading: reading.name.clone(),
        compared: match reading.answers {
            Answers::YesOrNo => None,
            Answers::Number => Some((Is::AtLeast, Given::Number(Number::Whole(1)))),
        },
    }
}

fn of_an_actor(actor: &Actor, offers: &mut Vec<Offer>) {
    let mut offer = |step: Step, about: &str| {
        offers.push(Offer {
            title: title_with(&actor.name, &step),
            about: about.to_string(),
            step,
        });
    };
    for action in &actor.actions {
        offer(told_to(actor, action), &action.help);
    }
    for reading in &actor.readings {
        offer(asked(actor, reading), &reading.help);
    }
}

fn plain(functions: &[String]) -> Vec<Offer> {
    let text = |text: &str| text.to_string();
    let mut offers = vec![
        Offer {
            title: text("Wait"),
            about: text("Goes on after some seconds"),
            step: Step::Wait(Number::Whole(1)),
        },
        Offer {
            title: text("Show Words"),
            about: text("Shows the player a line of words"),
            step: Step::Say(text("...")),
        },
        Offer {
            title: text("Remember"),
            about: text("Keeps a value under a name"),
            step: Step::Set {
                name: text("name"),
                to: Given::Flag(true),
            },
        },
        Offer {
            title: text("Check Something Remembered"),
            about: text("Goes one way or the other by a value that was kept"),
            step: Step::Check {
                name: text("name"),
                is: Is::Equal,
                to: Given::Flag(true),
                missing: Given::Flag(false),
            },
        },
        Offer {
            title: text("Add to Something Remembered"),
            about: text("Adds to a number that was kept"),
            step: Step::Add {
                name: text("name"),
                add: Number::Whole(1),
            },
        },
        Offer {
            title: text("Play an Animation"),
            about: text(
                "A state of a state machine: it plays until the questions after it lead to another state",
            ),
            step: Step::Play {
                animation: text("animation"),
                is_loop: true,
                speed: FULL_SPEED,
                by_steps: false,
            },
        },
        Offer {
            title: text("Blend Into the Next State"),
            about: text("How long one animation of a state machine goes over into the next"),
            step: Step::Blend(USUAL_BLEND),
        },
    ];
    for function in functions {
        offers.push(Offer {
            title: format!("Run {function}"),
            about: text("Runs that function, then goes on"),
            step: Step::Run(function.clone()),
        });
        offers.push(Offer {
            title: format!("Cancel the Waits of {function}"),
            about: text("Drops what that function still waits for"),
            step: Step::Cancel(function.clone()),
        });
    }
    offers
}

pub fn offers(actors: &[Actor], first: Option<&str>, functions: &[String]) -> Vec<Offer> {
    let mut offers = Vec::new();
    let is_first = |actor: &&Actor| Some(actor.id.as_str()) == first;
    for actor in actors.iter().filter(is_first) {
        of_an_actor(actor, &mut offers);
    }
    offers.extend(plain(functions));
    for actor in actors.iter().filter(|actor| !is_first(actor)) {
        of_an_actor(actor, &mut offers);
    }
    offers
}

pub fn found<'a>(offers: &'a [Offer], query: &str) -> Vec<&'a Offer> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let fits = |offer: &&Offer| {
        let title = offer.title.to_lowercase();
        words.iter().all(|word| title.contains(word))
    };
    offers.iter().filter(fits).collect()
}

#[cfg(test)]
mod tests {
    use tickora_project::{Hundredths, Object, Value};

    use super::*;

    fn level() -> Level {
        let kinds = Kinds::engine();
        let mut level = Level::new("Room");
        for (id, name) in [
            ("trigger-aaaa", "Half way"),
            ("point_light-aaaa", "Corridor lamp"),
            ("door-aaaa", "Cellar door"),
        ] {
            let kind = id.split('-').next().unwrap();
            let id = ObjectId::new(id).unwrap();
            let mut object = Object::new(id, kind, [Hundredths::ZERO; 3]);
            object.name = name.to_string();
            if kind == "door" {
                let model = Value::Text("meshes/door.glb".to_string());
                object.set(&kinds, "model", model).unwrap();
            }
            level.insert(&kinds, object).unwrap();
        }
        level
    }

    #[test]
    fn the_list_offers_what_each_object_can_do_and_is_searched_by_any_word() {
        let (kinds, level) = (Kinds::engine(), level());
        let actors = actors(&kinds, Some(&level));
        let all = offers(&actors, Some("point_light-aaaa"), &["rattle".to_string()]);
        assert!(all[0].title.starts_with("Corridor lamp: "));
        let titles = |query: &str| -> Vec<String> {
            let found = found(&all, query);
            found.into_iter().map(|it| it.title.clone()).collect()
        };
        assert_eq!(titles("lamp put"), ["Corridor lamp: Put Out"]);
        assert_eq!(titles("door shut"), ["Cellar door: Shut"]);
        assert!(titles("half way").iter().all(|it| !it.contains("Open")));
        assert!(titles("half way open").is_empty());
        assert_eq!(titles("wait")[0], "Wait");
        assert!(titles("run").contains(&"Run rattle".to_string()));
        assert!(titles("is player").contains(&"Whoever did it: Is Player?".to_string()));
        assert_eq!(titles("").len(), all.len());
        let put_out = &found(&all, "lamp put")[0].step;
        assert_eq!(
            *put_out,
            Step::Do {
                object: "point_light-aaaa".to_string(),
                action: "put_out".to_string()
            }
        );
    }

    #[test]
    fn a_shared_graph_is_offered_only_this_object_who_and_the_level() {
        let all = offers(&actors(&Kinds::engine(), None), None, &[]);
        let names = |step: &Step| object_of(step).map(str::to_string);
        let objects: Vec<String> = all.iter().filter_map(|it| names(&it.step)).collect();
        assert!(!objects.is_empty());
        assert!(
            objects
                .iter()
                .all(|it| [ME, WHO, LEVEL].contains(&it.as_str()))
        );
    }
}
