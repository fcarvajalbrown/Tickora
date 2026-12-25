use crate::support::Played;
use crate::support::write::Writer;

pub const CALCULATIONS: u32 = 100_000;
pub const CALCULATIONS_IN_A_FILE: u32 = 500;
pub const FUNCTIONS: u32 = 1_000;
pub const FUNCTIONS_IN_A_FILE: u32 = 250;
pub const SAME_CALCULATIONS: u64 = 8_779_618_296_049_399_669;
pub const SAME_FUNCTIONS: u64 = 5_988_896_808_822_513_942;

pub fn calculations(seed: u64) -> Played {
    let mut played = Played::new();
    let mut writer = Writer::new(seed);
    let names: Vec<String> = (0..CALCULATIONS_IN_A_FILE)
        .map(|i| format!("c{i}"))
        .collect();
    for _ in 0..CALCULATIONS / CALCULATIONS_IN_A_FILE {
        let text: String = names.iter().map(|name| writer.calculation(name)).collect();
        played.language.read("levels/sums.rhai", &text).unwrap();
        for name in &names {
            played.run_and_hash(name);
        }
    }
    played
}

pub fn functions(seed: u64) -> Played {
    let mut played = Played::new();
    let mut writer = Writer::new(seed);
    for file in 0..FUNCTIONS / FUNCTIONS_IN_A_FILE {
        let first = file * FUNCTIONS_IN_A_FILE;
        let text: String = (first..first + FUNCTIONS_IN_A_FILE)
            .map(|i| {
                writer.function(
                    &format!("f{i}"),
                    first..first + FUNCTIONS_IN_A_FILE,
                    FUNCTIONS,
                )
            })
            .collect();
        played
            .language
            .read(&format!("scripts/part_{file}.rhai"), &text)
            .unwrap_or_else(|mistake| panic!("{mistake}\n{text}"));
    }
    for i in 0..FUNCTIONS {
        played.run_and_hash(&format!("f{i}"));
        played.hash_cellar();
        let due = std::mem::take(&mut played.cellar.borrow_mut().waiting);
        for (_, name) in due.iter().take(2) {
            played.run_and_hash(name);
        }
    }
    played
}
