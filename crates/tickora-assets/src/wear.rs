use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use tickora_render::mesh::{NormalMap, vertex_tangents};
use tickora_render::surface::{
    MATERIAL_FILE_ENDING, MaterialFile, Slot, glow_picture_name, layer_name,
};
use tickora_render::{Drawn, Mesh};

use crate::error::{AssetError, Problem};
use crate::path::AssetPath;
use crate::set::AssetSet;
use crate::source::{AssetSource, Found, is_below};

const MATERIALS: &str = "materials";

pub type Texts = BTreeMap<AssetPath, Option<String>>;

pub fn material_name(file: &AssetPath) -> Option<&str> {
    let inside = file.as_str().strip_prefix(MATERIALS)?.strip_prefix('/')?;
    inside
        .strip_suffix(MATERIAL_FILE_ENDING)
        .filter(|name| !name.is_empty())
}

pub struct Worn<'a> {
    pub on_disk: &'a dyn AssetSource,
    pub texts: &'a Texts,
}

impl AssetSource for Worn<'_> {
    fn label(&self) -> String {
        self.on_disk.label()
    }

    fn read(&self, file: &AssetPath) -> Result<Cow<'_, [u8]>, AssetError> {
        match self.texts.get(file) {
            Some(Some(text)) => Ok(Cow::Borrowed(text.as_bytes())),
            Some(None) => Err(AssetError::new(file, Problem::Missing, "does not exist")),
            None => self.on_disk.read(file),
        }
    }

    fn list(&self, folder: &str) -> Result<Vec<AssetPath>, AssetError> {
        self.on_disk.list(folder)
    }

    fn find(&self, folder: &str) -> Found {
        let mut found = self.on_disk.find(folder);
        found
            .files
            .retain(|file| !matches!(self.texts.get(file), Some(None)));
        for (file, text) in self.texts {
            if text.is_some() && is_below(file, folder) && !found.files.contains(file) {
                found.files.push(file.clone());
            }
        }
        found.files.sort();
        found
    }
}

type Dressed = HashMap<(usize, String), (Arc<Mesh>, Arc<Mesh>)>;

#[derive(Clone, Debug, Default)]
pub struct Dressings(pub(crate) Arc<Mutex<Dressed>>);

impl PartialEq for Dressings {
    fn eq(&self, _: &Dressings) -> bool {
        true
    }
}

fn is_a_stain(file: &MaterialFile) -> bool {
    matches!(file.decal(), Ok(Some(_)))
}

fn differ_in_numbers_only(one: &MaterialFile, other: &MaterialFile) -> bool {
    Slot::ALL
        .iter()
        .all(|slot| one.picture(*slot) == other.picture(*slot))
        && one.layers() == other.layers()
        && one.material().drawn == other.material().drawn
        && one.notes() == other.notes()
        && is_a_stain(one) == is_a_stain(other)
}

impl AssetSet {
    pub fn change_numbers(
        &mut self,
        name: &str,
        before: &MaterialFile,
        after: &MaterialFile,
        all: &BTreeMap<String, MaterialFile>,
    ) -> bool {
        if !self.materials.contains_key(name) || !differ_in_numbers_only(before, after) {
            return false;
        }
        let mut layers = Vec::new();
        for (other, file) in all {
            let names = file.layers().unwrap_or_default();
            for (at, _) in names.iter().enumerate().filter(|(_, it)| *it == name) {
                layers.push(layer_name(other, at));
            }
            let stands_in = |own: &String| match self.materials.get(own) {
                Some(material) => material.drawn == Drawn::Layers,
                None => !self.textures.contains_key(own),
            };
            if names.iter().any(|own| own == name) && names.iter().any(stands_in) {
                return false;
            }
        }
        let mut material = after.material();
        let glows = self.textures.contains_key(&glow_picture_name(name));
        if after.picture(Slot::Glow).is_some() && !glows {
            material.glow = [0.0; 3];
        }
        let of_a_model = format!("/{name}");
        let is_a_copy = |own: &str| {
            let model = own.strip_suffix(&of_a_model);
            model.is_some_and(|it| {
                [".glb", ".gltf", ".obj"]
                    .iter()
                    .any(|end| it.ends_with(end))
            }) && !all.contains_key(own)
        };
        for (own, held) in &mut self.materials {
            if own == name || layers.contains(own) || is_a_copy(own) {
                *held = material;
            }
        }
        if let Ok(Some(look)) = after.decal() {
            self.decals.insert(name.to_string(), look);
        }
        true
    }

    pub fn dressed(&self, mesh: &Arc<Mesh>, material: &str) -> Arc<Mesh> {
        if mesh.primitives.iter().all(|part| part.material == material) {
            return mesh.clone();
        }
        let key = (Arc::as_ptr(mesh) as usize, material.to_string());
        let mut known = self
            .dressings
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (_, dressed) = known
            .entry(key)
            .or_insert_with(|| (mesh.clone(), Arc::new(self.dress(mesh, material))));
        dressed.clone()
    }

    fn dress(&self, mesh: &Mesh, material: &str) -> Mesh {
        let mut mesh = mesh.clone();
        for part in &mut mesh.primitives {
            part.material = material.to_string();
            let tangents = part.normal_map.take().map(|map| map.tangents);
            part.normal_map = self.normal_maps.get(material).map(|image| NormalMap {
                image: image.clone(),
                scale: 1.0,
                tangents: tangents.unwrap_or_else(|| {
                    vertex_tangents(&part.positions, &part.normals, &part.uvs, &part.indices)
                }),
            });
        }
        mesh
    }
}
