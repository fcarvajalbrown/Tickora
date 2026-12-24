#[path = "common/box3d_cases.rs"]
mod box3d_cases;

use box3d_cases::{Input, hash_of, run_case};

#[test]
fn stored_cases_give_the_results_of_the_c() {
    let mut names = include_str!("box3d_results.txt").split_ascii_whitespace();
    let mut input = Input::new(include_str!("box3d_cases.txt"));
    let mut different = Vec::new();
    let count = input.whole();
    assert!(count > 100);
    for _ in 0..count {
        let seed = names.next().unwrap();
        let suite = names.next().unwrap();
        let index = names.next().unwrap();
        let wanted = names.next().unwrap();
        if format!("{:016x}", hash_of(&run_case(&mut input))) != wanted {
            different.push(format!("{suite} {index} of seed {seed}"));
        }
    }
    assert!(names.next().is_none());
    assert!(different.is_empty(), "not as the C: {different:?}");
}
