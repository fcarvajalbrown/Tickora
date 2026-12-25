use tickora_play::Timeline;

use super::Mine;
use super::roof::LAST_WARNING_TICKS;
use crate::component::Player;
use crate::sounds;
use crate::words::Words;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Summons {
    Bell,
    Settle,
    GiveWay,
}

const OPENING_TICKS: u32 = 90;
const OPENING_EVERY_TICKS: u32 = 170;
pub const FIRST_BELL_TICKS: u32 = 5_400;
pub const SETTLE_WARNING_TICKS: u32 = 9_000;
pub const GIVE_WAY_TICKS: u32 = 12_600;
pub const SUMMONS: [(u32, Summons); 16] = [
    (OPENING_TICKS, Summons::Bell),
    (OPENING_TICKS + OPENING_EVERY_TICKS, Summons::Bell),
    (OPENING_TICKS + 2 * OPENING_EVERY_TICKS, Summons::Bell),
    (OPENING_TICKS + 3 * OPENING_EVERY_TICKS, Summons::Bell),
    (OPENING_TICKS + 4 * OPENING_EVERY_TICKS, Summons::Bell),
    (OPENING_TICKS + 5 * OPENING_EVERY_TICKS, Summons::Bell),
    (FIRST_BELL_TICKS, Summons::Bell),
    (FIRST_BELL_TICKS + 72, Summons::Bell),
    (FIRST_BELL_TICKS + 96, Summons::Bell),
    (FIRST_BELL_TICKS + 120, Summons::Bell),
    (SETTLE_WARNING_TICKS, Summons::Settle),
    (SETTLE_WARNING_TICKS + 180, Summons::Bell),
    (SETTLE_WARNING_TICKS + 252, Summons::Bell),
    (SETTLE_WARNING_TICKS + 276, Summons::Bell),
    (SETTLE_WARNING_TICKS + 300, Summons::Bell),
    (GIVE_WAY_TICKS, Summons::GiveWay),
];
const NOTICE_TICKS: u32 = 600;

impl Mine {
    pub fn waited(&self) -> u32 {
        self.get::<Timeline>(self.summons).clock
    }

    pub fn after_waiting(mut self, ticks: u32) -> Self {
        self.edit::<Timeline>(self.summons).clock = ticks;
        self
    }

    pub(super) fn call_down(&mut self) {
        if self.get::<Player>(self.player).descended {
            return;
        }
        let cue = self.edit::<Timeline>(self.summons).step(&SUMMONS);
        let at = self.location(self.summons);
        match cue {
            Some(Summons::Bell) => self.play(sounds::SHIFT_BELL, at),
            Some(Summons::Settle) => {
                self.play(sounds::ENTRANCE_CRACK, at);
                self.creak_around_the_player();
            }
            Some(Summons::GiveWay) => {
                self.crack_entrance(LAST_WARNING_TICKS);
                self.creak_around_the_player();
            }
            None => {}
        }
    }

    fn creak_around_the_player(&mut self) {
        let at = self.location(self.player);
        self.play(sounds::ROOF_GROAN, at);
    }

    pub(super) fn called_down(&self) -> Option<Words> {
        if self.get::<Player>(self.player).descended {
            return None;
        }
        let line: &Timeline = self.get(self.summons);
        let shown = |at: u32| line.since(at).is_some_and(|age| age < NOTICE_TICKS);
        if shown(SETTLE_WARNING_TICKS) || line.since(GIVE_WAY_TICKS).is_some() {
            Some(if self.has_lamp() {
                Words::new(
                    "THE WAY IN WILL NOT HOLD, GO DOWN",
                    "LA ENTRADA NO VA A AGUANTAR, BAJA",
                )
            } else {
                Words::new(
                    "THE WAY IN WILL NOT HOLD, TAKE A LAMP",
                    "LA ENTRADA NO VA A AGUANTAR, TOMA UNA LÁMPARA",
                )
            })
        } else if shown(FIRST_BELL_TICKS) && self.has_lamp() {
            Some(Words::new(
                "THE SHIFT BELL, GO DOWN",
                "LA CAMPANA DEL TURNO, BAJA",
            ))
        } else if shown(FIRST_BELL_TICKS) {
            Some(Words::new(
                "THE SHIFT BELL, TAKE A LAMP",
                "LA CAMPANA DEL TURNO, TOMA UNA LÁMPARA",
            ))
        } else {
            None
        }
    }
}
