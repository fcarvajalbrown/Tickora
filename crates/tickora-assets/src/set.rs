use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Weak};

use serde_json::Value;
use tickora_audio::import::{self, ENDINGS as SOUND_ENDINGS, Imported as SoundFile};
use tickora_audio::wav::{READ_SAMPLE_RATE, Recording};
use tickora_audio::{Pick, Score, Source};
use tickora_render::mesh::{NormalMap, vertex_tangents};
use tickora_render::surface::{
    LAYERS, MATERIAL_FILE_ENDING, MaterialFile, Slot, bumps_picture_name, glow_picture_name,
    layer_name, surface_picture_name,
};
use tickora_render::texture::Content;
use tickora_render::{
    DecalLook, Drawn, Image, Imported, Material, Mesh, MeshInstance, Reading, Rotator, SkinnedMesh,
};

use crate::error::{AssetError, Problem};
use crate::image;
use crate::json::{self, Node};
use crate::layout::Layout;
use crate::music::{self, MUSIC_FILE_ENDING, MUSIC_FOLDER};
use crate::pack::Pack;
use crate::path::AssetPath;
use crate::placeholder::placeholder;
use crate::reading::{READINGS_FILE, Readings, reading_of, readings_in};
use crate::source::{AssetSource, Folder};
use crate::wear::Dressings;

const MANIFEST: &str = "manifest.json";
const TEXTURE_TABLE: &str = "textures/materials.json";
const SOUND_TABLE: &str = "audio/manifest.json";
const LAYOUT: &str = "layout.csv";
const MATERIAL_FOLDER: &str = "materials";
const MESH_FOLDER: &str = "meshes";

type MeshesByName = BTreeMap<String, Arc<Mesh>>;
type Materials = BTreeMap<String, Material>;

struct LayersFile {
    file: AssetPath,
    material: String,
    names: [String; LAYERS],
}

pub const MESH_ENDINGS: [&str; 3] = ["glb", "gltf", "obj"];
pub const BLENDER_ENDING: &str = "blend";
const UNREAD_MESH_ENDINGS: [&str; 9] = [
    "fbx", "dae", "stl", "usdz", "usd", "3ds", "ply", "skp", "max",
];
const OBJ: &str = "obj";
const UNREAD_SOUND_ENDINGS: [&str; 7] = ["m4a", "aac", "opus", "wma", "aiff", "aif", "mid"];
const SILENT_SAMPLES: usize = 4_800;
const THE_LAST_GOOD_ONE_STAYS: &str = "the last good one is used until it is mended";

#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    pub image: Arc<Image>,
    pub alpha: bool,
    pub tile_m: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AssetSet {
    pub meshes: BTreeMap<String, Arc<Mesh>>,
    pub moving: BTreeMap<String, Arc<SkinnedMesh>>,
    pub mesh_files: BTreeMap<AssetPath, String>,
    pub pieces: BTreeMap<String, Vec<String>>,
    pub textures: BTreeMap<String, Texture>,
    pub normal_maps: BTreeMap<String, Arc<Image>>,
    pub gobos: BTreeMap<String, Vec<Arc<Image>>>,
    pub materials: BTreeMap<String, Material>,
    pub sounds: BTreeMap<String, Recording>,
    pub decals: BTreeMap<String, DecalLook>,
    pub music: BTreeMap<AssetPath, Arc<Score>>,
    pub sound_files: BTreeSet<AssetPath>,
    pub layout: Option<Layout>,
    pub faults: Vec<AssetError>,
    pub dropped: Vec<AssetError>,
    pub dressings: Dressings,
    pub readings: BTreeMap<String, Reading>,
}

impl AssetSet {
    pub fn from_folder(path: impl AsRef<Path>) -> Result<AssetSet, AssetError> {
        AssetSet::load(&Folder::open(path)?)
    }

    pub fn from_pack(bytes: impl Into<Cow<'static, [u8]>>) -> Result<AssetSet, AssetError> {
        AssetSet::load(&Pack::parse(bytes)?)
    }

    pub fn load(source: &dyn AssetSource) -> Result<AssetSet, AssetError> {
        AssetSet::load_as(source, Manner::Strict).map_err(|e| e.within(&source.label()))
    }

    pub fn load_what_works(source: &dyn AssetSource) -> AssetSet {
        AssetSet::load_as(source, Manner::Forgiving).unwrap_or_else(|error| AssetSet {
            faults: vec![error],
            ..AssetSet::default()
        })
    }

    pub fn load_again(source: &dyn AssetSource, kept: &mut Kept) -> AssetSet {
        kept.keeps_models = true;
        let mut loader = Loader::new(source, Manner::Forgiving, std::mem::take(kept));
        let set = loader.load();
        *kept = loader.kept;
        kept.changed = loader.broken;
        kept.pictures.retain(|picture| picture.strong_count() > 0);
        set.unwrap_or_else(|error| AssetSet {
            faults: vec![error],
            ..AssetSet::default()
        })
    }

    fn load_as(source: &dyn AssetSource, manner: Manner) -> Result<AssetSet, AssetError> {
        Loader::new(source, manner, Kept::default()).load()
    }

    pub fn warnings(&self) -> impl Iterator<Item = String> {
        self.faults
            .iter()
            .chain(&self.dropped)
            .map(ToString::to_string)
    }

    pub fn with_normal_maps(mut self) -> AssetSet {
        let still = self.meshes.values_mut().map(Arc::make_mut);
        let moving = self.moving.values_mut();
        let moving = moving.map(|model| &mut Arc::make_mut(model).mesh);
        for mesh in still.chain(moving) {
            for primitive in &mut mesh.primitives {
                let Some(image) = self.normal_maps.get(&primitive.material) else {
                    continue;
                };
                primitive.normal_map.get_or_insert_with(|| NormalMap {
                    image: image.clone(),
                    scale: 1.0,
                    tangents: vertex_tangents(
                        &primitive.positions,
                        &primitive.normals,
                        &primitive.uvs,
                        &primitive.indices,
                    ),
                });
            }
        }
        self
    }

    pub fn mesh(&self, name: &str) -> Result<&Arc<Mesh>, AssetError> {
        named(&self.meshes, "mesh", name)
    }

    pub fn mesh_or_placeholder(&self, name: &str) -> Arc<Mesh> {
        self.meshes.get(name).cloned().unwrap_or_else(placeholder)
    }

    pub fn sound_or_silence(&self, name: &str, pick: Pick) -> Source {
        self.sound_source(name, pick).unwrap_or_else(|_| {
            let Recording { samples, rate, .. } = silence();
            Source::Pcm { samples, rate }
        })
    }

    pub fn mesh_in(&self, file: &AssetPath) -> Result<&Arc<Mesh>, AssetError> {
        let name = self.mesh_files.get(file).ok_or_else(|| {
            AssetError::new(
                file,
                Problem::Missing,
                "is not a model in the assets folder",
            )
        })?;
        self.mesh(name)
    }

    pub fn texture(&self, name: &str) -> Result<&Texture, AssetError> {
        named(&self.textures, "texture", name)
    }

    pub fn gobo(&self, name: &str) -> Result<&Vec<Arc<Image>>, AssetError> {
        named(&self.gobos, "gobo", name)
    }

    pub fn material(&self, name: &str) -> Result<&Material, AssetError> {
        named(&self.materials, "material", name)
    }

    pub fn recordings(&self, name: &str) -> Result<Vec<Recording>, AssetError> {
        if let Some(recording) = self.sounds.get(name) {
            return Ok(vec![recording.clone()]);
        }
        let mut takes: Vec<(u32, &Recording)> = self
            .sounds
            .iter()
            .filter_map(|(sound, samples)| match numbered(sound) {
                Some((base, number)) if base == name => Some((number, samples)),
                _ => None,
            })
            .collect();
        takes.sort_by_key(|(number, _)| *number);
        if takes.is_empty() {
            return Err(unknown("sound", name));
        }
        Ok(takes.into_iter().map(|(_, take)| take.clone()).collect())
    }

    pub fn sound_source(&self, name: &str, pick: Pick) -> Result<Source, AssetError> {
        let mut recordings = self.recordings(name)?;
        if let [one] = &recordings[..] {
            let (samples, rate) = (one.samples.clone(), one.rate);
            return Ok(match one.right.clone() {
                None => Source::Pcm { samples, rate },
                Some(right) => Source::Stereo {
                    left: samples,
                    right,
                    rate,
                },
            });
        }
        let mut rate = recordings[0].rate;
        if recordings.iter().any(|take| take.rate != rate) {
            rate = READ_SAMPLE_RATE;
            recordings = recordings.iter().map(|take| take.at_rate(rate)).collect();
        }
        let takes: Vec<Arc<[i32]>> = recordings.iter().map(Recording::mono).collect();
        Ok(Source::Takes {
            weights: vec![1; takes.len()].into(),
            takes: takes.into(),
            rate,
            pick,
        })
    }

    pub fn instances(&self) -> Result<Vec<MeshInstance>, AssetError> {
        let mut instances = Vec::new();
        for row in self.layout.iter().flat_map(|layout| &layout.rows) {
            if row.scale_x != 1.0 {
                return Err(AssetError::malformed(
                    LAYOUT,
                    format!("scales {} along x only, which is not supported", row.piece),
                ));
            }
            for name in named(&self.pieces, "piece", &row.piece)? {
                let mut instance = MeshInstance::new(self.mesh(name)?.clone(), row.location);
                instance.rotation = Rotator::new(0.0, row.yaw, 0.0);
                instance.scale = row.scale;
                instances.push(instance);
            }
        }
        Ok(instances)
    }
}

fn named<'a, T>(
    table: &'a BTreeMap<String, T>,
    kind: &str,
    name: &str,
) -> Result<&'a T, AssetError> {
    table.get(name).ok_or_else(|| unknown(kind, name))
}

fn unknown(kind: &str, name: &str) -> AssetError {
    AssetError::new(
        name,
        Problem::Missing,
        format!("the asset set has no such {kind}"),
    )
}

fn numbered(name: &str) -> Option<(&str, u32)> {
    let (base, digits) = name.rsplit_once('_')?;
    let plain = digits.bytes().all(|byte| byte.is_ascii_digit());
    Some((base, digits.parse().ok().filter(|_| plain)?))
}

#[derive(Clone, Copy, PartialEq)]
enum Manner {
    Strict,
    Forgiving,
}

struct Picture {
    image: Arc<Image>,
    shrunk: Option<String>,
}

#[derive(Default)]
pub struct Kept {
    keeps_models: bool,
    read: HashMap<(AssetPath, Content), Picture>,
    pictures: Vec<Weak<Image>>,
    models: HashMap<(String, AssetPath), Arc<Imported>>,
    sounds: HashMap<AssetPath, Arc<SoundFile>>,
    texts: HashMap<AssetPath, Vec<u8>>,
    changed: HashSet<AssetPath>,
}

impl Kept {
    pub fn has_changed(&mut self, file: &AssetPath) {
        self.changed.insert(file.clone());
        let is_a_part = !file.has_ending(&MESH_ENDINGS) && !file.has_ending(&[BLENDER_ENDING]);
        if file.folder().starts_with(MESH_FOLDER) && is_a_part {
            let models = self.models.keys().map(|(_, model)| model.clone());
            self.changed.extend(models);
        }
    }

    pub fn is_gone(&mut self, file: &AssetPath) {
        self.has_changed(file);
        self.changed.remove(file);
        self.read.retain(|(known, _), _| known != file);
        self.models.retain(|(_, known), _| known != file);
        self.sounds.remove(file);
        self.texts.remove(file);
    }
}

struct Loader<'a> {
    source: &'a dyn AssetSource,
    manner: Manner,
    kept: Kept,
    told: HashSet<(AssetPath, Content)>,
    read_now: HashSet<(AssetPath, Option<Content>)>,
    broken: HashSet<AssetPath>,
    layered: Vec<LayersFile>,
    sound_names: BTreeMap<AssetPath, String>,
    readings: Readings,
    set: AssetSet,
}

fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err("is damaged in a way that stops its reader".to_string()))
}

pub fn made_by_blender(file: &AssetPath) -> Option<AssetPath> {
    AssetPath::new(&format!("{file}.glb")).ok()
}

pub fn read_model(
    source: &dyn AssetSource,
    name: &str,
    file: &AssetPath,
    bytes: &[u8],
) -> Result<Imported, AssetError> {
    read_model_as(source, name, file, bytes, reading_of(source, file))
}

fn read_model_as(
    source: &dyn AssetSource,
    name: &str,
    file: &AssetPath,
    bytes: &[u8],
    reading: Reading,
) -> Result<Imported, AssetError> {
    let fetch = |link: &str| {
        let file = file.linked(link)?;
        let bytes = source.read(&file).map_err(|error| error.to_string())?;
        Ok(bytes.into_owned())
    };
    let read = guarded(|| match file.has_ending(&[OBJ]) {
        true => tickora_render::import_obj(name, bytes, &fetch, reading),
        false => tickora_render::import_as(name, bytes, &fetch, reading),
    });
    read.map_err(|e| AssetError::malformed(file, e))
}

impl<'a> Loader<'a> {
    fn new(source: &'a dyn AssetSource, manner: Manner, kept: Kept) -> Loader<'a> {
        Loader {
            source,
            manner,
            kept,
            told: HashSet::new(),
            read_now: HashSet::new(),
            broken: HashSet::new(),
            layered: Vec::new(),
            sound_names: BTreeMap::new(),
            readings: Readings::new(),
            set: AssetSet::default(),
        }
    }

    fn model(
        &mut self,
        name: &str,
        file: &AssetPath,
        bytes: &[u8],
    ) -> Result<Arc<Imported>, AssetError> {
        let key = (name.to_string(), file.clone());
        let known = self.kept.models.get(&key).cloned();
        if let Some(known) = known.as_ref().filter(|_| self.is_fresh(file, None)) {
            return Ok(known.clone());
        }
        let reading = self.readings.get(file.as_str()).copied();
        let reading = reading.unwrap_or_default();
        let read = match read_model_as(self.source, name, file, bytes, reading) {
            Ok(read) => Arc::new(read),
            Err(error) => return self.the_last_good(known, file, error),
        };
        self.read_now.insert((file.clone(), None));
        if self.kept.keeps_models {
            self.kept.models.insert(key, read.clone());
        }
        Ok(read)
    }

    fn is_fresh(&self, file: &AssetPath, content: Option<Content>) -> bool {
        !self.kept.changed.contains(file) || self.read_now.contains(&(file.clone(), content))
    }

    fn the_last_good<T>(
        &mut self,
        known: Option<T>,
        file: &AssetPath,
        mut error: AssetError,
    ) -> Result<T, AssetError> {
        let Some(known) = known.filter(|_| error.problem != Problem::Missing) else {
            return Err(error);
        };
        if self.broken.insert(file.clone()) {
            error.reason = format!("{}; {THE_LAST_GOOD_ONE_STAYS}", error.reason);
            self.set.faults.push(error);
        }
        Ok(known)
    }

    fn text_of<T>(
        &mut self,
        file: &AssetPath,
        read: impl Fn(&[u8]) -> Result<T, AssetError>,
    ) -> Result<T, AssetError> {
        let source = self.source;
        let bytes = source.read(file);
        let error = match bytes.and_then(|bytes| Ok((read(&bytes)?, bytes))) {
            Ok((value, bytes)) => {
                if self.kept.keeps_models {
                    self.kept.texts.insert(file.clone(), bytes.into_owned());
                }
                return Ok(value);
            }
            Err(error) => error,
        };
        let known = self.kept.texts.get(file);
        let known = known.and_then(|bytes| read(bytes).ok());
        self.the_last_good(known, file, error)
    }

    fn heard(&mut self, file: &AssetPath, bytes: &[u8]) -> Result<Arc<SoundFile>, AssetError> {
        let known = self.kept.sounds.get(file).cloned();
        if let Some(known) = known.as_ref().filter(|_| self.is_fresh(file, None)) {
            return Ok(known.clone());
        }
        let ending = file.ending().unwrap_or_default();
        let read = match guarded(|| import::import(bytes.to_vec(), &ending)) {
            Ok(read) => Arc::new(read),
            Err(error) => {
                return self.the_last_good(known, file, AssetError::malformed(file, error));
            }
        };
        self.read_now.insert((file.clone(), None));
        if self.kept.keeps_models {
            self.kept.sounds.insert(file.clone(), read.clone());
        }
        Ok(read)
    }
}

impl Loader<'_> {
    fn load(&mut self) -> Result<AssetSet, AssetError> {
        let file = known(MANIFEST)?;
        let manifest = match self.table(&file) {
            Err(error) if error.problem == Problem::Missing && self.manner == Manner::Forgiving => {
                Value::Object(Default::default())
            }
            Err(error) => {
                self.fault(error)?;
                Value::Object(Default::default())
            }
            Ok(manifest) => manifest,
        };
        let root = Node::root(&file, &manifest);
        if let Err(error) = root.fields() {
            self.fault(error)?;
        }
        if is_sound_table(&root) {
            self.listed_sounds(&root)?;
            return Ok(std::mem::take(&mut self.set));
        }
        self.normal_maps()?;
        let textures = self.textures()?;
        let table = root.get("materials").map(|table| materials(&table));
        match table.unwrap_or(textures) {
            Ok(materials) => self.set.materials = materials,
            Err(error) => self.fault(error)?,
        }
        self.material_files()?;
        self.readings()?;
        if let Some(table) = root.get("meshes") {
            self.listed_meshes(&table)?;
        }
        self.found_meshes()?;
        self.pieces(&root)?;
        match self.gobos() {
            Ok(gobos) => self.set.gobos = gobos,
            Err(error) => self.fault(error)?,
        }
        self.sounds()?;
        self.music()?;
        match self.layout() {
            Ok(layout) => self.set.layout = layout,
            Err(error) => self.fault(error)?,
        }
        Ok(std::mem::take(&mut self.set))
    }

    fn fault(&mut self, error: AssetError) -> Result<(), AssetError> {
        match self.manner {
            Manner::Strict => Err(error),
            Manner::Forgiving => {
                self.set.faults.push(error);
                Ok(())
            }
        }
    }

    fn drop_part(&mut self, file: &AssetPath, reason: impl std::fmt::Display) {
        self.set.dropped.push(AssetError::malformed(file, reason));
    }

    fn table(&mut self, file: &AssetPath) -> Result<Value, AssetError> {
        self.text_of(file, |bytes| json::parse(file, bytes))
    }

    fn found(&mut self, folder: &str, unread: &[&str]) -> Result<Vec<AssetPath>, AssetError> {
        let found = self.source.find(folder);
        for error in found.unusable {
            self.fault(error)?;
        }
        for file in found.files.iter().filter(|file| file.has_ending(unread)) {
            let better = if folder == "meshes" {
                "GLB or OBJ"
            } else {
                "WAV, OGG, MP3 or FLAC"
            };
            self.drop_part(
                file,
                format!("is of a kind that is not read; save it as {better}"),
            );
        }
        Ok(found.files)
    }

    fn listed_file(&mut self, node: &Node, endings: &[&str]) -> Result<AssetPath, AssetError> {
        let file = node.file.beside(node.text()?).map_err(|e| {
            let mut error = node.error(format!("is not usable: {e}"));
            error.problem = Problem::BadPath;
            error
        })?;
        if self.manner == Manner::Strict || !is_missing(self.source, &file) {
            return Ok(file);
        }
        let beside = self.source.list(file.folder()).unwrap_or_default();
        let other = beside.into_iter().find(|other| {
            other.stem() == file.stem() && *other != file && other.has_ending(endings)
        });
        if let Some(other) = &other {
            self.drop_part(
                &file,
                format!("does not exist; {other} is used in its place"),
            );
        }
        Ok(other.unwrap_or(file))
    }

    fn bytes_of(&mut self, file: &AssetPath) -> Result<Vec<u8>, AssetError> {
        let source = self.source;
        let error = match source.read(file) {
            Ok(bytes) => return Ok(bytes.into_owned()),
            Err(error) => error,
        };
        let mut models = self.kept.models.keys();
        let is_known =
            self.kept.sounds.contains_key(file) || models.any(|(_, known)| known == file);
        self.the_last_good(is_known.then(Vec::new), file, error)
    }

    fn named_by(&mut self, node: &Node, file: &AssetPath) -> Result<Vec<u8>, AssetError> {
        self.bytes_of(file).map_err(|mut error| {
            error.reason = format!("{}, named by {}", error.reason, node.file);
            error
        })
    }

    fn share(&mut self, image: Arc<Image>) -> Arc<Image> {
        let mut known = self.kept.pictures.iter().filter_map(Weak::upgrade);
        if let Some(known) = known.find(|known| *known == image) {
            return known;
        }
        self.kept.pictures.push(Arc::downgrade(&image));
        image
    }

    fn mesh(&mut self, name: &str, file: &AssetPath, bytes: &[u8]) -> Result<Mesh, AssetError> {
        let imported = Arc::unwrap_or_clone(self.model(name, file, bytes)?);
        for reason in imported.faults {
            self.fault(AssetError::malformed(file, reason))?;
        }
        for reason in imported.dropped {
            self.drop_part(file, reason);
        }
        let mut mesh = imported.mesh;
        let mut names_of_ours: BTreeMap<String, String> = BTreeMap::new();
        for primitive in &mut mesh.primitives {
            if let Some(map) = &mut primitive.normal_map {
                map.image = self.share(map.image.clone());
            }
            let label = primitive.material.clone();
            let listed = self.set.materials.get(&label).copied();
            let layered = listed.is_some_and(|material| material.drawn == Drawn::Layers);
            if layered && !primitive.is_painted() {
                self.drop_part(
                    file,
                    format!(
                        "has no colour painted on its corners, so material {label:?} shows its three layers evenly mixed"
                    ),
                );
            }
            let own = match imported.pictures.contains_key(&label) && !layered {
                true => format!("{file}/{label}"),
                false => label.clone(),
            };
            let names = [
                (label.clone(), own.clone()),
                (surface_picture_name(&label), surface_picture_name(&own)),
                (glow_picture_name(&label), glow_picture_name(&own)),
            ];
            for (theirs, ours) in names {
                if let Some(picture) = imported.pictures.get(&theirs) {
                    let image = self.share(picture.clone());
                    self.set.textures.entry(ours).or_insert_with(|| Texture {
                        image,
                        alpha: false,
                        tile_m: None,
                    });
                }
            }
            if let Some(material) = listed.or(imported.materials.get(&label).copied()) {
                self.set.materials.entry(own.clone()).or_insert(material);
            }
            names_of_ours.insert(label, own.clone());
            primitive.material = own;
        }
        if let Some(mut moving) = imported.moving {
            for primitive in &mut moving.mesh.primitives {
                if let Some(map) = &mut primitive.normal_map {
                    map.image = self.share(map.image.clone());
                }
                if let Some(ours) = names_of_ours.get(&primitive.material) {
                    primitive.material.clone_from(ours);
                }
            }
            self.set.moving.insert(name.to_string(), Arc::new(moving));
        }
        Ok(mesh)
    }

    fn material_files(&mut self) -> Result<(), AssetError> {
        let mut files = self.found(MATERIAL_FOLDER, &[])?;
        files.retain(|file| file.as_str().ends_with(MATERIAL_FILE_ENDING));
        for file in files {
            if let Err(error) = self.material_file(&file) {
                self.fault(error)?;
            }
        }
        for layers in std::mem::take(&mut self.layered) {
            self.layers_file(&layers)?;
        }
        Ok(())
    }

    fn cannot_be_a_layer(&self, name: &str) -> Option<&'static str> {
        match self.set.materials.get(name) {
            Some(material) if material.drawn == Drawn::Layers => {
                Some("which is made of layers itself")
            }
            Some(_) => None,
            None if self.set.textures.contains_key(name) => None,
            None => Some("which does not exist"),
        }
    }

    fn layers_file(&mut self, layers: &LayersFile) -> Result<(), AssetError> {
        let LayersFile {
            file,
            material,
            names,
        } = layers;
        let stand_in = names
            .iter()
            .find(|name| self.cannot_be_a_layer(name).is_none());
        for (at, name) in names.iter().enumerate() {
            let mut shown = Some(name);
            if let Some(reason) = self.cannot_be_a_layer(name) {
                shown = stand_in;
                let instead = match stand_in {
                    Some(other) => format!("{other:?} is shown in its place"),
                    None => "that part is drawn white".to_string(),
                };
                self.fault(AssetError::malformed(
                    file,
                    format!(
                        "its layer {} is the material {name:?}, {reason}; {instead}",
                        at + 1
                    ),
                ))?;
            }
            let Some(shown) = shown else {
                continue;
            };
            let own = layer_name(material, at);
            let set = &mut self.set;
            let numbers = set.materials.get(shown).copied().unwrap_or_default();
            set.materials.insert(own.clone(), numbers);
            for (theirs, ours) in [
                (shown.clone(), own.clone()),
                (surface_picture_name(shown), surface_picture_name(&own)),
            ] {
                if let Some(texture) = set.textures.get(&theirs).cloned() {
                    set.textures.insert(ours, texture);
                }
            }
            if let Some(image) = set.normal_maps.get(shown).cloned() {
                set.normal_maps
                    .entry(material.clone())
                    .or_insert_with(|| image.clone());
                let texture = Texture {
                    image,
                    alpha: false,
                    tile_m: None,
                };
                set.textures.insert(bumps_picture_name(&own), texture);
            }
        }
        let flat = Image {
            width: 1,
            height: 1,
            pixels: vec![128, 128, 255, 255],
        };
        self.set
            .normal_maps
            .entry(material.clone())
            .or_insert_with(|| Arc::new(flat));
        Ok(())
    }

    fn material_file(&mut self, file: &AssetPath) -> Result<(), AssetError> {
        let read = self.text_of(file, |bytes| {
            let text = std::str::from_utf8(bytes)
                .map_err(|_| AssetError::malformed(file, "is not text"))?;
            MaterialFile::parse(text).map_err(|e| AssetError::malformed(file, e))
        })?;
        let name = file
            .as_str()
            .strip_prefix(MATERIAL_FOLDER)
            .and_then(|rest| rest.strip_prefix('/'))
            .and_then(|rest| rest.strip_suffix(MATERIAL_FILE_ENDING))
            .unwrap_or(file.stem())
            .to_string();
        let mut material = read.material();
        if let Ok(Some(look)) = read.decal() {
            self.set.decals.insert(name.clone(), look);
        }
        for note in read.notes() {
            self.drop_part(file, note);
        }
        for slot in Slot::ALL {
            let Some(path) = read.picture(slot) else {
                continue;
            };
            let content = match slot {
                Slot::Color | Slot::Glow => Content::Colour,
                Slot::Surface => Content::Data,
                Slot::Bumps => Content::Normal,
            };
            let picture = known(path).and_then(|path| self.image(&path, content));
            let image = match picture {
                Ok(image) => image,
                Err(error) => {
                    self.picture_fault(error, file, &name)?;
                    if slot == Slot::Glow {
                        material.glow = [0.0; 3];
                    }
                    continue;
                }
            };
            let texture = |image| Texture {
                image,
                alpha: false,
                tile_m: None,
            };
            match slot {
                Slot::Color => {
                    self.set.textures.insert(name.clone(), texture(image));
                }
                Slot::Surface => {
                    let surface = surface_picture_name(&name);
                    self.set.textures.insert(surface, texture(image));
                }
                Slot::Glow => {
                    let glow = glow_picture_name(&name);
                    self.set.textures.insert(glow, texture(image));
                }
                Slot::Bumps => {
                    self.set.normal_maps.insert(name.clone(), image);
                }
            }
        }
        if let Some(names) = read.layers() {
            self.layered.push(LayersFile {
                file: file.clone(),
                material: name.clone(),
                names,
            });
        }
        self.set.materials.insert(name, material);
        Ok(())
    }

    fn readings(&mut self) -> Result<(), AssetError> {
        let file = known(READINGS_FILE)?;
        let read = self.text_of(&file, |bytes| readings_in(&json::parse(&file, bytes)?));
        match read {
            Ok(readings) => {
                self.set.readings.clone_from(&readings);
                self.readings = readings;
            }
            Err(error) if error.problem == Problem::Missing => {}
            Err(error) => self.fault(error)?,
        }
        Ok(())
    }

    fn tell_of_blender(&mut self, files: &[AssetPath]) {
        for file in files.iter().filter(|it| it.has_ending(&[BLENDER_ENDING])) {
            let is_made = made_by_blender(file).is_some_and(|made| files.contains(&made));
            if !is_made {
                self.drop_part(
                    file,
                    "is Blender's own file; the editor makes a GLB of it when Blender is installed, or export it from Blender as GLB",
                );
            }
        }
    }

    fn listed_meshes(&mut self, table: &Node) -> Result<(), AssetError> {
        let entries = match table.fields() {
            Ok(entries) => entries,
            Err(error) => return self.fault(error),
        };
        for (name, entry) in entries {
            if let Err(error) = self.listed_mesh(name, &entry) {
                self.fault(error)?;
                self.set.meshes.insert(name.to_string(), placeholder());
            }
        }
        Ok(())
    }

    fn listed_mesh(&mut self, name: &str, entry: &Node) -> Result<(), AssetError> {
        let files = entry.need("files")?;
        let [node] = &files.items()?[..] else {
            return Err(files.error("should name exactly one file"));
        };
        let file = self.listed_file(node, &MESH_ENDINGS)?;
        let mut called = vec![file.clone()];
        called.extend(node.file.beside(node.text()?));
        for file in called {
            let names = &mut self.set.mesh_files;
            names.entry(file).or_insert_with(|| name.to_string());
        }
        let bytes = self.bytes_of(&file).map_err(|mut error| {
            error.reason = format!("{}, named by {}", error.reason, node.file);
            error
        })?;
        let mesh = self.mesh(name, &file, &bytes)?;
        if let Err(error) = matches_entry(&mesh, entry, &file) {
            match self.manner {
                Manner::Strict => return Err(error),
                Manner::Forgiving => self.set.dropped.push(error),
            }
        }
        self.set.meshes.insert(name.to_string(), Arc::new(mesh));
        Ok(())
    }

    fn found_meshes(&mut self) -> Result<(), AssetError> {
        let files = self.found("meshes", &UNREAD_MESH_ENDINGS)?;
        self.tell_of_blender(&files);
        for file in files {
            if !file.has_ending(&MESH_ENDINGS) || self.set.mesh_files.contains_key(&file) {
                continue;
            }
            let name = free_name(&file, "meshes", &self.set.meshes);
            let read = self.bytes_of(&file);
            let mesh = match read.and_then(|bytes| self.mesh(&name, &file, &bytes)) {
                Ok(mesh) => Arc::new(mesh),
                Err(error) => {
                    self.fault(error)?;
                    placeholder()
                }
            };
            self.set.meshes.insert(name.clone(), mesh);
            self.set.mesh_files.insert(file, name);
        }
        Ok(())
    }

    fn pieces(&mut self, root: &Node) -> Result<(), AssetError> {
        let entries = match root.get("pieces").map(|table| table.fields()) {
            Some(Ok(entries)) => entries,
            Some(Err(error)) => {
                self.fault(error)?;
                Vec::new()
            }
            None => Vec::new(),
        };
        for (name, list) in entries {
            match piece(&list, &self.set.meshes) {
                Ok(parts) => {
                    self.set.pieces.insert(name.to_string(), parts);
                }
                Err(error) => self.fault(error)?,
            }
        }
        let used: BTreeSet<&String> = self.set.pieces.values().flatten().collect();
        let loose: Vec<String> = self
            .set
            .meshes
            .keys()
            .filter(|name| !used.contains(name) && !self.set.pieces.contains_key(*name))
            .cloned()
            .collect();
        for name in loose {
            self.set.pieces.insert(name.clone(), vec![name]);
        }
        Ok(())
    }

    fn picture_fault(
        &mut self,
        mut error: AssetError,
        named_by: &AssetPath,
        material: &str,
    ) -> Result<(), AssetError> {
        let mut faults = self.set.faults.iter_mut();
        let told = faults.find(|told| told.file == error.file && told.problem == error.problem);
        let Some(told) = told else {
            error.reason = format!(
                "{}, named by {named_by}. Material {material:?} is drawn without it",
                error.reason
            );
            return self.fault(error);
        };
        if !told.reason.contains(named_by.as_str()) {
            told.reason = format!(
                "{}. {named_by} names it too: material {material:?} is drawn without it",
                told.reason
            );
        }
        Ok(())
    }

    fn image(&mut self, file: &AssetPath, content: Content) -> Result<Arc<Image>, AssetError> {
        let key = (file.clone(), content);
        let is_known = self.kept.read.contains_key(&key);
        if !is_known || !self.is_fresh(file, Some(content)) {
            let source = self.source;
            let picture = source.read(file).and_then(|bytes| {
                guarded(|| image::read(file, &bytes, content))
                    .map_err(|e| AssetError::malformed(file, e))
            });
            match picture {
                Ok(picture) => {
                    let shrunk = picture.shrunk_from.map(|[width, height]| {
                        let (to_width, to_height) = (picture.image.width, picture.image.height);
                        format!(
                            "is {width}x{height} pixels, which is made smaller, {to_width}x{to_height}"
                        )
                    });
                    let image = self.share(Arc::new(picture.image));
                    let picture = Picture { image, shrunk };
                    self.kept.read.insert(key.clone(), picture);
                    self.read_now.insert((file.clone(), Some(content)));
                }
                Err(error) => self.the_last_good(is_known.then_some(()), file, error)?,
            }
        }
        let known = &self.kept.read[&key];
        let (image, shrunk) = (known.image.clone(), known.shrunk.clone());
        if self.told.insert(key)
            && let Some(shrunk) = shrunk
        {
            self.drop_part(file, shrunk);
        }
        Ok(image)
    }

    fn pictures(&mut self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        let mut files = self.found(folder, &[])?;
        files.retain(|file| file.has_ending(&image::ENDINGS));
        Ok(files)
    }

    fn normal_maps(&mut self) -> Result<(), AssetError> {
        for file in self.pictures("normals")? {
            match self.image(&file, Content::Normal) {
                Ok(image) => {
                    self.set.normal_maps.insert(file.stem().to_string(), image);
                }
                Err(error) => self.fault(error)?,
            }
        }
        Ok(())
    }

    fn textures(&mut self) -> Result<Result<Materials, AssetError>, AssetError> {
        let files = self.pictures("textures")?;
        let file = known(TEXTURE_TABLE)?;
        let table = match self.table(&file) {
            Err(error) if error.problem == Problem::Missing => Value::Object(Default::default()),
            Err(error) => {
                self.fault(error)?;
                Value::Object(Default::default())
            }
            Ok(table) => table,
        };
        let root = Node::root(&file, &table);
        let entries = match root.fields() {
            Ok(entries) => entries,
            Err(error) => {
                self.fault(error)?;
                Vec::new()
            }
        };
        let mut shine = Ok(BTreeMap::new());
        for (name, entry) in entries {
            if let Err(error) = self.listed_texture(name, &entry, &files) {
                self.fault(error)?;
                self.set
                    .textures
                    .insert(name.to_string(), missing_texture());
            }
            if entry.get("specular").is_some()
                && let Ok(found) = &mut shine
            {
                match material(&entry) {
                    Ok(material) => {
                        found.insert(name.to_string(), material);
                    }
                    Err(error) => shine = Err(error),
                }
            }
        }
        for file in files {
            if self.set.textures.contains_key(file.stem()) {
                continue;
            }
            let texture = match self.image(&file, Content::Colour) {
                Ok(image) => Texture {
                    image,
                    alpha: false,
                    tile_m: None,
                },
                Err(error) => {
                    self.fault(error)?;
                    missing_texture()
                }
            };
            self.set.textures.insert(file.stem().to_string(), texture);
        }
        Ok(shine)
    }

    fn listed_texture(
        &mut self,
        name: &str,
        entry: &Node,
        files: &[AssetPath],
    ) -> Result<(), AssetError> {
        let usual = entry
            .file
            .beside(&format!("{name}.png"))
            .map_err(|e| AssetError::new(entry.file, Problem::BadPath, e))?;
        let other = files.iter().find(|file| {
            file.stem() == name && file.folder() == usual.folder() && !files.contains(&usual)
        });
        let picture = other.unwrap_or(&usual);
        let image = self.image(picture, Content::Colour).map_err(|mut error| {
            error.reason = format!("{}, named by {}", error.reason, entry.file);
            error
        })?;
        let texture = Texture {
            image,
            alpha: match entry.get("alpha") {
                Some(alpha) => alpha.flag()?,
                None => false,
            },
            tile_m: match entry.get("tile_m") {
                Some(tile_m) => Some(tile_m.number()?),
                None => None,
            },
        };
        self.set.textures.insert(name.to_string(), texture);
        Ok(())
    }

    fn gobos(&mut self) -> Result<BTreeMap<String, Vec<Arc<Image>>>, AssetError> {
        let mut frames: BTreeMap<String, BTreeMap<u32, Arc<Image>>> = BTreeMap::new();
        for file in self.pictures("gobos")? {
            let (name, frame) = numbered(file.stem()).unwrap_or((file.stem(), 0));
            let image = self.image(&file, Content::Colour)?;
            let taken = frames.entry(name.to_string()).or_default();
            if taken.insert(frame, image).is_some() {
                return Err(AssetError::malformed(
                    &file,
                    format!("is a second frame {frame} of gobo {name:?}"),
                ));
            }
        }
        for (name, frames) in &frames {
            if let Some(gap) = (0..).zip(frames.keys()).find(|(want, have)| want != *have) {
                return Err(AssetError::new(
                    format!("gobos/{name}_{}.png", gap.0),
                    Problem::Missing,
                    format!("does not exist, but frame {} of the gobo does", gap.1),
                ));
            }
        }
        Ok(frames
            .into_iter()
            .map(|(name, frames)| (name, frames.into_values().collect()))
            .collect())
    }

    fn sounds(&mut self) -> Result<(), AssetError> {
        let file = known(SOUND_TABLE)?;
        match self.table(&file) {
            Ok(table) => self.listed_sounds(&Node::root(&file, &table))?,
            Err(error) if error.problem == Problem::Missing => {}
            Err(error) => self.fault(error)?,
        }
        for file in self.found("audio", &UNREAD_SOUND_ENDINGS)? {
            if !file.has_ending(&SOUND_ENDINGS) || self.set.sound_files.contains(&file) {
                continue;
            }
            let name = free_name(&file, "audio", &self.set.sounds);
            let read = self.bytes_of(&file);
            let recording = match read.and_then(|bytes| self.sound(&file, &bytes)) {
                Ok(recording) => recording,
                Err(error) => {
                    self.fault(error)?;
                    silence()
                }
            };
            self.set.sounds.insert(name.clone(), recording);
            self.sound_names.insert(file.clone(), name);
            self.set.sound_files.insert(file);
        }
        Ok(())
    }

    fn music(&mut self) -> Result<(), AssetError> {
        let mut files = self.found(MUSIC_FOLDER, &[])?;
        files.retain(|file| file.as_str().ends_with(MUSIC_FILE_ENDING));
        for file in files {
            let read = self.table(&file).and_then(|json| {
                music::score(&Node::root(&file, &json), &|sound| {
                    let name = self.sound_names.get(sound)?;
                    self.set.sounds.get(name).cloned()
                })
            });
            match read {
                Ok(score) => {
                    self.set.music.insert(file, Arc::new(score));
                }
                Err(error) => self.fault(error)?,
            }
        }
        Ok(())
    }

    fn listed_sounds(&mut self, table: &Node) -> Result<(), AssetError> {
        let entries = match table.fields() {
            Ok(entries) => entries,
            Err(error) => return self.fault(error),
        };
        for (name, entry) in entries {
            let recording = match self.listed_sound(name, &entry) {
                Ok(recording) => recording,
                Err(error) => {
                    self.fault(error)?;
                    silence()
                }
            };
            self.set.sounds.insert(name.to_string(), recording);
        }
        Ok(())
    }

    fn listed_sound(&mut self, name: &str, entry: &Node) -> Result<Recording, AssetError> {
        let node = entry.need("file")?;
        let file = self.listed_file(&node, &SOUND_ENDINGS)?;
        self.set.sound_files.insert(file.clone());
        self.sound_names.insert(file.clone(), name.to_string());
        let bytes = self.named_by(&node, &file)?;
        self.sound(&file, &bytes)
    }

    fn sound(&mut self, file: &AssetPath, bytes: &[u8]) -> Result<Recording, AssetError> {
        let imported = Arc::unwrap_or_clone(self.heard(file, bytes)?);
        for reason in imported.faults {
            self.fault(AssetError::malformed(file, reason))?;
        }
        for reason in imported.dropped {
            self.drop_part(file, reason);
        }
        Ok(imported.recording)
    }

    fn layout(&self) -> Result<Option<Layout>, AssetError> {
        let file = known(LAYOUT)?;
        let bytes = match self.source.read(&file) {
            Err(error) if error.problem == Problem::Missing => return Ok(None),
            read => read?,
        };
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| AssetError::malformed(&file, "is not UTF-8 text"))?;
        let layout = Layout::parse(text).map_err(|e| AssetError::malformed(&file, e))?;
        match layout
            .rows
            .iter()
            .find(|row| !self.set.pieces.contains_key(&row.piece))
        {
            Some(row) => Err(AssetError::malformed(
                &file,
                format!("places {:?}, a piece {MANIFEST} does not have", row.piece),
            )),
            None => Ok(Some(layout)),
        }
    }
}

fn is_sound_table(root: &Node) -> bool {
    let is_sound = |entry: &Node| entry.get("file").is_some();
    root.get("meshes").is_none()
        && root.get("pieces").is_none()
        && root
            .fields()
            .is_ok_and(|fields| fields.iter().any(|(_, entry)| is_sound(entry)))
}

fn is_missing(source: &dyn AssetSource, file: &AssetPath) -> bool {
    source
        .read(file)
        .is_err_and(|error| error.problem == Problem::Missing)
}

fn free_name<T>(file: &AssetPath, folder: &str, taken: &BTreeMap<String, T>) -> String {
    let inside = file.as_str().strip_prefix(folder).unwrap_or(file.as_str());
    let inside = inside.trim_start_matches('/');
    let without_ending = inside.rsplit_once('.').map_or(inside, |(name, _)| name);
    [file.stem(), without_ending, inside]
        .into_iter()
        .find(|name| !taken.contains_key(*name))
        .unwrap_or(file.as_str())
        .to_string()
}

fn missing_texture() -> Texture {
    Texture {
        image: Arc::new(tickora_render::import::checker()),
        alpha: false,
        tile_m: None,
    }
}

fn silence() -> Recording {
    Recording {
        samples: vec![0; SILENT_SAMPLES].into(),
        right: None,
        rate: READ_SAMPLE_RATE,
    }
}

fn known(path: &str) -> Result<AssetPath, AssetError> {
    AssetPath::new(path).map_err(|e| AssetError::new(path, Problem::BadPath, e))
}

fn matches_entry(mesh: &Mesh, entry: &Node, file: &AssetPath) -> Result<(), AssetError> {
    if let Some(node) = entry.get("triangles") {
        let (listed, found) = (node.count()?, mesh.triangle_count() as u64);
        if listed != found {
            return Err(AssetError::malformed(
                file,
                format!("has {found} triangles where {} lists {listed}", node.file),
            ));
        }
    }
    if let Some(node) = entry.get("materials") {
        for listed in node.items()? {
            let name = listed.text()?;
            if !mesh.primitives.iter().any(|own| own.material == name) {
                return Err(AssetError::malformed(
                    file,
                    format!("has no material {name:?}, which {} lists", node.file),
                ));
            }
        }
    }
    Ok(())
}

fn piece(list: &Node, meshes: &MeshesByName) -> Result<Vec<String>, AssetError> {
    let mut parts = Vec::new();
    for part in list.items()? {
        let mesh = part.text()?;
        if !meshes.contains_key(mesh) {
            return Err(part.error(format!("names {mesh:?}, which is not a mesh")));
        }
        parts.push(mesh.to_string());
    }
    Ok(parts)
}

fn materials(table: &Node) -> Result<BTreeMap<String, Material>, AssetError> {
    table
        .fields()?
        .into_iter()
        .map(|(name, entry)| Ok((name.to_string(), material(&entry)?)))
        .collect()
}

fn material(entry: &Node) -> Result<Material, AssetError> {
    let shine = entry.need("specular")?;
    let specular = if shine.is_list() {
        let [red, green, blue] = &shine.items()?[..] else {
            return Err(shine.error("should have three numbers"));
        };
        [red.number()?, green.number()?, blue.number()?]
    } else {
        [shine.number()?; 3]
    }
    .map(|value| value as f32);
    if specular.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return Err(shine.error("should be finite and at least 0"));
    }
    let gloss = entry.need("specular_power")?;
    let specular_power = gloss.number()? as f32;
    if !(0.0..=1.0).contains(&specular_power) {
        return Err(gloss.error("should be from 0 to 1"));
    }
    Ok(Material {
        specular,
        specular_power,
        ..Material::MATTE
    })
}
