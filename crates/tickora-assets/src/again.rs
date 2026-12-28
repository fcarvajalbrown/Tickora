use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, PoisonError};

use tickora_render::surface::{BUMPS_MARK, SURFACE_MARK};
use tickora_render::texture::Content;
use tickora_render::{Drawn, Image};

use crate::set::AssetSet;

fn keep_the_same<K: Ord, T: PartialEq>(
    now: &mut BTreeMap<K, Arc<T>>,
    before: &BTreeMap<K, Arc<T>>,
) {
    for (name, own) in now {
        if let Some(known) = before.get(name).filter(|known| *known == own) {
            *own = known.clone();
        }
    }
}

fn address<T>(of: &Arc<T>) -> usize {
    Arc::as_ptr(of) as usize
}

impl AssetSet {
    pub fn sharing_with(mut self, before: &AssetSet) -> AssetSet {
        keep_the_same(&mut self.meshes, &before.meshes);
        keep_the_same(&mut self.moving, &before.moving);
        keep_the_same(&mut self.music, &before.music);
        self.dress_as(before);
        self
    }

    fn dress_as(&self, before: &AssetSet) {
        let names: HashMap<usize, &String> = before
            .meshes
            .iter()
            .map(|(name, mesh)| (address(mesh), name))
            .collect();
        let same_bumps = |material: &str| {
            let [now, then] = [self, before].map(|set| set.normal_maps.get(material).map(address));
            now == then
        };
        let worn = before.dressings.0.lock();
        let worn: Vec<_> = worn
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(key, dressed)| (key.clone(), dressed.clone()))
            .collect();
        for ((bare, material), (mesh, dressed)) in worn {
            let Some(own) = names.get(&bare).and_then(|name| self.meshes.get(*name)) else {
                continue;
            };
            if Arc::ptr_eq(own, &mesh) && same_bumps(&material) {
                let mut known = self.dressings.0.lock();
                let known = known.as_mut().unwrap_or_else(|poisoned| poisoned.get_mut());
                known.insert((bare, material), (mesh, dressed));
            } else {
                self.dressed(own, &material);
            }
        }
    }

    pub fn pictures(&self) -> Vec<(Arc<Image>, Content)> {
        let coloured = self.textures.iter().map(|(name, texture)| {
            let is_cut_out = self
                .materials
                .get(name)
                .is_some_and(|material| material.drawn == Drawn::CutOut);
            let content = match () {
                () if name.ends_with(SURFACE_MARK) => Content::Data,
                () if name.ends_with(BUMPS_MARK) => Content::Normal,
                () if is_cut_out => Content::CutOut,
                () => Content::Colour,
            };
            (texture.image.clone(), content)
        });
        let bumps = self.normal_maps.values();
        let bumps = bumps.map(|image| (image.clone(), Content::Normal));
        let bumps_of_models = self.meshes.values().flat_map(|mesh| &mesh.primitives);
        let bumps_of_models = bumps_of_models
            .filter_map(|part| Some((part.normal_map.as_ref()?.image.clone(), Content::Normal)));
        coloured.chain(bumps).chain(bumps_of_models).collect()
    }

    pub fn pictures_not_in(&self, before: &AssetSet) -> Vec<(Arc<Image>, Content)> {
        let known = before.pictures();
        let mut known: HashSet<(usize, Content)> = known
            .iter()
            .map(|(image, content)| (address(image), *content))
            .collect();
        let mut fresh = self.pictures();
        fresh.retain(|(image, content)| known.insert((address(image), *content)));
        fresh
    }
}
