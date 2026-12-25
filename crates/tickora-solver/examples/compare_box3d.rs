#[path = "../tests/common/box3d_cases.rs"]
mod box3d_cases;

use box3d_cases::{Input, run_case};
use std::io::Write;

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let [cases, results] = paths.as_slice() else {
        eprintln!("usage: compare_box3d <cases> <results>");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(cases).expect("the cases can be read");
    let mut out = std::fs::File::create(results).expect("the results can be written");
    let mut input = Input::new(&text);
    for _ in 0..input.whole() {
        let values = run_case(&mut input);
        let words: Vec<String> = values.iter().map(i64::to_string).collect();
        writeln!(out, "{}", words.join(" ")).expect("the results can be written");
    }
}
