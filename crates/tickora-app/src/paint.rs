use crate::canvas::Canvas;
use crate::font::Face;

pub const TEXT: [u8; 4] = [204, 198, 184, 255];
pub const DIM: [u8; 4] = [152, 145, 130, 255];
pub const PLATE: [u8; 4] = [0, 0, 0, 170];

#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub height: u32,
    pub unit: u32,
    pub margin: i32,
    pub title: u32,
    pub heading: u32,
    pub body: u32,
    pub small: u32,
}

impl Metrics {
    pub fn new(width: u32, height: u32) -> Self {
        let unit = height.min(width * 3 / 4);
        Metrics {
            height,
            unit,
            margin: (width * 9 / 100) as i32,
            title: unit * 135 / 1000,
            heading: unit * 66 / 1000,
            body: unit * 47 / 1000,
            small: unit * 35 / 1000,
        }
    }
}

pub fn faded(color: [u8; 4], alpha: f64) -> [u8; 4] {
    let alpha = (f64::from(color[3]) * alpha.clamp(0.0, 1.0)).round() as u8;
    [color[0], color[1], color[2], alpha]
}

pub fn shadowed(
    canvas: &mut Canvas,
    face: &Face,
    text: &str,
    (x, y): (i32, i32),
    tracking: u32,
    color: [u8; 4],
) {
    let offset = (face.size / 18).max(1) as i32;
    let shadow = [0, 0, 0, (u32::from(color[3]) * 3 / 4) as u8];
    if canvas.outlined {
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1)] {
            let at = (x + dx * offset * 2, y + dy * offset * 2);
            face.draw(canvas, text, at, tracking, shadow);
        }
    }
    face.draw(canvas, text, (x + offset, y + offset), tracking, shadow);
    face.draw(canvas, text, (x, y), tracking, color);
}

pub fn centred(
    canvas: &mut Canvas,
    face: &Face,
    text: &str,
    y: i32,
    tracking: u32,
    color: [u8; 4],
) {
    let x = (canvas.width as i32 - face.width(text, tracking) as i32) / 2;
    shadowed(canvas, face, text, (x, y), tracking, color);
}
