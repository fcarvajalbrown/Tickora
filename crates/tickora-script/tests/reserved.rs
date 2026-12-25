use tickora_project::{Kinds, RESERVED_WORDS};
use tickora_script::Language;

fn is_a_name(word: &str) -> bool {
    let text = format!("fn f(me, who) {{ me.{word}(); me.{word} }}");
    Language::new(|_| {}).read("levels/a.rhai", &text).is_ok()
}

#[test]
fn the_script_language_refuses_every_reserved_word_and_takes_every_word_of_a_kind() {
    let free: Vec<&str> = RESERVED_WORDS
        .into_iter()
        .filter(|word| is_a_name(word))
        .collect();
    assert_eq!(free, Vec::<&str>::new());
    let kinds = Kinds::engine();
    for kind in kinds.iter().chain([kinds.world()]) {
        let events = kind.events().iter().map(|event| &event.name);
        let actions = kind.actions().iter().map(|action| &action.name);
        let readings = kind.readings().iter().map(|reading| &reading.name);
        for word in events.chain(actions).chain(readings) {
            assert!(is_a_name(word), "{word} of {} is no name", kind.name());
        }
    }
}
