use std::path::PathBuf;

use tickora_mine_mcp::bots::{play, tools_of};
use tickora_playtest::{Campaign, Job, report};

fn jobs(bots: &[&str], seeds: std::ops::Range<u64>) -> Vec<Job> {
    seeds
        .flat_map(|seed| {
            bots.iter().map(move |bot| Job {
                variant: "all".to_string(),
                bot: bot.to_string(),
                seed,
            })
        })
        .collect()
}

fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn the_same_seeds_give_the_same_report_on_one_thread_and_on_three() {
    let jobs = jobs(&["careful", "human", "hurried"], 0..4);
    let [one, three] = [1, 3].map(|threads| {
        let campaign = Campaign::open(&folder(&format!("bots-{threads}")), "same").unwrap();
        report::summary(&campaign.run(&jobs, threads, play).unwrap())
    });
    assert_eq!(one, three);
    assert!(!one.contains("crashed"), "{one}");
}

#[test]
fn a_player_who_burns_every_can_and_may_not_crank_is_reported_as_a_dead_end() {
    let dead_end = (0..40)
        .map(|seed| {
            let mut job = jobs(&["dawdler"], seed..seed + 1).remove(0);
            job.variant = "no-crank".to_string();
            play(&job)
        })
        .find(|run| run.result == "dead end")
        .expect("some seed strands the dawdler without fuel");
    assert_eq!(dead_end.count("ran out of all fuel"), 1);
    assert_eq!(dead_end.count("fuel left in ticks"), 0);
    assert_eq!(dead_end.count("ticks at the crank"), 0);
    assert!(!dead_end.won);
}

#[test]
fn a_player_who_burns_every_can_can_still_crank_the_cage_down_and_win() {
    let win = (0..40)
        .map(|seed| play(&jobs(&["dawdler"], seed..seed + 1)[0]))
        .inspect(|run| assert_ne!(run.result, "dead end"))
        .find(|run| run.won)
        .expect("some seed lets the dawdler out by the crank");
    assert_eq!(win.count("ran out of all fuel"), 1);
    assert_eq!(win.count("lift cranked all the way"), 1);
}

#[test]
fn a_forbidden_tool_is_never_used() {
    let mut job = jobs(&["human"], 0..1).remove(0);
    job.variant = "no-wind+no-run".to_string();
    for seed in 0..3 {
        job.seed = seed;
        assert_eq!(play(&job).count("lamp wound"), 0);
    }
    assert!(tools_of("no-ladder").is_err());
}
