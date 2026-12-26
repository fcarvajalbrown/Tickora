use std::fs;
use std::path::PathBuf;

use tickora_core::rng::Rng;
use tickora_project::{
    Gives, Hundredths, Item, Items, Meter, Meters, Pair, item_file, project_items,
};

const BANDAGE: &str = r#"{
  "format": "tickora-item 0",
  "label": "bandage",
  "text": "Stops the bleeding.",
  "model": "meshes/bandage.glb",
  "at_most": 3,
  "gives": [
    {
      "meter": "health",
      "by": 35
    }
  ],
  "made_from": [
    {
      "of": [
        "cloth",
        "cloth"
      ]
    }
  ],
  "sound": "audio/cloth.wav",
  "loudness": 10
}
"#;

fn read(text: &str) -> Result<Item, String> {
    Item::read(text.as_bytes()).map_err(|error| error.to_string())
}

fn with(old: &str, new: &str) -> String {
    assert_eq!(BANDAGE.matches(old).count(), 1, "{old}");
    BANDAGE.replace(old, new)
}

fn made(of: [&str; 2], keeps: &[&str]) -> Item {
    let mut item = Item::new("thing", "a.glb");
    item.made_from = vec![Pair::new(of, keeps).unwrap()];
    item
}

#[test]
fn the_bandage_of_the_design_is_read_and_written_with_the_same_bytes() {
    let item = read(BANDAGE).unwrap();
    assert_eq!(item.write(), BANDAGE);
    assert_eq!((item.at_most, item.can_drop), (3, true));
    let by = Hundredths::whole(35);
    let meter = "health".to_string();
    assert_eq!(item.gives, [Gives { meter, by }]);
    assert!(item.can_be_used());
    let plain = read(&with(",\n  \"loudness\": 10", "")).unwrap();
    assert_eq!(plain.loudness, Hundredths::whole(5));
}

#[test]
fn a_thousand_random_items_keep_their_bytes() {
    let mut rng = Rng::from_seed(11);
    let names = ["cloth", "fuse", "bottle_2"];
    let pick = |rng: &mut Rng| names[rng.below(3) as usize];
    for _ in 0..1_000 {
        let mut item = Item::new("Lámpara \"vieja\"", "meshes/señal.glb");
        item.at_most = rng.below(99) + 1;
        item.can_drop = rng.chance(1, 2);
        if rng.chance(1, 2) {
            item.text = "Ñ \\ \n 灯".to_string();
        }
        for _ in 0..rng.below(4) {
            let by = Hundredths::new(i64::from(rng.below(20_000)) + 1).unwrap();
            let meter = pick(&mut rng).to_string();
            item.gives.push(Gives { meter, by });
        }
        for _ in 0..rng.below(4) {
            let of = [pick(&mut rng), pick(&mut rng)];
            let keeps: &[&str] = if rng.chance(1, 2) { &of[1..] } else { &[] };
            item.made_from.push(Pair::new(of, keeps).unwrap());
        }
        if rng.chance(1, 2) {
            item.run = "use_it".to_string();
        }
        item.loudness = Hundredths::new(rng.below(10_001).into()).unwrap();
        let text = item.write();
        let again = read(&text).unwrap();
        assert_eq!(again, item);
        assert_eq!(again.write(), text);
    }
}

#[test]
fn what_an_unknown_member_says_is_kept() {
    let text = with("\"at_most\": 3", "\"at_most\": 3,\n  \"weight\": 1.50");
    let written = read(&text).unwrap().write();
    assert!(written.contains("\"weight\": 1.50"), "{written}");
}

#[test]
fn every_mistake_names_the_member_and_what_is_accepted() {
    let long = "a".repeat(401);
    for (old, new, said) in [
        ("tickora-item 0", "tickora-item 7", "format 7"),
        (
            "\"label\": \"bandage\"",
            "\"label\": \"\"",
            "needs \"label\"",
        ),
        ("meshes/bandage.glb", "meshes/bandage.png", ".glb or .gltf"),
        ("\"at_most\": 3", "\"at_most\": 0", "from 1 to 99"),
        ("\"by\": 35", "\"by\": 0", "gives nothing"),
        (
            "\"meter\": \"health\"",
            "\"meter\": \"Health!\"",
            "small letters",
        ),
        (
            "\"by\": 35",
            "\"by\": 35,\n      \"to\": 3",
            "unknown \"to\"",
        ),
        ("\"loudness\": 10", "\"loudness\": 101", "from 0 to 100"),
        (
            "\"made_from\"",
            "\"on_made\": \"Tear\",\n  \"made_from\"",
            "small letters",
        ),
        ("Stops the bleeding.", long.as_str(), "longer than 400"),
    ] {
        let reason = read(&with(old, new)).unwrap_err();
        assert!(reason.contains(said), "{reason}");
    }
    let kept = Pair::new(["cloth", "cloth"], &["fuse"]).unwrap_err();
    assert!(kept.contains("fuse"), "{kept}");
    let thrice = Pair::new(["cloth", "cloth"], &["cloth"; 3]).unwrap_err();
    assert!(thrice.contains("cloth"), "{thrice}");
}

#[test]
fn a_pair_works_in_both_orders_and_not_when_two_results_want_it() {
    let mut items = Items::default();
    items.add("torch", made(["cloth", "stick"], &[])).unwrap();
    let found = |items: &Items, one: &str, other: &str| {
        items.made_of(one, other).map(|(name, _)| name.to_string())
    };
    let torch = Some("torch".to_string());
    assert_eq!(found(&items, "cloth", "stick"), torch);
    assert_eq!(found(&items, "stick", "cloth"), torch);
    assert_eq!(found(&items, "cloth", "cloth"), None);

    items.add("flag", made(["stick", "cloth"], &[])).unwrap();
    assert_eq!(found(&items, "cloth", "stick"), None);
    let told = items.warnings(&Meters::default());
    let told: Vec<String> = told.iter().map(ToString::to_string).collect();
    let both = told.iter().find(|it| it.contains("neither works")).unwrap();
    assert!(both.contains(&item_file("torch")) && both.contains(&item_file("flag")));
    assert!(told.iter().any(|it| it.contains("no item of this project")));
}

#[test]
fn an_item_for_a_meter_that_is_not_there_is_told() {
    let mut items = Items::default();
    items.add("bandage", read(BANDAGE).unwrap()).unwrap();
    items.add("cloth", Item::new("cloth", "a.glb")).unwrap();
    let mut meters = Meters::default();
    let told = items.warnings(&meters);
    assert_eq!(told.len(), 1);
    assert!(told[0].reason.contains("\"health\""), "{}", told[0]);
    meters.add("health", Meter::new("Health")).unwrap();
    assert_eq!(items.warnings(&meters), []);
}

#[test]
fn what_is_taken_leaves_out_what_the_pair_keeps() {
    let taken = |of: [&str; 2], keeps: &[&str]| {
        let pair = Pair::new(of, keeps).unwrap();
        pair.taken().join(" ")
    };
    assert_eq!(taken(["cloth", "cloth"], &[]), "cloth cloth");
    assert_eq!(taken(["cloth", "cloth"], &["cloth"]), "cloth");
    assert_eq!(taken(["bottle", "can"], &["can"]), "bottle");
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_broken_file_is_named_and_the_others_are_read() {
    let folder = format!("tickora-items-{}", std::process::id());
    let scratch = Scratch(std::env::temp_dir().join(folder));
    let _ = fs::remove_dir_all(&scratch.0);
    fs::create_dir_all(scratch.0.join("items/old")).unwrap();
    let write = |file: &str, text: &str| fs::write(scratch.0.join(file), text).unwrap();
    write("items/bandage.item.json", BANDAGE);
    write("items/cloth.item.json", "{\n  \"format\": oops\n}");
    write("items/Big.item.json", BANDAGE);
    write("items/old/fuse.item.json", BANDAGE);
    write("items/readme.txt", "not an item");
    let (items, warnings) = project_items(&scratch.0);
    let names: Vec<&String> = items.iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["bandage"]);
    let told: Vec<String> = warnings.iter().map(ToString::to_string).collect();
    assert_eq!(told.len(), 3, "{told:?}");
    for file in ["cloth", "Big", "old/fuse"] {
        let file = item_file(file);
        assert!(told.iter().any(|it| it.contains(&file)), "{told:?}");
    }
    let (none, quiet) = project_items(&scratch.0.join("nowhere"));
    assert!(none.is_empty() && quiet.is_empty(), "{quiet:?}");
}
