use crate::canvas::Canvas;
use crate::font::{Face, Letters};

pub const TEXT: [u8; 4] = [204, 198, 184, 255];
pub const DIM: [u8; 4] = [152, 145, 130, 255];
pub const PLATE: [u8; 4] = [0, 0, 0, 170];

#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub width: u32,
    pub height: u32,
    pub unit: u32,
    pub margin: i32,
    pub title: u32,
    pub heading: u32,
    pub body: u32,
    pub small: u32,
    pub letters: Letters,
}

impl Metrics {
    pub fn new(width: u32, height: u32) -> Self {
        Metrics::of((width, height), Letters::default())
    }

    pub fn of((width, height): (u32, u32), letters: Letters) -> Self {
        let unit = height.min(width * 3 / 4);
        Metrics {
            width,
            height,
            unit,
            margin: (width * 9 / 100) as i32,
            title: letters.grown(unit * 135 / 1000),
            heading: letters.grown(unit * 66 / 1000),
            body: letters.grown(unit * 47 / 1000),
            small: letters.grown(unit * 35 / 1000),
            letters,
        }
    }

    pub fn face(&self, wanted: u32) -> &'static Face {
        self.letters.font().face(wanted)
    }

    pub fn fitted(&self, wanted: u32, text: &str, tracking: u32, room: u32) -> &'static Face {
        self.letters.font().fitted(wanted, text, tracking, room)
    }

    pub fn canvas(&self) -> Canvas {
        Canvas::new(self.width, self.height).with(self.letters)
    }

    pub fn dry_canvas(&self) -> Canvas {
        Canvas::dry(self.width, self.height).with(self.letters)
    }

    pub fn usual(&self) -> Metrics {
        let letters = Letters::new(self.letters.font(), 0);
        Metrics::of((self.width, self.height), letters)
    }

    pub fn with_body(self, face: &Face) -> Metrics {
        let body = if self.letters.is_larger() {
            face.size
        } else {
            self.body
        };
        Metrics { body, ..self }
    }

    pub fn with_small(self, face: &Face) -> Metrics {
        let small = if self.letters.is_larger() {
            face.size
        } else {
            self.small
        };
        Metrics { small, ..self }
    }

    pub fn between(
        &self,
        (least, wanted): (u32, u32),
        fits: impl Fn(&Face) -> bool,
    ) -> &'static Face {
        self.letters.font().between((least, wanted), fits)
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
