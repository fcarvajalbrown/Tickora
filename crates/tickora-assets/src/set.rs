use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use tickora_audio::wav::{Recording, read_recording};
use tickora_audio::{Pick, Source};
use tickora_render::mesh::{NormalMap, vertex_tangents};
use tickora_render::{Image, Material, Mesh, MeshInstance, Rotator};

use crate::error::{AssetError, Problem};
use crate::json::{self, Node};
use crate::layout::Layout;
use crate::pack::Pack;
use crate::path::AssetPath;
use crate::source::{AssetSource, Folder};
use crate::{glb, image};

const MANIFEST: &str = "manifest.json";
const TEXTURE_TABLE: &str = "textures/materials.json";
const SOUND_TABLE: &str = "audio/manifest.json";
const LAYOUT: &str = "layout.csv";

type MeshesByName = BTreeMap<String, Arc<Mesh>>;
type NamesByFile = BTreeMap<AssetPath, String>;

#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    pub image: Arc<Image>,
    pub alpha: bool,
    pub tile_m: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AssetSet {
    pub meshes: BTreeMap<String, Arc<Mesh>>,
    pub mesh_files: BTreeMap<AssetPath, String>,
    pub pieces: BTreeMap<String, Vec<String>>,
    pub textures: BTreeMap<String, Texture>,
    pub normal_maps: BTreeMap<String, Arc<Image>>,
    pub gobos: BTreeMap<String, Vec<Arc<Image>>>,
    pub materials: BTreeMap<String, Material>,
    pub sounds: BTreeMap<String, Recording>,
    pub layout: Option<Layout>,
}

impl AssetSet {
    pub fn from_folder(path: impl AsRef<Path>) -> Result<AssetSet, AssetError> {
        AssetSet::load(&Folder::open(path)?)
    }

    pub fn from_pack(bytes: impl Into<Cow<'static, [u8]>>) -> Result<AssetSet, AssetError> {
        AssetSet::load(&Pack::parse(bytes)?)
    }

    pub fn load(source: &dyn AssetSource) -> Result<AssetSet, AssetError> {
        let loader = Loader {
            source,
            maps: Vec::new(),
        };
        loader.load().map_err(|e| e.within(&source.label()))
    }

    pub fn with_normal_maps(mut self) -> AssetSet {
        for mesh in self.meshes.values_mut() {
            for primitive in &mut Arc::make_mut(mesh).primitives {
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

    pub fn mesh_in(&self, file: &AssetPath) -> Result<&Arc<Mesh>, AssetError> {
        let name = self.mesh_files.get(file).ok_or_else(|| {
            AssetError::new(
                file,
                Problem::Missing,
                format!("is not a mesh that {MANIFEST} lists"),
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
        let mut takes: Vec<(u32, &Recording)> = self
            .sounds
            .iter()
            .filter_map(|(sound, samples)| match numbered(sound) {
                Some((base, number)) if base == name => Some((number, samples)),
                _ => None,
            })
            .collect();
        takes.sort_by_key(|(number, _)| *number);
        match (self.sounds.get(name), takes.is_empty()) {
            (Some(_), false) => Err(AssetError::malformed(
                name,
                "is both one sound and a set of numbered takes",
            )),
            (Some(samples), true) => Ok(vec![samples.clone()]),
            (None, false) => Ok(takes.into_iter().map(|(_, take)| take.clone()).collect()),
            (None, true) => Err(unknown("sound", name)),
        }
    }

    pub fn sound_source(&self, name: &str, pick: Pick) -> Result<Source, AssetError> {
        let recordings = self.recordings(name)?;
        let rate = recordings[0].rate;
        if recordings.iter().any(|take| take.rate != rate) {
            return Err(AssetError::malformed(name, "has takes at different rates"));
        }
        let takes: Vec<Arc<[i32]>> = recordings.into_iter().map(|take| take.samples).collect();
        Ok(match <[Arc<[i32]>; 1]>::try_from(takes) {
            Ok([samples]) => Source::Pcm { samples, rate },
            Err(takes) => Source::Takes {
                weights: vec![1; takes.len()].into(),
                takes: takes.into(),
                rate,
                pick,
            },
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

struct Loader<'a> {
    source: &'a dyn AssetSource,
    maps: Vec<Arc<Image>>,
}

impl Loader<'_> {
    fn load(mut self) -> Result<AssetSet, AssetError> {
        let file = known(MANIFEST)?;
        let manifest = json::parse(&file, &self.source.read(&file)?)?;
        let root = Node::root(&file, &manifest);
        if root.get("meshes").is_none() && root.get("pieces").is_none() {
            return Ok(AssetSet {
                sounds: self.sounds(&root)?,
                ..AssetSet::default()
            });
        }
        let normal_maps = self.normal_maps()?;
        let (meshes, mesh_files) = self.meshes(&root.need("meshes")?)?;
        let pieces = pieces(&root.need("pieces")?, &meshes)?;
        Ok(AssetSet {
            layout: self.layout(&pieces)?,
            textures: self.textures()?,
            gobos: self.gobos()?,
            materials: match root.get("materials") {
                Some(table) => materials(&table)?,
                None => self.texture_materials()?,
            },
            sounds: self.sound_table()?,
            meshes,
            mesh_files,
            pieces,
            normal_maps,
        })
    }

    fn named_file(&self, node: &Node) -> Result<(AssetPath, Cow<'_, [u8]>), AssetError> {
        let file = node.file.beside(node.text()?).map_err(|e| {
            let mut error = node.error(format!("is not usable: {e}"));
            error.problem = Problem::BadPath;
            error
        })?;
        let bytes = self.source.read(&file).map_err(|mut error| {
            error.reason = format!("{}, named by {}", error.reason, node.file);
            error
        })?;
        Ok((file, bytes))
    }

    fn share(&mut self, image: Arc<Image>) -> Arc<Image> {
        match self.maps.iter().find(|known| **known == image) {
            Some(known) => known.clone(),
            None => {
                self.maps.push(image.clone());
                image
            }
        }
    }

    fn meshes(&mut self, table: &Node) -> Result<(MeshesByName, NamesByFile), AssetError> {
        let mut meshes = BTreeMap::new();
        let mut names = BTreeMap::new();
        for (name, entry) in table.fields()? {
            let files = entry.need("files")?;
            let [node] = &files.items()?[..] else {
                return Err(files.error("should name exactly one file"));
            };
            let (file, bytes) = self.named_file(node)?;
            let mut mesh = glb::read(name, &bytes).map_err(|e| AssetError::malformed(&file, e))?;
            matches_entry(&mesh, &entry, &file)?;
            for primitive in &mut mesh.primitives {
                if let Some(map) = &mut primitive.normal_map {
                    map.image = self.share(map.image.clone());
                }
            }
            meshes.insert(name.to_string(), Arc::new(mesh));
            names.entry(file).or_insert_with(|| name.to_string());
        }
        Ok((meshes, names))
    }

    fn image(&self, file: &AssetPath) -> Result<Arc<Image>, AssetError> {
        decode(file, &self.source.read(file)?)
    }

    fn pictures(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        let mut files = self.source.list(folder)?;
        files.retain(|file| file.as_str().ends_with(".png"));
        Ok(files)
    }

    fn normal_maps(&mut self) -> Result<BTreeMap<String, Arc<Image>>, AssetError> {
        let mut maps = BTreeMap::new();
        for file in self.pictures("normals")? {
            let image = self.image(&file)?;
            maps.insert(file.stem().to_string(), self.share(image));
        }
        Ok(maps)
    }

    fn textures(&self) -> Result<BTreeMap<String, Texture>, AssetError> {
        let mut textures = BTreeMap::new();
        if self.source.list("textures")?.is_empty() {
            return Ok(textures);
        }
        let file = known(TEXTURE_TABLE)?;
        let table = json::parse(&file, &self.source.read(&file)?)?;
        for (name, entry) in Node::root(&file, &table).fields()? {
            let picture = file
                .beside(&format!("{name}.png"))
                .map_err(|e| AssetError::new(&file, Problem::BadPath, e))?;
            let image = self.image(&picture).map_err(|mut error| {
                error.reason = format!("{}, named by {file}", error.reason);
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
            textures.insert(name.to_string(), texture);
        }
        Ok(textures)
    }

    fn texture_materials(&self) -> Result<BTreeMap<String, Material>, AssetError> {
        let mut found = BTreeMap::new();
        if self.source.list("textures")?.is_empty() {
            return Ok(found);
        }
        let file = known(TEXTURE_TABLE)?;
        let table = json::parse(&file, &self.source.read(&file)?)?;
        for (name, entry) in Node::root(&file, &table).fields()? {
            if entry.get("specular").is_some() {
                found.insert(name.to_string(), material(&entry)?);
            }
        }
        Ok(found)
    }

    fn gobos(&self) -> Result<BTreeMap<String, Vec<Arc<Image>>>, AssetError> {
        let mut frames: BTreeMap<String, BTreeMap<u32, Arc<Image>>> = BTreeMap::new();
        for file in self.pictures("gobos")? {
            let (name, frame) = numbered(file.stem()).unwrap_or((file.stem(), 0));
            let image = self.image(&file)?;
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

    fn sound_table(&self) -> Result<BTreeMap<String, Recording>, AssetError> {
        if self.source.list("audio")?.is_empty() {
            return Ok(BTreeMap::new());
        }
        let file = known(SOUND_TABLE)?;
        let table = json::parse(&file, &self.source.read(&file)?)?;
        self.sounds(&Node::root(&file, &table))
    }

    fn sounds(&self, table: &Node) -> Result<BTreeMap<String, Recording>, AssetError> {
        let mut sounds = BTreeMap::new();
        for (name, entry) in table.fields()? {
            let (file, bytes) = self.named_file(&entry.need("file")?)?;
            let recording = read_recording(&bytes).map_err(|e| AssetError::malformed(&file, e))?;
            if recording.samples.is_empty() {
                return Err(AssetError::malformed(&file, "holds no samples"));
            }
            sounds.insert(name.to_string(), recording);
        }
        Ok(sounds)
    }

    fn layout(&self, pieces: &BTreeMap<String, Vec<String>>) -> Result<Option<Layout>, AssetError> {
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
            .find(|row| !pieces.contains_key(&row.piece))
        {
            Some(row) => Err(AssetError::malformed(
                &file,
                format!("places {:?}, a piece {MANIFEST} does not have", row.piece),
            )),
            None => Ok(Some(layout)),
        }
    }
}

fn known(path: &str) -> Result<AssetPath, AssetError> {
    AssetPath::new(path).map_err(|e| AssetError::new(path, Problem::BadPath, e))
}

fn decode(file: &AssetPath, bytes: &[u8]) -> Result<Arc<Image>, AssetError> {
    image::read(bytes)
        .map(Arc::new)
        .map_err(|e| AssetError::malformed(file, e))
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

fn pieces(
    table: &Node,
    meshes: &BTreeMap<String, Arc<Mesh>>,
) -> Result<BTreeMap<String, Vec<String>>, AssetError> {
    let mut pieces = BTreeMap::new();
    for (name, list) in table.fields()? {
        let mut parts = Vec::new();
        for part in list.items()? {
            let mesh = part.text()?;
            if !meshes.contains_key(mesh) {
                return Err(part.error(format!("names {mesh:?}, which is not a mesh")));
            }
            parts.push(mesh.to_string());
        }
        pieces.insert(name.to_string(), parts);
    }
    Ok(pieces)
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
    })
}
