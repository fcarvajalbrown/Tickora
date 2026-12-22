use tickora_mine::Outcome;
use tickora_render::PixelRect;

use crate::font;

pub const HINT_TICKS: u64 = 8 * 60;
pub const HINT: [&str; 2] = [
    "WASD MOVE  SHIFT RUN  MOUSE LOOK",
    "F LAMP  R WIND  E USE  ESC PAUSE",
];
pub const END_DELAY_TICKS: u64 = 50;
pub const PAUSED: &str = "PAUSED";
pub const PAUSED_LINE: &str = "CLICK OR ESC  RESUME   R  RESTART   Q  QUIT";
pub const RESTART_LINE: &str = "R  RESTART";
const TEXT: [u8; 4] = [230, 225, 210, 255];
const SHADOW: [u8; 4] = [0, 0, 0, 200];

#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub outcome: Outcome,
    pub prompt: Option<&'a str>,
    pub ticks: u64,
    pub ticks_since_end: u64,
    pub paused: bool,
}

pub fn end_title(outcome: Outcome) -> Option<&'static str> {
    match outcome {
        Outcome::Playing => None,
        Outcome::Escaped => Some("YOU MADE IT OUT"),
        Outcome::Caught => Some("IT FOUND YOU"),
    }
}

pub fn build(width: u32, height: u32, view: View) -> Vec<PixelRect> {
    let mut rects = Vec::new();
    let body = (height / 240).max(1);
    let title = end_title(view.outcome);
    let screen = if view.paused {
        Some((PAUSED, PAUSED_LINE))
    } else {
        title
            .filter(|_| view.ticks_since_end >= END_DELAY_TICKS)
            .map(|title| (title, RESTART_LINE))
    };
    if let Some((title, line)) = screen {
        rects.push(PixelRect {
            x0: 0,
            y0: 0,
            x1: width,
            y1: height,
            color: [0, 0, 0, 170],
        });
        centred(&mut rects, title, width, height * 2 / 5, body * 2);
        centred(&mut rects, line, width, height * 3 / 5, body);
        return rects;
    }
    if title.is_some() {
        return rects;
    }
    if let Some(prompt) = view.prompt {
        centred(&mut rects, prompt, width, height * 5 / 6, body);
    }
    if view.ticks < HINT_TICKS {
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

    const PLAYING: View = View {
        outcome: Outcome::Playing,
        prompt: None,
        ticks: HINT_TICKS,
        ticks_since_end: 0,
        paused: false,
    };

    #[test]
    fn nothing_is_drawn_without_a_prompt_after_the_hint() {
        let quiet = PLAYING;
        let drawn = |view| !build(1280, 720, view).is_empty();
        assert!(!drawn(quiet));
        assert!(drawn(View { ticks: 0, ..quiet }));
        assert!(drawn(View {
            prompt: Some("E  TAKE"),
            ..quiet
        }));
        assert!(drawn(View {
            paused: true,
            ..quiet
        }));
    }

    #[test]
    fn the_end_screen_waits_so_the_catch_is_seen() {
        let caught = View {
            outcome: Outcome::Caught,
            ..PLAYING
        };
        assert!(build(1280, 720, caught).is_empty());
        let later = View {
            ticks_since_end: END_DELAY_TICKS,
            ..caught
        };
        assert!(!build(1280, 720, later).is_empty());
    }

    #[test]
    fn text_stays_inside_small_and_large_windows() {
        for (width, height) in [(320, 240), (1280, 720), (2048, 1152)] {
            for outcome in [Outcome::Playing, Outcome::Escaped, Outcome::Caught] {
                for paused in [false, true] {
                    let view = View {
                        outcome,
                        prompt: Some("E  POUR FUEL"),
                        ticks: 0,
                        ticks_since_end: END_DELAY_TICKS,
                        paused,
                    };
                    for rect in build(width, height, view) {
                        assert!(rect.x1 <= width && rect.y1 <= height, "{rect:?}");
                    }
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
