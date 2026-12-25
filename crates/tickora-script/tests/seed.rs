mod support;

use support::proof;
use tickora_script::rhai::config::hashing::set_hashing_seed;

#[test]
fn how_the_lookup_tables_are_laid_out_reaches_no_result() {
    set_hashing_seed(Some([11, 22, 33, 44])).unwrap();
    let sums = proof::calculations(1);
    assert_eq!(sums.hasher.finish(), proof::SAME_CALCULATIONS);
    assert!(sums.succeeded > proof::CALCULATIONS as usize / 2);
    let functions = proof::functions(2);
    assert_eq!(functions.hasher.finish(), proof::SAME_FUNCTIONS);
    assert!(functions.succeeded > proof::FUNCTIONS as usize / 2);
    assert!(functions.mistakes.len() > 5);
}
