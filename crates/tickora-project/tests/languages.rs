use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use tickora_project::{
    Kinds, Language, ProjectFile, ProjectFolder, language_file, missing_words, project_languages,
    texts_in_a_graph, texts_in_a_script,
};

const LEVEL: &str = r#"{"format": "tickora-level 0", "objects": [
    {"id": "note-a", "kind": "note", "name": "Old letter", "at": [0, 0, 0],
      "set": {"model": "meshes/a.glb", "text": ["Burn this.", "", "[new_page]", "Now."]}},
    {"id": "key-a", "kind": "key", "name": "Key 3", "at": [0, 0, 0],
      "set": {"model": "meshes/a.glb", "label": "cellar key"}},
    {"id": "trigger-a", "kind": "trigger", "at": [0, 0, 0], "set": {"message": "It is cold."}}
]}"#;
const SCRIPT: &str =
    "fn a(me, who) {\n    say(\"Who is \\\"there\\\"?\");\n    // say(\"Never\");\n}\n";
const ITEM: &str = r#"{"format": "tickora-item 0", "label": "fuse", "text": "Still good.", "model": "meshes/a.glb"}"#;
const TEXTS: [&str; 9] = [
    "Burn this.",
    "It is cold.",
    "Now.",
    "Old letter",
    "Still good.",
    "The House",
    "Who is \"there\"?",
    "cellar key",
    "fuse",
];

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str, about: &str) -> Scratch {
        let folder = format!("tickora-languages-{name}-{}", std::process::id());
        let scratch = Scratch(std::env::temp_dir().join(folder));
        let _ = fs::remove_dir_all(&scratch.0);
        for (file, text) in [
            ("tickora.json", about),
            ("levels/hall.level.json", LEVEL),
            ("levels/hall.rhai", SCRIPT),
            ("items/fuse.item.json", ITEM),
        ] {
            scratch.write(file, text);
        }
        scratch
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn told(&self) -> Vec<String> {
        let (folder, _) = ProjectFolder::open(&self.0, Kinds::engine()).unwrap();
        folder.warnings().iter().map(ToString::to_string).collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn about(more: &str) -> String {
    format!(r#"{{"format": "tickora-project 0", "name": "The House"{more}}}"#)
}

fn spanish(words: &[&str]) -> String {
    let words = words.iter().map(|text| format!("{text:?}: \"palabras\""));
    let words: Vec<String> = words.collect();
    format!(
        r#"{{"format": "tickora-words 0", "name": "Spanish", "words": {{{}}}}}"#,
        words.join(", ")
    )
}

#[test]
fn every_text_the_player_reads_is_asked_for_and_a_missing_one_is_named() {
    let scratch = Scratch::new("asked", &about(""));
    assert_eq!(scratch.told(), [""; 0]);
    scratch.write("languages/es.json", &spanish(&[]));
    let missing = |text: &&str| format!("languages/es.json has no words for {text:?}");
    let all: Vec<String> = TEXTS.iter().map(missing).collect();
    assert_eq!(scratch.told(), all);
    scratch.write("languages/es.json", &spanish(&TEXTS[1..]));
    assert_eq!(scratch.told(), all[..1]);
    scratch.write("languages/es.json", &spanish(&TEXTS));
    assert_eq!(scratch.told(), [""; 0]);
}

#[test]
fn a_broken_language_is_named_and_the_others_are_read() {
    let scratch = Scratch::new("broken", &about(""));
    scratch.write("languages/fr.json", "{\"format\": oops}");
    scratch.write("languages/Big.json", &spanish(&[]));
    scratch.write("languages/es.json", &spanish(&TEXTS));
    scratch.write("languages/notes.txt", "not a language");
    let (languages, told) = project_languages(&scratch.0, &ProjectFile::new("x"));
    let codes: Vec<&str> = languages.iter().map(|it| it.code.as_str()).collect();
    assert_eq!(codes, ["en", "es"]);
    assert_eq!(languages[0].name, "English");
    assert_eq!(told.len(), 2, "{told:?}");
    for file in ["fr", "Big"].map(language_file) {
        assert!(told.iter().any(|it| it.reason.contains(&file)), "{told:?}");
    }
}

#[test]
fn a_game_can_be_written_in_another_language_than_the_engine() {
    let text = about(r#", "language": "es""#);
    let project = ProjectFile::read(text.as_bytes()).unwrap();
    assert_eq!(project.language.as_deref(), Some("es"));
    assert_eq!(
        ProjectFile::read(project.write().as_bytes()),
        Ok(project.clone())
    );
    let scratch = Scratch::new("written", &text);
    assert!(scratch.told()[0].contains("languages/es.json"));
    scratch.write("languages/es.json", &spanish(&["Settings"]));
    scratch.write("languages/en.json", &spanish(&TEXTS));
    let (languages, told) = project_languages(&scratch.0, &project);
    assert_eq!(told, []);
    assert_eq!(languages[0].code, "es");
    let engine = BTreeSet::from(["Settings", "Volume"].map(str::to_string));
    let missing = missing_words(&languages, &BTreeSet::new(), &engine);
    assert_eq!(
        missing,
        [
            "languages/es.json has no words for \"Volume\"",
            "languages/en.json has no words for \"Settings\"",
            "languages/en.json has no words for \"Volume\"",
        ]
    );
}

#[test]
fn words_that_lose_a_place_are_named_and_empty_ones_count_as_missing() {
    let read = |words: &str| {
        let text =
            format!(r#"{{"format": "tickora-words 0", "name": "Spanish", "words": {words}}}"#);
        Language::read("es", text.as_bytes())
    };
    let (language, told) = read(r#"{"take the {1}": "tomar", "Yes": "", "No": 3}"#).unwrap();
    assert_eq!(language.words.len(), 1);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(
        told.iter().any(|it| it.contains("leave out {1}")),
        "{told:?}"
    );
    assert!(read(r#"{"Yes": "a", "Yes": "b"}"#).is_err());
    assert!(read("[]").is_err());
    assert!(Language::read("es", br#"{"format": "tickora-words 0"}"#).is_err());
}

#[test]
fn only_whole_texts_that_a_script_says_are_found() {
    let script = "say( \"One\\n\" ); essay(\"Two\"); say(\"Three\" + 3); say(`Four`); say(\"\");\nx.say(\"Five\")";
    let found: Vec<String> = texts_in_a_script(script).into_iter().collect();
    assert_eq!(found, ["Five", "One\n"]);
}

#[test]
fn the_texts_that_a_graph_says_are_found_and_a_broken_graph_gives_none() {
    let graph = r#"{"format": "tickora-graph 0", "functions": {"f": {
        "boxes": {"say-a2b3": {"say": "It is locked."}, "wait-h6xs": {"wait": 1.5}},
        "wires": {"start": "say-a2b3", "say-a2b3": "wait-h6xs"}}}}"#;
    let found: Vec<String> = texts_in_a_graph(graph).into_iter().collect();
    assert_eq!(found, ["It is locked."]);
    assert!(texts_in_a_graph("{").is_empty());
}
