use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::record::Record;
use crate::stats::{self, Interval, Paired};

const TICKS_PER_SECOND: u64 = 60;
const MOST_PLACES: usize = 6;

pub type Group<'a> = BTreeMap<(&'a str, &'a str), Vec<&'a Record>>;

pub fn groups(records: &[Record]) -> Group<'_> {
    let mut groups = Group::new();
    for record in records {
        groups
            .entry((&record.bot, &record.variant))
            .or_default()
            .push(record);
    }
    groups
}

pub fn summary(records: &[Record]) -> String {
    let groups = groups(records);
    let mut out = String::from("## Results\n\n");
    out += "| Bot | Tools | Runs | Wins | 95% interval | Median win | 10% to 90% |\n";
    out += "| --- | --- | --- | --- | --- | --- | --- |\n";
    for ((bot, variant), runs) in &groups {
        let wins = runs.iter().filter(|run| run.won).count() as u64;
        let rate = stats::share(wins, runs.len() as u64);
        let mut lengths: Vec<u64> = runs.iter().filter(|r| r.won).map(|r| r.ticks).collect();
        lengths.sort_unstable();
        let at = |percent| stats::quantile(&lengths, percent) / TICKS_PER_SECOND;
        let _ = writeln!(
            out,
            "| {bot} | {variant} | {} | {wins} | {} | {} s | {} to {} s |",
            runs.len(),
            interval(rate, 100.0),
            at(50),
            at(10),
            at(90)
        );
    }
    out += "\n## How runs end\n\n| Bot | Tools | Result | Cause | Runs | Share |\n";
    out += "| --- | --- | --- | --- | --- | --- |\n";
    for ((bot, variant), runs) in &groups {
        let mut ends: BTreeMap<(&str, &str), u64> = BTreeMap::new();
        for run in runs {
            *ends.entry((&run.result, &run.cause)).or_default() += 1;
        }
        let mut ends: Vec<_> = ends.into_iter().collect();
        ends.sort_by_key(|(end, count)| (std::cmp::Reverse(*count), *end));
        for ((result, cause), count) in ends {
            let share = 100.0 * count as f64 / runs.len() as f64;
            let _ = writeln!(
                out,
                "| {bot} | {variant} | {result} | {cause} | {count} | {share:.1}% |"
            );
        }
    }
    out += "\n## Where lost runs end\n\n| Bot | Tools | Places with the most runs |\n| --- | --- | --- |\n";
    for ((bot, variant), runs) in &groups {
        let mut places: BTreeMap<&str, u64> = BTreeMap::new();
        for run in runs.iter().filter(|run| !run.won) {
            *places.entry(&run.place).or_default() += 1;
        }
        let mut places: Vec<_> = places.into_iter().collect();
        places.sort_by_key(|(place, count)| (std::cmp::Reverse(*count), *place));
        let places: Vec<String> = places
            .into_iter()
            .take(MOST_PLACES)
            .map(|(place, count)| format!("{place}: {count}"))
            .collect();
        let _ = writeln!(out, "| {bot} | {variant} | {} |", places.join(", "));
    }
    out += "\n## What happened in them\n\nMean per run, and the share of runs where it happened at all.\n\n";
    out += &counted(&groups);
    out
}

fn counted(groups: &Group) -> String {
    let names: BTreeSet<&str> = groups
        .values()
        .flatten()
        .flat_map(|run| run.counts.keys().map(String::as_str))
        .collect();
    let mut out = String::from("| Count |");
    for (bot, variant) in groups.keys() {
        let _ = write!(out, " {bot}, {variant} |");
    }
    out += "\n| --- |";
    out += &" --- |".repeat(groups.len());
    out.push('\n');
    for name in names {
        let _ = write!(out, "| {name} |");
        for runs in groups.values() {
            let total: i64 = runs.iter().map(|run| run.count(name)).sum();
            let some = runs.iter().filter(|run| run.count(name) != 0).count();
            let n = runs.len() as f64;
            let _ = write!(
                out,
                " {:.2} ({:.1}%) |",
                total as f64 / n,
                100.0 * some as f64 / n
            );
        }
        out.push('\n');
    }
    out
}

pub fn examples(records: &[Record], each: usize) -> String {
    let mut out = String::from("\n## Seeds to watch\n\n");
    for ((bot, variant), runs) in groups(records) {
        let mut ends: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for run in runs {
            let seeds = ends.entry(&run.result).or_default();
            if seeds.len() < each {
                seeds.push(run.seed.to_string());
            }
        }
        for (result, seeds) in ends {
            let _ = writeln!(out, "- {bot}, {variant}, {result}: {}", seeds.join(", "));
        }
    }
    out
}

pub fn compare(names: (&str, &str), before: &[Record], after: &[Record]) -> String {
    let mut out = format!(
        "\n## {} against {}\n\nMcNemar's exact test on the seeds both played.\n\n",
        names.1, names.0
    );
    out += "| Bot | Seeds | Now won | Now lost | Difference in points, 95% interval | p |\n";
    out += "| --- | --- | --- | --- | --- | --- |\n";
    for (bot, paired) in pair_up(before, after) {
        let _ = writeln!(
            out,
            "| {bot} | {} | {} | {} | {} | {:.4} |",
            paired.seeds,
            paired.gained,
            paired.lost,
            interval(paired.difference, 100.0),
            paired.p
        );
    }
    out
}

pub fn variants(records: &[Record], base: &str) -> String {
    let of = |variant: &str| -> Vec<Record> {
        records
            .iter()
            .filter(|record| record.variant == variant)
            .cloned()
            .collect()
    };
    let others: BTreeSet<&str> = records
        .iter()
        .map(|record| record.variant.as_str())
        .filter(|variant| *variant != base)
        .collect();
    others
        .into_iter()
        .map(|other| compare((other, base), &of(other), &of(base)))
        .collect()
}

fn pair_up(before: &[Record], after: &[Record]) -> BTreeMap<String, Paired> {
    let known: BTreeMap<(&str, u64), bool> = before
        .iter()
        .map(|record| ((record.bot.as_str(), record.seed), record.won))
        .collect();
    let mut pairs: BTreeMap<String, Vec<(bool, bool)>> = BTreeMap::new();
    for record in after {
        if let Some(won) = known.get(&(record.bot.as_str(), record.seed)) {
            pairs
                .entry(record.bot.clone())
                .or_default()
                .push((*won, record.won));
        }
    }
    pairs
        .into_iter()
        .map(|(bot, pairs)| (bot, stats::mcnemar(pairs)))
        .collect()
}

pub fn interval(of: Interval, scale: f64) -> String {
    format!(
        "{:.1} ({:.1} to {:.1})",
        of.value * scale,
        of.low * scale,
        of.high * scale
    )
}
