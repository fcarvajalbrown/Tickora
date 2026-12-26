use tickora_app::Device;
use tickora_app::canvas::Canvas;
use tickora_mine::{Dream, Language, Mine, Outcome};
use tickora_render::PixelRect;

use crate::game::remaining_cans;
use crate::hud::Hud;
use crate::menu::View;
use crate::play::END_DELAY_TICKS;
use crate::screens::{self, BLACKOUT_TICKS, Info, Summary};
use crate::settings::Settings;

pub struct Seen {
    hud: Hud,
    seed: u64,
    cans: usize,
    began: u64,
    ended: Option<u64>,
}

impl Seen {
    pub fn new(start: &Mine, seed: u64) -> Self {
        Seen {
            hud: Hud::default(),
            seed,
            cans: remaining_cans(start),
            began: 0,
            ended: None,
        }
    }

    pub fn resumed(self, mine: &Mine, tick: u64, began: u64) -> Self {
        let over = mine.story() != Outcome::Playing;
        Seen {
            hud: Hud::of(mine, Language::English),
            began,
            ended: over.then(|| tick.saturating_sub(END_DELAY_TICKS + BLACKOUT_TICKS)),
            ..self
        }
    }

    pub fn follow(&mut self, mine: &Mine, tick: u64, restarted: bool) {
        if mine.story() == Outcome::Playing {
            self.ended = None;
        } else if self.ended.is_none() {
            self.ended = Some(tick);
        }
        if restarted {
            self.began = tick;
            self.hud = Hud::default();
        }
        self.hud.follow(mine, Language::English);
    }

    pub fn overlay(&self, mine: &Mine, tick: u64, (width, height): (u32, u32)) -> Vec<PixelRect> {
        let mut canvas = Canvas::new(width, height);
        let run_ticks = self.ended.unwrap_or(tick).saturating_sub(self.began);
        let since_end = self.ended.map_or(0, |ended| tick.saturating_sub(ended));
        let dark = mine.falls_asleep(tick);
        if dark > 0.0 {
            canvas.veil([0, 0, 0, (dark * 255.0) as u8]);
        }
        if mine.story() == Outcome::Playing {
            self.hud.draw_in(&mut canvas, mine, run_ticks, 0);
        } else if since_end >= END_DELAY_TICKS {
            let info = Info {
                view: View::End(mine.story()),
                selected: 0,
                in_run: true,
                settings: &Settings::default(),
                summary: Summary {
                    seconds: run_ticks / 60,
                    found: self.cans.saturating_sub(remaining_cans(mine)),
                    total: self.cans,
                    seed: self.seed,
                },
                end_age: since_end - END_DELAY_TICKS,
                ending: mine.dream().and_then(Dream::ending),
                device: Device::Keys,
                readout: None,
            };
            screens::draw(&mut canvas, &info);
        }
        canvas.rects
    }
}
