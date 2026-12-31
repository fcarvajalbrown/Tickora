use std::rc::Rc;

use tickora_core::ecs::World;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::save::Parts;
use tickora_objects::{
    Held, Journal, MeterStates, Objects, OnScreen, Pack, Setup, words_of_a_note,
};
use tickora_project::{
    Gives, Hundredths, Item, Items, Kinds, Level, Meter, Meters, Pair, Saving, WhileReading,
};

const LEVEL: &str = r#"{"format": "tickora-level 0", "objects": [
    {"id": "note-a", "kind": "note", "name": "Letter", "at": [0, 0, 0],
     "set": {"model": "a.glb", "text": ["One.", "[new_page]", "Two."]}}]}"#;

struct Table {
    objects: Objects,
    world: World,
    meters: Meters,
    items: Rc<Items>,
}

fn items() -> Items {
    let mut items = Items::default();
    let mut bandage = Item::new("bandage", "a.glb");
    bandage.gives = vec![Gives {
        meter: "health".to_string(),
        by: Hundredths::whole(30),
    }];
    bandage.made_from = vec![Pair::new(["cloth", "cloth"], &[]).unwrap()];
    let mut cloth = Item::new("cloth", "a.glb");
    cloth.at_most = 6;
    let mut fuse = Item::new("fuse", "a.glb");
    fuse.can_drop = false;
    let mut flask = Item::new("flask", "a.glb");
    flask.run = "pour".to_string();
    for (name, item) in [
        ("bandage", bandage),
        ("cloth", cloth),
        ("fuse", fuse),
        ("flask", flask),
    ] {
        items.add(name, item).unwrap();
    }
    items
}

fn open(reading: WhileReading) -> Table {
    let kinds = Kinds::engine();
    let level = Level::read(&kinds, LEVEL.as_bytes()).unwrap();
    let mut health = Meter::new("Health");
    health.starts_at = Hundredths::whole(50);
    let mut meters = Meters::default();
    meters.add("health", health).unwrap();
    let items = items();
    let mut world = World::new();
    world.register::<Pack>();
    world.register::<Journal>();
    world.register::<MeterStates>();
    let player = world.spawn();
    let mut pack = Pack::default();
    for (name, count) in [("cloth", 4), ("fuse", 1), ("flask", 1)] {
        pack.take(&items, name, count, 20);
    }
    world.insert(player, pack).unwrap();
    world.insert(player, Journal::default()).unwrap();
    world
        .insert(player, MeterStates::at_start(&meters))
        .unwrap();
    let setup = Setup {
        level: &level,
        kinds: &kinds,
        reading,
        saving: Saving::Places,
        sound_ticks: &|_| None,
        animation_ticks: &|_, _| None,
        tree_text: &|_| None,
        machines: &Default::default(),
        nowhere: &Default::default(),
        file: "levels/a.level.json",
        items: &items,
    };
    let objects = Objects::open(&setup, &mut world).unwrap();
    Table {
        objects,
        world,
        meters,
        items: Rc::new(items),
    }
}

impl Table {
    fn rows(&self) -> Vec<Held> {
        self.world.query::<Pack>()[0].1.rows().to_vec()
    }

    fn row(&self, item: &str) -> usize {
        self.rows().iter().position(|row| row.item == item).unwrap()
    }

    fn count(&self, item: &str) -> u32 {
        self.world.query::<Pack>()[0].1.count_of(item)
    }

    fn health(&self) -> Hundredths {
        let states = self.world.query::<MeterStates>();
        states[0].1.get("health").unwrap().value()
    }

    fn use_it(&mut self, item: &str) {
        let row = self.row(item);
        self.objects
            .use_carried(&mut self.world, &self.meters, row, Location::default());
    }

    fn drop_it(&mut self, item: &str) {
        let row = self.row(item);
        self.objects
            .drop_carried(&mut self.world, row, Location::default());
    }

    fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        self.objects.hash_into(&mut hasher);
        hasher.finish()
    }
}

#[test]
fn the_open_pack_stops_the_world_or_only_the_player() {
    for (reading, stops) in [(WhileReading::Stops, true), (WhileReading::GoesOn, false)] {
        let mut table = open(reading);
        let before = table.hash();
        assert!(table.objects.put_on_screen(&table.world, OnScreen::Pack));
        assert!(table.objects.is_reading());
        assert_eq!(table.objects.stands_still(), stops);
        assert_ne!(table.hash(), before);
        assert!(table.objects.close_the_screen());
        assert_eq!(table.hash(), before);
    }
}

#[test]
fn an_item_moves_its_meter_once_and_is_kept_when_nothing_would_change() {
    let mut table = open(WhileReading::Stops);
    let cloth = table.row("cloth");
    let refused =
        table
            .objects
            .combine_carried(&mut table.world, (cloth, cloth), Location::default());
    assert_eq!((refused, table.count("cloth")), (None, 2));
    table.use_it("bandage");
    assert_eq!(table.health(), Hundredths::whole(80));
    assert_eq!(table.count("bandage"), 0);
    let cloth = table.row("cloth");
    table
        .objects
        .combine_carried(&mut table.world, (cloth, cloth), Location::default());
    table.use_it("bandage");
    let row = table.world.query_mut::<Pack>();
    for (_, pack) in row {
        assert_eq!(pack.take(&table.items, "bandage", 1, 20), 1);
    }
    assert_eq!(table.health(), Hundredths::whole(100));
    table.use_it("bandage");
    assert_eq!(table.count("bandage"), 1);
}

#[test]
fn an_item_with_a_function_closes_the_pack_and_one_with_nothing_says_so() {
    let mut table = open(WhileReading::Stops);
    table.objects.put_on_screen(&table.world, OnScreen::Pack);
    table.use_it("fuse");
    assert_eq!(table.objects.said(), Some("That is of no use by itself."));
    assert_eq!(table.objects.on_screen(), Some(OnScreen::Pack));
    table.use_it("flask");
    assert_eq!(table.objects.on_screen(), None);
    let calls: Vec<&str> = table
        .objects
        .put_off()
        .map(|call| call.function.as_str())
        .collect();
    assert_eq!(calls, ["pour"]);
}

#[test]
fn what_is_dropped_lies_there_after_a_load_and_is_taken_again() {
    let mut table = open(WhileReading::Stops);
    table.drop_it("fuse");
    assert_eq!(table.count("fuse"), 1);
    let before = table.hash();
    table.drop_it("cloth");
    table.drop_it("flask");
    assert_eq!((table.count("cloth"), table.count("flask")), (3, 0));
    assert_eq!(table.objects.drawn(&table.world).count(), 3);
    let hash = table.hash();
    let mut parts = Parts::default();
    table.objects.save(&mut parts).unwrap();
    let mut loaded = open(WhileReading::Stops);
    loaded.objects.load(&mut parts, &loaded.world).unwrap();
    parts.finish().unwrap();
    assert_eq!(loaded.hash(), hash);
    for id in ["drop:1", "drop:2"] {
        table.objects.use_object(&mut table.world, id);
    }
    assert_eq!((table.count("cloth"), table.count("flask")), (4, 1));
    assert_eq!(table.hash(), before);
}

#[test]
fn only_a_page_that_was_read_can_be_read_again() {
    let mut table = open(WhileReading::Stops);
    let first = OnScreen::Page(0);
    assert!(!table.objects.put_on_screen(&table.world, first));
    table.objects.use_object(&mut table.world, "note-a");
    table.objects.use_object(&mut table.world, "note-a");
    assert!(!table.objects.is_reading());
    assert!(table.objects.put_on_screen(&table.world, first));
    let kinds = Kinds::engine();
    let level = Level::read(&kinds, LEVEL.as_bytes()).unwrap();
    let words = words_of_a_note(&level, &kinds, "note-a").unwrap();
    assert_eq!(words.title, "Letter");
    assert_eq!(words.text.len(), 3);
}
