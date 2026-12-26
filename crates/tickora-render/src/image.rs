use tickora_core::hash::StateHasher;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::texture::{Content, mip_chain};

pub const MAX_SOURCE_SIZE: u32 = 8192;
const PNG_SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
const JPEG_SIGNATURE: [u8; 3] = [0xFF, 0xD8, 0xFF];
const PNG_SIZE_AT: usize = 16;

fn jpeg(bytes: &[u8]) -> JpegDecoder<ZCursor<&[u8]>> {
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(MAX_SOURCE_SIZE as usize)
        .set_max_height(MAX_SOURCE_SIZE as usize);
    JpegDecoder::new_with_options(ZCursor::new(bytes), options)
}

fn size_of(bytes: &[u8]) -> Result<[u32; 2], String> {
    if bytes.starts_with(&PNG_SIGNATURE) {
        let side = |at: usize| {
            bytes
                .get(at..at + 4)
                .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
                .ok_or("ends before its PNG size")
        };
        return Ok([side(PNG_SIZE_AT)?, side(PNG_SIZE_AT + 4)?]);
    }
    if !bytes.starts_with(&JPEG_SIGNATURE) {
        return Err("is not a PNG or JPEG".to_string());
    }
    let mut decoder = jpeg(bytes);
    decoder
        .decode_headers()
        .map_err(|e| format!("cannot be decoded: {e}"))?;
    let (width, height) = decoder.dimensions().ok_or("the JPEG has no size")?;
    Ok([width as u32, height as u32])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, String> {
        let expected = width as usize * height as usize * 4;
        if pixels.len() != expected {
            return Err(format!(
                "{width}x{height} RGBA needs {expected} bytes, got {}",
                pixels.len()
            ));
        }
        Ok(Image {
            width,
            height,
            pixels,
        })
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.pixels[at],
            self.pixels[at + 1],
            self.pixels[at + 2],
            self.pixels[at + 3],
        ]
    }

    pub fn pixel_hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        hasher.write_u32(self.width);
        hasher.write_u32(self.height);
        hasher.write_bytes(&self.pixels);
        hasher.finish()
    }

    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&self.pixels)
            .map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(out)
    }

    pub fn from_jpeg(bytes: &[u8]) -> Result<Self, String> {
        let mut decoder = jpeg(bytes);
        let pixels = decoder.decode().map_err(|e| e.to_string())?;
        let (width, height) = decoder.dimensions().ok_or("the JPEG has no size")?;
        Image::new(width as u32, height as u32, pixels)
    }

    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let [width, height] = size_of(bytes)?;
        if width == 0 || height == 0 || width.max(height) > MAX_SOURCE_SIZE {
            return Err(format!(
                "is {width}x{height}, sides must be from 1 to {MAX_SOURCE_SIZE} pixels"
            ));
        }
        let read = if bytes.starts_with(&PNG_SIGNATURE) {
            Image::from_png(bytes)
        } else {
            Image::from_jpeg(bytes)
        };
        read.map_err(|e| format!("cannot be decoded: {e}"))
    }

    pub fn fitted(self, content: Content) -> Image {
        if self.width.max(self.height) <= crate::MAX_SIZE {
            return self;
        }
        let fits = |level: &Image| level.width.max(level.height) <= crate::MAX_SIZE;
        mip_chain(&self, content.keeping_holes())
            .into_iter()
            .find(fits)
            .unwrap_or(self)
    }

    pub fn from_png(bytes: &[u8]) -> Result<Self, String> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
        let size = reader
            .output_buffer_size()
            .ok_or("PNG is too large to decode")?;
        let mut buffer = vec![0; size];
        let frame = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
        buffer.truncate(frame.buffer_size());
        let pixels = match (frame.color_type, frame.bit_depth) {
            (png::ColorType::Rgba, png::BitDepth::Eight) => buffer,
            (png::ColorType::Rgb, png::BitDepth::Eight) => buffer
                .chunks(3)
                .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
                .collect(),
            (png::ColorType::Grayscale, png::BitDepth::Eight) => buffer
                .iter()
                .flat_map(|grey| [*grey, *grey, *grey, 255])
                .collect(),
            (png::ColorType::GrayscaleAlpha, png::BitDepth::Eight) => buffer
                .chunks(2)
                .flat_map(|pair| [pair[0], pair[0], pair[0], pair[1]])
                .collect(),
            (color, depth) => {
                return Err(format!("a PNG of {color:?} at {depth:?} is not read"));
            }
        };
        Image::new(frame.width, frame.height, pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker() -> Image {
        let mut pixels = Vec::new();
        for y in 0..3u8 {
            for x in 0..5u8 {
                pixels.extend_from_slice(&[x * 40, y * 80, (x + y) * 10, 255 - x]);
            }
        }
        Image::new(5, 3, pixels).unwrap()
    }

    #[test]
    fn png_round_trips() {
        let image = checker();
        let back = Image::from_png(&image.to_png().unwrap()).unwrap();
        assert_eq!(back, image);
    }

    #[test]
    fn rgb_png_reads_as_opaque_rgba() {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[1, 2, 3, 4, 5, 6]).unwrap();
        }
        let image = Image::from_png(&bytes).unwrap();
        assert_eq!(image.pixels, [1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn pixel_hash_depends_on_size_and_pixels() {
        let image = checker();
        let mut other = image.clone();
        other.pixels[7] ^= 1;
        assert_ne!(image.pixel_hash(), other.pixel_hash());
        let reshaped = Image::new(3, 5, image.pixels.clone()).unwrap();
        assert_ne!(image.pixel_hash(), reshaped.pixel_hash());
    }

    #[test]
    fn rejects_wrong_buffer_length() {
        assert!(Image::new(2, 2, vec![0; 15]).is_err());
    }

    #[test]
    fn pixel_reads_rgba() {
        assert_eq!(checker().pixel(4, 2), [160, 160, 60, 251]);
    }
}
