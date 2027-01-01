use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tickora_core::debugging::{Mark, Spot};
use tickora_core::path::AssetPath;
use tickora_project::graph::GraphFile;
use tickora_script::lines_that_run;

use crate::open::OpenProject;

pub const KEPT_IN: &str = "work/editor/debugger";
pub const FILE: &str = "marks.json";
const FORMAT: &str = "tickora-editor-marks 0";
const IGNORE_FILE: &str = ".gitignore";
const IGNORE_ALL: &str = "*\n";
const NO_LINE: &str = "Nothing runs on that line or below it, so the game cannot stop there";

#[derive(Serialize, Deserialize)]
struct Written {
    format: String,
    marks: Vec<WrittenMark>,
}

#[derive(Serialize, Deserialize)]
struct WrittenMark {
    file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    function: Option<String>,
    #[serde(default, rename = "box", skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default)]
    words: String,
}

#[derive(Default)]
pub struct Stops {
    writes: bool,
    root: Option<PathBuf>,
    marks: BTreeMap<Mark, String>,
    looked_at: Option<u64>,
    problem: Option<String>,
}

fn read(path: &Path) -> Result<BTreeMap<Mark, String>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error.to_string()),
    };
    let written: Written = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if written.format != FORMAT {
        return Err(format!("its format is {:?}", written.format));
    }
    let marks = written.marks.into_iter().filter_map(|one| {
        let mark = match (one.line, one.function, one.id) {
            (Some(line), ..) => Mark::line(&one.file, line),
            (None, Some(function), Some(id)) => Mark::of_a_box(&one.file, &function, &id),
            _ => return None,
        };
        Some((mark, one.words))
    });
    Ok(marks.collect())
}

fn words_of(text: &str, line: usize) -> Option<&str> {
    let words = text.lines().nth(line.checked_sub(1)?)?.trim();
    (!words.is_empty()).then_some(words)
}

fn moved(text: &str, line: usize, words: &str) -> Option<usize> {
    if words_of(text, line) == Some(words) {
        return Some(line);
    }
    let same = (1..)
        .zip(text.lines())
        .filter(|(_, other)| other.trim() == words);
    let nearest = same
        .map(|(other, _)| other)
        .min_by_key(|other: &usize| other.abs_diff(line));
    nearest.or_else(|| words_of(text, line).map(|_| line))
}

fn has_box(text: &str, function: &str, id: &str) -> bool {
    match GraphFile::read(text) {
        Ok((graph, _)) => {
            let function = graph.functions.get(function);
            function.is_some_and(|function| function.boxes.contains_key(id))
        }
        Err(_) => true,
    }
}

impl Stops {
    pub fn writes_files(&mut self) {
        self.writes = true;
    }

    pub fn open(&mut self, root: Option<&Path>) {
        *self = Stops {
            writes: self.writes,
            root: root.map(Path::to_path_buf),
            ..Stops::default()
        };
        let Some(path) = self.path() else {
            return;
        };
        match read(&path) {
            Ok(marks) => self.marks = marks,
            Err(reason) => {
                self.problem = Some(format!("{} was not used: {reason}", path.display()));
            }
        }
    }

    fn path(&self) -> Option<PathBuf> {
        let root = self.root.as_ref().filter(|_| self.writes)?;
        Some(root.join(KEPT_IN).join(FILE))
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn marks(&self) -> impl ExactSizeIterator<Item = (&Mark, &str)> {
        self.marks
            .iter()
            .map(|(mark, words)| (mark, words.as_str()))
    }

    pub fn has(&self, mark: &Mark) -> bool {
        self.marks.contains_key(mark)
    }

    pub fn lines_of(&self, file: &AssetPath) -> Vec<usize> {
        let marks = self.marks.keys().filter(|mark| mark.file == file.as_str());
        let lines = marks.filter_map(|mark| match mark.spot {
            Spot::Line(line) => Some(line),
            Spot::Box { .. } => None,
        });
        lines.collect()
    }

    pub fn boxes_of(&self, file: &AssetPath, name: &str) -> BTreeSet<String> {
        let marks = self.marks.keys().filter(|mark| mark.file == file.as_str());
        let boxes = marks.filter_map(|mark| match &mark.spot {
            Spot::Box { function, id } if function == name => Some(id.clone()),
            _ => None,
        });
        boxes.collect()
    }

    pub fn put(&mut self, mark: &Mark, text: &str) -> Result<Mark, String> {
        let (mark, words) = match &mark.spot {
            Spot::Line(line) => {
                let lines = lines_that_run(text)
                    .ok_or("The script has a mistake, so its lines cannot be marked yet")?;
                let line = *lines.range(line..).next().ok_or(NO_LINE)?;
                let words = words_of(text, line).unwrap_or_default();
                (Mark::line(&mark.file, line), words)
            }
            Spot::Box { function, id } => {
                if !has_box(text, function, id) {
                    return Err(format!("{} has no box {id} in {function}", mark.file));
                }
                (mark.clone(), "")
            }
        };
        self.marks.insert(mark.clone(), words.to_string());
        self.save();
        Ok(mark)
    }

    pub fn take_away(&mut self, mark: &Mark) -> bool {
        let was_there = self.marks.remove(mark).is_some();
        if was_there {
            self.save();
        }
        was_there
    }

    pub fn turn(&mut self, mark: &Mark, text: &str) -> Result<(), String> {
        if self.take_away(mark) {
            return Ok(());
        }
        let before = self.marks.len();
        let put = self.put(mark, text)?;
        if self.marks.len() == before {
            self.take_away(&put);
        }
        Ok(())
    }

    pub fn follow(&mut self, project: &OpenProject) {
        if self.looked_at == Some(project.revision()) {
            return;
        }
        self.looked_at = Some(project.revision());
        let before = self.marks.clone();
        self.marks = before
            .iter()
            .filter_map(|(mark, words)| {
                let file = AssetPath::new(&mark.file).ok()?;
                let text = project.project().script(&file)?;
                match &mark.spot {
                    Spot::Line(line) => {
                        let line = moved(text, *line, words)?;
                        let words = words_of(text, line)?.to_string();
                        Some((Mark::line(&mark.file, line), words))
                    }
                    Spot::Box { function, id } => {
                        has_box(text, function, id).then(|| (mark.clone(), words.clone()))
                    }
                }
            })
            .collect();
        if self.marks != before {
            self.save();
        }
    }

    fn save(&mut self) {
        let Some(path) = self.path() else {
            return;
        };
        let marks = self.marks.iter().map(|(mark, words)| {
            let (line, function, id) = match &mark.spot {
                Spot::Line(line) => (Some(*line), None, None),
                Spot::Box { function, id } => (None, Some(function.clone()), Some(id.clone())),
            };
            WrittenMark {
                file: mark.file.clone(),
                line,
                function,
                id,
                words: words.clone(),
            }
        });
        let written = Written {
            format: FORMAT.to_string(),
            marks: marks.collect(),
        };
        let text = serde_json::to_string_pretty(&written).expect("the marks are plain data");
        let saved = crate::layout::replace(&path, &(text + "\n")).and_then(|()| {
            let folder = path.parent().unwrap_or(&path);
            fs::write(folder.join(IGNORE_FILE), IGNORE_ALL)
        });
        self.problem = saved
            .err()
            .map(|reason| format!("{} is not saved: {reason}", path.display()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "levels/cellar.rhai";
    const TEXT: &str = "fn bang(me, who) {\n\n    say(\"a\");\n    say(\"b\");\n}\n";

    fn lines(stops: &Stops) -> Vec<usize> {
        stops.lines_of(&AssetPath::new(SCRIPT).unwrap())
    }

    #[test]
    fn a_mark_goes_to_the_next_line_that_runs_and_is_turned_off_again() {
        let mut stops = Stops::default();
        stops.turn(&Mark::line(SCRIPT, 1), TEXT).unwrap();
        assert_eq!(lines(&stops), [3]);
        stops.turn(&Mark::line(SCRIPT, 2), TEXT).unwrap();
        assert_eq!(lines(&stops), [0; 0]);
        assert!(stops.turn(&Mark::line(SCRIPT, 5), TEXT).is_err());
        assert!(stops.turn(&Mark::line(SCRIPT, 1), "fn (").is_err());
        assert_eq!(stops.marks().len(), 0);
    }

    #[test]
    fn a_mark_follows_its_line_when_others_are_written_above_it() {
        let longer = TEXT.replace("\n\n", "\n\n    say(\"new\");\n\n");
        assert_eq!(moved(TEXT, 4, "say(\"b\");"), Some(4));
        assert_eq!(moved(&longer, 4, "say(\"b\");"), Some(6));
        assert_eq!(moved(TEXT, 3, "say(\"gone\");"), Some(3));
        assert_eq!(moved(TEXT, 9, "say(\"gone\");"), None);
    }

    #[test]
    fn marks_are_there_again_when_the_project_is_opened_again() {
        let name = format!("tickora-marks-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&root);
        let mut stops = Stops::default();
        stops.writes_files();
        stops.open(Some(&root));
        let line = stops.put(&Mark::line(SCRIPT, 4), TEXT).unwrap();
        let graph = r#"{"format": "tickora-graph 0", "functions": {"f": {"boxes": {"say-aaaa": {"say": "x"}}, "wires": {"start": "say-aaaa"}}}}"#;
        let known = Mark::of_a_box("levels/cellar.graph.json", "f", "say-aaaa");
        stops.put(&known, graph).unwrap();
        let unknown = Mark::of_a_box("levels/cellar.graph.json", "f", "say-bbbb");
        assert!(stops.put(&unknown, graph).is_err());
        assert_eq!(stops.problem(), None);
        let mut again = Stops::default();
        again.writes_files();
        again.open(Some(&root));
        assert!(again.has(&line) && again.has(&known));
        assert_eq!(again.marks().len(), 2);
        fs::write(root.join(KEPT_IN).join(FILE), "{").unwrap();
        again.open(Some(&root));
        assert!(again.problem().unwrap().contains("was not used"));
        fs::remove_dir_all(&root).unwrap();
    }
}
