use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tickora_core::path::AssetPath;

use crate::backup::{Backup, Backups, Why};
use crate::folder::{
    self, ASSET_FOLDER, PROJECT_FILE, contents, files_in, level_kinds, place, plain, project_kinds,
    write_whole,
};
use crate::graph::{GRAPH_ENDING, GRAPH_FOLDER};
use crate::item_file::{self, ITEM_ENDING, ITEM_FOLDER};
use crate::json::Json;
use crate::kind::Kinds;
use crate::kind_file::{self, KIND_ENDING, KIND_FOLDER};
use crate::language_file::{self, LANGUAGE_ENDING, LANGUAGE_FOLDER};
use crate::letters::rooms_from_letters;
use crate::level::Level;
use crate::meter_file::{self, METER_ENDING, METER_FOLDER};
use crate::project::{LEVEL_ENDING, LEVEL_FOLDER};
use crate::read;
use crate::text_file::{MATERIAL_ENDING, MATERIAL_FOLDER};
use crate::write;

const HALF_CONVERTED: &str = ".converting";
const FORMAT_MEMBER: &str = "format";
const VERSION_MEMBER: &str = "version";
const NOTHING_CHANGED: &str = "Nothing was changed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileSort {
    pub folder: &'static str,
    pub ending: &'static str,
    pub format: &'static str,
    pub what: &'static str,
    pub newest: u32,
}

pub type StepDoes = fn(&mut Json, &Around, &mut Told) -> Result<(), String>;

#[derive(Clone, Copy, Debug)]
pub struct ConversionStep {
    pub format: &'static str,
    pub from: u32,
    pub to: u32,
    pub does: StepDoes,
}

#[derive(Clone, Debug)]
pub struct Chain {
    sorts: Vec<FileSort>,
    steps: Vec<ConversionStep>,
}

#[derive(Debug)]
pub struct Around<'a> {
    root: &'a Path,
    own_kinds: &'a Kinds,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversionNote {
    pub file: AssetPath,
    pub object: Option<String>,
    pub what: String,
}

#[derive(Debug)]
pub struct Told {
    file: AssetPath,
    changes: Vec<ConversionNote>,
    left: Vec<ConversionNote>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rewritten {
    file: AssetPath,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Conversion {
    root: PathBuf,
    files: Vec<Rewritten>,
    changes: Vec<ConversionNote>,
    left: Vec<ConversionNote>,
}

type PutInPlace<'a> = &'a mut dyn FnMut(&Path, &Path) -> io::Result<()>;

impl FileSort {
    const fn in_the_format(
        folder: &'static str,
        ending: &'static str,
        what: &'static str,
        format: &'static str,
        newest: u32,
    ) -> FileSort {
        FileSort {
            folder,
            ending,
            format,
            what,
            newest,
        }
    }

    fn files(&self, root: &Path) -> Result<Vec<AssetPath>, String> {
        if self.folder.is_empty() {
            return Ok(vec![plain(self.ending)]);
        }
        files_in(root, self.folder, &[self.ending], &mut Vec::new())
    }

    fn version_of(&self, json: &Json) -> Option<u32> {
        let format = json.member(FORMAT_MEMBER)?.text()?;
        if format == self.format {
            return match json.member(VERSION_MEMBER)? {
                Json::Number(version) => version.parse().ok(),
                _ => None,
            };
        }
        let version = format.strip_prefix(self.format)?.strip_prefix(' ')?;
        version.parse().ok()
    }

    fn write_version(&self, json: &mut Json, version: u32) {
        let has_its_own_member = json.member(VERSION_MEMBER).is_some()
            && json.member(FORMAT_MEMBER).and_then(Json::text) == Some(self.format);
        let (name, value) = if has_its_own_member {
            (VERSION_MEMBER, Json::Number(version.to_string()))
        } else {
            let text = format!("{} {version}", self.format);
            (FORMAT_MEMBER, Json::Text(text))
        };
        json.set_member(name, value);
    }
}

impl Around<'_> {
    pub fn has_asset(&self, file: &str) -> bool {
        self.root.join(ASSET_FOLDER).join(file).is_file()
    }

    pub fn has_own_kind(&self, name: &str) -> bool {
        self.own_kinds.get(name).is_some()
    }
}

impl Told {
    fn about(file: &AssetPath) -> Told {
        Told {
            file: file.clone(),
            changes: Vec::new(),
            left: Vec::new(),
        }
    }

    fn note(&self, object: Option<&str>, what: String) -> ConversionNote {
        ConversionNote {
            file: self.file.clone(),
            object: object.map(str::to_string),
            what,
        }
    }

    pub fn changed(&mut self, object: Option<&str>, what: impl Into<String>) {
        let note = self.note(object, what.into());
        self.changes.push(note);
    }

    pub fn left(&mut self, object: Option<&str>, what: impl Into<String>) {
        let note = self.note(object, what.into());
        self.left.push(note);
    }
}

impl fmt::Display for ConversionNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.file)?;
        if let Some(object) = &self.object {
            write!(f, "{object}: ")?;
        }
        f.write_str(&self.what)
    }
}

impl Chain {
    pub fn new(sorts: Vec<FileSort>, steps: Vec<ConversionStep>) -> Chain {
        Chain { sorts, steps }
    }

    pub fn engine() -> Chain {
        let sort = FileSort::in_the_format;
        Chain {
            sorts: vec![
                sort("", PROJECT_FILE, "project", folder::FORMAT, folder::VERSION),
                sort(
                    LEVEL_FOLDER,
                    LEVEL_ENDING,
                    "level",
                    write::FORMAT,
                    write::VERSION,
                ),
                sort(LEVEL_FOLDER, GRAPH_ENDING, "graph", "tickora-graph", 0),
                sort(GRAPH_FOLDER, GRAPH_ENDING, "graph", "tickora-graph", 0),
                sort(
                    MATERIAL_FOLDER,
                    MATERIAL_ENDING,
                    "material",
                    "tickora-material",
                    0,
                ),
                sort(
                    ITEM_FOLDER,
                    ITEM_ENDING,
                    "item",
                    item_file::FORMAT,
                    item_file::VERSION,
                ),
                sort(
                    METER_FOLDER,
                    METER_ENDING,
                    "meter",
                    meter_file::FORMAT,
                    meter_file::VERSION,
                ),
                sort(
                    KIND_FOLDER,
                    KIND_ENDING,
                    "kind",
                    kind_file::FORMAT,
                    kind_file::VERSION,
                ),
                sort(
                    LANGUAGE_FOLDER,
                    LANGUAGE_ENDING,
                    "language file",
                    language_file::FORMAT,
                    language_file::VERSION,
                ),
            ],
            steps: vec![ConversionStep {
                format: write::FORMAT,
                from: 0,
                to: 0,
                does: rooms_from_letters,
            }],
        }
    }

    pub fn sorts(&self) -> &[FileSort] {
        &self.sorts
    }

    fn climb(
        &self,
        sort: &FileSort,
        mut version: u32,
        json: &mut Json,
        around: &Around,
        told: &mut Told,
    ) -> Result<(), String> {
        let started_at = version;
        loop {
            let here = |step: &&ConversionStep| step.format == sort.format && step.from == version;
            for step in self.steps.iter().filter(here).filter(|it| it.to == version) {
                (step.does)(json, around, told)?;
            }
            if version == sort.newest {
                break;
            }
            let onward = self.steps.iter().filter(here).find(|it| it.to > version);
            let step = onward
                .ok_or_else(|| format!("this Tickora knows no way on from format {version}"))?;
            (step.does)(json, around, told)?;
            version = step.to;
            sort.write_version(json, version);
        }
        if version != started_at {
            let what = format!("goes from format {started_at} to format {version}");
            told.changed(None, what);
        }
        Ok(())
    }

    pub fn look(&self, root: &Path) -> Result<Conversion, String> {
        let (own_kinds, _) = project_kinds(root, Kinds::engine());
        let around = Around {
            root,
            own_kinds: &own_kinds,
        };
        let mut found = Conversion {
            root: root.to_path_buf(),
            files: Vec::new(),
            changes: Vec::new(),
            left: Vec::new(),
        };
        let mut newer = Vec::new();
        let mut failed = Vec::new();
        for sort in &self.sorts {
            for file in sort.files(root)? {
                let Some(before) = contents(&place(root, &file)?, &file)? else {
                    continue;
                };
                let mut told = Told::about(&file);
                let json = read::parse(&before).ok();
                let Some(mut json) = json.filter(|it| it.repeated_name().is_none()) else {
                    told.left(None, "cannot be read as it is");
                    found.left.append(&mut told.left);
                    continue;
                };
                let Some(version) = sort.version_of(&json) else {
                    told.left(
                        None,
                        format!("does not say which {} format it has", sort.what),
                    );
                    found.left.append(&mut told.left);
                    continue;
                };
                if version > sort.newest {
                    newer.push(format!(
                        "{file} is a {} of format {version}, and this Tickora reads up to format {}",
                        sort.what, sort.newest
                    ));
                    continue;
                }
                let was = json.clone();
                let after = self
                    .climb(sort, version, &mut json, &around, &mut told)
                    .and_then(|()| {
                        let is_new = json != was;
                        is_new
                            .then(|| written(root, sort, &file, &json))
                            .transpose()
                    });
                match after {
                    Ok(Some(after)) => found.files.push(Rewritten {
                        file,
                        before: Some(before),
                        after,
                    }),
                    Ok(None) => {}
                    Err(reason) => failed.push(format!("{file} cannot be converted: {reason}")),
                }
                found.changes.append(&mut told.changes);
                found.left.append(&mut told.left);
            }
        }
        if !newer.is_empty() {
            return Err(format!(
                "a newer Tickora made this project: {}. {NOTHING_CHANGED}; open it with that Tickora or a later one",
                newer.join("; ")
            ));
        }
        if !failed.is_empty() {
            return Err(format!("{}. {NOTHING_CHANGED}", failed.join("; ")));
        }
        Ok(found)
    }
}

fn written(root: &Path, sort: &FileSort, file: &AssetPath, json: &Json) -> Result<Vec<u8>, String> {
    let text = json.print();
    if sort.format != write::FORMAT || sort.newest != write::VERSION {
        return Ok(text.into_bytes());
    }
    let (kinds, _) = level_kinds(root, Kinds::engine(), file.as_str(), text.as_bytes());
    let level = Level::read(&kinds, text.as_bytes()).map_err(|error| error.to_string())?;
    Ok(level.write().into_bytes())
}

fn half(path: &Path) -> PathBuf {
    let mut name = path.file_name().map(OsString::from).unwrap_or_default();
    name.push(HALF_CONVERTED);
    path.with_file_name(name)
}

fn write_half(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(half(path))?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn drop_halves(places: &[PathBuf]) {
    for place in places {
        let _ = fs::remove_file(half(place));
    }
}

fn put_back(it: &Rewritten, place: &Path) -> io::Result<()> {
    match &it.before {
        Some(before) => write_whole(place, before),
        None => fs::remove_file(place),
    }
}

fn put_back_first(files: &[Rewritten], places: &[PathBuf], count: usize) -> Vec<String> {
    let changed = files.iter().zip(places).take(count);
    changed
        .filter(|(it, place)| put_back(it, place).is_err())
        .map(|(it, _)| it.file.to_string())
        .collect()
}

fn replace_all(
    root: &Path,
    files: &[Rewritten],
    why: Why,
    put: PutInPlace,
) -> Result<Backup, String> {
    let mut places = Vec::new();
    for it in files {
        let place = place(root, &it.file)?;
        let now = contents(&place, &it.file)?;
        if now != it.before {
            return Err(format!(
                "{} changed after the list was made. {NOTHING_CHANGED}; look again",
                it.file
            ));
        }
        places.push(place);
    }
    let backup =
        Backups::keep_whole(root, why).map_err(|reason| format!("{reason}. {NOTHING_CHANGED}"))?;
    for (it, place) in files.iter().zip(&places) {
        let folder = place.parent().map_or(Ok(()), fs::create_dir_all);
        if let Err(error) = folder.and_then(|()| write_half(place, &it.after)) {
            drop_halves(&places);
            return Err(format!(
                "{} cannot be written: {error}. {NOTHING_CHANGED}",
                it.file
            ));
        }
    }
    for (count, (it, place)) in files.iter().zip(&places).enumerate() {
        let Err(error) = put(&half(place), place) else {
            continue;
        };
        drop_halves(&places);
        let stuck = put_back_first(files, &places, count);
        let failed = format!("{} cannot be written: {error}", it.file);
        return Err(if stuck.is_empty() {
            format!("{failed}. What was written before it is as it was again")
        } else {
            format!(
                "{failed}. These could not be put back either: {}. They are as they were in {}",
                stuck.join(", "),
                backup.folder().display()
            )
        });
    }
    Ok(backup)
}

pub fn take_back(root: &Path, backup: &Backup) -> Result<Backup, String> {
    let mut files = Vec::new();
    for (file, after) in backup.read_files()? {
        let now = contents(&place(root, &file)?, &file)?;
        if now.as_deref() != Some(after.as_slice()) {
            files.push(Rewritten {
                file,
                before: now,
                after,
            });
        }
    }
    replace_all(root, &files, Why::BringBack, &mut |from, to| {
        fs::rename(from, to)
    })
}

pub fn before_the_last_conversion(root: &Path) -> Result<Backup, String> {
    let mut all = Backups::listed(root)?.into_iter();
    all.find(|backup| backup.why() == Why::Converted)
        .ok_or_else(|| "this project has no backup from a conversion".to_string())
}

impl Conversion {
    pub fn look(root: &Path) -> Result<Conversion, String> {
        Chain::engine().look(root)
    }

    pub fn is_needed(&self) -> bool {
        !self.files.is_empty()
    }

    pub fn files(&self) -> impl ExactSizeIterator<Item = &AssetPath> {
        self.files.iter().map(|it| &it.file)
    }

    pub fn changes(&self) -> &[ConversionNote] {
        &self.changes
    }

    pub fn left(&self) -> &[ConversionNote] {
        &self.left
    }

    pub fn text(&self) -> String {
        let listed = |notes: &[ConversionNote]| {
            let lines = notes.iter().map(|note| format!("  {note}\n"));
            lines.collect::<String>()
        };
        let mut text = format!("What changes:\n{}", listed(&self.changes));
        if !self.left.is_empty() {
            text += &format!("What stays as it is:\n{}", listed(&self.left));
        }
        text
    }

    pub fn convert(&self) -> Result<Backup, String> {
        self.convert_through(&mut |from, to| fs::rename(from, to))
    }

    fn convert_through(&self, put: PutInPlace) -> Result<Backup, String> {
        replace_all(&self.root, &self.files, Why::Converted, put)
    }
}

impl Json {
    pub(crate) fn member(&self, name: &str) -> Option<&Json> {
        let Json::Object(members) = self else {
            return None;
        };
        let mut members = members.iter();
        members.find(|(found, _)| found == name).map(|(_, it)| it)
    }

    pub(crate) fn set_member(&mut self, name: &str, value: Json) {
        let Json::Object(members) = self else {
            return;
        };
        let mut sorted: BTreeMap<String, Json> = std::mem::take(members).into_iter().collect();
        sorted.insert(name.to_string(), value);
        members.extend(sorted);
    }
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;

    use super::*;
    use crate::graph::GRAPH_FORMAT;

    const LEVELS: [&str; 3] = ["a", "b", "c"];

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let name = format!("tickora-converting-{name}-{}", std::process::id());
            let root = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("levels")).unwrap();
            let about = "{\"format\": \"tickora-project 0\", \"name\": \"Test\"}";
            fs::write(root.join(PROJECT_FILE), about).unwrap();
            for level in LEVELS {
                let text = format!(
                    "{{\"format\": \"tickora-level 0\", \"objects\": [], \"title\": \"{level}\"}}"
                );
                fs::write(root.join(folder::level_file(level)), text).unwrap();
            }
            Scratch(root)
        }

        fn bytes(&self) -> Vec<Vec<u8>> {
            let read = |level: &str| fs::read(self.0.join(folder::level_file(level))).unwrap();
            LEVELS.map(read).to_vec()
        }

        fn is_without_halves(&self) -> bool {
            let all = fs::read_dir(self.0.join("levels")).unwrap();
            let mut names = all.map(|it| it.unwrap().file_name().into_string().unwrap());
            names.all(|name| !name.ends_with(HALF_CONVERTED))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn name_from_title(json: &mut Json, _: &Around, told: &mut Told) -> Result<(), String> {
        if let Some(title) = json.member("title").cloned() {
            json.set_member("name", title);
            told.changed(None, "title is called name");
        }
        Ok(())
    }

    fn says_it_is_dark(json: &mut Json, _: &Around, _: &mut Told) -> Result<(), String> {
        let name = json.member("name").and_then(Json::text).unwrap_or_default();
        let name = format!("{name}, dark");
        json.set_member("name", Json::Text(name));
        Ok(())
    }

    fn fails_at_b(json: &mut Json, _: &Around, _: &mut Told) -> Result<(), String> {
        match json.member("title").and_then(Json::text) {
            Some("b") => Err("it does not fit".to_string()),
            _ => Ok(()),
        }
    }

    fn step(from: u32, to: u32, does: StepDoes) -> ConversionStep {
        ConversionStep {
            format: write::FORMAT,
            from,
            to,
            does,
        }
    }

    fn chain(newest: u32, steps: &[ConversionStep]) -> Chain {
        let level = FileSort::in_the_format;
        let level = level(LEVEL_FOLDER, LEVEL_ENDING, "level", write::FORMAT, newest);
        Chain::new(vec![level], steps.to_vec())
    }

    fn two_steps() -> Chain {
        chain(
            2,
            &[step(1, 2, says_it_is_dark), step(0, 1, name_from_title)],
        )
    }

    #[test]
    fn a_file_goes_up_step_by_step_and_then_stays() {
        let scratch = Scratch::new("steps");
        let before = scratch.bytes();
        let found = two_steps().look(&scratch.0).unwrap();
        assert_eq!(found.files().len(), 3);
        assert_eq!(scratch.bytes(), before);
        let told: Vec<String> = found.changes().iter().map(ToString::to_string).collect();
        assert_eq!(told[0], "levels/a.level.json: title is called name");
        assert_eq!(
            told[1],
            "levels/a.level.json: goes from format 0 to format 2"
        );
        let backup = found.convert().unwrap();
        let after = scratch.bytes();
        let text = String::from_utf8(after[0].clone()).unwrap();
        assert!(text.contains("\"tickora-level 2\"") && text.contains("\"a, dark\""));
        assert!(!two_steps().look(&scratch.0).unwrap().is_needed());
        take_back(&scratch.0, &backup).unwrap();
        assert_eq!(scratch.bytes(), before);
    }

    #[test]
    fn a_version_beside_the_format_goes_up_too() {
        let mut json = Json::parse("{\"format\": \"tickora-material\", \"version\": 0}").unwrap();
        let sort = FileSort::in_the_format("", "", "material", "tickora-material", 1);
        assert_eq!(sort.version_of(&json), Some(0));
        sort.write_version(&mut json, 1);
        assert_eq!(sort.version_of(&json), Some(1));
        assert_eq!(
            json.member(FORMAT_MEMBER).and_then(Json::text),
            Some("tickora-material")
        );
    }

    #[test]
    fn a_step_that_fails_changes_no_file() {
        let scratch = Scratch::new("fails");
        let before = scratch.bytes();
        let failing = chain(1, &[step(0, 1, fails_at_b)]);
        let told = failing.look(&scratch.0).unwrap_err();
        assert!(told.contains("levels/b.level.json") && told.contains("it does not fit"));
        let without_a_way = chain(1, &[]).look(&scratch.0).unwrap_err();
        assert!(without_a_way.contains("no way on from format 0"));
        assert_eq!(scratch.bytes(), before);
        assert!(!scratch.0.join("work").exists());
    }

    #[test]
    fn a_disk_that_fails_in_the_middle_leaves_every_file_as_it_was() {
        let scratch = Scratch::new("disk");
        let before = scratch.bytes();
        let found = two_steps().look(&scratch.0).unwrap();
        for last in 0..LEVELS.len() {
            let mut written = 0;
            let told = found.convert_through(&mut |from, to| {
                if written == last {
                    return Err(io::Error::from(ErrorKind::StorageFull));
                }
                written += 1;
                fs::rename(from, to)
            });
            assert!(told.unwrap_err().contains("cannot be written"));
            assert_eq!(written, last);
            assert_eq!(scratch.bytes(), before);
            assert!(scratch.is_without_halves());
        }
    }

    #[test]
    fn a_half_that_cannot_be_written_stops_it_before_the_first_file() {
        let scratch = Scratch::new("half");
        let before = scratch.bytes();
        let found = two_steps().look(&scratch.0).unwrap();
        let in_the_way = half(&scratch.0.join(folder::level_file("c")));
        fs::create_dir(&in_the_way).unwrap();
        assert!(found.convert().unwrap_err().contains(NOTHING_CHANGED));
        fs::remove_dir(&in_the_way).unwrap();
        assert_eq!(scratch.bytes(), before);
        assert!(scratch.is_without_halves());
    }

    #[test]
    fn no_backup_means_no_conversion_and_a_file_changed_since_stops_it() {
        let scratch = Scratch::new("no-backup");
        let before = scratch.bytes();
        let found = two_steps().look(&scratch.0).unwrap();
        fs::write(scratch.0.join("work"), "a file where the folder goes").unwrap();
        assert!(found.convert().unwrap_err().contains(NOTHING_CHANGED));
        assert_eq!(scratch.bytes(), before);
        fs::remove_file(scratch.0.join("work")).unwrap();
        let changed = scratch.0.join(folder::level_file("b"));
        fs::write(&changed, "{}").unwrap();
        assert!(found.convert().unwrap_err().contains("changed after"));
        assert_eq!(fs::read(&changed).unwrap(), b"{}");
        assert_eq!(scratch.bytes()[0], before[0]);
        assert!(!scratch.0.join("work").exists());
    }

    #[test]
    fn the_format_of_a_graph_is_the_one_its_reader_takes() {
        let chain = Chain::engine();
        let graphs = chain.sorts().iter().filter(|it| it.what == "graph");
        for sort in graphs {
            assert_eq!(format!("{} {}", sort.format, sort.newest), GRAPH_FORMAT);
        }
    }
}
