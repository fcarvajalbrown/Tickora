use tickora_core::console::{IS_BUILT_IN, Order, Word};
use tickora_objects::console::{words_of_the_level, words_of_the_scripts};

use crate::cellar::Cellar;

pub const OURS: &[Order<Cellar>] = &[Order {
    name: "lamp",
    takes: "SECONDS",
    about: "Fills the lamp with oil for some seconds",
    run: Cellar::fill_the_lamp,
}];

pub fn words(cellar: &Cellar) -> Vec<Word> {
    if !IS_BUILT_IN {
        return Vec::new();
    }
    let mut words = words_of_the_level();
    words.extend(OURS.iter().map(Order::word));
    words.extend(words_of_the_scripts(cellar.things().scripts()));
    words
}
