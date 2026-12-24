use tickora_render::Image;
use tickora_render::texture::Content;

use crate::path::AssetPath;

pub const ENDINGS: [&str; 3] = ["png", "jpg", "jpeg"];

pub struct Picture {
    pub image: Image,
    pub shrunk_from: Option<[u32; 2]>,
}

pub fn read(file: &AssetPath, bytes: &[u8], content: Content) -> Result<Picture, String> {
    let is_png = file.ending().is_some_and(|ending| ending == "png");
    if is_png && !bytes.starts_with(b"\x89PNG") {
        return Err("is not a PNG".to_string());
    }
    let image = Image::read(bytes)?;
    let before = [image.width, image.height];
    let image = image.fitted(content);
    let shrunk = before != [image.width, image.height];
    Ok(Picture {
        image,
        shrunk_from: shrunk.then_some(before),
    })
}
