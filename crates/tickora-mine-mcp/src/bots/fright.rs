use std::fmt::Write as _;

use tickora_mine::{Mine, Mode, Monster, Outcome, Tile, hide, passing};
use tickora_playtest::Record;
use tickora_playtest::report::Group;

use super::tally::Tally;

const TOOK_A_CAN: &str = "took a can";
const STARTLED: &str = "startled by the hide";
const WAITED: &str = "ticks from the can to the fright";
const HEARD: &str = "heard the mare";
const GLIMPSED: &str = "glimpsed the mare";
const FOLLOWED: &str = "ticks from the fright to the glimpse";
const FRIGHT_PLACE: &str = "row and column of the fright";
const GLIMPSE_PLACE: &str = "row and column of the glimpse";
const HUNTED: &str = "hunts that began within 30 s of the fright";
const CAUGHT: &str = "caught within 30 s of the fright";
const CAUGHT_AT_ONCE: &str = "caught within 2 s of the fright";
const AT_ONCE_TICKS: u64 = 120;

#[derive(Default)]
pub(super) struct Fright {
    dropped_at: Option<u64>,
    hunted: bool,
    over: bool,
}

impl Fright {
    pub fn note(&mut self, tick: u64, mine: &Mine, tally: &mut Tally) {
        let hide = mine.hide();
        let hunts = mine.get::<Monster>(mine.monster()).mode == Mode::Hunt;
        if hide.since_can > 0 {
            tally.mark(TOOK_A_CAN);
        }
        if hide.stage == hide::Stage::Dropping && self.dropped_at.is_none() {
            self.dropped_at = Some(tick);
            tally.add(FRIGHT_PLACE, place(hide.tile));
            tally.add(WAITED, i64::from(hide.since_can));
        }
        if hide.startled {
            tally.mark(STARTLED);
        }
        let passing = mine.passing().stage;
        if !matches!(passing, passing::Stage::Waiting) {
            tally.mark(HEARD);
        }
        if matches!(passing, passing::Stage::Crossing) && !tally.has(GLIMPSED) {
            let to = mine.passing_location();
            tally.add(GLIMPSE_PLACE, place(mine.grid().tile_at(to.x, to.y)));
            tally.add(FOLLOWED, self.dropped_at.map_or(0, |at| (tick - at) as i64));
            tally.mark(GLIMPSED);
        }
        let since = self.dropped_at.map(|at| tick - at);
        if since.is_some_and(|since| since < u64::from(hide::CALM_TICKS)) {
            tally.add(HUNTED, i64::from(hunts && !self.hunted));
            if mine.outcome() == Outcome::Caught && !self.over {
                self.over = true;
                tally.mark(CAUGHT);
                if since.is_some_and(|since| since < AT_ONCE_TICKS) {
                    tally.mark(CAUGHT_AT_ONCE);
                }
            }
        }
        self.hunted = hunts;
    }
}

fn place(tile: Tile) -> i64 {
    i64::from(tile.row * 100 + tile.column)
}

pub(super) fn table(groups: &Group<'_>) -> String {
    let mut out = String::from(
        "\n| Bot | Tools | Games | Took a can | Startled | Seconds from the can, median | 9 in 10 under | Heard the Mare | Glimpsed her | Hunts within 30 s | Caught within 30 s | Caught within 2 s |\n",
    );
    out += "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n";
    for ((bot, variant), runs) in groups {
        let total = |name: &str| runs.iter().map(|run| run.count(name)).sum::<i64>();
        let mut waited: Vec<i64> = runs
            .iter()
            .filter(|run| run.count(STARTLED) > 0)
            .map(|run: &&Record| run.count(WAITED) / 60)
            .collect();
        waited.sort_unstable();
        let at = |percent: usize| {
            waited
                .get((waited.len() * percent / 100).min(waited.len().saturating_sub(1)))
                .map_or(String::new(), |seconds| seconds.to_string())
        };
        let _ = writeln!(
            out,
            "| {bot} | {variant} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            runs.len(),
            total(TOOK_A_CAN),
            total(STARTLED),
            at(50),
            at(90),
            total(HEARD),
            total(GLIMPSED),
            total(HUNTED),
            total(CAUGHT),
            total(CAUGHT_AT_ONCE),
        );
    }
    out
}
