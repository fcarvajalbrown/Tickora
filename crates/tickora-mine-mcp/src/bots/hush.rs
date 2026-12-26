use std::fmt::Write;

use tickora_audio::component::PlaySound;
use tickora_mine::{Command, Lamp, Mine, Outcome, Tile, sounds};

use super::Bot;
use super::fair::reaches_him;

const SAME_KNOCKING_TICKS: u64 = 45;
const STILL_AFTER_THE_FIRST_KNOCK: u64 = 158;
const STIRS_AFTER_THE_FIRST_KNOCK: u64 = 62;
const STIRS_FOR: u64 = 88;
const WARY_TICKS: u64 = 1_200;
const TUCKS_WITHIN_TILES: usize = 3;
const AT_THE_WALL_BY: u64 = 56;
const FLEES_FOR_TICKS: u64 = 480;
const QUIET_ENOUGH_TICKS: u64 = 600;
const TUCKED_AT_MOST_TICKS: u64 = 2_700;
const OUT_FOR_AT_LEAST_TICKS: u64 = 900;
const HALF_CM_WALKED: u32 = 8;
const HALF_CM_RUN: u32 = 15;
const HALF_CM_CREPT: u32 = 4;
pub(super) const TRACE_EVERY_TICKS: u64 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    Freezes,
    Fidgets,
    Shuts,
    Douses,
    Tucks,
    Presses,
}

impl Manner {
    fn darkens_with(self) -> Option<Command> {
        match self {
            Manner::Shuts | Manner::Tucks | Manner::Presses => Some(Command::Shutter),
            Manner::Douses => Some(Command::Lamp),
            Manner::Freezes | Manner::Fidgets => None,
        }
    }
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
    darkened: bool,
    tucked: bool,
    tucks_from: u64,
    flees_until: u64,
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
            darkened: false,
            tucked: false,
            tucks_from: 0,
            flees_until: 0,
            owed: 0,
        }
    }

    fn hears_its_breath(&mut self, tick: u64) {
        if !matches!(self.manner, Manner::Tucks | Manner::Presses) {
            return;
        }
        self.flees_until = tick + FLEES_FOR_TICKS;
        self.wary_until = tick;
        self.still_until = tick;
        self.stirs_at = None;
    }

    fn hears_a_knock(&mut self, tick: u64) {
        self.flees_until = tick;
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
    in_his_ears(mine, sounds::MONSTER_KNOCK)
}

fn in_his_ears(mine: &Mine, sound: &str) -> bool {
    let bank = sounds::sound_bank();
    let wanted = bank.id(sound).expect("a mine sound");
    mine.world()
        .query::<PlaySound>()
        .into_iter()
        .any(|(_, play)| {
            play.sound == wanted && reaches_him(mine, play.sound, play.gain, play.location)
        })
}

impl Bot {
    pub(super) fn listen_for_knocks(&mut self, tick: u64) {
        let knocked = knocked_in_his_ears(self.runner.sim());
        let breathed = in_his_ears(self.runner.sim(), sounds::MONSTER_REAR);
        if let (Some(hush), true) = (&mut self.hush, breathed) {
            hush.hears_its_breath(tick);
        }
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
            self.darken(true);
            let turned = self.press_to_the_wall();
            while self.playing() && self.hush.is_some_and(|hush| self.tick() < hush.still_until) {
                self.one_tick();
            }
            if turned != 0 {
                self.log.push(
                    self.tick(),
                    Command::Look {
                        yaw: -turned,
                        pitch: 0,
                    },
                );
            }
            if self.tucks_now() {
                self.tuck();
            }
            self.darken(false);
            self.go_on_as_before();
        }
        if hush.stirs_at.is_some_and(|at| tick >= at) {
            self.hush.as_mut().expect("it was there").stirs_at = None;
            self.stir();
        }
    }

    pub(super) fn keeps_the_lamp_shut(&self) -> bool {
        self.hush
            .is_some_and(|hush| matches!(hush.manner, Manner::Tucks | Manner::Presses))
    }

    fn press_to_the_wall(&mut self) -> i32 {
        let Some(hush) = self.hush.filter(|_| self.keeps_the_lamp_shut()) else {
            return 0;
        };
        let (here, at) = (self.tile(), self.mine().location(self.mine().player()));
        let centre = self.grid().centre(here);
        let off_the_middle = (at.x - centre.x).to_f64().hypot((at.y - centre.y).to_f64());
        let wall = here
            .neighbours()
            .into_iter()
            .find(|tile| self.grid().blocks_walking(*tile));
        let until = hush.knocking_from.unwrap_or(0) + AT_THE_WALL_BY;
        let (Some(wall), true) = (wall, off_the_middle < 60.0 && self.tick() < until) else {
            return 0;
        };
        let yaw = match (wall.row - here.row, wall.column - here.column) {
            (-1, 0) => 0,
            (0, 1) => 9_000,
            (1, 0) => 18_000,
            _ => 27_000,
        };
        let turned = (yaw - self.player().yaw + 54_000) % 36_000 - 18_000;
        let tick = self.tick();
        self.log.push(
            tick,
            Command::Look {
                yaw: turned,
                pitch: 0,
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
        while self.playing() && self.tick() < until {
            self.one_tick();
        }
        self.log.push(
            self.tick(),
            Command::Move {
                forward: 0,
                right: 0,
            },
        );
        turned
    }

    fn tucks_now(&self) -> bool {
        self.hush.is_some_and(|hush| {
            hush.manner == Manner::Tucks && !hush.tucked && self.tick() >= hush.tucks_from
        }) && self.playing()
    }

    fn niche(&self) -> Option<Vec<Tile>> {
        let (grid, here) = (self.grid(), self.tile());
        let cage = super::cage(self);
        if grid.is_dead_end(here) && here != cage {
            return Some(Vec::new());
        }
        grid.tiles()
            .filter(|tile| grid.is_dead_end(*tile) && *tile != cage)
            .filter_map(|tile| grid.path(here, tile))
            .filter(|way| way.len() <= TUCKS_WITHIN_TILES)
            .min_by_key(Vec::len)
    }

    fn tuck(&mut self) {
        let Some(way) = self.niche() else {
            return;
        };
        let (from, moves, ran) = (self.tile(), self.moves, self.run);
        let began = self.tick();
        self.hush.as_mut().expect("it was there").tucked = true;
        if ran {
            self.set_run(false);
        }
        self.log.push(began, Command::Creep(true));
        for next in way {
            if !self.playing() {
                break;
            }
            self.step_to(next);
        }
        self.halt();
        let heard = |bot: &Bot| bot.hush.and_then(|hush| hush.knocking_from).unwrap_or(0);
        let flees = |bot: &Bot| bot.hush.is_some_and(|hush| bot.tick() < hush.flees_until);
        while self.playing()
            && !flees(self)
            && self.tick() < heard(self) + QUIET_ENOUGH_TICKS
            && self.tick() < began + TUCKED_AT_MOST_TICKS
        {
            self.wait(1);
        }
        if self.playing() && self.tile() != from {
            self.follow(from);
        }
        if ran {
            self.set_run(true);
        }
        self.moves = moves;
        let hush = self.hush.as_mut().expect("it was there");
        hush.tucked = false;
        hush.tucks_from = self.runner.tick() + OUT_FOR_AT_LEAST_TICKS;
    }

    fn darken(&mut self, dark: bool) {
        let Some(hush) = self.hush else {
            return;
        };
        let Some(command) = hush.manner.darkens_with() else {
            return;
        };
        let lamp: &Lamp = self.mine().get(self.mine().player());
        let gives_him_away = match hush.manner {
            Manner::Shuts | Manner::Tucks | Manner::Presses => lamp.shines() && !lamp.shut,
            _ => lamp.on,
        };
        if !dark && hush.tucked {
            return;
        }
        let turns = if dark {
            gives_him_away
        } else {
            hush.darkened && !gives_him_away
        };
        if turns {
            self.log.push(self.tick(), command);
        }
        self.hush.as_mut().expect("it was there").darkened =
            dark && (hush.darkened || gives_him_away);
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
