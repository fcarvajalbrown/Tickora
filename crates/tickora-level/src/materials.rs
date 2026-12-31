use std::collections::BTreeMap;

use tickora_assets::AssetSet;
use tickora_project::member_text::{Mistake, members, with_member, without_member};
use tickora_project::{Json, Level, Project, material_file};
use tickora_render::material_members::{Member, Takes, Usual, members as described};
use tickora_render::surface::{
    KEPT_MEMBERS, LAYERS, MATERIAL_FORMAT, MATERIAL_VERSION, is_known_member,
};
use tickora_render::{Drawn, MaterialFile};

const DRAWN: &str = "drawn";
const SOLID: &str = "solid";
const LAYERED: &str = "layers";
const HEAD: [&str; 2] = ["format", "version"];

#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub member: &'static Member,
    pub usual: Usual,
    pub value: Option<Json>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub held: Vec<Held>,
    pub kept: Vec<(String, String)>,
    pub mistakes: Vec<Mistake>,
    pub notes: Vec<Mistake>,
}

pub fn new_material() -> String {
    format!(
        "{{\n  \"format\": \"{MATERIAL_FORMAT}\",\n  \"version\": {MATERIAL_VERSION},\n  \"color\": [1, 1, 1],\n  \"rough\": 0.8\n}}\n"
    )
}

fn number(value: f64) -> Json {
    Json::Number(value.to_string())
}

fn usual(usual: Usual) -> Json {
    match usual {
        Usual::Nothing => Json::Text(String::new()),
        Usual::Number(value) => number(value),
        Usual::Colour(parts) => Json::List(parts.map(number).to_vec()),
        Usual::Word(word) => Json::Text(word.to_string()),
    }
}

fn fits(member: &Member, value: &Json) -> bool {
    let within = |value: &Json, least: f64, most: f64| {
        value
            .number()
            .is_some_and(|it| (least..=most).contains(&it))
    };
    match member.takes {
        Takes::Number { least, most } => within(value, least, most),
        Takes::Count { least, most } => {
            within(value, f64::from(least), f64::from(most))
                && value.number().is_some_and(|it| it.fract() == 0.0)
        }
        Takes::Colour => match value {
            Json::List(parts) => {
                parts.len() == 3
                    && parts
                        .iter()
                        .all(|part| within(part, 0.0, f64::from(f32::MAX)))
            }
            _ => false,
        },
        Takes::Choice(words) => value.text().is_some_and(|it| words.contains(&it)),
        Takes::Picture | Takes::Material => value.text().is_some(),
    }
}

fn part_of(member: &Member, value: &Json) -> Option<Json> {
    match (member.part, value) {
        (None, value) => Some(value.clone()),
        (Some(part), Json::List(parts)) if parts.len() == member.parts() => {
            parts.get(part).cloned()
        }
        (Some(_), _) => None,
    }
}

fn blamed(reason: &str) -> Option<&str> {
    reason.split('"').nth(1)
}

impl Sheet {
    pub fn read(text: &str) -> Sheet {
        let found = match members(text) {
            Ok(found) => found,
            Err(mistake) => {
                return Sheet {
                    mistakes: vec![mistake],
                    ..Sheet::default()
                };
            }
        };
        let written: BTreeMap<&str, &Json> = found
            .iter()
            .map(|it| (it.name.as_str(), &it.value))
            .collect();
        let at = |reason: &str| {
            let own = blamed(reason).and_then(|name| found.iter().rev().find(|it| it.name == name));
            Mistake {
                line: own.map_or(1, |it| it.line),
                member: own
                    .map(|it| it.name.clone())
                    .filter(|name| !HEAD.contains(&name.as_str())),
                reason: reason.to_string(),
            }
        };
        let read = MaterialFile::parse(text);
        let drawn = written.get(DRAWN).and_then(|value| value.text());
        let drawn = drawn.unwrap_or(SOLID);
        let held = described().filter_map(|member| {
            let own = written.get(member.name).copied();
            let value = own.and_then(|value| part_of(member, value));
            let value = value.filter(|value| fits(member, value));
            (own.is_some() || member.is_seen(drawn)).then_some(Held {
                member,
                usual: member.usual_in(drawn),
                value,
            })
        });
        let is_shown = |name: &str| described().any(|member| member.name == name);
        let kept = found
            .iter()
            .filter(|it| !HEAD.contains(&it.name.as_str()) && !is_shown(&it.name))
            .map(|it| (it.name.clone(), it.value.compact()));
        let kept = kept.collect();
        let held = held.collect();
        let (mistakes, notes) = match &read {
            Ok(read) => {
                let mut notes: Vec<Mistake> = read.notes().iter().map(|note| at(note)).collect();
                let strangers = found.iter().filter(|it| {
                    let known =
                        is_known_member(&it.name) || KEPT_MEMBERS.contains(&it.name.as_str());
                    !known && it.name != "specular_power"
                });
                notes.extend(strangers.map(|it| Mistake {
                    line: it.line,
                    member: Some(it.name.clone()),
                    reason: format!("{:?} is not known here; it is kept as it is", it.name),
                }));
                (Vec::new(), notes)
            }
            Err(reason) => (vec![at(reason)], Vec::new()),
        };
        Sheet {
            held,
            kept,
            mistakes,
            notes,
        }
    }

    pub fn value(&self, key: &str) -> Option<Json> {
        let held = self.held.iter().find(|it| it.member.key() == key)?;
        Some(held.value.clone().unwrap_or_else(|| usual(held.usual)))
    }
}

fn whole_value(text: &str, member: &Member, value: Json) -> Result<Json, String> {
    let Some(part) = member.part else {
        return Ok(value);
    };
    let found = members(text).map_err(|mistake| mistake.reason)?;
    let own = found.into_iter().rev().find(|it| it.name == member.name);
    let mut parts = match own.map(|it| it.value) {
        Some(Json::List(parts)) if parts.len() == member.parts() => parts,
        _ if member.takes == Takes::Material => vec![value.clone(); LAYERS],
        _ => vec![usual(member.usual); member.parts()],
    };
    parts[part] = value;
    Ok(Json::List(parts))
}

fn checked(before: &str, after: String) -> Result<String, String> {
    match MaterialFile::parse(&after) {
        Err(reason) if MaterialFile::parse(before).is_ok() => Err(reason),
        _ => Ok(after),
    }
}

pub fn with_value(
    text: &str,
    key: &str,
    value: Option<Json>,
    others: &[String],
) -> Result<String, String> {
    let member = Member::of_key(key).ok_or_else(|| format!("a material has no {key:?}"))?;
    let value = match (value, member.part) {
        (None, Some(_)) if member.takes != Takes::Material => Some(usual(member.usual)),
        (value, _) => value,
    };
    let is_nothing =
        |value: &Json| member.takes == Takes::Picture && value.text().is_some_and(str::is_empty);
    let said = |mistake: Mistake| format!("line {}: {}", mistake.line, mistake.reason);
    let Some(value) = value.filter(|value| !is_nothing(value)) else {
        return checked(text, without_member(text, member.name).map_err(said)?);
    };
    if !fits(member, &value) {
        return Err(format!("{key:?} cannot be {}", value.compact()));
    }
    let mut text_now = text.to_string();
    let lacks_layers = !Sheet::read(text)
        .held
        .iter()
        .any(|it| it.member.name == LAYERED && it.value.is_some());
    if member.name == DRAWN && value.text() == Some(LAYERED) && lacks_layers {
        let first = others
            .first()
            .ok_or("layers show three other materials, and there is no other yet")?;
        let names = Json::List(vec![Json::Text(first.clone()); LAYERS]);
        text_now = with_member(&text_now, LAYERED, &names).map_err(said)?;
    }
    let whole = whole_value(&text_now, member, value)?;
    let is_usual = whole == Json::List(vec![usual(member.usual); member.parts()]);
    let after = if member.part.is_some() && is_usual {
        without_member(&text_now, member.name)
    } else {
        with_member(&text_now, member.name, &whole)
    };
    checked(text, after.map_err(said)?)
}

pub fn with_whole_value(text: &str, name: &str, value: Option<&Json>) -> Result<String, String> {
    if HEAD.contains(&name) || !is_known_member(name) {
        let mut known: Vec<&str> = described().map(|member| member.name).collect();
        known.dedup();
        return Err(format!(
            "a material has no {name:?}; it has {}",
            known.join(", ")
        ));
    }
    let after = match value {
        Some(value) => with_member(text, name, value),
        None => without_member(text, name),
    };
    after.map_err(|mistake| format!("line {}: {}", mistake.line, mistake.reason))
}

pub fn can_be_layers(set: &AssetSet, but: &str) -> Vec<String> {
    let own = set
        .materials
        .iter()
        .filter(|(_, material)| material.drawn != Drawn::Layers)
        .map(|(name, _)| name);
    let mut names: Vec<String> = own
        .chain(set.textures.keys())
        .filter(|name| {
            let is_layered = set
                .materials
                .get(*name)
                .is_some_and(|material| material.drawn == Drawn::Layers);
            !is_layered && !name.contains('#') && *name != but
        })
        .cloned()
        .collect();
    names.sort();
    names.dedup();
    names
}

pub fn free_name(project: &Project, wanted: &str) -> String {
    let taken: Vec<String> = project
        .texts()
        .map(|(file, _)| file.as_str().to_lowercase())
        .collect();
    let is_free = |name: &String| {
        material_file(name).is_ok_and(|file| !taken.contains(&file.as_str().to_lowercase()))
    };
    std::iter::once(wanted.to_string())
        .chain((2..).map(|number| format!("{wanted}_{number}")))
        .find(is_free)
        .expect("numbers do not end")
}

pub fn worn_by(level: &Level, file_in_assets: &str) -> usize {
    level
        .objects()
        .filter(|object| {
            object.settings().written().any(|(name, value)| {
                name == "material" && value.to_json().text() == Some(file_in_assets)
            })
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> Json {
        Json::Text(value.to_string())
    }

    fn others() -> Vec<String> {
        vec!["brick".to_string()]
    }

    #[test]
    fn a_value_is_written_read_back_and_taken_out_again() {
        let start = new_material();
        assert!(Sheet::read(&start).mistakes.is_empty());
        for (key, value) in [
            ("metal", number(0.25)),
            (
                "glow",
                Json::List(vec![number(1.0), number(0.5), number(0.0)]),
            ),
            ("color_picture", text("textures/rock.png")),
        ] {
            let more = with_value(&start, key, Some(value.clone()), &others()).unwrap();
            assert_eq!(Sheet::read(&more).value(key), Some(value), "{more}");
            assert_eq!(with_value(&more, key, None, &others()).unwrap(), start);
        }
    }

    #[test]
    fn layers_get_materials_and_each_part_changes_alone() {
        let start = new_material();
        assert!(with_value(&start, "drawn", Some(text("layers")), &[]).is_err());
        let layered = with_value(&start, "drawn", Some(text("layers")), &others()).unwrap();
        let mixed = with_value(&layered, "layers.1", Some(text("rock")), &others()).unwrap();
        let sheet = Sheet::read(&mixed);
        assert_eq!(sheet.value("layers.0"), Some(text("brick")));
        assert_eq!(sheet.value("layers.1"), Some(text("rock")));
        let often = with_value(&mixed, "repeats.2", Some(number(4.0)), &others()).unwrap();
        assert!(often.contains("\"repeats\": [1, 1, 4]"), "{often}");
        assert_eq!(
            with_value(&often, "repeats.2", None, &others()).unwrap(),
            mixed
        );
    }

    #[test]
    fn mistakes_stand_at_their_line_and_a_new_value_mends_them() {
        let start = new_material();
        let wrong = start.replace("0.8", "8");
        let sheet = Sheet::read(&wrong);
        assert_eq!(sheet.mistakes.len(), 1);
        assert_eq!(sheet.mistakes[0].line, 5);
        assert_eq!(sheet.mistakes[0].member.as_deref(), Some("rough"));
        let mended = with_value(&wrong, "rough", Some(number(0.8)), &others()).unwrap();
        assert_eq!(mended, start);
        let broken = start.replace("0.8", "oh");
        assert_eq!(Sheet::read(&broken).mistakes[0].line, 5);
        assert!(with_value(&broken, "rough", Some(number(0.8)), &others()).is_err());
        assert!(with_value(&start, "rough", Some(number(8.0)), &others()).is_err());
    }

    #[test]
    fn what_is_not_known_is_kept_and_told() {
        let odd = new_material().replace("\"rough\"", "\"mine\": [1, 2],\n  \"rough\"");
        let sheet = Sheet::read(&odd);
        assert_eq!(sheet.kept, [("mine".to_string(), "[1,2]".to_string())]);
        assert_eq!(sheet.notes[0].line, 5);
        let more = with_value(&odd, "metal", Some(number(1.0)), &others()).unwrap();
        assert!(more.contains("\"mine\": [1, 2],\n"), "{more}");
    }

    #[test]
    fn an_agent_gives_whole_values_and_only_known_ones() {
        let start = new_material();
        let more = with_whole_value(&start, "rough", Some(&number(0.1))).unwrap();
        assert_eq!(more, start.replace("0.8", "0.1"));
        let error = with_whole_value(&start, "mine", Some(&number(1.0))).unwrap_err();
        assert!(error.contains("rough"), "{error}");
        assert!(with_whole_value(&start, "format", None).is_err());
    }
}
