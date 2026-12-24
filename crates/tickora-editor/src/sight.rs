use egui::{Pos2, Rect, pos2};
use tickora_level::ray::along;
use tickora_level::{Lens, Ray};
use tickora_render::math::Vec3;

const HALVINGS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub lens: Lens,
    pub place: Rect,
}

impl Sight {
    pub fn pixel(&self, at: Pos2) -> [f64; 2] {
        let share = (at - self.place.min) / self.place.size();
        [
            f64::from(share.x) * f64::from(self.lens.width),
            f64::from(share.y) * f64::from(self.lens.height),
        ]
    }

    pub fn from_pixel(&self, [x, y]: [f64; 2]) -> Pos2 {
        let across = (x / f64::from(self.lens.width)) as f32;
        let down = (y / f64::from(self.lens.height)) as f32;
        self.place.min + self.place.size() * egui::vec2(across, down)
    }

    pub fn point(&self, at: Vec3) -> Option<Pos2> {
        self.lens.see(at).map(|seen| self.from_pixel(seen.at))
    }

    pub fn ray(&self, at: Pos2) -> Ray {
        self.lens.ray(self.pixel(at))
    }

    pub fn centimetres(&self, at: Vec3, points: f32) -> Option<f64> {
        let depth = self.lens.see(at)?.depth;
        let pixels = f64::from(points / self.place.width()) * f64::from(self.lens.width);
        Some(self.lens.centimetres_per_pixel(depth) * pixels)
    }

    pub fn line(&self, from: Vec3, to: Vec3) -> Option<[Pos2; 2]> {
        match (self.point(from), self.point(to)) {
            (Some(from), Some(to)) => Some([from, to]),
            (Some(near), None) => Some([near, self.last_seen(from, to)]),
            (None, Some(near)) => Some([self.last_seen(to, from), near]),
            (None, None) => None,
        }
    }

    fn last_seen(&self, seen: Vec3, unseen: Vec3) -> Pos2 {
        let step = [0, 1, 2].map(|axis| unseen[axis] - seen[axis]);
        let (mut good, mut bad) = (0.0, 1.0);
        for _ in 0..HALVINGS {
            let middle = f64::midpoint(good, bad);
            if self.lens.see(along(seen, step, middle)).is_some() {
                good = middle;
            } else {
                bad = middle;
            }
        }
        self.point(along(seen, step, good))
            .unwrap_or(pos2(0.0, 0.0))
    }
}
