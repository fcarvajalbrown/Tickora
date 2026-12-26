use std::collections::BTreeMap;

use tickora_core::rng::Rng;
use tickora_objects::{Held, NotMade, Pack};
use tickora_project::{Item, Items, Pair};

const PLACES: usize = 6;
const NAMES: [&str; 5] = ["cloth", "bandage", "bottle", "can", "torch"];

fn items() -> Items {
    let mut items = Items::default();
    let mut add = |name: &str, at_most: u32, made_from: &[([&str; 2], &[&str])]| {
        let mut item = Item::new(name, "a.glb");
        item.at_most = at_most;
        let pairs = made_from.iter();
        item.made_from = pairs
            .map(|(of, keeps)| Pair::new(*of, keeps).unwrap())
            .collect();
        items.add(name, item).unwrap();
    };
    add("cloth", 6, &[]);
    add("bandage", 3, &[(["cloth", "cloth"], &[])]);
    add("bottle", 1, &[]);
    add("can", 1, &[]);
    add("torch", 1, &[(["bottle", "can"], &["can"])]);
    items
}

fn held(rows: &[(&str, u32)]) -> Vec<Held> {
    let rows = rows.iter().map(|(item, count)| Held {
        item: item.to_string(),
        count: *count,
    });
    rows.collect()
}

#[test]
fn taking_fills_rows_and_then_opens_new_ones() {
    let (items, mut pack) = (items(), Pack::default());
    assert_eq!(pack.take(&items, "cloth", 4, PLACES), 4);
    assert_eq!(pack.take(&items, "bottle", 1, PLACES), 1);
    assert_eq!(pack.take(&items, "cloth", 5, PLACES), 5);
    assert_eq!(
        pack.rows(),
        held(&[("cloth", 6), ("bottle", 1), ("cloth", 3)])
    );
    assert_eq!(pack.take_away("cloth", 4), 4);
    assert_eq!(pack.rows(), held(&[("cloth", 5), ("bottle", 1)]));
    assert_eq!(pack.take_away("cloth", 9), 5);
    assert_eq!(pack.take_away("cloth", 1), 0);
}

#[test]
fn what_does_not_fit_is_left_lying() {
    let (items, mut pack) = (items(), Pack::default());
    assert_eq!(pack.take(&items, "cloth", 15, 2), 12);
    assert_eq!(pack.take(&items, "can", 1, 2), 0);
    assert_eq!(pack.take(&items, "unknown", 1, PLACES), 0);
    assert_eq!(pack.count_of("cloth"), 12);
}

#[test]
fn two_of_the_same_need_two_and_the_order_does_not_matter() {
    let (items, mut pack) = (items(), Pack::default());
    pack.take(&items, "cloth", 1, PLACES);
    let one = pack.combine(&items, "cloth", "cloth", PLACES);
    assert_eq!(one, Err(NotMade::Lacks("cloth".to_string())));
    pack.take(&items, "cloth", 1, PLACES);
    let two = pack.combine(&items, "cloth", "cloth", PLACES);
    assert_eq!(two, Ok("bandage".to_string()));
    assert_eq!(pack.rows(), held(&[("bandage", 1)]));

    pack.take(&items, "can", 1, PLACES);
    pack.take(&items, "bottle", 1, PLACES);
    let torch = pack.combine(&items, "can", "bottle", PLACES);
    assert_eq!(torch, Ok("torch".to_string()));
    assert_eq!(pack.count_of("can"), 1);
    assert_eq!(pack.count_of("bottle"), 0);
    let odd = pack.combine(&items, "torch", "can", PLACES);
    assert_eq!(odd, Err(NotMade::NoSuchPair));
}

#[test]
fn without_room_nothing_is_lost_and_a_freed_place_counts() {
    let (items, mut full) = (items(), Pack::default());
    full.take(&items, "cloth", 3, 1);
    let before = full.clone();
    let refused = full.combine(&items, "cloth", "cloth", 1);
    assert_eq!(refused, Err(NotMade::NoRoom));
    assert_eq!(full, before);
    full.take_away("cloth", 1);
    let made = full.combine(&items, "cloth", "cloth", 1);
    assert_eq!(made, Ok("bandage".to_string()));
}

#[test]
fn a_hundred_thousand_random_doings_agree_with_a_plain_count() {
    let (items, mut pack) = (items(), Pack::default());
    let mut rng = Rng::from_seed(21);
    let mut plain: BTreeMap<&str, u32> = BTreeMap::new();
    for _ in 0..100_000 {
        let [one, other] = [0; 2].map(|_| NAMES[rng.below(5) as usize]);
        match rng.below(3) {
            0 => {
                let taken = pack.take(&items, one, rng.below(5), PLACES);
                *plain.entry(one).or_default() += taken;
            }
            1 => {
                let gone = pack.take_away(one, rng.below(5));
                *plain.entry(one).or_default() -= gone;
            }
            _ => {
                let before = pack.clone();
                match pack.combine(&items, one, other, PLACES) {
                    Ok(made) if made == "bandage" => {
                        *plain.entry("cloth").or_default() -= 2;
                        *plain.entry("bandage").or_default() += 1;
                    }
                    Ok(_) => {
                        *plain.entry("bottle").or_default() -= 1;
                        *plain.entry("torch").or_default() += 1;
                    }
                    Err(_) => assert_eq!(pack, before),
                }
            }
        }
        for name in NAMES {
            let count = plain.get(name).copied().unwrap_or_default();
            assert_eq!(pack.count_of(name), count, "{name}");
        }
        assert!(pack.rows().len() <= PLACES);
        for row in pack.rows() {
            assert!((1..=items.get(&row.item).unwrap().at_most).contains(&row.count));
        }
    }
}
