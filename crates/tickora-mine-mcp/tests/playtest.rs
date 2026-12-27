use std::path::PathBuf;

use tickora_core::sim::Runner;
use tickora_mine::{Mine, Start, Tools};
use tickora_mine_mcp::bots::{Kit, Persona, fairness, kit_of, play};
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
        let records = campaign.run(&jobs, threads, play).unwrap();
        report::summary(&records) + fairness(&records).as_str()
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
    assert!(kit_of("no-ladder").is_err());
    assert!(!kit_of("all").unwrap().placed.more_lamps);
    assert!(kit_of("more-lamps").unwrap().placed.more_lamps);
    assert!(kit_of("more-lamps+no-wind").unwrap().placed.more_lamps);
}

#[test]
fn a_measured_game_has_the_hashes_of_the_same_game_unmeasured() {
    for bot in ["careful", "human", "careless"] {
        let persona = Persona::named(bot).unwrap();
        for seed in 0..3 {
            let mut measured = persona.sent_in(seed, Kit::default());
            persona.play(&mut measured);
            let mine = Mine::supplied(seed, Start::Underground, Tools::ALL);
            let mut unmeasured = Runner::new(mine, seed);
            let hash = unmeasured.run(&measured.log, measured.tick());
            assert_eq!(hash, measured.runner.replay_hash(), "{bot} {seed}");
            let run = play(&jobs(&[bot], seed..seed + 1)[0]);
            assert_eq!(run.hash, unmeasured.state_hash(), "{bot} {seed}");
        }
    }
}

#[test]
fn only_a_catch_can_lack_a_sign_and_only_a_winner_meets_the_mare() {
    for run in jobs(&["careful", "human"], 0..6).iter().map(play) {
        let unwarned = run.count("caught without a sign");
        let breath = run.count("caught without a sign but its breath");
        assert!(unwarned <= breath && breath <= i64::from(run.result == "caught"));
        assert!(run.count("met the mare") <= i64::from(run.won));
        let ends = [
            "hides that ended found",
            "hides that it passed by",
            "hides that he left",
        ];
        let hides: i64 = ends.into_iter().map(|end| run.count(end)).sum();
        assert_eq!(hides, run.spans["hides in ticks"].len() as i64);
        let caught = usize::from(run.result == "caught");
        assert_eq!(run.spans["chased before the catch in ticks"].len(), caught);
        assert_eq!(run.spans["warned before the catch in ticks"].len(), caught);
    }
}
