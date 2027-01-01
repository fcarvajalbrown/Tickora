use tickora_core::path::AssetPath;

use crate::error::Warning;
use crate::json::Json;
use crate::kind::{Kind, Kinds, MAP_OF_LETTERS, Type, Unit, Value};
use crate::line::{Line, no_such_event};
use crate::number::Hundredths;
use crate::read::{self, Members};
use crate::warnings::listed;

pub const KIND_FOLDER: &str = "kinds/";
pub const KIND_ENDING: &str = ".kind.json";
pub(crate) const FORMAT: &str = "tickora-kind";
pub(crate) const VERSION: u32 = 0;
const NOTHING: &str = "nothing";
const WORDS_OF_THE_ENGINE: [&str; 3] = ["level", "world", NOTHING];
const FARTHEST: i64 = 10_000_000;

pub fn kind_file(name: &str) -> String {
    format!("{KIND_FOLDER}{name}{KIND_ENDING}")
}

fn number(members: &mut Members, name: &str) -> Result<Option<Hundredths>, String> {
    let Some(json) = members.take(name) else {
        return Ok(None);
    };
    match Type::anywhere().read(json) {
        Ok(Value::Fixed(number)) => Ok(Some(number)),
        Ok(_) => Err(format!("{name:?} should be a number")),
        Err(reason) => Err(format!("{name:?} {reason}")),
    }
}

fn texts(members: &mut Members, name: &str) -> Result<Vec<String>, String> {
    let Some(Json::List(items)) = members.take(name) else {
        return Err(format!("needs {name:?}, a list of texts"));
    };
    let texts: Option<Vec<String>> = items
        .iter()
        .map(|item| item.text().map(str::to_string))
        .collect();
    texts
        .filter(|texts| !texts.is_empty())
        .ok_or_else(|| format!("needs {name:?}, a list of texts"))
}

fn takes(members: &mut Members, optional: bool) -> Result<Type, String> {
    let wanted = members.text("takes")?.to_string();
    let far = Hundredths::MAX;
    let mut range = || -> Result<(Hundredths, Hundredths), String> {
        let min = number(members, "min")?.unwrap_or(Hundredths::MIN);
        let max = number(members, "max")?.unwrap_or(far);
        if min > max {
            return Err(format!("\"min\" is {min}, above \"max\", which is {max}"));
        }
        Ok((min, max))
    };
    let whole = |number: Hundredths| number.count() / Hundredths::whole(1).count();
    let known = [
        Type::Flag,
        Type::Whole {
            min: -FARTHEST,
            max: FARTHEST,
        },
        Type::anywhere(),
        Type::Color,
        Type::Vector {
            min: Hundredths::MIN,
            max: far,
        },
        Type::Text,
        Type::Lines { most: None },
        Type::Choice(Vec::new()),
        Type::Asset {
            endings: Vec::new(),
            optional,
        },
        Type::Object {
            kinds: Vec::new(),
            optional,
        },
        Type::Level,
    ];
    let names: Vec<&str> = known.iter().map(Type::wants).collect();
    let found = known.iter().find(|it| it.wants() == wanted);
    Ok(match found {
        None => {
            return Err(format!(
                "\"takes\" should be one of: {}; found {wanted:?}",
                names.join("; ")
            ));
        }
        Some(Type::Whole { .. }) => {
            let (min, max) = range()?;
            Type::Whole {
                min: whole(min),
                max: whole(max),
            }
        }
        Some(Type::Fixed { .. }) => {
            let (min, max) = range()?;
            Type::Fixed { min, max }
        }
        Some(Type::Vector { .. }) => {
            let (min, max) = range()?;
            Type::Vector { min, max }
        }
        Some(Type::Choice(_)) => Type::Choice(texts(members, "choices")?),
        Some(Type::Asset { .. }) => Type::Asset {
            endings: texts(members, "endings")?,
            optional,
        },
        Some(Type::Object { .. }) => Type::Object {
            kinds: texts(members, "kinds")?,
            optional,
        },
        Some(other) => other.clone(),
    })
}

fn unit(members: &mut Members) -> Result<Unit, String> {
    let wanted = members.text("unit")?;
    if wanted.is_empty() {
        return Ok(Unit::None);
    }
    let known = Unit::ALL.into_iter().find(|unit| unit.name() == wanted);
    known.ok_or_else(|| {
        let names: Vec<&str> = Unit::ALL.iter().map(|unit| unit.name()).collect();
        format!(
            "\"unit\" should be one of {}, found {wanted:?}",
            names.join(", ")
        )
    })
}

fn with_setting(kind: Kind, json: &Json) -> Result<Kind, String> {
    let mut members = Members::of(json)?;
    let name = members.text("name")?.to_string();
    let about = |reason: String| format!("the setting {name:?}: {reason}");
    let default = members.take("default");
    let is_empty = default.and_then(Json::text) == Some("");
    let takes = takes(&mut members, is_empty).map_err(about)?;
    let unit = unit(&mut members).map_err(about)?;
    let help = members.text("help")?.to_string();
    if let Some(unknown) = members.rest().into_keys().next() {
        return Err(about(format!("holds an unknown {unknown:?}")));
    }
    match default {
        None => kind.needs(&name, takes, unit, &help),
        Some(json) => {
            let value = takes
                .read(json)
                .map_err(|reason| about(format!("its default {reason}")))?;
            kind.has(&name, takes, unit, value, &help)
        }
    }
}

pub(crate) fn read(
    engine: &Kinds,
    file: &AssetPath,
    bytes: &[u8],
) -> Result<(Kind, Vec<Warning>), String> {
    let json = read::parse(bytes).map_err(|error| error.to_string())?;
    if let Some(name) = json.repeated_name() {
        return Err(format!("has {name:?} twice"));
    }
    let mut members = Members::of(&json)?;
    read::check_format(members.need("format")?, FORMAT, VERSION, "kind")?;
    let name = members.text("name")?;
    if engine.get(name).is_some() || WORDS_OF_THE_ENGINE.contains(&name) {
        let what = if engine.get(name).is_some() {
            "kind"
        } else {
            "word"
        };
        return Err(format!(
            "{name} is a {what} of the engine; choose another name"
        ));
    }
    if file.as_str() != kind_file(name) {
        return Err(format!(
            "holds the kind {name:?}, so its file should be {}",
            kind_file(name)
        ));
    }
    let help = members.text("help")?;
    let from = members.text("from")?;
    let mut kind = match engine.get(from) {
        Some(base) => base.built_on(name, help),
        None if from == NOTHING => Kind::new(name, help),
        None if from == MAP_OF_LETTERS => {
            return Err(format!(
                "\"from\" names {from:?}, a map of letters, which Tickora no longer plays. Build such rooms from placed pieces, then delete the objects of this kind and this file"
            ));
        }
        None => {
            let names: Vec<&str> = engine.iter().map(Kind::name).chain([NOTHING]).collect();
            return Err(format!(
                "\"from\" should be a kind of the engine, found {from:?}; there are {}",
                listed(&names, "and")
            ));
        }
    };
    match members.take("settings") {
        None => {}
        Some(Json::List(items)) => {
            for item in items {
                kind = with_setting(kind, item)?;
            }
        }
        Some(other) => {
            return Err(format!(
                "\"settings\" should be a list, found {}",
                other.what()
            ));
        }
    }
    match members.take("set") {
        None => {}
        Some(Json::Object(defaults)) => {
            for (setting, value) in defaults {
                kind.set_default(setting, value)?;
            }
        }
        Some(other) => {
            return Err(format!(
                "\"set\" should be an object, found {}",
                other.what()
            ));
        }
    }
    let lines = members.take("on").map_or(Ok(Vec::new()), Line::read_list)?;
    let unknown = members.rest().into_keys();
    let mut reasons: Vec<String> = unknown
        .map(|it| format!("holds an unknown {it:?}"))
        .collect();
    for line in &lines {
        let unknown = line.unknown();
        reasons.extend(unknown.map(|it| format!("holds an unknown {it:?} under \"on\"")));
        reasons.extend(no_such_event(&kind, name, line));
    }
    let warnings = reasons.into_iter().map(|reason| Warning {
        object: None,
        reason: format!("{file}: {reason}"),
    });
    let warnings = warnings.collect();
    Ok((kind.runs(lines), warnings))
}
