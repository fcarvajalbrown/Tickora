use std::time::{Duration, Instant};
use std::vec::IntoIter;

use tickora_render::MeshInstance;

use crate::canvas::Canvas;
use crate::font;
use crate::game::Picture;
use crate::paint::{Metrics, TEXT, centred};
use crate::screens::Look;

const PARTS: usize = 12;
const THERE_AND_BACK: f64 = 2.0;
const WANDERING: i32 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waiting {
    pub since: Duration,
    pub loaded: Option<f64>,
}

impl Waiting {
    pub fn begun(at: Instant, loaded: Option<f64>) -> Waiting {
        Waiting {
            since: at.elapsed(),
            loaded,
        }
    }

    pub fn lit(&self, length: i32) -> (i32, i32) {
        if let Some(loaded) = self.loaded {
            return (0, (f64::from(length) * loaded.clamp(0.0, 1.0)) as i32);
        }
        let piece = length / WANDERING;
        let along = (self.since.as_secs_f64() / THERE_AND_BACK).fract() * 2.0;
        let along = if along > 1.0 { 2.0 - along } else { along };
        let from = (f64::from(length - piece) * along) as i32;
        (from, from + piece)
    }

    pub fn line(&self, canvas: &mut Canvas, (x, y): (i32, i32), (length, thick): (i32, i32)) {
        let look = Look::PLAIN;
        canvas.fill((x, y), (x + length, y + thick), look.rule);
        let (from, to) = self.lit(length);
        canvas.fill((x + from, y), (x + to, y + thick), look.chosen);
    }
}

pub fn title(canvas: &mut Canvas, title: &str, waiting: &Waiting) {
    let metrics = Metrics::new(canvas.width, canvas.height);
    let room = (canvas.width as i32 - 2 * metrics.margin) as u32;
    let face = font::fitted(metrics.heading, title, 0, room);
    let y = canvas.height as i32 * 45 / 100;
    centred(canvas, face, title, y, 0, TEXT);
    let length = face.width(title, 0) as i32;
    let x = (canvas.width as i32 - length) / 2;
    let under = y + face.cap as i32 + face.size as i32 / 2;
    let thick = (metrics.height / 540).max(1) as i32;
    waiting.line(canvas, (x, under), (length, thick));
}

pub struct Parts {
    picture: Picture,
    rest: IntoIter<MeshInstance>,
    whole: usize,
    is_begun: bool,
}

impl Parts {
    pub fn of(mut picture: Picture) -> Parts {
        let all = std::mem::take(&mut picture.scene.instances);
        Parts {
            whole: all.len(),
            rest: all.into_iter(),
            picture,
            is_begun: false,
        }
    }

    pub fn with_more(&mut self) -> Option<&Picture> {
        if self.is_begun && self.rest.as_slice().is_empty() {
            return None;
        }
        self.is_begun = true;
        let more = self.rest.by_ref().take(self.whole.div_ceil(PARTS));
        self.picture.scene.instances.extend(more);
        Some(&self.picture)
    }

    pub fn loaded(&self) -> f64 {
        self.picture.scene.instances.len() as f64 / self.whole.max(1) as f64
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tickora_render::{Mesh, PerspectiveCamera, Rotator, Scene3};

    use super::*;

    fn picture(pieces: usize) -> Picture {
        let ahead = Rotator::new(0.0, 0.0, 0.0);
        let camera = PerspectiveCamera::new([0.0; 3], ahead, 80.0).unwrap();
        let mesh = Arc::new(Mesh {
            name: "block".to_string(),
            primitives: Vec::new(),
        });
        let mut scene = Scene3::new(camera);
        scene.instances = (0..pieces)
            .map(|piece| MeshInstance::new(mesh.clone(), [piece as f64, 0.0, 0.0]))
            .collect();
        Picture::new(scene, Vec::new())
    }

    #[test]
    fn the_parts_grow_in_order_to_the_whole_picture() {
        for pieces in [0, 1, 5, 12, 100] {
            let whole = picture(pieces);
            let mut parts = Parts::of(whole.clone());
            assert_eq!(parts.loaded(), 0.0);
            let mut steps = 0;
            let mut last = Vec::new();
            while let Some(part) = parts.with_more() {
                let found = &part.scene.instances;
                assert!(found.len() > last.len() || pieces == 0);
                last = found.iter().map(|one| one.location).collect();
                steps += 1;
            }
            let wanted = whole.scene.instances.iter().map(|one| one.location);
            assert_eq!(last, wanted.collect::<Vec<_>>());
            assert!((1..=PARTS).contains(&steps), "{pieces}: {steps}");
        }
    }

    #[test]
    fn the_line_moves_while_files_are_read_and_fills_while_they_go_to_the_card() {
        let at = |seconds: f64, loaded| Waiting {
            since: Duration::from_secs_f64(seconds),
            loaded,
        };
        let turn = THERE_AND_BACK;
        assert_eq!(at(0.0, None).lit(600), (0, 100));
        assert_eq!(at(turn / 2.0, None).lit(600), (500, 600));
        assert_eq!(at(turn * 0.75, None).lit(600).0, 250);
        assert_eq!(at(9.0, Some(0.5)).lit(600), (0, 300));
        assert_eq!(at(9.0, Some(1.0)).lit(600), (0, 600));
    }

    #[test]
    fn the_title_and_its_line_fit_every_window() {
        for (width, height) in [(320, 240), (720, 1280), (1280, 720), (3840, 2160)] {
            for loaded in [None, Some(0.0), Some(1.0)] {
                let mut canvas = Canvas::new(width, height);
                let waiting = Waiting {
                    since: Duration::from_secs(1),
                    loaded,
                };
                title(&mut canvas, "The Drowned Chapel of Saint Agnes", &waiting);
                assert_eq!(canvas.spilled, 0, "{width}x{height}");
                assert!(!canvas.rects.is_empty());
            }
        }
    }
}
