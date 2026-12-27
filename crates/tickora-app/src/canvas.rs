use tickora_render::PixelRect;

use crate::font::{Face, Letters};
use crate::paint::Metrics;

#[derive(Debug, Default)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub dry: bool,
    pub outlined: bool,
    pub spilled: usize,
    pub cut: usize,
    pub letters: Letters,
    pub rects: Vec<PixelRect>,
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        Canvas {
            width,
            height,
            dry: false,
            outlined: false,
            spilled: 0,
            cut: 0,
            letters: Letters::default(),
            rects: Vec::new(),
        }
    }

    pub fn dry(width: u32, height: u32) -> Self {
        Canvas {
            dry: true,
            ..Canvas::new(width, height)
        }
    }

    pub fn with(self, letters: Letters) -> Self {
        Canvas { letters, ..self }
    }

    pub fn metrics(&self) -> Metrics {
        Metrics::of((self.width, self.height), self.letters)
    }

    pub fn fitted(&mut self, wanted: u32, text: &str, room: u32) -> (&'static Face, String) {
        let face = self.letters.font().fitted(wanted, text, 0, room);
        let shown = face.shortened(text, room);
        self.cut += usize::from(shown != text);
        (face, shown)
    }

    pub fn fill(&mut self, from: (i32, i32), to: (i32, i32), color: [u8; 4]) {
        let inside =
            from.0 >= 0 && from.1 >= 0 && to.0 <= self.width as i32 && to.1 <= self.height as i32;
        self.spilled += usize::from(!inside && color[3] > 0);
        let x = |value: i32| value.clamp(0, self.width as i32) as u32;
        let y = |value: i32| value.clamp(0, self.height as i32) as u32;
        let rect = PixelRect {
            x0: x(from.0),
            y0: y(from.1),
            x1: x(to.0),
            y1: y(to.1),
            color,
        };
        if !self.dry && rect.x0 < rect.x1 && rect.y0 < rect.y1 && color[3] > 0 {
            self.rects.push(rect);
        }
    }

    pub fn veil(&mut self, color: [u8; 4]) {
        self.fill((0, 0), (self.width as i32, self.height as i32), color);
    }

    pub fn shade_left(&mut self, reach: f64, alpha: f64) {
        const STEPS: i32 = 96;
        let end = f64::from(self.width) * reach;
        for step in 0..STEPS {
            let from = (end * f64::from(step) / f64::from(STEPS)) as i32;
            let to = (end * f64::from(step + 1) / f64::from(STEPS)) as i32;
            let along = f64::from(step) / f64::from(STEPS);
            let strength = 1.0 - along * along * (3.0 - 2.0 * along);
            self.fill(
                (from, 0),
                (to, self.height as i32),
                [0, 0, 0, (alpha * strength).round() as u8],
            );
        }
    }
}
