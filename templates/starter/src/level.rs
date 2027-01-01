use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use tickora_app::report::tell;
use tickora_app::words::letters_without_a_picture;
use tickora_app::{Font, Place};
use tickora_assets::{AssetSet, Folder};
use tickora_audio::{Score, SoundBank};
use tickora_collision::ENDING;
use tickora_core::ecs::World;
use tickora_core::noise::Location;
use tickora_core::path::AssetPath;
use tickora_level::outlines::{Color, boxes_of};
use tickora_level::{Added, BakedLight, NOTHING_ADDED, Parts, Source, add_placed_models};
use tickora_objects::way::Solids;
use tickora_objects::{Ground, Objects, Setup, Words, check, taken_while_playing, words_of_a_note};
use tickora_physics::CollisionLevel;
use tickora_project::folder::PROJECT_FILE;
use tickora_project::project::{LEVEL_ENDING, LEVEL_FOLDER};
use tickora_project::ways::{
    about_creatures_that_come_along, reached_from, unknown_items, ways_out,
    without_effect as useless, wrong_way,
};
use tickora_project::{
    Hundredths, Items, Kinds, Level, Meters, NO_GO_AREA, Object, ObjectId, PATH_NODE, Project,
    ProjectFile, ProjectFolder, Saving, Value, WATER, Warning, WhileReading, item_file, kind_file,
    level_file, level_kinds, level_names, meter_file, missing_words, project_items,
    project_languages, project_meters, scripts_for, texts_of_the_game,
};
use tickora_render::{Lines, MeshInstance, PerspectiveCamera, Scene3};

use crate::hanging::about_lights_that_hung_by_themselves;
use crate::{assets, screens, sounds, tuning};

const FLOOR: &str = "meshes/floor.glb";
const UNNAMED: &str = "unnamed";
const NO_FLOOR: &str = "there is no floor to walk on: a level needs floor meshes, and their \"collision\" may not be \"none\"";

thread_local! {
    static TOLD: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
}

static NOTHING_HIDDEN: BTreeSet<ObjectId> = BTreeSet::new();

#[derive(Clone)]
pub struct Plan {
    pub start: Location,
    pub facing: i32,
    pub solids: Arc<Solids>,
    pub saving: Saving,
    pub reading: WhileReading,
    pub warnings: Vec<Warning>,
    nowhere: BTreeSet<ObjectId>,
    pub items: Items,
    pub meters: Meters,
    pub light: Option<Arc<BakedLight>>,
    project: Project,
    file: AssetPath,
    parts: PartsShown,
    about_solids: Vec<String>,
    pub rules: Rules,
}

#[derive(Clone)]
pub struct Levels {
    first: Arc<Plan>,
    others: BTreeMap<String, Arc<Plan>>,
}

type SoundTicks = dyn Fn(&str) -> Option<u32> + Send + Sync;
type AnimationTicks = dyn Fn(&str, &str) -> Option<u32> + Send + Sync;

#[derive(Clone)]
pub struct Rules {
    pub assets: Arc<AssetSet>,
    pub bank: Arc<SoundBank>,
    sound_ticks: Arc<SoundTicks>,
    animation_ticks: Arc<AnimationTicks>,
}

#[derive(Default)]
struct PartsShown(Mutex<Option<(Arc<AssetSet>, Arc<Parts>)>>);

impl Clone for PartsShown {
    fn clone(&self) -> PartsShown {
        PartsShown::default()
    }
}

impl Rules {
    fn of(assets: Arc<AssetSet>) -> Rules {
        let (heard, moving) = (assets.clone(), assets.clone());
        Rules {
            bank: Arc::new(sounds::bank(&assets)),
            sound_ticks: Arc::new(move |file| sounds::ticks_of(&heard, file)),
            animation_ticks: Arc::new(move |file, animation| {
                assets::ticks_of_an_animation(&moving, file, animation)
            }),
            assets,
        }
    }

    pub fn now() -> Rules {
        thread_local! {
            static KNOWN: RefCell<Option<Rules>> = const { RefCell::new(None) };
        }
        let assets = assets::now();
        KNOWN.with_borrow_mut(|known| {
            let same = known.take().filter(|it| Arc::ptr_eq(&it.assets, &assets));
            known
                .insert(same.unwrap_or_else(|| Rules::of(assets)))
                .clone()
        })
    }
}

impl Levels {
    pub fn only(plan: Arc<Plan>) -> Levels {
        Levels {
            first: plan,
            others: BTreeMap::new(),
        }
    }

    pub fn are_several(&self) -> bool {
        !self.others.is_empty()
    }

    pub fn files(&self) -> Vec<AssetPath> {
        let others = self.others.values();
        let all = others.chain([&self.first]);
        all.map(|plan| plan.file().clone()).collect()
    }

    pub fn with_first(&self, first: Arc<Plan>) -> Levels {
        Levels {
            first,
            others: self.others.clone(),
        }
    }

    pub fn first(&self) -> &Arc<Plan> {
        &self.first
    }

    pub fn get(&self, file: &str) -> Option<&Arc<Plan>> {
        if self.first.file.as_str() == file {
            return Some(&self.first);
        }
        self.others.get(file)
    }
}

impl Plan {
    pub fn read(bytes: &[u8]) -> Result<Plan, String> {
        Plan::kept_in(bytes, Kinds::engine(), None)
    }

    fn kept_in(bytes: &[u8], kinds: Kinds, solids: Option<&Path>) -> Result<Plan, String> {
        let level = Level::read(&kinds, bytes).map_err(|error| error.to_string())?;
        Plan::of(level, kinds, solids)
    }

    pub fn of(level: Level, kinds: Kinds, solids: Option<&Path>) -> Result<Plan, String> {
        if !tickora_collision::has_solids(&level, &kinds) {
            return Plan::new(level, kinds, None);
        }
        let folder = Folder::open(assets::folder()).map_err(|error| error.to_string())?;
        let opened = tickora_collision::open(solids, &level, &kinds, &folder);
        let name = level.name.clone();
        match Plan::new(level, kinds, Some(opened.level)) {
            Ok(plan) => Ok(Plan {
                about_solids: opened.notes,
                ..plan
            }),
            Err(reason) => {
                tell_once(&name, &opened.notes);
                Err(reason)
            }
        }
    }

    fn new(level: Level, kinds: Kinds, solid: Option<CollisionLevel>) -> Result<Plan, String> {
        if let Some(reason) = level.no_longer_played(&kinds) {
            return Err(reason);
        }
        let start = only(&level, "start")?.ok_or("the level has no start")?;
        let (at, facing) = (place(start), yaw(start));
        let solid = solid.ok_or(NO_FLOOR)?;
        let solids = Solids::new(solid, tuning::person());
        let mut warnings = about_floors(&level, &kinds);
        warnings.extend(about_lights_that_hung_by_themselves(&level, &kinds));
        let rules = Rules::now();
        let plan = Plan {
            start: solids.start(at)?,
            facing,
            solids: Arc::new(solids),
            warnings,
            saving: Saving::default(),
            reading: WhileReading::default(),
            nowhere: BTreeSet::new(),
            items: Items::default(),
            meters: Meters::default(),
            light: None,
            file: AssetPath::new(&level_file(UNNAMED))?,
            project: project(
                kinds,
                AssetPath::new(&level_file(UNNAMED))?,
                level,
                Vec::new(),
            )?,
            parts: PartsShown::default(),
            about_solids: Vec::new(),
            rules,
        };
        Objects::open(&plan.setup(), &mut World::new())?;
        Ok(plan)
    }

    pub fn changed(&self, place: Place) -> Result<Plan, String> {
        let (file, bytes) = bytes(place)?;
        let kinds = self.project.kinds().clone();
        let wanted = Level::read(&kinds, &bytes).map_err(|error| error.to_string())?;
        let (level, _) = taken_while_playing(self.level(), &wanted, &kinds);
        let (scripts, _) = scripts_for(&folder(place.project), &AssetPath::new(&file)?);
        Ok(Plan {
            project: project(kinds, self.file.clone(), level, scripts)?,
            parts: PartsShown::default(),
            ..self.clone()
        })
    }

    pub fn level(&self) -> &Level {
        let level = self.project.level(&self.file);
        level.expect("a plan is made with its level")
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn file(&self) -> &AssetPath {
        &self.file
    }

    pub fn ground(&self) -> Ground<'_> {
        Ground {
            level: self.file.as_str(),
            solids: &self.solids,
            start: self.start,
            facing: self.facing,
        }
    }

    fn find_the_ways_of_the_creatures(&self) -> Result<Vec<Warning>, String> {
        let mut world = World::new();
        let mut objects = Objects::open(&self.setup(), &mut world)?;
        let placed = objects.place_creatures(&mut world, &self.solids, 0);
        Ok(placed.unwrap_or_else(|reason| {
            vec![Warning {
                object: None,
                reason: format!("no creature moves: {reason}"),
            }]
        }))
    }

    pub fn about_the_ways_of_the_creatures(&self) -> Vec<Warning> {
        let kinds = self.project.kinds();
        let has = |kind: &str| of_base(self.level(), kinds, kind).next().is_some();
        if !has(NO_GO_AREA) && !has(PATH_NODE) {
            return Vec::new();
        }
        let mut world = World::new();
        let Ok(mut objects) = Objects::open(&self.setup(), &mut world) else {
            return Vec::new();
        };
        let placed = objects.place_creatures(&mut world, &self.solids, 0);
        placed.unwrap_or_default()
    }

    pub fn setup(&self) -> Setup<'_> {
        Setup {
            level: self.level(),
            kinds: self.project.kinds(),
            reading: self.reading,
            saving: self.saving,
            sound_ticks: &*self.rules.sound_ticks,
            animation_ticks: &*self.rules.animation_ticks,
            tree_text: &assets::text_of_a_tree,
            nowhere: &self.nowhere,
            file: self.file.as_str(),
            items: &self.items,
        }
    }

    pub fn music(&self) -> Option<Arc<Score>> {
        let kind = self.project.kinds().world();
        match self.level().world().get(kind, "music")? {
            Value::Text(file) => sounds::music(file),
            _ => None,
        }
    }

    pub fn has_notes(&self) -> bool {
        let kinds = self.project.kinds();
        of_base(self.level(), kinds, "note").next().is_some()
    }

    pub fn words_of(&self, note: &str) -> Option<Words> {
        words_of_a_note(self.level(), self.project.kinds(), note)
    }

    pub fn parts(&self) -> Arc<Parts> {
        let assets = assets::now();
        let mut shown = self.parts.0.lock().unwrap_or_else(PoisonError::into_inner);
        let known = shown.take().filter(|(of, _)| Arc::ptr_eq(of, &assets));
        let (_, parts) = shown.insert(known.unwrap_or_else(|| {
            let mut parts = self.source(&assets).parts();
            parts.warnings.extend(self.warnings.iter().cloned());
            parts.warnings.extend(self.about_missing_models(&assets));
            tell_once(self.name(), &self.about_solids);
            tell_once(self.name(), &parts.warnings);
            (assets, Arc::new(parts))
        }));
        parts.clone()
    }

    fn name(&self) -> &str {
        let name = self.level().name.as_str();
        if name.is_empty() {
            self.file.as_str()
        } else {
            name
        }
    }

    pub fn tell_what_is_wrong(&self) {
        self.parts();
    }

    fn about_missing_models(&self, assets: &AssetSet) -> Vec<Warning> {
        let mut placed = Added::default();
        add_placed_models(self.source(assets), &mut placed);
        placed.warnings
    }

    pub fn rigging(
        &self,
        assets: &AssetSet,
        objects: &Objects,
        world: &World,
    ) -> impl Iterator<Item = MeshInstance> {
        let drawn = tickora_level::rigging(self.source(assets), objects, world);
        drawn.into_iter().map(|(_, instance)| instance)
    }

    pub fn empty_scene(&self, camera: PerspectiveCamera) -> Scene3 {
        self.source(&assets::now()).empty_scene(camera).0
    }

    pub fn outlines(&self, kinds: &[&str], color: Color) -> Lines {
        boxes_of(self.source(&assets::now()), kinds, color)
    }

    fn source<'a>(&'a self, assets: &'a AssetSet) -> Source<'a> {
        Source {
            level: self.level(),
            kinds: self.project.kinds(),
            assets,
            hidden: &NOTHING_HIDDEN,
            added: &NOTHING_ADDED,
        }
    }
}

fn tell_once(level: &str, warnings: &[impl Display]) {
    for warning in warnings {
        let words = format!("{level}: {warning}");
        if TOLD.with_borrow_mut(|told| told.insert(words.clone())) {
            tell(words);
        }
    }
}

pub fn tell_everything_anew() {
    TOLD.with_borrow_mut(BTreeSet::clear);
}

fn of_kind<'a>(level: &'a Level, kind: &'a str) -> impl Iterator<Item = &'a Object> {
    level.objects().filter(move |object| object.kind() == kind)
}

fn of_base<'a>(
    level: &'a Level,
    kinds: &'a Kinds,
    base: &'a str,
) -> impl Iterator<Item = &'a Object> {
    level
        .objects()
        .filter(move |object| object.base_kind(kinds) == base)
}

fn project(
    kinds: Kinds,
    file: AssetPath,
    level: Level,
    scripts: Vec<(AssetPath, String)>,
) -> Result<Project, String> {
    Project::new(kinds, [(file, level)])
        .and_then(|project| project.with_scripts(scripts))
        .map_err(|refusal| refusal.to_string())
}

fn only<'a>(level: &'a Level, kind: &'a str) -> Result<Option<&'a Object>, String> {
    let mut found = of_kind(level, kind);
    let first = found.next();
    match found.next() {
        None => Ok(first),
        Some(second) => Err(format!(
            "the level can have one object of the kind {kind}, and {} is one too many",
            second.id()
        )),
    }
}

fn floor_meshes<'a>(level: &'a Level, kinds: &'a Kinds) -> impl Iterator<Item = &'a Object> {
    let floor = Value::Text(FLOOR.to_string());
    let objects = level.objects();
    objects.filter(move |object| object.get(kinds, "mesh") == Some(&floor))
}

fn about_floors(level: &Level, kinds: &Kinds) -> Vec<Warning> {
    let floors = floor_meshes(level, kinds);
    let without_a_shape = floors.filter(|floor| !tickora_collision::is_solid(floor, kinds));
    let warnings = without_a_shape.map(|floor| Warning {
        object: Some(floor.id().to_string()),
        reason: "is a floor nobody can walk on: its \"collision\" is \"none\"".to_string(),
    });
    warnings.collect()
}

fn place(object: &Object) -> Location {
    let [x, y, z] = object.at.map(Hundredths::to_fx);
    Location::new(x, y, z)
}

fn yaw(object: &Object) -> i32 {
    object.turn[1].count().rem_euclid(36_000) as i32
}

pub fn home() -> PathBuf {
    assets::find()
        .and_then(|assets| assets.parent().map(Path::to_path_buf))
        .unwrap_or_default()
}

fn first(project: &[u8], names: &[String]) -> Result<Option<String>, String> {
    let about = ProjectFile::read(project).map_err(|error| format!("{PROJECT_FILE}: {error}"))?;
    let Some(wanted) = about.first_level else {
        return Ok(names.first().cloned());
    };
    let found = names
        .iter()
        .find(|name| level_file(name) == wanted.as_str());
    match found {
        Some(name) => Ok(Some(name.clone())),
        None => Err(format!(
            "{PROJECT_FILE} starts with {wanted}, which is not there"
        )),
    }
}

fn folder(project: Option<&Path>) -> PathBuf {
    project.map_or_else(home, Path::to_path_buf)
}

fn about(project: Option<&Path>) -> Result<ProjectFile, String> {
    let about = ProjectFile::read(&read(project, PROJECT_FILE)?);
    about.map_err(|error| format!("{PROJECT_FILE}: {error}"))
}

pub fn name_of_the_game(project: Option<&Path>) -> Option<String> {
    let about = about(project).ok()?;
    Some(about.name).filter(|name| !name.is_empty())
}

pub fn font(project: Option<&Path>) -> (&'static Font, Vec<String>) {
    let Some(file) = about(project).ok().and_then(|about| about.font) else {
        return (Font::built_in(), Vec::new());
    };
    let read = std::fs::read(folder(project).join(file.as_str()));
    let read = read.map_err(|error| format!("cannot be read: {error}"));
    match read.and_then(Font::read) {
        Ok(font) => (font, Vec::new()),
        Err(reason) => (Font::built_in(), vec![format!("{file} {reason}")]),
    }
}

pub fn languages(project: Option<&Path>) -> (Vec<tickora_app::Language>, Vec<String>) {
    let root = folder(project);
    let Ok(about) = about(project) else {
        return (Vec::new(), Vec::new());
    };
    let (languages, told) = project_languages(&root, &about);
    if languages.is_empty() {
        return (Vec::new(), told.iter().map(ToString::to_string).collect());
    }
    let mut mistakes: Vec<String> = told.iter().map(ToString::to_string).collect();
    match ProjectFolder::open(&root, Kinds::engine()) {
        Ok((_, project)) => {
            let texts = texts_of_the_game(&about, &project, &project_items(&root).0);
            mistakes.extend(missing_words(&languages, &texts, &screens::words()));
        }
        Err(reason) => mistakes.push(reason),
    }
    let languages: Vec<_> = languages.into_iter().map(shown_in_the_settings).collect();
    let (font, _) = font(project);
    let of_a_language = |language| letters_without_a_picture(language, font);
    let without_a_picture = languages.iter().flat_map(of_a_language);
    mistakes.extend(without_a_picture);
    (languages, mistakes)
}

fn shown_in_the_settings(language: tickora_project::Language) -> tickora_app::Language {
    tickora_app::Language {
        code: language.code,
        name: language.name,
        words: language.words,
    }
}

fn read(project: Option<&Path>, inside: &str) -> Result<Vec<u8>, String> {
    let path = folder(project).join(inside);
    std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn names(project: Option<&Path>) -> Vec<String> {
    level_names(&folder(project)).unwrap_or_default()
}

pub fn bytes(place: Place) -> Result<(String, Vec<u8>), String> {
    let names = names(place.project);
    let name = match place.start {
        Some(name) => names.iter().find(|known| *known == name).cloned(),
        None => first(&read(place.project, PROJECT_FILE)?, &names)?,
    };
    let file = level_file(&name.ok_or_else(|| {
        let known = names.join(", ");
        format!("there is no such level in {LEVEL_FOLDER}; there is {known}")
    })?);
    read(place.project, &file).map(|bytes| (file, bytes))
}

fn solid_file(level: &str) -> String {
    let stem = level.strip_suffix(LEVEL_ENDING).unwrap_or(level);
    format!("{stem}{ENDING}")
}

fn behind(level: &Level, kinds: &Kinds) -> Vec<AssetPath> {
    ways_out(level, kinds)
        .into_iter()
        .map(|way| way.into)
        .collect()
}

pub fn saved_with(place: Place) -> Option<Vec<u8>> {
    let (file, bytes) = bytes(place).ok()?;
    let first = AssetPath::new(&file).ok()?;
    let mut whole = BTreeMap::new();
    let reached = reached_from(&first, |file| {
        let bytes = if *file == first {
            bytes.clone()
        } else {
            read(place.project, file.as_str()).unwrap_or_default()
        };
        let (bytes, behind) =
            one_saved_with(place.project, file.as_str(), bytes).unwrap_or_default();
        whole.insert(file.clone(), bytes);
        Ok::<_, String>(behind)
    });
    let mut bytes = whole.remove(&first).filter(|bytes| !bytes.is_empty())?;
    for file in reached.ok()?.iter().filter(|file| **file != first) {
        bytes.extend(file.as_str().as_bytes());
        bytes.extend(whole.remove(file).unwrap_or_default());
    }
    let root = folder(place.project);
    for (name, item) in project_items(&root).0.iter() {
        bytes.extend(item_file(name).as_bytes());
        bytes.extend(item.write().as_bytes());
    }
    for (name, meter) in project_meters(&root).0.iter() {
        bytes.extend(meter_file(name).as_bytes());
        bytes.extend(meter.write().as_bytes());
    }
    Some(bytes)
}

fn one_saved_with(
    project: Option<&Path>,
    file: &str,
    mut bytes: Vec<u8>,
) -> Option<(Vec<u8>, Vec<AssetPath>)> {
    let engine = Kinds::engine();
    let (kinds, _) = level_kinds(&folder(project), engine.clone(), file, &bytes);
    let level = Level::read(&kinds, &bytes).ok()?;
    let behind = behind(&level, &kinds);
    if tickora_collision::has_solids(&level, &kinds) {
        bytes.extend(read(project, &solid_file(file)).unwrap_or_default());
    }
    let used: BTreeSet<&str> = level.objects().map(Object::kind).collect();
    for kind in used.into_iter().filter(|kind| engine.get(kind).is_none()) {
        bytes.extend(read(project, &kind_file(kind)).unwrap_or_default());
    }
    let (scripts, _) = scripts_for(&folder(project), &AssetPath::new(file).ok()?);
    for (file, text) in scripts {
        bytes.extend(file.as_str().as_bytes());
        bytes.extend(text.as_bytes());
    }
    Some((bytes, behind))
}

fn know_where_the_exits_lead(
    plans: &mut BTreeMap<AssetPath, Plan>,
    torn: &BTreeMap<AssetPath, String>,
) {
    let mut told = Vec::new();
    for (file, plan) in &*plans {
        for way in ways_out(plan.level(), plan.project.kinds()) {
            let there = plans.get(&way.into);
            let there = there.map(|plan| (plan.level(), plan.project.kinds()));
            let is_torn = torn.get(&way.into);
            let is_torn =
                is_torn.map(|why| format!("leads to a level that cannot be played: {why}"));
            let wrong = is_torn.or_else(|| wrong_way(&way, there));
            told.extend(wrong.map(|reason| (file.clone(), way.exit, reason)));
        }
    }
    for (file, exit, reason) in told {
        let Some(plan) = plans.get_mut(&file) else {
            continue;
        };
        plan.warnings.push(Warning {
            object: Some(exit.to_string()),
            reason,
        });
        plan.nowhere.insert(exit);
    }
    let mut about = Vec::new();
    for (file, plan) in &*plans {
        let others = plans.iter().filter(|(other, _)| *other != file);
        let others = others.map(|(_, plan)| (plan.level(), plan.project.kinds()));
        let level = (plan.level(), plan.project.kinds());
        let mut warnings = useless(level.0, level.1);
        warnings.extend(about_creatures_that_come_along(file, level, others));
        about.push((file.clone(), warnings));
    }
    for (file, warnings) in about {
        if let Some(plan) = plans.get_mut(&file) {
            plan.warnings.extend(warnings);
        }
    }
}

impl Plan {
    fn has_water(&self) -> bool {
        let kinds = self.project.kinds();
        let mut objects = self.level().objects();
        objects.any(|object| object.base_kind(kinds) == WATER)
    }
}

pub fn open_all(place: Place) -> Result<Levels, String> {
    let (file, bytes) = bytes(place)?;
    let first = AssetPath::new(&file)?;
    let mut plans = BTreeMap::from([(first.clone(), open_one(place.project, &file, &bytes)?)]);
    let mut torn = BTreeMap::new();
    reached_from(&first, |file| {
        if !plans.contains_key(file) {
            let Ok(bytes) = read(place.project, file.as_str()) else {
                return Ok(Vec::new());
            };
            match open_one(place.project, file.as_str(), &bytes) {
                Ok(plan) => plans.insert(file.clone(), plan),
                Err(why) => {
                    torn.insert(file.clone(), why);
                    None
                }
            };
        }
        let plan = plans.get(file);
        Ok::<_, String>(
            plan.map_or_else(Vec::new, |plan| behind(plan.level(), plan.project.kinds())),
        )
    })?;
    know_where_the_exits_lead(&mut plans, &torn);
    if !plans.values().any(Plan::has_water) {
        for plan in plans.values_mut() {
            plan.meters = std::mem::take(&mut plan.meters).without_water();
        }
    }
    for plan in plans.values_mut() {
        let about_the_ways = plan.find_the_ways_of_the_creatures()?;
        plan.warnings.extend(about_the_ways);
    }
    let first = plans.remove(&first).ok_or("the first level is gone")?;
    let others = plans.into_iter();
    Ok(Levels {
        first: Arc::new(first),
        others: others
            .map(|(file, plan)| (file.to_string(), Arc::new(plan)))
            .collect(),
    })
}

pub fn open(place: Place) -> Result<Plan, String> {
    let first = open_all(place)?.first;
    Arc::into_inner(first).ok_or_else(|| "the level is open twice".to_string())
}

fn open_one(project_folder: Option<&Path>, file: &str, bytes: &[u8]) -> Result<Plan, String> {
    let solids = folder(project_folder).join(solid_file(file));
    let (kinds, told) = level_kinds(&folder(project_folder), Kinds::engine(), file, bytes);
    let plan = Plan::kept_in(bytes, kinds, Some(&solids));
    let mut plan = plan.map_err(|error| format!("{file}: {error}"))?;
    plan.warnings.extend(told);
    match BakedLight::beside(&folder(project_folder), &AssetPath::new(file)?) {
        Ok(light) => plan.light = light.map(Arc::new),
        Err(reason) => {
            let object = None;
            plan.warnings.push(Warning { object, reason });
        }
    }
    let about = about(project_folder)?;
    let (items, told) = project_items(&folder(project_folder));
    plan.warnings.extend(told);
    let (meters, told) = project_meters(&folder(project_folder));
    plan.warnings.extend(told);
    plan.warnings
        .extend(unknown_items(plan.level(), plan.project.kinds(), &items));
    (plan.items, plan.meters) = (items, meters);
    plan.saving = about.saving.unwrap_or_default();
    plan.reading = about.reading.unwrap_or_default();
    let (kinds, level) = (plan.project.kinds().clone(), plan.level().clone());
    plan.file = AssetPath::new(file)?;
    let (scripts, told) = scripts_for(&folder(project_folder), &plan.file);
    plan.warnings.extend(told);
    plan.project = project(kinds, plan.file.clone(), level, scripts)?;
    let found = check(&plan.project, &plan.file, plan.saving).found;
    plan.warnings.extend(found.iter().map(|found| Warning {
        object: None,
        reason: found.to_string(),
    }));
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_project_says_which_level_comes_first() {
        let names = ["attic", "hall"].map(str::to_string);
        let first = |rest: &str| {
            let project = format!(r#"{{"format": "tickora-project 0", "name": "House"{rest}}}"#);
            first(project.as_bytes(), &names)
        };
        let hall = first(r#", "first_level": "levels/hall.level.json""#);
        assert_eq!(hall, Ok(Some("hall".to_string())));
        assert_eq!(first(""), Ok(Some("attic".to_string())));
        let gone = first(r#", "first_level": "levels/well.level.json""#).unwrap_err();
        assert!(gone.contains("levels/well.level.json"), "{gone}");
    }
}
