use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tickora_core::path::AssetPath;
use tickora_render::import::links_of;

pub const REPLACED: &str = "work/editor/replaced";
pub const LARGEST_FILE: u64 = 1024 * 1024 * 1024;
const LARGEST_READ_FOR_LINKS: u64 = 256 * 1024 * 1024;
const MOST_FILES: usize = 1_000;
const MOST_NUMBERED: u32 = 10_000;
const UNFINISHED: &str = "tickora-unfinished";
const IGNORE_FILE: &str = ".gitignore";
const IGNORE_ALL: &str = "*\n";
const READ_AT_ONCE: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Model,
    Blender,
    Picture,
    Sound,
    Table,
    Font,
    Part,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OneCopy {
    pub from: PathBuf,
    pub to: AssetPath,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub kind: Kind,
    pub main: OneCopy,
    pub parts: Vec<OneCopy>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub groups: Vec<Group>,
    pub refused: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clashing {
    Replace,
    KeepBoth,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Written {
    file: AssetPath,
    is_new: bool,
    now: Mark,
}

type Mark = (u64, u64);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrived {
    pub groups: Vec<(Kind, AssetPath)>,
    replaced_in: Option<PathBuf>,
    written: Vec<Written>,
}

const MODELS: [&str; 3] = ["glb", "gltf", "obj"];
const BLENDER: [&str; 1] = ["blend"];
const PICTURES: [&str; 3] = ["png", "jpg", "jpeg"];
const SOUNDS: [&str; 5] = ["wav", "ogg", "oga", "mp3", "flac"];
const TABLES: [&str; 1] = ["csv"];
const FONTS: [&str; 2] = ["ttf", "otf"];
const PARTS: [&str; 2] = ["mtl", "bin"];
pub const TAKEN: &str = "GLB, glTF, OBJ and Blender models, PNG and JPEG pictures, WAV, OGG, MP3 and FLAC sounds, CSV tables, TTF and OTF fonts";

impl Kind {
    fn of(ending: &str) -> Option<Kind> {
        let kinds: [(Kind, &[&str]); 7] = [
            (Kind::Model, &MODELS),
            (Kind::Blender, &BLENDER),
            (Kind::Picture, &PICTURES),
            (Kind::Sound, &SOUNDS),
            (Kind::Table, &TABLES),
            (Kind::Font, &FONTS),
            (Kind::Part, &PARTS),
        ];
        let mut kinds = kinds.into_iter();
        let found = kinds.find(|(_, endings)| endings.contains(&ending));
        found.map(|(kind, _)| kind)
    }

    fn homes(self) -> &'static [&'static str] {
        match self {
            Kind::Model | Kind::Blender | Kind::Part => &["assets/meshes"],
            Kind::Picture => &[
                "assets/textures",
                "assets/normals",
                "assets/gobos",
                "assets/materials",
                "assets/meshes",
            ],
            Kind::Sound => &["assets/audio"],
            Kind::Table => &["tables"],
            Kind::Font => &["fonts"],
        }
    }

    fn folder(self, shown: &str) -> &str {
        let is_below = |home: &&&str| {
            let rest = shown.strip_prefix(**home);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        match self.homes().iter().find(is_below) {
            Some(_) => shown,
            None => self.homes()[0],
        }
    }
}

fn ending_of(path: &Path) -> String {
    let ending = path.extension().unwrap_or_default();
    ending.to_string_lossy().to_ascii_lowercase()
}

fn named(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

fn way_out(ending: &str) -> String {
    match ending {
        "fbx" | "dae" | "3ds" | "stl" | "ply" | "max" | "usd" | "usdz" => {
            "open it in Blender and export it as GLB".to_string()
        }
        "skp" => "export it from SketchUp as GLB".to_string(),
        _ => format!("the editor takes {TAKEN}"),
    }
}

fn links_in(path: &Path) -> Vec<String> {
    let is_small = fs::metadata(path).is_ok_and(|about| about.len() <= LARGEST_READ_FOR_LINKS);
    let ending = ending_of(path);
    if !is_small || !matches!(ending.as_str(), "obj" | "mtl" | "gltf") {
        return Vec::new();
    }
    let bytes = fs::read(path).unwrap_or_default();
    links_of(&ending, &bytes)
}

fn is_inside(link: &str) -> bool {
    let mut parts = Path::new(link).components();
    !link.is_empty() && parts.all(|part| matches!(part, Component::Normal(_)))
}

fn parts_of(main: &Path, folder: &str, refused: &mut Vec<String>) -> Vec<OneCopy> {
    let beside = main.parent().unwrap_or(Path::new(""));
    let mut found: Vec<OneCopy> = Vec::new();
    let mut asked = BTreeSet::new();
    let mut left = links_in(main);
    while let Some(link) = left.pop() {
        if !asked.insert(link.clone()) || asked.len() > MOST_FILES {
            continue;
        }
        let from = beside.join(&link);
        let to = AssetPath::new(&format!("{folder}/{link}"));
        let to = to.ok().filter(|_| is_inside(&link));
        match to {
            Some(to) if from.is_file() => {
                left.extend(links_in(&from));
                found.push(OneCopy { from, to });
            }
            Some(_) => refused.push(format!(
                "{} names {link}, which is not beside it",
                named(main)
            )),
            None => refused.push(format!(
                "{} names {link}, which is outside its folder, so it is not copied",
                named(main)
            )),
        }
    }
    found.sort_by(|one, other| one.to.cmp(&other.to));
    found
}

fn check(path: &Path) -> Result<Kind, String> {
    let name = named(path);
    let about = fs::metadata(path).map_err(|error| format!("{name} cannot be read: {error}"))?;
    if about.is_dir() {
        return Err(format!("{name} is a folder; drop the files in it"));
    }
    let ending = ending_of(path);
    let kind = Kind::of(&ending)
        .ok_or_else(|| format!("{name} is of a kind that is not read; {}", way_out(&ending)))?;
    if about.len() > LARGEST_FILE {
        return Err(format!(
            "{name} has {} MB; a file may have {}",
            about.len() / 1024 / 1024,
            LARGEST_FILE / 1024 / 1024
        ));
    }
    Ok(kind)
}

pub fn plan(shown: &str, dropped: &[PathBuf]) -> Plan {
    let mut plan = Plan::default();
    for path in dropped.iter().take(MOST_FILES) {
        let kind = match check(path) {
            Ok(kind) => kind,
            Err(reason) => {
                plan.refused.push(reason);
                continue;
            }
        };
        let folder = kind.folder(shown);
        match AssetPath::new(&format!("{folder}/{}", named(path))) {
            Ok(to) => {
                let parts = parts_of(path, folder, &mut plan.refused);
                let main = OneCopy {
                    from: path.clone(),
                    to,
                };
                plan.groups.push(Group { kind, main, parts });
            }
            Err(reason) => plan
                .refused
                .push(format!("{} needs another name: {reason}", named(path))),
        }
    }
    let all = plan.groups.iter().flat_map(|group| &group.parts);
    let parts: BTreeSet<PathBuf> = all.map(|part| part.from.clone()).collect();
    plan.groups
        .retain(|group| !parts.contains(&group.main.from));
    plan
}

fn read_whole(file: &mut File, mut take: impl FnMut(&[u8])) -> io::Result<()> {
    let mut held = vec![0; READ_AT_ONCE];
    loop {
        match file.read(&mut held)? {
            0 => return Ok(()),
            count => take(&held[..count]),
        }
    }
}

fn mark(path: &Path) -> Option<Mark> {
    let mut hasher = tickora_core::hash::StateHasher::new();
    let mut length = 0;
    let mut file = File::open(path).ok()?;
    read_whole(&mut file, |bytes| {
        length += bytes.len() as u64;
        hasher.write_bytes(bytes);
    })
    .ok()?;
    Some((length, hasher.finish()))
}

fn is_the_same(one: &Path, other: &Path) -> bool {
    let length = |path: &Path| fs::metadata(path).ok().map(|about| about.len());
    length(one) == length(other) && mark(one).is_some_and(|it| mark(other) == Some(it))
}

impl Group {
    fn copies(&self) -> impl Iterator<Item = &OneCopy> {
        std::iter::once(&self.main).chain(&self.parts)
    }

    fn clashes(&self, root: &Path) -> Vec<AssetPath> {
        let clashes = self.copies().filter(|copy| {
            let to = root.join(copy.to.as_str());
            fs::symlink_metadata(&to).is_ok() && !is_the_same(&copy.from, &to)
        });
        clashes.map(|copy| copy.to.clone()).collect()
    }

    fn beside_the_other(&self, root: &Path) -> Result<Group, String> {
        let folder = self.main.to.folder();
        let (stem, name) = (self.main.to.stem(), self.main.to.file_name());
        let ending = &name[stem.len()..];
        for number in 2..MOST_NUMBERED {
            let is_free = |inside: &str| fs::symlink_metadata(root.join(inside)).is_err();
            if self.parts.is_empty() {
                let to = format!("{folder}/{stem} {number}{ending}");
                if is_free(&to) {
                    let mut group = self.clone();
                    group.main.to = AssetPath::new(&to)?;
                    return Ok(group);
                }
                continue;
            }
            let own = format!("{folder}/{stem} {number}");
            if is_free(&own) {
                let mut group = self.clone();
                for copy in std::iter::once(&mut group.main).chain(&mut group.parts) {
                    let inside = &copy.to.as_str()[folder.len()..];
                    copy.to = AssetPath::new(&format!("{own}{inside}"))?;
                }
                return Ok(group);
            }
        }
        Err(format!("{} has too many copies already", self.main.to))
    }
}

impl Plan {
    pub fn clashes(&self, root: &Path) -> Vec<AssetPath> {
        let clashes = self.groups.iter().flat_map(|group| group.clashes(root));
        let clashes: BTreeSet<AssetPath> = clashes.collect();
        clashes.into_iter().collect()
    }

    pub fn carry_out(&self, root: &Path, clashing: Clashing) -> Result<Arrived, String> {
        let mut arrived = Arrived::default();
        let done = self.copy_into(root, clashing, &mut arrived);
        match done {
            Ok(()) => Ok(arrived),
            Err(reason) => {
                let _ = arrived.take_back(root);
                Err(reason)
            }
        }
    }

    fn copy_into(
        &self,
        root: &Path,
        clashing: Clashing,
        arrived: &mut Arrived,
    ) -> Result<(), String> {
        for group in &self.groups {
            let moved = match clashing {
                Clashing::KeepBoth if !group.clashes(root).is_empty() => {
                    Some(group.beside_the_other(root)?)
                }
                _ => None,
            };
            let group = moved.as_ref().unwrap_or(group);
            for copy in group.copies() {
                arrived.copy(root, copy)?;
            }
            let main = (group.kind, group.main.to.clone());
            arrived.groups.push(main);
        }
        Ok(())
    }
}

fn place_in(root: &Path, file: &AssetPath) -> Result<PathBuf, String> {
    let to = root.join(file.as_str());
    let folder = to.parent().unwrap_or(root);
    let failed = |error: io::Error| format!("{file} cannot be written: {error}");
    fs::create_dir_all(folder).map_err(failed)?;
    let (real, inside) = (folder.canonicalize(), root.canonicalize());
    if !real.map_err(failed)?.starts_with(inside.map_err(failed)?) {
        return Err(format!("{file} is behind a link that leaves the project"));
    }
    Ok(to)
}

fn write_anew(from: &Path, to: &Path) -> io::Result<()> {
    let name = named(to);
    let fresh = to.with_file_name(format!("{name}.{UNFINISHED}-{}", std::process::id()));
    let mut source = File::open(from)?.take(LARGEST_FILE);
    let written = File::create(&fresh).and_then(|mut file| {
        io::copy(&mut source, &mut file)?;
        file.sync_all()
    });
    let done = written.and_then(|()| fs::rename(&fresh, to));
    if done.is_err() {
        let _ = fs::remove_file(&fresh);
    }
    done
}

fn new_folder_for_replaced(root: &Path) -> io::Result<PathBuf> {
    let all = root.join(REPLACED);
    fs::create_dir_all(&all)?;
    fs::write(all.join(IGNORE_FILE), IGNORE_ALL)?;
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let mut number = since.unwrap_or_default().as_millis();
    loop {
        let folder = all.join(number.to_string());
        match fs::create_dir(&folder) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
            made => return made.map(|()| folder),
        }
    }
}

impl Arrived {
    fn copy(&mut self, root: &Path, copy: &OneCopy) -> Result<(), String> {
        let file = &copy.to;
        let to = place_in(root, file)?;
        let failed = |error: io::Error| format!("{file} cannot be written: {error}");
        if is_the_same(&copy.from, &to) {
            return Ok(());
        }
        let is_new = fs::symlink_metadata(&to).is_err();
        if !is_new {
            let folder = match &self.replaced_in {
                Some(folder) => folder.clone(),
                None => new_folder_for_replaced(root).map_err(failed)?,
            };
            let kept = folder.join(file.as_str());
            self.replaced_in = Some(folder);
            fs::create_dir_all(kept.parent().unwrap_or(root)).map_err(failed)?;
            write_anew(&to, &kept).map_err(failed)?;
        }
        write_anew(&copy.from, &to).map_err(failed)?;
        let now = mark(&to).ok_or_else(|| format!("{file} cannot be read again"))?;
        self.written.push(Written {
            file: file.clone(),
            is_new,
            now,
        });
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.written.len()
    }

    pub fn has_replaced(&self) -> bool {
        self.replaced_in.is_some()
    }

    pub fn take_back(&self, root: &Path) -> Result<Vec<AssetPath>, String> {
        let mut changed = Vec::new();
        for written in self.written.iter().rev() {
            let file = &written.file;
            let to = root.join(file.as_str());
            let failed = |error: io::Error| format!("{file} cannot be taken back: {error}");
            if mark(&to) != Some(written.now) {
                changed.push(file.clone());
                continue;
            }
            match self.replaced_in.as_ref().filter(|_| !written.is_new) {
                Some(kept) => write_anew(&kept.join(file.as_str()), &to).map_err(failed)?,
                None => fs::remove_file(&to).map_err(failed)?,
            }
        }
        Ok(changed)
    }
}
