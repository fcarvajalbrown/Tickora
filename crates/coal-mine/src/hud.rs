use tickora_mine::Outcome;
use tickora_render::PixelRect;

use crate::font;

pub const HINT_TICKS: u64 = 8 * 60;
pub const HINT: [&str; 2] = [
    "WASD MOVE  SHIFT RUN  MOUSE LOOK",
    "F LAMP  E USE  R RESTART  ESC MOUSE",
];
pub const RESTART_LINE: &str = "R  RESTART";
const TEXT: [u8; 4] = [230, 225, 210, 255];
const SHADOW: [u8; 4] = [0, 0, 0, 200];

pub fn end_title(outcome: Outcome) -> Option<&'static str> {
    match outcome {
        Outcome::Playing => None,
        Outcome::Escaped => Some("YOU MADE IT OUT"),
        Outcome::Caught => Some("IT FOUND YOU"),
    }
}

pub fn build(
    width: u32,
    height: u32,
    outcome: Outcome,
    prompt: Option<&str>,
    ticks: u64,
) -> Vec<PixelRect> {
    let mut rects = Vec::new();
    let body = (height / 240).max(1);
    if let Some(title) = end_title(outcome) {
        rects.push(PixelRect {
            x0: 0,
            y0: 0,
            x1: width,
            y1: height,
            color: [0, 0, 0, 170],
        });
        centred(&mut rects, title, width, height * 2 / 5, body * 2);
        centred(&mut rects, RESTART_LINE, width, height * 3 / 5, body);
        return rects;
    }
    if let Some(prompt) = prompt {
        centred(&mut rects, prompt, width, height * 5 / 6, body);
    }
    if ticks < HINT_TICKS {
        for (index, line) in HINT.iter().enumerate() {
            let y = height / 12 + index as u32 * (font::GLYPH_HEIGHT + 4) * body;
            centred(&mut rects, line, width, y, body);
        }
    }
    rects
}

fn centred(rects: &mut Vec<PixelRect>, text: &str, width: u32, y: u32, wanted: u32) {
    let mut scale = wanted;
    while scale > 1 && font::width(text, scale) > width {
        scale -= 1;
    }
    let x = width.saturating_sub(font::width(text, scale)) / 2;
    let offset = (scale / 2).max(1);
    rects.extend(font::layout(text, x + offset, y + offset, scale, SHADOW));
    rects.extend(font::layout(text, x, y, scale, TEXT));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_drawn_without_a_prompt_after_the_hint() {
        assert!(build(1280, 720, Outcome::Playing, None, HINT_TICKS).is_empty());
        assert!(!build(1280, 720, Outcome::Playing, None, 0).is_empty());
        assert!(!build(1280, 720, Outcome::Playing, Some("E  TAKE"), HINT_TICKS).is_empty());
    }

    #[test]
    fn text_stays_inside_small_and_large_windows() {
        for (width, height) in [(320, 240), (1280, 720), (2048, 1152)] {
            for outcome in [Outcome::Playing, Outcome::Escaped, Outcome::Caught] {
                for rect in build(width, height, outcome, Some("E  POUR FUEL"), 0) {
                    assert!(rect.x1 <= width && rect.y1 <= height, "{rect:?}");
                }
            }
        }
    }

    #[test]
    fn end_screens_have_their_titles() {
        assert_eq!(end_title(Outcome::Escaped), Some("YOU MADE IT OUT"));
        assert_eq!(end_title(Outcome::Caught), Some("IT FOUND YOU"));
        assert_eq!(end_title(Outcome::Playing), None);
    }
}
