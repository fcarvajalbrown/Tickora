use tickora_render::{Image, MAX_SIZE};

const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
const SIZE_AT: usize = 16;

pub fn check(bytes: &[u8]) -> Result<(), String> {
    if !bytes.starts_with(&SIGNATURE) {
        return Err("is not a PNG".to_string());
    }
    let side = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or("ends before its PNG size")
    };
    let (width, height) = (side(SIZE_AT)?, side(SIZE_AT + 4)?);
    if width == 0 || height == 0 || width.max(height) > MAX_SIZE {
        return Err(format!(
            "is {width}x{height}, sides must be from 1 to {MAX_SIZE} pixels"
        ));
    }
    Ok(())
}

pub fn read(bytes: &[u8]) -> Result<Image, String> {
    check(bytes)?;
    Image::from_png(bytes).map_err(|e| format!("cannot be decoded: {e}"))
}
