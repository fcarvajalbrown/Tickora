use std::thread;

use tickora_mine::dream::LAST_PICTURE_TICKS;
use tickora_mine::{DREAM_AFTER_TICKS, Outcome};
use tickora_mine_mcp::bots::careful;
use tickora_mine_mcp::bots::dreamer::{Dreamer, MOST_TICKS, Night};

const SEEDS: u64 = 1_000;

fn nights() -> Vec<(u64, Night)> {
    let workers = thread::available_parallelism().map_or(4, |n| n.get() as u64);
    thread::scope(|scope| {
        let each: Vec<_> = (0..workers)
            .map(|worker| {
                scope.spawn(move || {
                    (worker..SEEDS)
                        .step_by(workers as usize)
                        .map(|seed| (seed, Dreamer::new(seed).night()))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        each.into_iter()
            .flat_map(|worker| worker.join().expect("a night ends"))
            .collect()
    })
}

#[test]
fn a_bot_that_must_hear_her_wins_about_half_of_its_nights_and_by_both_ways() {
    let nights = nights();
    let count = |wanted: &dyn Fn(&Night) -> bool| -> usize {
        nights.iter().filter(|(_, night)| wanted(night)).count()
    };
    let won = count(&|night| night.outcome == Outcome::Escaped);
    let dropped = count(&|night| night.outcome == Outcome::Escaped && night.beast_fell);
    let slipped = won - dropped;
    let caught = count(&|night| night.outcome == Outcome::Caught);
    let fallen = count(&|night| night.outcome == Outcome::Fallen);
    let late = count(&|night| night.ticks >= MOST_TICKS);
    let stranded: Vec<u64> = nights
        .iter()
        .filter(|(_, night)| night.stranded)
        .map(|(seed, _)| *seed)
        .collect();
    let bells: usize = nights.iter().map(|(_, night)| night.bells).sum();
    let mut seconds: Vec<u64> = nights
        .iter()
        .filter(|(_, night)| night.outcome == Outcome::Escaped)
        .map(|(_, night)| night.ticks / 60)
        .collect();
    seconds.sort_unstable();
    println!(
        "{won} of {SEEDS} won, {dropped} by dropping her, {slipped} by slipping past, {caught} caught, {fallen} fallen, {late} out of time, {} dead ends, {:.1} bells, wins in {:?} s shortest, median, longest",
        stranded.len(),
        bells as f64 / SEEDS as f64,
        [
            seconds.first(),
            seconds.get(seconds.len() / 2),
            seconds.last()
        ]
        .map(|s| s.copied().unwrap_or(0)),
    );
    assert!(stranded.is_empty(), "dead ends: {stranded:?}");
    assert!((400..=700).contains(&won), "{won} won");
    assert!(dropped * 10 >= won && slipped * 10 >= won);
}

#[test]
fn the_dream_begins_a_while_after_the_win_and_not_before() {
    let mut bot = (0..)
        .map(careful)
        .find(|bot| bot.mine().outcome() == Outcome::Escaped)
        .expect("some seed is winnable");
    let begins = bot.player().ended + DREAM_AFTER_TICKS;
    assert_eq!(bot.mine().story(), Outcome::Playing);
    while bot.tick() < begins - 1 {
        bot.runner.step(&bot.log);
    }
    assert!(bot.mine().dream().is_none());
    bot.runner.step(&bot.log);
    bot.runner.step(&bot.log);
    assert!(bot.mine().dream().is_some());
    assert_eq!(bot.mine().outcome(), Outcome::Escaped);
    assert_eq!(bot.mine().story(), Outcome::Playing);
}

#[test]
fn both_endings_are_reached_from_the_first_step_in_the_mine_to_the_last_picture() {
    let whole = |seed: u64| {
        let mut bot = careful(seed);
        if bot.mine().outcome() != Outcome::Escaped {
            return None;
        }
        while bot.mine().dream().is_none() {
            bot.runner.step(&bot.log);
        }
        let mut dreamer = Dreamer::new(seed);
        (dreamer.runner, dreamer.log) = (bot.runner, bot.log);
        while dreamer.dream().outcome() == Outcome::Playing {
            dreamer.step();
        }
        let ending = dreamer.dream().ending()?;
        for _ in 0..=LAST_PICTURE_TICKS {
            dreamer.runner.step(&dreamer.log);
        }
        let shown = dreamer
            .dream()
            .shows_the_last_picture(dreamer.runner.tick());
        assert!(shown.is_some(), "{seed}");
        Some(ending)
    };
    let mut reached = Vec::new();
    for ending in (0..60).filter_map(whole) {
        if !reached.contains(&ending) {
            reached.push(ending);
        }
        if reached.len() == 2 {
            return;
        }
    }
    panic!("only {reached:?}");
}
