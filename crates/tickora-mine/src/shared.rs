use std::sync::{Arc, Mutex, PoisonError};

use tickora_render::{Image, Primitive};

static IMAGES: Mutex<Vec<Arc<Image>>> = Mutex::new(Vec::new());

pub(crate) fn image(image: Image) -> Arc<Image> {
    let mut known = IMAGES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(first) = known.iter().find(|first| ***first == image) {
        return first.clone();
    }
    let first = Arc::new(image);
    known.push(first.clone());
    first
}

pub(crate) fn png(name: &str, bytes: &[u8]) -> Arc<Image> {
    image(Image::from_png(bytes).unwrap_or_else(|e| panic!("embedded {name}.png: {e}")))
}

pub(crate) fn normal_map(primitive: &mut Primitive) {
    if let Some(map) = &mut primitive.normal_map {
        map.image = image(Image::clone(&map.image));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_images_are_one_copy_and_different_ones_are_not() {
        let of = |shade: u8| Image {
            width: 1,
            height: 1,
            pixels: vec![shade, 7, 7, 255],
        };
        assert!(Arc::ptr_eq(&image(of(1)), &image(of(1))));
        assert!(!Arc::ptr_eq(&image(of(1)), &image(of(2))));
    }
}
