mod support;

use support::proof;

fn told(name: &str, played: &support::Played) {
    println!("{name}: {} succeeded", played.succeeded);
    for (kind, count) in &played.mistakes {
        println!("  {count} x {kind}");
    }
}

#[test]
fn a_hundred_thousand_calculations_give_the_same_hash_everywhere() {
    let played = proof::calculations(1);
    told("calculations", &played);
    assert!(played.succeeded > proof::CALCULATIONS as usize / 2);
    assert_eq!(played.hasher.finish(), proof::SAME_CALCULATIONS);
}

#[test]
fn a_thousand_functions_that_run_each_other_give_the_same_hash_everywhere() {
    let played = proof::functions(2);
    told("functions", &played);
    assert!(played.succeeded > proof::FUNCTIONS as usize / 2);
    assert_eq!(played.hasher.finish(), proof::SAME_FUNCTIONS);
    assert_ne!(proof::functions(3).hasher.finish(), proof::SAME_FUNCTIONS);
}
