use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use tickora_assets::made_by_blender;
use tickora_assets::set::BLENDER_ENDING;
use tickora_core::path::AssetPath;
use tickora_level::AssetFile;
use tickora_project::folder::ASSET_FOLDER;
use tickora_project::project::{LEVEL_ENDING, LEVEL_FOLDER};
use tickora_project::{
    ITEM_ENDING, MATERIAL_ENDING, METER_ENDING, TABLE_FOLDER, is_text_file, material_name,
};

use crate::carried::Thing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    Level,
    Mesh,
    Blender,
    Texture,
    Material,
    Sound,
    Table,
    Item,
    Meter,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContentFile {
    pub path: AssetPath,
    pub sort: Sort,
    pub name: String,
    pub on_disk: Option<AssetFile>,
    searched: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tile<'a> {
    Folder { path: &'a str, name: &'a str },
    File(&'a ContentFile),
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Folder {
    folders: BTreeSet<(String, String)>,
    files: Vec<usize>,
    others: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Folder(usize),
    File(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    folder: String,
    folders: Vec<String>,
    places: Vec<Place>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub open: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content {
    files: Vec<ContentFile>,
    folders: BTreeMap<String, Folder>,
    places: BTreeMap<AssetPath, usize>,
    levels: Vec<AssetPath>,
    carried: Vec<AssetPath>,
}

impl Sort {
    pub fn name(self) -> &'static str {
        match self {
            Sort::Level => "Level",
            Sort::Mesh => "Mesh",
            Sort::Blender => "Blender file",
            Sort::Texture => "Texture",
            Sort::Material => "Material",
            Sort::Sound => "Sound",
            Sort::Table => "Table",
            Sort::Item => "Item",
            Sort::Meter => "Meter",
        }
    }

    fn of_asset(file: &AssetPath) -> Option<Sort> {
        if material_name(file).is_some() {
            return Some(Sort::Material);
        }
        match Thing::of(file) {
            Some(Thing::Item) => return Some(Sort::Item),
            Some(Thing::Meter) => return Some(Sort::Meter),
            None => {}
        }
        if is_a_table(file) {
            return Some(Sort::Table);
        }
        let ending = file.ending()?;
        match ending.as_str() {
            "glb" | "gltf" | "obj" => Some(Sort::Mesh),
            BLENDER_ENDING => Some(Sort::Blender),
            "png" | "jpg" | "jpeg" => Some(Sort::Texture),
            "wav" | "ogg" | "oga" | "mp3" | "flac" => Some(Sort::Sound),
            _ => None,
        }
    }
}

pub(crate) fn is_a_table(file: &AssetPath) -> bool {
    is_text_file(file) && file.as_str().starts_with(TABLE_FOLDER)
}

fn without_blender(stem: &str) -> &str {
    let ending = stem.len().checked_sub(BLENDER_ENDING.len() + 1);
    let ending = ending.and_then(|at| stem.split_at_checked(at));
    let is_blender = |ending: &str| ending[1..].eq_ignore_ascii_case(BLENDER_ENDING);
    match ending {
        Some((name, ending)) if ending.starts_with('.') && is_blender(ending) => name,
        _ => stem,
    }
}

impl ContentFile {
    pub(crate) fn of_a_model(path: AssetPath) -> ContentFile {
        ContentFile::new(path, Sort::Mesh, None)
    }

    fn new(path: AssetPath, sort: Sort, on_disk: Option<AssetFile>) -> ContentFile {
        let name = match sort {
            Sort::Level => path.file_name().trim_end_matches(LEVEL_ENDING),
            Sort::Material => path.file_name().trim_end_matches(MATERIAL_ENDING),
            Sort::Item => path.file_name().trim_end_matches(ITEM_ENDING),
            Sort::Meter => path.file_name().trim_end_matches(METER_ENDING),
            Sort::Mesh => without_blender(path.stem()),
            Sort::Blender | Sort::Texture | Sort::Sound | Sort::Table => path.stem(),
        }
        .to_string();
        ContentFile {
            searched: format!("{} {}", name, sort.name()).to_lowercase(),
            path,
            sort,
            name,
            on_disk,
        }
    }

    pub fn in_assets(&self) -> Option<AssetPath> {
        let inside = self.path.as_str().strip_prefix(ASSET_FOLDER)?;
        AssetPath::new(inside.strip_prefix('/')?).ok()
    }
}

pub fn last_part(folder: &str) -> &str {
    folder.rsplit_once('/').map_or(folder, |(_, name)| name)
}

pub fn parent(folder: &str) -> &str {
    folder.rsplit_once('/').map_or("", |(above, _)| above)
}

fn in_project(root: &Path, file: &AssetFile) -> Option<AssetPath> {
    let inside = file.path.strip_prefix(root).ok()?;
    let parts: Option<Vec<&str>> = inside.iter().map(|part| part.to_str()).collect();
    AssetPath::new(&parts?.join("/")).ok()
}

impl Content {
    pub fn new<'a>(
        root: &Path,
        assets: &[AssetFile],
        levels: impl Iterator<Item = &'a AssetPath>,
    ) -> Content {
        Content::with_texts(root, assets, levels, std::iter::empty())
    }

    pub fn with_texts<'a>(
        root: &Path,
        assets: &[AssetFile],
        levels: impl Iterator<Item = &'a AssetPath>,
        texts: impl Iterator<Item = &'a AssetPath>,
    ) -> Content {
        let mut content = Content::default();
        content.folder(LEVEL_FOLDER.trim_end_matches('/'));
        let mut unsaved: BTreeSet<&AssetPath> = texts.collect();
        let made: BTreeSet<AssetPath> = assets
            .iter()
            .filter_map(|file| in_project(root, file))
            .filter(|file| file.as_str().ends_with(".glb"))
            .collect();
        for file in assets {
            let Some(path) = in_project(root, file) else {
                continue;
            };
            unsaved.remove(&path);
            let is_made = made_by_blender(&path).is_some_and(|it| made.contains(&it));
            match Sort::of_asset(&path).filter(|sort| *sort != Sort::Blender || !is_made) {
                Some(sort) => content
                    .files
                    .push(ContentFile::new(path, sort, Some(file.clone()))),
                None => content.folder(path.folder()).others += 1,
            }
        }
        for path in unsaved {
            if Thing::of(path).is_some() || is_a_table(path) {
                content.carried.push(path.clone());
            }
            if let Some(sort) = Sort::of_asset(path) {
                content
                    .files
                    .push(ContentFile::new(path.clone(), sort, None));
            }
        }
        for path in levels {
            content.levels.push(path.clone());
            content
                .files
                .push(ContentFile::new(path.clone(), Sort::Level, None));
        }
        content
            .files
            .sort_by(|one, other| (&one.searched, &one.path).cmp(&(&other.searched, &other.path)));
        for at in 0..content.files.len() {
            let folder = content.files[at].path.folder().to_string();
            content.folder(&folder).files.push(at);
            content.places.insert(content.files[at].path.clone(), at);
        }
        content
    }

    fn folder(&mut self, path: &str) -> &mut Folder {
        if !self.folders.contains_key(path) {
            if !path.is_empty() {
                let name = last_part(path);
                let named = (name.to_lowercase(), name.to_string());
                self.folder(parent(path)).folders.insert(named);
            }
            self.folders.insert(path.to_string(), Folder::default());
        }
        self.folders.get_mut(path).expect("it was just put there")
    }

    pub fn has_levels<'a>(&self, levels: impl Iterator<Item = &'a AssetPath>) -> bool {
        self.levels.iter().eq(levels)
    }

    pub fn has_carried<'a>(&self, texts: impl Iterator<Item = &'a AssetPath>) -> bool {
        let carried = texts.filter(|file| Thing::of(file).is_some() || is_a_table(file));
        self.carried.iter().eq(carried)
    }

    pub fn has_folder(&self, path: &str) -> bool {
        self.folders.contains_key(path)
    }

    pub fn files(&self) -> &[ContentFile] {
        &self.files
    }

    pub fn file(&self, path: &AssetPath) -> Option<&ContentFile> {
        self.files.get(*self.places.get(path)?)
    }

    pub fn on_disk(&self, path: &str) -> Option<&AssetFile> {
        self.file(&AssetPath::new(path).ok()?)?.on_disk.as_ref()
    }

    pub fn others(&self, folder: &str) -> usize {
        self.folders.get(folder).map_or(0, |folder| folder.others)
    }

    pub fn shown(&self, folder: &str, search: &str) -> Shown {
        let words: Vec<String> = search
            .to_lowercase()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let mut shown = Shown {
            folder: folder.to_string(),
            ..Shown::default()
        };
        if words.is_empty() {
            if let Some(inside) = self.folders.get(folder) {
                let names = inside.folders.iter().map(|(_, name)| name);
                shown.folders = names.map(|name| joined(folder, name)).collect();
                let folders = (0..shown.folders.len()).map(Place::Folder);
                shown.places = folders
                    .chain(inside.files.iter().copied().map(Place::File))
                    .collect();
            }
            return shown;
        }
        let below = |file: &ContentFile| {
            let rest = file.path.as_str().strip_prefix(folder);
            folder.is_empty() || rest.is_some_and(|rest| rest.starts_with('/'))
        };
        let found = self.files.iter().enumerate().filter(|(_, file)| {
            words.iter().all(|word| file.searched.contains(word)) && below(file)
        });
        shown.places = found.map(|(at, _)| Place::File(at)).collect();
        shown
    }

    pub fn tile<'a>(&'a self, shown: &'a Shown, at: usize) -> Option<Tile<'a>> {
        Some(match *shown.places.get(at)? {
            Place::Folder(at) => {
                let path = shown.folders.get(at)?;
                Tile::Folder {
                    path,
                    name: last_part(path),
                }
            }
            Place::File(at) => Tile::File(self.files.get(at)?),
        })
    }

    pub fn branches(&self, open: &BTreeSet<String>) -> Vec<Branch> {
        let mut branches = Vec::new();
        self.branches_below("", 0, open, &mut branches);
        branches
    }

    fn branches_below(
        &self,
        above: &str,
        depth: usize,
        open: &BTreeSet<String>,
        branches: &mut Vec<Branch>,
    ) {
        for (_, name) in self.folders.get(above).iter().flat_map(|at| &at.folders) {
            let path = joined(above, name);
            let has_more = !self.folders[&path].folders.is_empty();
            let is_open = open.contains(&path);
            branches.push(Branch {
                path: path.clone(),
                name: name.clone(),
                depth,
                open: has_more.then_some(is_open),
            });
            if is_open {
                self.branches_below(&path, depth + 1, open, branches);
            }
        }
    }
}

impl Shown {
    pub fn len(&self) -> usize {
        self.places.len()
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub fn files(&self) -> usize {
        self.places.len() - self.folders.len()
    }

    pub fn folder(&self) -> &str {
        &self.folder
    }
}

fn joined(above: &str, name: &str) -> String {
    if above.is_empty() {
        name.to_string()
    } else {
        format!("{above}/{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> Content {
        let root = Path::new("project");
        let assets = [
            "assets/manifest.json",
            "assets/meshes/Wall_b.glb",
            "assets/meshes/wall_a.glb",
            "assets/meshes/doors/wall_door.glb",
            "assets/textures/wall.png",
            "assets/audio/step.wav",
        ]
        .map(|path| AssetFile {
            path: root.join(path),
            bytes: 1,
            changed: None,
        });
        let levels = ["levels/main.level.json", "levels/deep/pit.level.json"]
            .map(|path| AssetPath::new(path).unwrap());
        Content::new(root, &assets, levels.iter())
    }

    fn told(folder: &str, search: &str) -> Vec<String> {
        let content = content();
        let shown = content.shown(folder, search);
        let tiles = (0..shown.len()).map(|at| content.tile(&shown, at).unwrap());
        tiles
            .map(|tile| match tile {
                Tile::Folder { path, .. } => format!("{path}/"),
                Tile::File(file) => format!("{} {}", file.sort.name(), file.name),
            })
            .collect()
    }

    #[test]
    fn a_folder_shows_its_folders_first_and_only_files_the_editor_knows() {
        assert_eq!(told("", ""), ["assets/", "levels/"]);
        let folders = ["assets/audio/", "assets/meshes/", "assets/textures/"];
        assert_eq!(told("assets", ""), folders);
        assert_eq!(content().others("assets"), 1);
        assert_eq!(
            told("assets/meshes", ""),
            ["assets/meshes/doors/", "Mesh wall_a", "Mesh Wall_b"]
        );
        assert_eq!(told("levels", ""), ["levels/deep/", "Level main"]);
        assert!(told("nowhere", "").is_empty());
    }

    #[test]
    fn a_search_looks_in_the_folder_and_below_it() {
        assert_eq!(told("", "WALL tex"), ["Texture wall"]);
        let walls = ["Mesh wall_a", "Mesh Wall_b", "Mesh wall_door"];
        assert_eq!(told("assets/meshes", "wall"), walls);
        assert_eq!(told("assets/meshes/doors", "wall"), ["Mesh wall_door"]);
        assert_eq!(told("assets/mesh", "wall"), Vec::<String>::new());
        assert_eq!(told("", "level"), ["Level main", "Level pit"]);
    }

    #[test]
    fn the_tree_shows_what_is_in_open_folders() {
        let open = ["assets", "levels"].map(str::to_string).into();
        let branches = content().branches(&open);
        let told: Vec<_> = branches
            .iter()
            .map(|branch| (branch.depth, branch.name.as_str(), branch.open))
            .collect();
        assert_eq!(
            told,
            [
                (0, "assets", Some(true)),
                (1, "audio", None),
                (1, "meshes", Some(false)),
                (1, "textures", None),
                (0, "levels", Some(true)),
                (1, "deep", None),
            ]
        );
    }

    #[test]
    fn a_path_in_the_assets_folder_is_the_one_a_mesh_object_holds() {
        let content = content();
        let mesh = content.files().iter().find(|file| file.name == "wall_a");
        let inside = mesh.unwrap().in_assets().unwrap();
        assert_eq!(inside.as_str(), "meshes/wall_a.glb");
        let level = content.files().iter().find(|file| file.name == "main");
        assert_eq!(level.unwrap().in_assets(), None);
    }
}
