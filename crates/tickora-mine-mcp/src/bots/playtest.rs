use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use tickora_mine::{Mode, Outcome};
use tickora_playtest::{Job, Record};

use super::dreamer::Dreamer;
use super::fair::{
    CHASED, HIDES, MET_ALL_THREE, MET_THE_HIDE, MET_THE_MARE, MET_THE_STOOPER, WARNED,
};
use super::trial::{self, Futures};
use super::{Bot, Kit, Persona, ROSTER, Tool, mode};

const ALL_TOOLS: &str = "all";
const FORBIDDEN: &str = "no-";
const ABSENT: &str = "without-";
const SAMPLE_SEEDS: std::ops::Range<u64> = 9_000_000..9_000_003;
const SAMPLE_THREADS: usize = 6;
const MEASURES: &str = "signs-chases-and-knocks";

pub fn kit_of(variant: &str) -> Result<Kit, String> {
    let mut kit = Kit::default();
    if variant == ALL_TOOLS {
        return Ok(kit);
    }
    for part in variant.split('+') {
        let named = |prefix: &str| {
            Tool::ALL
                .into_iter()
                .find(|tool| part.strip_prefix(prefix) == Some(tool.name()))
        };
        let absent = named(ABSENT);
        let tool = named(FORBIDDEN).or(absent).ok_or_else(|| {
            format!("{part} is not {ALL_TOOLS}, {FORBIDDEN}<tool> or {ABSENT}<tool>")
        })?;
        kit.forbidden.insert(tool);
        match absent {
            None => {}
            Some(Tool::Props) => kit.placed.props = false,
            Some(tool) => {
                return Err(format!(
                    "{} is always in the mine; forbid it instead",
                    tool.name()
                ));
            }
        }
    }
    Ok(kit)
}

fn sent_in(job: &Job) -> (Persona, Bot, Futures) {
    let persona = Persona::named(&job.bot).expect("the bot is on the roster");
    let kit = kit_of(&job.variant).expect("the variant was checked");
    let (trial, futures) = trial::weigh_both(&persona, job.seed, &kit);
    let mut bot = persona.sent_in(job.seed, kit);
    bot.trial = trial;
    (persona, bot, futures)
}

pub fn play(job: &Job) -> Record {
    let (persona, mut bot, futures) = sent_in(job);
    persona.play(&mut bot);
    futures.write_to(&mut bot.tally);
    record(job, bot)
}

pub fn diary(job: &Job) -> (Vec<String>, Record) {
    let (persona, mut bot, _) = sent_in(job);
    bot.diary = Some(Vec::new());
    persona.play(&mut bot);
    (bot.diary.take().unwrap_or_default(), record(job, bot))
}

pub fn trace(job: &Job) -> (Vec<String>, Record) {
    let (persona, mut bot, _) = sent_in(job);
    bot.trace = Some(Vec::new());
    persona.play(&mut bot);
    (bot.trace.take().unwrap_or_default(), record(job, bot))
}

pub fn fingerprint() -> String {
    let mut all = 0xcbf2_9ce4_8422_2325_u64;
    let jobs: Vec<Job> = ROSTER
        .into_iter()
        .flat_map(|persona| {
            SAMPLE_SEEDS.map(move |seed| Job {
                variant: ALL_TOOLS.to_string(),
                bot: persona.name.to_string(),
                seed,
            })
        })
        .collect();
    let next = AtomicUsize::new(0);
    let hashes = Mutex::new(vec![0; jobs.len()]);
    thread::scope(|scope| {
        for _ in 0..SAMPLE_THREADS {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(index) else {
                        return;
                    };
                    let hash = play(job).hash;
                    hashes.lock().expect("no bot panics here")[index] = hash;
                }
            });
        }
    });
    for hash in hashes.into_inner().expect("no bot panics here") {
        all = (all ^ hash).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{all:016x}-{MEASURES}")
}

fn record(job: &Job, mut bot: Bot) -> Record {
    let outcome = bot.mine().outcome();
    let stranded = bot.tally.stranded;
    let result = match outcome {
        Outcome::Playing if stranded => "dead end",
        Outcome::Playing if bot.tick() >= bot.deadline() => "out of time",
        Outcome::Playing => "stopped",
        other => other.name(),
    };
    let left = i64::from(bot.generator().fuel);
    let closest = bot.closest_cm.min(1e6).round() as i64;
    let cause = cause(&bot, outcome);
    let dry = bot.tally.dry_at.is_some();
    bot.tally.add("ran out of all fuel", i64::from(dry));
    let last = bot.tile();
    bot.tally.add("fuel left in ticks", left);
    bot.tally.add("closest approach in cm", closest);
    let won = outcome == Outcome::Escaped;
    let (ticks, hash) = (bot.tick(), bot.runner.state_hash());
    let mut tally = bot.tally;
    let fair = std::mem::take(&mut tally.fair);
    fair.write_to(&mut tally);
    let stooper = tally.has("encounters");
    let comings = tally.counts.get("comings of the hide");
    let hide = comings.is_some_and(|comings| *comings > 0);
    let mare = won && Dreamer::goes_on_to_meet_the_mare(job.seed, bot.runner, bot.log);
    for (name, met) in [
        (MET_THE_STOOPER, stooper),
        (MET_THE_HIDE, hide),
        (MET_THE_MARE, mare),
        (MET_ALL_THREE, stooper && hide && mare),
    ] {
        tally.add(name, i64::from(met));
    }
    Record {
        bot: job.bot.clone(),
        variant: job.variant.clone(),
        seed: job.seed,
        won,
        result: result.to_string(),
        cause,
        place: format!("row {} column {}", last.row, last.column),
        ticks,
        hash,
        counts: tally
            .counts
            .iter()
            .map(|(name, count)| (name.to_string(), *count))
            .collect(),
        spans: [
            (HIDES, fair.hides),
            (WARNED, fair.warned),
            (CHASED, fair.chased),
        ]
        .into_iter()
        .map(|(name, lengths)| (name.to_string(), lengths))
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
