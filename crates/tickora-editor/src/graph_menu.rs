use tickora_project::graph::{Given, Is, Number, Step};
use tickora_project::{Answers, Kind, Kinds, Level, ObjectId};

use crate::fields::{shown_name, title};

pub const ME: &str = "me";
pub const WHO: &str = "who";
pub const LEVEL: &str = "level";

const OF_WHO: [&str; 2] = ["is_player", "is_creature"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub title: String,
    pub about: String,
    pub step: Step,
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

pub fn title_of(level: Option<&Level>, step: &Step) -> String {
    match step {
        Step::Do { object, action } => format!("{}: {}", name_of(level, object), title(action)),
        Step::Ask {
            object, reading, ..
        } => format!("{}: {}?", name_of(level, object), title(reading)),
        Step::Check { .. } => "Check Something Remembered".to_string(),
        Step::Set { .. } => "Remember".to_string(),
        Step::Add { .. } => "Add to Something Remembered".to_string(),
        Step::Wait(_) => "Wait".to_string(),
        Step::Say(_) => "Show Words".to_string(),
        Step::Run(_) => "Run a Function".to_string(),
        Step::Cancel(_) => "Cancel the Waits of a Function".to_string(),
        Step::Unknown => "A box this version does not know".to_string(),
    }
}

fn of_a_kind(level: Option<&Level>, object: &str, kind: &Kind, offers: &mut Vec<Offer>) {
    for action in kind.actions() {
        let step = Step::Do {
            object: object.to_string(),
            action: action.name.clone(),
        };
        offers.push(Offer {
            title: title_of(level, &step),
            about: action.help.clone(),
            step,
        });
    }
    for reading in kind.readings() {
        let compared = match reading.answers {
            Answers::YesOrNo => None,
            Answers::Number => Some((Is::AtLeast, Given::Number(Number::Whole(1)))),
        };
        let step = Step::Ask {
            object: object.to_string(),
            reading: reading.name.clone(),
            compared,
        };
        offers.push(Offer {
            title: title_of(level, &step),
            about: reading.help.clone(),
            step,
        });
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

fn of_who(offers: &mut Vec<Offer>) {
    for reading in OF_WHO {
        let step = Step::Ask {
            object: WHO.to_string(),
            reading: reading.to_string(),
            compared: None,
        };
        offers.push(Offer {
            title: title_of(None, &step),
            about: "Asks who made this happen".to_string(),
            step,
        });
    }
}

pub fn offers(
    kinds: &Kinds,
    level: Option<&Level>,
    first: Option<&ObjectId>,
    functions: &[String],
) -> Vec<Offer> {
    let mut offers = Vec::new();
    match level {
        Some(level) => {
            let chosen = first.and_then(|id| level.object(id));
            let others = level.objects().filter(|it| Some(it.id()) != first);
            for object in chosen.into_iter().chain(others) {
                if let Some(kind) = kinds.get(object.kind()) {
                    of_a_kind(Some(level), object.id().as_str(), kind, &mut offers);
                }
            }
        }
        None => {
            let mut own = Vec::new();
            for kind in kinds.iter() {
                of_a_kind(None, ME, kind, &mut own);
            }
            own.sort_by(|a, b| a.title.cmp(&b.title));
            own.dedup_by(|a, b| a.title == b.title);
            offers.extend(own);
        }
    }
    of_who(&mut offers);
    of_a_kind(level, LEVEL, kinds.world(), &mut offers);
    offers.extend(plain(functions));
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
        let lamp = ObjectId::new("point_light-aaaa").unwrap();
        let all = offers(&kinds, Some(&level), Some(&lamp), &["rattle".to_string()]);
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
        let all = offers(&Kinds::engine(), None, None, &[]);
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
