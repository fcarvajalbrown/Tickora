use std::collections::HashMap;
use std::sync::Arc;

use super::{Renderer, cost, shade};
use crate::image::Image;
use crate::texture::{Content, Sampling};

const MOST_KB_ON_THE_WAY: u32 = 64 << 10;

type Key = (usize, Content, Sampling);

pub(super) struct Shelved {
    _image: Arc<Image>,
    pub view: wgpu::TextureView,
    bytes: u64,
}

pub(super) type Held = Vec<Option<Arc<Shelved>>>;

#[derive(Default)]
pub(super) struct Shelf {
    pictures: HashMap<Key, Arc<Shelved>>,
    white: Option<wgpu::TextureView>,
    pub uploaded: u32,
    pub uploaded_kb: u32,
    on_the_way_kb: u32,
}

impl Shelf {
    pub(super) fn count(&self) -> usize {
        self.pictures.len()
    }

    pub(super) fn bytes(&self) -> u64 {
        self.pictures.values().map(|picture| picture.bytes).sum()
    }

    pub(super) fn start_frame(&mut self) {
        self.uploaded = 0;
        self.uploaded_kb = 0;
        self.on_the_way_kb = 0;
    }

    fn keep(
        &mut self,
        key: Key,
        image: &Arc<Image>,
        view: wgpu::TextureView,
        bytes: usize,
    ) -> Arc<Shelved> {
        let made = Arc::new(Shelved {
            _image: image.clone(),
            view,
            bytes: bytes as u64,
        });
        self.pictures.insert(key, made.clone());
        made
    }

    pub(super) fn drop_unused(&mut self) {
        self.pictures
            .retain(|_, picture| Arc::strong_count(picture) > 1);
    }
}

impl Renderer {
    pub(super) fn shelved(
        &self,
        shelf: &mut Shelf,
        pictures: shade::Pictures<'_>,
        sampling: Sampling,
    ) -> Held {
        pictures
            .with_contents()
            .into_iter()
            .map(|(image, content)| Some(self.shelved_one(shelf, image?, content, sampling)))
            .collect()
    }

    fn shelved_one(
        &self,
        shelf: &mut Shelf,
        image: &Arc<Image>,
        content: Content,
        sampling: Sampling,
    ) -> Arc<Shelved> {
        let key = (Arc::as_ptr(image) as usize, content, sampling);
        if let Some(known) = shelf.pictures.get(&key) {
            return known.clone();
        }
        if let Some((view, bytes)) = self.graphics.ready.view(image, content, sampling) {
            return shelf.keep(key, image, view, bytes);
        }
        let (view, bytes) = self.texture_view(image, content, sampling);
        shelf.uploaded += 1;
        shelf.uploaded_kb += cost::kilobytes(bytes);
        shelf.on_the_way_kb += cost::kilobytes(bytes);
        if shelf.on_the_way_kb >= MOST_KB_ON_THE_WAY {
            shelf.on_the_way_kb = 0;
            self.let_go_of_what_was_sent();
        }
        shelf.keep(key, image, view, bytes)
    }

    fn let_go_of_what_was_sent(&self) {
        self.queue.submit([]);
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    pub(super) fn white_view(&self, shelf: &mut Shelf) -> wgpu::TextureView {
        shelf
            .white
            .get_or_insert_with(|| {
                self.texture_view(&self.mesh.white, Content::Colour, Sampling::Nearest)
                    .0
            })
            .clone()
    }
}
