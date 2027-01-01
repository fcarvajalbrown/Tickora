use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::described::{plain, unknown_members};
use crate::error::Warning;
use crate::folder::{ProjectFile, files_described};
use crate::graph::{Given, GraphFile, Sort, Step};
use crate::item_file::Items;
use crate::json::Json;
use crate::kind::{Kinds, Value};
use crate::level::{Level, Object};
use crate::project::Project;
use crate::read::{self, Members};

pub const LANGUAGE_FOLDER: &str = "languages/";
pub const LANGUAGE_ENDING: &str = ".json";
pub const USUAL_LANGUAGE: &str = "en";
const USUAL_NAME: &str = "English";
pub(crate) const FORMAT: &str = "tickora-words";
pub(crate) const VERSION: u32 = 0;
const SAY: &str = "say";
const COMMENT: &str = "//";
const NEW_PAGE: &str = "[new_page]";
const SHOWN_TO_THE_PLAYER: [(&str, &str); 12] = [
    ("creature", "ending"),
    ("door", "locked_text"),
    ("exit", "ending"),
    ("exit", "locked_text"),
    ("exit", "prompt"),
    ("hiding_spot", "prompt"),
    ("key", "label"),
    ("note", "text"),
    ("note", "title"),
    ("sound", "subtitle"),
    ("trigger", "message"),
    ("trigger", "prompt"),
];
const NAMED_AFTER_THE_OBJECT: [(&str, &str); 2] = [("key", "label"), ("note", "title")];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Language {
    pub code: String,
    pub name: String,
    pub words: BTreeMap<String, String>,
}

pub fn language_file(code: &str) -> String {
    format!("{LANGUAGE_FOLDER}{code}{LANGUAGE_ENDING}")
}

fn places(text: &str) -> BTreeSet<&str> {
    let starts = text.match_indices('{').map(|(at, _)| at);
    starts
        .filter_map(|at| text.get(at..at + 3))
        .filter(|place| {
            let inside = place.strip_prefix('{').and_then(|it| it.strip_suffix('}'));
            inside.is_some_and(|it| matches!(it.as_bytes(), [b'1'..=b'9']))
        })
        .collect()
}

impl Language {
    pub fn new(code: &str) -> Language {
        let name = if code == USUAL_LANGUAGE {
            USUAL_NAME
        } else {
            code
        };
        Language {
            code: code.to_string(),
            name: name.to_string(),
            words: BTreeMap::new(),
        }
    }

    pub fn read(code: &str, bytes: &[u8]) -> Result<(Language, Vec<String>), String> {
        let code = plain("the name of a language file", code)?;
        let json = read::parse(bytes).map_err(|error| error.to_string())?;
        if let Some(name) = json.repeated_name() {
            return Err(format!("has {name:?} twice"));
        }
        let mut members = Members::of(&json)?;
        read::check_format(members.need("format")?, FORMAT, VERSION, "language file")?;
        let name = members.text("name")?.trim().to_string();
        if name.is_empty() {
            return Err("needs \"name\", what the player reads in the settings".to_string());
        }
        let mut words = BTreeMap::new();
        let mut told = Vec::new();
        match members.take("words") {
            None => {}
            Some(Json::Object(pairs)) => {
                for (text, translated) in pairs {
                    let Some(translated) = translated.text() else {
                        told.push(format!(
                            "the words for {text:?} should be text, found {}",
                            translated.what()
                        ));
                        continue;
                    };
                    for place in places(text).difference(&places(translated)) {
                        told.push(format!("the words for {text:?} leave out {place}"));
                    }
                    if !translated.trim().is_empty() {
                        words.insert(text.clone(), translated.to_string());
                    }
                }
            }
            Some(other) => {
                return Err(format!(
                    "\"words\" should be an object, found {}",
                    other.what()
                ));
            }
        }
        told.extend(unknown_members(&members.rest()));
        Ok((Language { code, name, words }, told))
    }
}

pub fn project_languages(root: &Path, about: &ProjectFile) -> (Vec<Language>, Vec<Warning>) {
    let mut languages = Vec::new();
    let mut warnings = files_described(root, LANGUAGE_FOLDER, LANGUAGE_ENDING, |code, bytes| {
        let (language, told) = Language::read(code, bytes)?;
        languages.push(language);
        Ok(told)
    });
    let first = about.language.as_deref().unwrap_or(USUAL_LANGUAGE);
    match languages.iter().position(|language| language.code == first) {
        Some(at) => languages[..=at].rotate_right(1),
        None if languages.is_empty() && first == USUAL_LANGUAGE => {}
        None => {
            languages.insert(0, Language::new(first));
            if first != USUAL_LANGUAGE {
                warnings.push(Warning {
                    object: None,
                    reason: format!(
                        "the game is written in {first:?}, and there is no {} with the words of the engine",
                        language_file(first)
                    ),
                });
            }
        }
    }
    (languages, warnings)
}

fn add(texts: &mut BTreeSet<String>, text: &str) {
    if !text.trim().is_empty() && text.trim() != NEW_PAGE {
        texts.insert(text.to_string());
    }
}

fn add_object(texts: &mut BTreeSet<String>, object: &Object, kinds: &Kinds) {
    let base = object.base_kind(kinds);
    let shown = SHOWN_TO_THE_PLAYER.iter().filter(|(kind, _)| *kind == base);
    for place in shown {
        match object.get(kinds, place.1) {
            Some(Value::Text(text)) if text.is_empty() => {
                if NAMED_AFTER_THE_OBJECT.contains(place) {
                    add(texts, &object.name);
                }
            }
            Some(Value::Text(text)) => add(texts, text),
            Some(Value::Lines(rows)) => rows.iter().for_each(|row| add(texts, row)),
            _ => {}
        }
    }
}

pub fn texts_in_a_level(level: &Level, kinds: &Kinds) -> BTreeSet<String> {
    let mut texts = BTreeSet::new();
    for object in level.objects() {
        add_object(&mut texts, object, kinds);
    }
    texts
}

fn text_in_quotes(script: &str) -> Option<(String, &str)> {
    let mut letters = script.strip_prefix('"')?.chars();
    let mut text = String::new();
    loop {
        match letters.next()? {
            '"' => return Some((text, letters.as_str())),
            '\\' => text.push(match letters.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                other => other,
            }),
            letter => text.push(letter),
        }
    }
}

pub fn texts_in_a_script(script: &str) -> BTreeSet<String> {
    let mut texts = BTreeSet::new();
    for (at, _) in script.match_indices(SAY) {
        let (before, after) = (&script[..at], &script[at + SAY.len()..]);
        let is_part_of_a_word =
            before.ends_with(|letter: char| letter.is_alphanumeric() || letter == '_');
        let line = before.rsplit('\n').next().unwrap_or(before);
        if is_part_of_a_word || line.contains(COMMENT) {
            continue;
        }
        let quoted = after.trim_start().strip_prefix('(').map(str::trim_start);
        if let Some((text, rest)) = quoted.and_then(text_in_quotes)
            && rest.trim_start().starts_with(')')
        {
            add(&mut texts, &text);
        }
    }
    texts
}

pub fn texts_in_a_graph(graph: &str) -> BTreeSet<String> {
    let mut texts = BTreeSet::new();
    let Ok((file, _)) = GraphFile::read(graph) else {
        return texts;
    };
    let boxes = file
        .functions
        .values()
        .flat_map(|function| function.boxes.values());
    for one in boxes {
        if let Step::Say(said) = &one.step {
            add(&mut texts, said);
        }
    }
    texts
}

fn texts_handed_over(project: &Project) -> BTreeSet<String> {
    let graphs = project.graphs();
    let graphs = graphs.filter_map(|(_, text)| GraphFile::read(text).ok());
    let graphs: Vec<GraphFile> = graphs.map(|(graph, _)| graph).collect();
    let functions = || graphs.iter().flat_map(|graph| graph.functions.iter());
    let is_a_text = |function: &str, input: &str| {
        let takes = functions().filter(|(name, _)| *name == function);
        let mut takes = takes.flat_map(|(_, known)| &known.takes);
        takes.any(|known| known.name == input && known.sort == Sort::Text)
    };
    let mut texts = BTreeSet::new();
    for one in functions().flat_map(|(_, function)| function.boxes.values()) {
        let Step::Run(run) = &one.step else {
            continue;
        };
        for (input, given) in &run.with {
            if let Given::Text(text) = given
                && is_a_text(&run.function, input)
            {
                add(&mut texts, text);
            }
        }
    }
    texts
}

pub fn texts_of_the_game(
    about: &ProjectFile,
    project: &Project,
    items: &Items,
) -> BTreeSet<String> {
    let mut texts = BTreeSet::new();
    add(&mut texts, &about.name);
    for (_, level) in project.levels() {
        texts.extend(texts_in_a_level(level, project.kinds()));
    }
    for (_, script) in project.scripts() {
        texts.extend(texts_in_a_script(script));
    }
    for (_, graph) in project.graphs() {
        texts.extend(texts_in_a_graph(graph));
    }
    texts.extend(texts_handed_over(project));
    for (_, item) in items.iter() {
        add(&mut texts, &item.label);
        add(&mut texts, &item.text);
    }
    texts
}

pub fn missing_words(
    languages: &[Language],
    of_the_game: &BTreeSet<String>,
    of_the_engine: &BTreeSet<String>,
) -> Vec<String> {
    let Some((first, others)) = languages.split_first() else {
        return Vec::new();
    };
    let is_missing = |language: &Language, text: &str| {
        let has_words = language.words.contains_key(text);
        (!has_words).then(|| {
            format!(
                "{} has no words for {text:?}",
                language_file(&language.code)
            )
        })
    };
    let of_the_first = of_the_engine
        .iter()
        .filter(|_| first.code != USUAL_LANGUAGE)
        .filter_map(|text| is_missing(first, text));
    let mut missing: Vec<String> = of_the_first.collect();
    let mut wanted: BTreeSet<&str> = first.words.keys().map(String::as_str).collect();
    wanted.extend(of_the_game.iter().chain(of_the_engine).map(String::as_str));
    for language in others {
        let texts = wanted.iter();
        missing.extend(texts.filter_map(|text| is_missing(language, text)));
    }
    missing
}
