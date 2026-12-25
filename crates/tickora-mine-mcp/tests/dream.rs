use std::thread;

use tickora_mine::{DREAM_AFTER_TICKS, Outcome};
use tickora_mine_mcp::bots::careful;
use tickora_mine_mcp::bots::dreamer::{Dreamer, Night, Way, plans};

const SEEDS: u64 = 1_000;

fn best_night(seed: u64, way: Way) -> (usize, Night) {
    let mut plans = plans();
    if way == Way::Drop {
        plans.truncate(1);
    }
    let mut nights = plans
        .iter()
        .map(|plan| Dreamer::new(seed, way).with_plan(*plan).night())
        .enumerate();
    let first = nights.next().expect("there is a plan");
    if first.1.outcome == Outcome::Escaped {
        return first;
    }
    nights
        .find(|(_, night)| night.outcome == Outcome::Escaped)
        .unwrap_or(first)
}

fn nights(way: Way) -> Vec<(u64, usize, Night)> {
    let workers = thread::available_parallelism().map_or(4, |n| n.get() as u64);
    thread::scope(|scope| {
        let each: Vec<_> = (0..workers)
            .map(|worker| {
                scope.spawn(move || {
                    (worker..SEEDS)
                        .step_by(workers as usize)
                        .map(|seed| {
                            let (plan, night) = best_night(seed, way);
                            (seed, plan, night)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        each.into_iter()
            .flat_map(|worker| worker.join().expect("a night ends"))
            .collect()
    })
}

fn report(way: Way, nights: &[(u64, usize, Night)]) {
    let won = nights
        .iter()
        .filter(|(_, _, night)| night.outcome == Outcome::Escaped)
        .count();
    let stranded = nights.iter().filter(|(_, _, night)| night.stranded).count();
    let bells = nights
        .iter()
        .map(|(_, _, night)| night.bells)
        .sum::<usize>() as f64;
    let mut seconds: Vec<u64> = nights
        .iter()
        .map(|(_, _, night)| night.ticks / 60)
        .collect();
    seconds.sort_unstable();
    let by_plan: Vec<usize> = (0..plans().len())
        .map(|plan| nights.iter().filter(|(_, by, _)| *by == plan).count())
        .collect();
    println!(
        "{way:?}: {won} of {} won, {stranded} dead ends, {:.1} bells, {} s shortest, {} s median, {} s longest, plans {by_plan:?}",
        nights.len(),
        bells / nights.len() as f64,
        seconds[0],
        seconds[seconds.len() / 2],
        seconds[seconds.len() - 1],
    );
}

fn check(way: Way, beast_falls: bool) {
    let nights = nights(way);
    report(way, &nights);
    let lost: Vec<_> = nights
        .iter()
        .filter(|(_, _, night)| {
            night.outcome != Outcome::Escaped || night.beast_fell != beast_falls || night.stranded
        })
        .collect();
    assert!(
        lost.is_empty(),
        "{} nights went wrong: {:?}",
        lost.len(),
        &lost[..lost.len().min(12)]
    );
}

#[test]
fn every_layout_can_be_won_by_dropping_the_beast() {
    check(Way::Drop, true);
}

#[test]
fn every_layout_can_be_won_by_slipping_past_the_beast() {
    check(Way::Slip, false);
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
