use alacritty_terminal::term::color::Colors as Changed;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use egui::Color32;

pub use crate::look::TerminalColors as Palette;

const NAMED: usize = 16;
const CUBE_END: usize = 232;
const RAMP_END: usize = 256;
const DIM_KEEPS: f32 = 0.66;

impl Default for Palette {
    fn default() -> Palette {
        crate::look::Look::default().terminal
    }
}

impl Palette {
    pub fn named(&self) -> [Color32; NAMED] {
        [
            self.black,
            self.red,
            self.green,
            self.yellow,
            self.blue,
            self.magenta,
            self.cyan,
            self.white,
            self.bright_black,
            self.bright_red,
            self.bright_green,
            self.bright_yellow,
            self.bright_blue,
            self.bright_magenta,
            self.bright_cyan,
            self.bright_white,
        ]
    }

    pub fn at(&self, index: usize) -> Color32 {
        const FOREGROUND: usize = NamedColor::Foreground as usize;
        const BACKGROUND: usize = NamedColor::Background as usize;
        const CURSOR: usize = NamedColor::Cursor as usize;
        const DIM_BLACK: usize = NamedColor::DimBlack as usize;
        const DIM_WHITE: usize = NamedColor::DimWhite as usize;
        const DIM_FOREGROUND: usize = NamedColor::DimForeground as usize;
        match index {
            0..NAMED => self.named()[index],
            NAMED..CUBE_END => {
                let cube = index - NAMED;
                let part = |place: usize| match cube / place % 6 {
                    0 => 0,
                    step => (step * 40 + 55) as u8,
                };
                Color32::from_rgb(part(36), part(6), part(1))
            }
            CUBE_END..RAMP_END => Color32::from_gray(((index - CUBE_END) * 10 + 8) as u8),
            BACKGROUND => self.background,
            CURSOR => self.cursor,
            DIM_BLACK..=DIM_WHITE => self.dimmed(self.named()[index - DIM_BLACK]),
            DIM_FOREGROUND => self.dimmed(self.text),
            FOREGROUND.. => self.text,
        }
    }

    pub fn of(&self, color: Color, changed: &Changed) -> Color32 {
        let index = match color {
            Color::Spec(rgb) => return shown(rgb),
            Color::Named(name) => name as usize,
            Color::Indexed(index) => usize::from(index),
        };
        changed[index].map_or_else(|| self.at(index), shown)
    }

    pub fn dimmed(&self, color: Color32) -> Color32 {
        self.background.lerp_to_gamma(color, DIM_KEEPS)
    }

    pub fn asked(&self, index: usize) -> Rgb {
        let [r, g, b, _] = self.at(index).to_array();
        Rgb { r, g, b }
    }
}

fn shown(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_256_colours_are_those_of_xterm() {
        let palette = Palette::default();
        for (index, rgb) in [
            (16, [0, 0, 0]),
            (21, [0, 0, 255]),
            (110, [135, 175, 215]),
            (196, [255, 0, 0]),
            (231, [255, 255, 255]),
            (232, [8, 8, 8]),
            (255, [238, 238, 238]),
        ] {
            let [r, g, b] = rgb;
            assert_eq!(palette.at(index), Color32::from_rgb(r, g, b), "{index}");
        }
        assert_eq!(palette.at(256), palette.text);
        assert_eq!(palette.at(257), palette.background);
        assert_eq!(palette.at(258), palette.cursor);
        assert_eq!(palette.at(260), palette.dimmed(palette.red));
        assert_eq!(palette.at(267), palette.text);
    }
}
