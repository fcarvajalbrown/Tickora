use std::fmt::Write;

use tickora_audio::component::PlaySound;
use tickora_mine::{Command, Mine, Outcome, sounds};

use super::Bot;
use super::fair::reaches_him;

const SAME_KNOCKING_TICKS: u64 = 45;
const STILL_AFTER_THE_FIRST_KNOCK: u64 = 158;
const STIRS_AFTER_THE_FIRST_KNOCK: u64 = 62;
const STIRS_FOR: u64 = 88;
const WARY_TICKS: u64 = 1_200;
const HALF_CM_WALKED: u32 = 8;
const HALF_CM_RUN: u32 = 15;
const HALF_CM_CREPT: u32 = 4;
pub(super) const TRACE_EVERY_TICKS: u64 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    Freezes,
    Fidgets,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Hush {
    manner: Manner,
    knocking_from: Option<u64>,
    knockings: u32,
    still_until: u64,
    stirs_at: Option<u64>,
    wary_until: u64,
    creeping: bool,
    owed: u32,
}

impl Hush {
    pub(super) fn new(manner: Manner) -> Hush {
        Hush {
            manner,
            knocking_from: None,
            knockings: 0,
            still_until: 0,
            stirs_at: None,
            wary_until: 0,
            creeping: false,
            owed: 0,
        }
    }

    fn hears_a_knock(&mut self, tick: u64) {
        self.wary_until = tick + WARY_TICKS;
        if self
            .knocking_from
            .is_some_and(|from| tick - from <= SAME_KNOCKING_TICKS)
        {
            return;
        }
        self.knocking_from = Some(tick);
        self.knockings += 1;
        if self.manner == Manner::Fidgets && self.knockings.is_multiple_of(2) {
            self.stirs_at = Some(tick + STIRS_AFTER_THE_FIRST_KNOCK);
        } else {
            self.still_until = tick + STILL_AFTER_THE_FIRST_KNOCK;
        }
    }
}

pub(super) fn knocked_in_his_ears(mine: &Mine) -> bool {
    let bank = sounds::sound_bank();
    let knock = bank.id(sounds::MONSTER_KNOCK).expect("a mine sound");
    mine.world()
        .query::<PlaySound>()
        .into_iter()
        .any(|(_, play)| {
            play.sound == knock && reaches_him(mine, play.sound, play.gain, play.location)
        })
}

impl Bot {
    pub(super) fn listen_for_knocks(&mut self, tick: u64) {
        let knocked = knocked_in_his_ears(self.runner.sim());
        if let (Some(hush), true) = (&mut self.hush, knocked) {
            hush.hears_a_knock(tick);
        }
    }

    pub(super) fn keep_the_hush(&mut self) {
        let Some(hush) = self.hush else {
            return;
        };
        let tick = self.tick();
        let wary = tick < hush.wary_until;
        if wary != hush.creeping {
            self.log.push(tick, Command::Creep(wary));
            self.hush.as_mut().expect("it was there").creeping = wary;
        }
        if tick < hush.still_until {
            self.log.push(
                tick,
                Command::Move {
                    forward: 0,
                    right: 0,
                },
            );
            while self.playing() && self.hush.is_some_and(|hush| self.tick() < hush.still_until) {
                self.one_tick();
            }
            self.go_on_as_before();
        }
        if hush.stirs_at.is_some_and(|at| tick >= at) {
            self.hush.as_mut().expect("it was there").stirs_at = None;
            self.stir();
        }
    }

    fn go_on_as_before(&mut self) {
        let (forward, right) = self.moves;
        let creeping = self.hush.is_some_and(|hush| hush.creeping);
        self.log.push(self.tick(), Command::Move { forward, right });
        self.log.push(self.tick(), Command::Creep(creeping));
    }

    fn stir(&mut self) {
        let here = self.tile();
        let open = here
            .neighbours()
            .into_iter()
            .find(|tile| !self.grid().blocks_walking(*tile));
        let Some(next) = open else {
            return;
        };
        let yaw = match (next.row - here.row, next.column - here.column) {
            (-1, 0) => 0,
            (0, 1) => 9_000,
            (1, 0) => 18_000,
            _ => 27_000,
        };
        let facing = self.player();
        let tick = self.tick();
        self.log.push(
            tick,
            Command::Look {
                yaw: yaw - facing.yaw,
                pitch: -facing.pitch,
            },
        );
        self.log.push(tick, Command::Creep(true));
        self.log.push(
            tick,
            Command::Move {
                forward: 1,
                right: 0,
            },
        );
        for _ in 0..STIRS_FOR {
            if !self.playing() {
                break;
            }
            self.one_tick();
        }
        self.go_on_as_before();
    }

    pub(super) fn ticks_for_one(&mut self) -> u64 {
        let moving = self.moves != (0, 0);
        let fast = self.run;
        match &mut self.hush {
            Some(hush) if hush.creeping && moving => {
                hush.owed += if fast { HALF_CM_RUN } else { HALF_CM_WALKED };
                let ticks = hush.owed / HALF_CM_CREPT;
                hush.owed %= HALF_CM_CREPT;
                u64::from(ticks)
            }
            _ => 1,
        }
    }

    pub(super) fn trace_the_tick(&mut self, tick: u64) {
        if self.trace.is_none() {
            return;
        }
        let mine = self.runner.sim();
        let knocked = mine
            .world()
            .query::<PlaySound>()
            .into_iter()
            .any(|(_, play)| sounds::sound_bank().name(play.sound) == Some(sounds::MONSTER_KNOCK));
        let ended = mine.outcome() != Outcome::Playing;
        if !tick.is_multiple_of(TRACE_EVERY_TICKS) && !knocked && !ended {
            return;
        }
        let (he, it) = (mine.location(mine.player()), mine.location(mine.monster()));
        let grid = mine.grid();
        let (he_tile, it_tile) = (grid.tile_at(he.x, he.y), grid.tile_at(it.x, it.y));
        let mut line = format!(
            "{{\"tick\":{tick},\"he\":[{:.0},{:.0}],\"it\":[{:.0},{:.0}],\"he_tile\":[{},{}],\"it_tile\":[{},{}],\"knocked\":{knocked},\"creeps\":{},\"lit\":{},\"outcome\":\"{}\"",
            he.x.to_f64(),
            he.y.to_f64(),
            it.x.to_f64(),
            it.y.to_f64(),
            he_tile.row,
            he_tile.column,
            it_tile.row,
            it_tile.column,
            mine.creeps(),
            mine.player_lit(),
            mine.outcome().name(),
        );
        if let Some(knocking) = mine.knocking() {
            let seeker = &knocking.seeker;
            let _ = write!(
                line,
                ",\"act\":\"{}\",\"sure\":{},\"target\":[{},{}],\"search_left\":{},\"belief\":[",
                seeker.act.name(),
                seeker.sure,
                seeker.target.row,
                seeker.target.column,
                seeker.search_left,
            );
            let held: Vec<String> = seeker
                .belief
                .held()
                .map(|(tile, number)| format!("[{},{},{number}]", tile.row, tile.column))
                .collect();
            line += &held.join(",");
            line += "]";
        }
        line += "}";
        self.trace.get_or_insert_default().push(line);
    }
}
