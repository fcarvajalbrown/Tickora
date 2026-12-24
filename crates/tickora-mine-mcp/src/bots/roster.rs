use std::collections::BTreeSet;

use tickora_mine::power;

use super::senses::Senses;
use super::{Bot, Nerve, Tool, cage, landing};

pub type Policy = fn(u64, &BTreeSet<Tool>) -> Bot;

pub const ROSTER: [(&str, Policy); 6] = [
    ("straight", play_straight),
    ("careless", play_careless),
    ("careful", play_careful),
    ("human", play_human),
    ("hurried", play_hurried),
    ("dawdler", play_dawdler),
];

pub fn named(name: &str) -> Option<Policy> {
    ROSTER
        .into_iter()
        .find(|(bot, _)| *bot == name)
        .map(|(_, policy)| policy)
}

fn sent(seed: u64, forbidden: &BTreeSet<Tool>, nerve: Nerve) -> Bot {
    let mut bot = Bot::new(seed);
    bot.nerve = nerve;
    bot.forbidden = forbidden.clone();
    bot
}

fn sent_blind(seed: u64, forbidden: &BTreeSet<Tool>, nerve: Nerve) -> Bot {
    let mut bot = sent(seed, forbidden, nerve);
    bot.senses = Some(Senses::new(seed, bot.runner.sim()));
    bot
}

fn play_straight(seed: u64, forbidden: &BTreeSet<Tool>) -> Bot {
    let mut bot = sent(seed, forbidden, Nerve::Careless);
    bot.set_run(true);
    bot.follow(landing(&bot));
    bot.use_it();
    bot.wait(u64::from(power::HOIST_TUNING.travel_ticks) * 2);
    bot.step_to(cage(&bot));
    bot
}

fn play_careless(seed: u64, forbidden: &BTreeSet<Tool>) -> Bot {
    let mut bot = sent(seed, forbidden, Nerve::Careless);
    bot.set_run(true);
    bot.escape();
    bot
}

fn play_careful(seed: u64, forbidden: &BTreeSet<Tool>) -> Bot {
    let mut bot = sent(seed, forbidden, Nerve::Careful);
    bot.escape();
    bot
}

fn play_human(seed: u64, forbidden: &BTreeSet<Tool>) -> Bot {
    let mut bot = sent_blind(seed, forbidden, Nerve::Careful);
    bot.escape();
    bot
}

fn play_hurried(seed: u64, forbidden: &BTreeSet<Tool>) -> Bot {
    let mut bot = sent_blind(seed, forbidden, Nerve::Hurried);
    bot.escape();
    bot
}

fn play_dawdler(seed: u64, forbidden: &BTreeSet<Tool>) -> Bot {
    let mut bot = sent(seed, forbidden, Nerve::Careful);
    bot.waste_the_fuel();
    bot.escape();
    bot
}

pub fn straight(seed: u64) -> Bot {
    play_straight(seed, &BTreeSet::new())
}

pub fn careless(seed: u64) -> Bot {
    play_careless(seed, &BTreeSet::new())
}

pub fn careful(seed: u64) -> Bot {
    play_careful(seed, &BTreeSet::new())
}

pub fn human(seed: u64) -> Bot {
    play_human(seed, &BTreeSet::new())
}

pub fn hurried(seed: u64) -> Bot {
    play_hurried(seed, &BTreeSet::new())
}
