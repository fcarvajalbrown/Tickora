use tickora_core::path::AssetPath;
use tickora_project::ways::{arrival, exits_that_follow, reached_from, unknown_items, ways_out};
use tickora_project::{
    Author, Command, Edit, Field, Item, Items, Kinds, Level, ObjectId, Project, Value,
};

type Case<'a> = (&'a [&'a str], Option<&'a [&'a str]>, &'a str);

const CELLAR: &str = "levels/cellar.level.json";
const ATTIC: &str = "levels/attic.level.json";
const TOP: &str =
    r#"{"id": "arrival-a", "kind": "arrival", "at": [0, 0, 0], "name": "Top of the stairs"}"#;
const TILES: &str =
    r#"{"id": "tiles-a", "kind": "tiles", "at": [0, 0, 0], "set": {"rows": ["S"]}}"#;

fn file(path: &str) -> AssetPath {
    AssetPath::new(path).unwrap()
}

fn level(objects: &[&str]) -> Level {
    let text = format!(
        r#"{{"format": "tickora-level 0", "name": "Room", "objects": [{}]}}"#,
        objects.join(", ")
    );
    Level::read(&Kinds::engine(), text.as_bytes()).unwrap()
}

fn exit(set: &str) -> String {
    format!(r#"{{"id": "exit-a", "kind": "exit", "at": [0, 0, 0], "set": {{{set}}}}}"#)
}

fn told(set: &str, cellar: &[&str], attic: Option<&[&str]>) -> Vec<String> {
    let exit = exit(set);
    let mut cellar = cellar.to_vec();
    cellar.push(&exit);
    let mut levels = vec![(file(CELLAR), level(&cellar))];
    levels.extend(attic.map(|attic| (file(ATTIC), level(attic))));
    let project = Project::new(Kinds::engine(), levels).unwrap();
    let warnings = project.way_warnings(&file(CELLAR));
    warnings.iter().map(ToString::to_string).collect()
}

const UP: &str = r#""leads_to": "levels/attic.level.json", "arrives_at": "Top of the stairs""#;

#[test]
fn a_way_that_arrives_and_an_exit_that_wins_are_told_nothing() {
    assert_eq!(told(UP, &[], Some(&[TOP])), [""; 0]);
    let by_id = r#""leads_to": "levels/attic.level.json", "arrives_at": "arrival-a""#;
    assert_eq!(told(by_id, &[], Some(&[TOP])), [""; 0]);
    let to_the_start = r#""leads_to": "levels/attic.level.json""#;
    assert_eq!(told(to_the_start, &[], Some(&[])), [""; 0]);
    assert_eq!(told(r#""ending": "Free.""#, &[], None), [""; 0]);
}

#[test]
fn every_way_that_goes_nowhere_says_why() {
    let another = TOP.replace("arrival-a", "arrival-b");
    let unnamed = r#"{"id": "arrival-c", "kind": "arrival", "at": [0, 0, 0]}"#;
    let cases: [Case; 5] = [
        (
            &[],
            None,
            "leads to levels/attic.level.json, which is not in this project",
        ),
        (
            &[],
            Some(&[]),
            "arrives at \"Top of the stairs\", but attic has no arrival with that name; it has none",
        ),
        (
            &[],
            Some(&[unnamed]),
            "arrives at \"Top of the stairs\", but attic has no arrival with that name; it has \"arrival-c\"",
        ),
        (
            &[],
            Some(&[TOP, &another]),
            "attic has two arrivals called \"Top of the stairs\"",
        ),
        (
            &[],
            Some(&[TOP, TILES]),
            "leads to a level that cannot be played: tiles-a is a map of letters, which Tickora no longer plays. Build its rooms from placed pieces, as in the cellar of a new game, then delete this object",
        ),
    ];
    for (cellar, attic, reason) in cases {
        assert_eq!(told(UP, cellar, attic), [format!("exit-a: {reason}")]);
    }
}

#[test]
fn a_setting_without_effect_is_told() {
    assert_eq!(
        told(&format!(r#"{UP}, "ending": "Free.""#), &[], Some(&[TOP])),
        ["exit-a: leads to another level, so its ending is never shown"]
    );
    assert_eq!(
        told(r#""arrives_at": "Top""#, &[], None),
        ["exit-a: names an arrival but no level, so it wins the game"]
    );
}

#[test]
fn an_exit_takes_a_level_file_and_nothing_else() {
    let text = format!(
        r#"{{"format": "tickora-level 0", "name": "Room", "objects": [{}]}}"#,
        exit(r#""leads_to": "attic""#)
    );
    let refused = Level::read(&Kinds::engine(), text.as_bytes()).unwrap_err();
    let refused = refused.to_string();
    assert!(refused.contains("levels/cellar.level.json"), "{refused}");
}

#[test]
fn a_way_names_its_exit_its_level_and_its_arrival() {
    let kinds = Kinds::engine();
    let ways = ways_out(&level(&[&exit(UP)]), &kinds);
    assert_eq!(ways.len(), 1);
    assert_eq!(ways[0].into, file(ATTIC));
    let attic = level(&[TOP]);
    let found = arrival(&ways[0].into, &attic, &kinds, &ways[0].arrives_at).unwrap();
    assert_eq!(found.unwrap().id().as_str(), "arrival-a");
}

#[test]
fn every_level_behind_the_exits_is_found_once_also_in_a_circle() {
    let [a, b, c] = ["a", "b", "c"].map(|name| file(&format!("levels/{name}.level.json")));
    let leads_to = |from: &AssetPath| -> Result<Vec<AssetPath>, String> {
        Ok(if *from == a {
            vec![b.clone(), a.clone()]
        } else if *from == b {
            vec![c.clone(), a.clone()]
        } else {
            vec![b.clone()]
        })
    };
    let reached: Vec<AssetPath> = reached_from(&a, leads_to).unwrap().into_iter().collect();
    assert_eq!(reached, [a.clone(), b.clone(), c.clone()]);
    assert!(reached_from(&a, |_| Err::<Vec<AssetPath>, _>("torn")).is_err());
}

#[test]
fn a_creature_that_comes_along_needs_one_body_in_another_level() {
    let mare = |id: &str| {
        format!(
            r#"{{"id": "{id}", "kind": "creature", "at": [0, 0, 0], "set": {{"comes_along": "mare"}}}}"#
        )
    };
    let (one, two) = (mare("creature-a"), mare("creature-b"));
    let told = |cellar: &[&str], attic: &[&str]| told(UP, cellar, Some(attic));
    assert_eq!(told(&[&one], &[TOP, &one]), [""; 0]);
    assert_eq!(
        told(&[&one], &[TOP]),
        [
            "creature-a: comes along as \"mare\", but no other level has a creature of that name, so it never leaves"
        ]
    );
    assert_eq!(
        told(&[&one, &two], &[TOP, &one]),
        [
            "creature-b: cellar has two creatures that come along as \"mare\"; one creature has one body in a level"
        ]
    );
    let late = one.replace(r#""comes_along": "mare""#, r#""comes_after": 5"#);
    assert_eq!(
        told(&[&late], &[TOP]),
        ["creature-a: has no name under \"comes_along\", so it stays in its level"]
    );
}

#[test]
fn an_item_and_a_door_name_an_item_of_the_project() {
    let mut items = Items::default();
    items.add("fuse", Item::new("fuse", "a.glb")).unwrap();
    let told = |kind: &str, set: &str| {
        let object =
            format!(r#"{{"id": "it-a", "kind": "{kind}", "at": [0, 0, 0], "set": {{{set}}}}}"#);
        let warnings = unknown_items(&level(&[&object]), &Kinds::engine(), &items);
        let reasons = warnings.into_iter().map(|warning| warning.reason);
        reasons.collect::<Vec<String>>()
    };
    assert_eq!(told("item", r#""item": "fuse""#), [""; 0]);
    let door = |more: &str| format!(r#""model": "a.glb"{more}"#);
    assert_eq!(told("door", &door("")), [""; 0]);
    assert_eq!(told("item", ""), ["names no item, so it cannot be taken"]);
    assert_eq!(
        told("door", &door(r#", "opens_with": "fuze""#)),
        ["names the item \"fuze\", but there is no items/fuze.item.json in this project"]
    );
}

#[test]
fn exits_in_every_level_follow_an_arrival_that_gets_another_name() {
    let follow = |attic: &[&str], name: &str| {
        let levels = [
            (file(CELLAR), level(&[&exit(UP)])),
            (file(ATTIC), level(attic)),
        ];
        let project = Project::new(Kinds::engine(), levels).unwrap();
        let id = ObjectId::new("arrival-a").unwrap();
        let field = Field::Name(name.to_string());
        let rename = vec![Command::new(&file(ATTIC), Edit::Change(id, field))];
        let more = exits_that_follow(&project, &rename);
        let texts = more.into_iter().map(|command| {
            assert_eq!(command.file, file(CELLAR));
            match command.edit {
                Edit::Change(_, Field::Setting(_, Some(Value::Text(text)))) => text,
                other => panic!("{other:?}"),
            }
        });
        texts.collect::<Vec<String>>()
    };
    assert_eq!(follow(&[TOP], "Landing"), ["Landing"]);
    assert_eq!(follow(&[TOP], ""), ["arrival-a"]);
    assert_eq!(follow(&[TOP], "Top of the stairs"), [""; 0]);
    let twin = TOP.replace("arrival-a", "arrival-b");
    let landing = twin.replace("Top of the stairs", "Landing");
    assert_eq!(follow(&[TOP, &landing], "Landing"), ["arrival-a"]);
    assert_eq!(follow(&[TOP, &twin], "Landing"), [""; 0]);
}

#[test]
fn an_exit_in_an_old_map_of_letters_is_left_alone_and_told_about() {
    let levels = [
        (file(CELLAR), level(&[TILES, &exit(UP)])),
        (file(ATTIC), level(&[TOP])),
    ];
    let mut project = Project::new(Kinds::engine(), levels).unwrap();
    let field = Field::Name("Landing".to_string());
    let edit = Edit::Change(ObjectId::new("arrival-a").unwrap(), field);
    let rename = vec![Command::new(&file(ATTIC), edit)];
    assert_eq!(exits_that_follow(&project, &rename), []);
    let before = project.level(&file(CELLAR)).unwrap().write();
    project.run(Author::Person, "Rename", rename).unwrap();
    assert_eq!(project.level(&file(CELLAR)).unwrap().write(), before);
    let told = project.way_warnings(&file(CELLAR));
    let told: Vec<String> = told.iter().map(ToString::to_string).collect();
    let names_it = |told: &String| told.contains("arrives at \"Top of the stairs\"");
    assert!(told.iter().any(names_it), "{told:?}");
}
