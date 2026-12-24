use std::collections::BTreeSet;

use tickora_mine::{Mode, Outcome};
use tickora_playtest::{Job, Record};

use super::{Bot, LIMIT, Persona, ROSTER, Tool, mode};

const ALL_TOOLS: &str = "all";
const WITHOUT: &str = "no-";
const SAMPLE_SEEDS: std::ops::Range<u64> = 9_000_000..9_000_003;

pub fn tools_of(variant: &str) -> Result<BTreeSet<Tool>, String> {
    if variant == ALL_TOOLS {
        return Ok(BTreeSet::new());
    }
    variant
        .split('+')
        .map(|part| {
            Tool::ALL
                .into_iter()
                .find(|tool| part.strip_prefix(WITHOUT) == Some(tool.name()))
                .ok_or_else(|| format!("{part} is not {ALL_TOOLS} or {WITHOUT}<tool>"))
        })
        .collect()
}

fn sent_in(job: &Job) -> (Persona, Bot) {
    let persona = Persona::named(&job.bot).expect("the bot is on the roster");
    let forbidden = tools_of(&job.variant).expect("the variant was checked");
    let bot = persona.sent_in(job.seed, forbidden);
    (persona, bot)
}

pub fn play(job: &Job) -> Record {
    let (persona, mut bot) = sent_in(job);
    persona.play(&mut bot);
    record(job, bot)
}

pub fn diary(job: &Job) -> (Vec<String>, Record) {
    let (persona, mut bot) = sent_in(job);
    bot.diary = Some(Vec::new());
    persona.play(&mut bot);
    (bot.diary.take().unwrap_or_default(), record(job, bot))
}

pub fn fingerprint() -> String {
    let mut all = 0xcbf2_9ce4_8422_2325_u64;
    for persona in ROSTER {
        for seed in SAMPLE_SEEDS {
            let run = play(&Job {
                variant: ALL_TOOLS.to_string(),
                bot: persona.name.to_string(),
                seed,
            });
            all = (all ^ run.hash).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("{all:016x}")
}

fn record(job: &Job, mut bot: Bot) -> Record {
    let outcome = bot.mine().outcome();
    let stranded = bot.tally.stranded_at.is_some();
    let result = match outcome {
        Outcome::Playing if stranded => "dead end",
        Outcome::Playing if bot.tick() >= LIMIT => "out of time",
        Outcome::Playing => "stopped",
        other => other.name(),
    };
    let left = i64::from(bot.generator().fuel);
    let closest = bot.closest_cm.min(1e6).round() as i64;
    let cause = cause(&bot, outcome);
    bot.tally.add("stranded without fuel", i64::from(stranded));
    let last = bot.tile();
    bot.tally.add("last row", i64::from(last.row));
    bot.tally.add("last column", i64::from(last.column));
    bot.tally.add("fuel left in ticks", left);
    bot.tally.add("closest approach in cm", closest);
    Record {
        bot: job.bot.clone(),
        variant: job.variant.clone(),
        seed: job.seed,
        won: outcome == Outcome::Escaped,
        result: result.to_string(),
        cause,
        ticks: bot.tick(),
        hash: bot.runner.state_hash(),
        counts: bot
            .tally
            .counts
            .iter()
            .map(|(name, count)| (name.to_string(), *count))
            .collect(),
    }
}

fn cause(bot: &Bot, outcome: Outcome) -> String {
    if outcome != Outcome::Caught {
        return String::new();
    }
    let power = if bot.mine().lamps_powered() {
        "lamps on"
    } else {
        "lamps off"
    };
    let how = match (mode(bot), bot.tally.hunt_from, bot.tally.lure) {
        (Mode::Hunt, Some(lure), _) => format!("drawn by {lure}, then seen"),
        (Mode::Hunt, None, _) => "seen".to_string(),
        (_, _, Some(lure)) => format!("drawn by {lure}, never seen"),
        _ => "walked into it".to_string(),
    };
    format!("{how}, {power}")
}
