use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use tickora_assets::AssetSet;
use tickora_core::rng::Rng;
use tickora_level::{Added, Lens, LevelView, NOTHING_ADDED, Source, corners};
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId, Value, Warning};
use tickora_render::{PerspectiveCamera, Rotator};

static KINDS: LazyLock<Kinds> = LazyLock::new(Kinds::engine);
static NOTHING: BTreeSet<ObjectId> = BTreeSet::new();
static ASSETS: LazyLock<AssetSet> = LazyLock::new(|| {
    let starter = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter/assets");
    AssetSet::from_folder(starter).unwrap()
});

fn id(text: &str) -> ObjectId {
    ObjectId::new(text).unwrap()
}

fn object(name: &str, at: [i16; 3]) -> Object {
    let kind = name.split('-').next().unwrap();
    Object::new(id(name), kind, at.map(Hundredths::whole))
}

fn mesh(name: &str, file: &str, at: [i16; 3]) -> Object {
    let mut mesh = object(name, at);
    let file = Value::Text(format!("meshes/{file}.glb"));
    mesh.set(&KINDS, "mesh", file).unwrap();
    mesh
}

fn level(objects: impl IntoIterator<Item = Object>) -> Level {
    let mut level = Level::new("Test");
    for object in objects {
        level.insert(&KINDS, object).unwrap();
    }
    level
}

fn source(level: &Level) -> Source<'_> {
    Source {
        level,
        kinds: &KINDS,
        assets: &ASSETS,
        hidden: &NOTHING,
        added: &NOTHING_ADDED,
    }
}

fn near(found: Option<f64>, wanted: f64) {
    let found = found.unwrap();
    assert!((found - wanted).abs() < 0.01, "{found} is not {wanted}");
}

#[test]
fn an_object_falls_to_the_highest_surface_below_it() {
    let crates = mesh("mesh-crts", "crates", [0, 0, 0]);
    let alone = level([crates.clone()]);
    let (low, high) = source(&alone).extent(&id("mesh-crts")).unwrap();
    assert!(high[2] > 20.0 && low[2].abs() < 2.0, "{low:?} {high:?}");
    let floor = mesh("mesh-flr1", "floor", [0, 0, 0]);
    let floor_top = {
        let alone = level([floor.clone()]);
        source(&alone).extent(&id("mesh-flr1")).unwrap().1[2]
    };
    let room = level([
        floor,
        crates,
        mesh("mesh-high", "flask", [90, 90, 300]),
        object("point_light-lamp", [90, -90, 150]),
        object("point_light-away", [5000, 0, 150]),
    ]);
    let room = source(&room);
    let (bottom, _) = room.extent(&id("mesh-high")).unwrap();
    near(room.fall(&id("mesh-high")), bottom[2] - floor_top);
    near(room.fall(&id("point_light-lamp")), 150.0 - floor_top);
    assert_eq!(room.fall(&id("point_light-away")), None);
    assert_eq!(room.fall(&id("mesh-gone")), None);
}

#[test]
fn an_object_sunk_into_the_floor_comes_up_and_one_at_rest_stays() {
    let floor = mesh("mesh-flr1", "floor", [0, 0, 0]);
    for start in [-20, 40] {
        let mut barrels = mesh("mesh-brls", "barrels", [0, 0, start]);
        let sunk = level([floor.clone(), barrels.clone()]);
        let fall = source(&sunk).fall(&id("mesh-brls")).unwrap();
        assert_eq!(fall < 0.0, start < 0, "{fall}");
        barrels.at[2] = Hundredths::nearest(f64::from(start) - fall).unwrap();
        let rested = level([floor.clone(), barrels]);
        near(source(&rested).fall(&id("mesh-brls")), 0.0);
    }
}

#[test]
fn a_hidden_floor_holds_nothing() {
    let room = level([
        mesh("mesh-flr1", "floor", [0, 0, 0]),
        mesh("mesh-high", "flask", [0, 0, 300]),
    ]);
    let hidden = BTreeSet::from([id("mesh-flr1")]);
    let hiding = Source {
        hidden: &hidden,
        ..source(&room)
    };
    assert_eq!(hiding.fall(&id("mesh-high")), None);
}

#[test]
fn the_corners_of_an_area_turn_with_it() {
    let mut area = object("area-door", [100, 0, 50]);
    let size = [200, 100, 60].map(Hundredths::whole);
    area.set(&KINDS, "size", Value::Vector(size)).unwrap();
    area.turn[1] = Hundredths::whole(90);
    let room = level([area.clone()]);
    let (low, high) = source(&room).extent(&id("area-door")).unwrap();
    for (found, wanted) in [(low, [50.0, -100.0, 20.0]), (high, [150.0, 100.0, 80.0])] {
        for axis in 0..3 {
            assert!((found[axis] - wanted[axis]).abs() < 1e-9, "{found:?}");
        }
    }
    assert!(corners(&area, source(&room)).is_some());
    let lamp = object("point_light-lamp", [0, 0, 0]);
    assert_eq!(corners(&lamp, source(&room)), None);
}

#[test]
fn what_a_game_adds_is_drawn_found_and_stood_on_as_part_of_its_object() {
    let floor = level([mesh("mesh-flr1", "floor", [0, 0, 0])]);
    let floor = source(&floor).parts().meshes.remove(0).1;
    let mut beside = floor.clone();
    beside.location = [200.0, 0.0, 0.0];
    let mut group = object("prefab-room", [0, 0, 0]);
    let file = Value::Text("prefabs/room.prefab.json".to_string());
    group.set(&KINDS, "file", file).unwrap();
    let room = level([group, mesh("mesh-high", "flask", [200, 0, 300])]);
    assert_eq!(source(&room).fall(&id("mesh-high")), None);
    let bare = source(&room).parts();
    assert!(bare.warnings[0].reason.contains("not drawn"));
    let own = Warning {
        object: None,
        reason: "it is damp".to_string(),
    };
    let added = Added {
        meshes: BTreeMap::from([(id("prefab-room"), vec![floor, beside])]),
        warnings: vec![own.clone()],
        ..Added::default()
    };
    let room = Source {
        added: &added,
        ..source(&room)
    };
    let down = Rotator::new(-90.0, 0.0, 0.0);
    let camera = PerspectiveCamera::new([200.0, 60.0, 600.0], down, 60.0).unwrap();
    let view = LevelView::new(room, Lens::new(camera, 200, 200));
    assert_eq!(view.scene().instances.len(), 3);
    assert_eq!(view.warnings(), [own]);
    assert_eq!(view.object_at([100.0, 100.0]), Some(id("prefab-room")));
    near(room.fall(&id("mesh-high")), 300.0);
    let (low, high) = room.extent(&id("prefab-room")).unwrap();
    assert_eq!([low[0], high[0]].map(f64::round), [-100.0, 300.0]);
    let hidden = BTreeSet::from([id("prefab-room")]);
    let hiding = Source {
        hidden: &hidden,
        ..room
    };
    assert_eq!(hiding.parts().meshes.len(), 1);
    assert_eq!(hiding.fall(&id("mesh-high")), None);
}

fn heap(count: usize, side: u32) -> Level {
    let mut rng = Rng::from_seed(41);
    let mut place = move |span: u32| i16::try_from(rng.below(span)).unwrap();
    let floor = mesh("mesh-flr1", "floor", [0, 0, 0]);
    let things = (0..count).map(move |at| {
        let file = ["crates", "flask", "barrels"][at % 3];
        let mut thing = mesh(
            &format!("mesh-{at:04}"),
            file,
            [place(side), place(side), place(900) + 30],
        );
        thing.turn[1] = Hundredths::whole(place(360));
        thing
    });
    level([floor].into_iter().chain(things))
}

#[test]
fn dropping_together_ends_like_dropping_one_after_the_other_from_below() {
    let mut one_by_one = heap(40, 180);
    let ids: Vec<ObjectId> = one_by_one.objects().map(|it| it.id().clone()).collect();
    let ids = &ids[1..];
    let together = source(&one_by_one).dropped(ids);
    assert!(together.len() > 30);
    let mut order: Vec<&ObjectId> = ids.iter().collect();
    let low = |id: &&ObjectId| source(&one_by_one).extent(id).unwrap().0[2];
    order.sort_by(|one, other| low(one).total_cmp(&low(other)));
    let mut expected = Vec::new();
    for id in order {
        let Some(fall) = source(&one_by_one).fall(id) else {
            continue;
        };
        let objects = one_by_one.objects().cloned().map(|mut object| {
            if object.id() == id {
                let z = Hundredths::nearest(object.at[2].to_f64() - fall).unwrap();
                object.at[2] = z;
                expected.push((id.clone(), object.at));
            }
            object
        });
        one_by_one = level(objects.collect::<Vec<_>>());
    }
    assert_eq!(together, expected);
}

#[test]
fn a_thousand_objects_are_dropped_without_a_long_wait() {
    let heap = heap(1000, 3000);
    let ids: Vec<ObjectId> = heap.objects().map(|it| it.id().clone()).collect();
    let start = Instant::now();
    let dropped = source(&heap).dropped(&ids[1..]);
    let took = start.elapsed();
    println!("{} objects dropped in {took:?}", dropped.len());
    let limit = if cfg!(debug_assertions) { 20 } else { 2 };
    assert!(took < Duration::from_secs(limit), "it took {took:?}");
}

#[test]
fn the_marks_that_no_mesh_hides_are_those_a_ray_reaches_first() {
    let mut rng = Rng::from_seed(7);
    let mut crowd = heap(400, 1500);
    for lamp in 0..150 {
        let mut place = |span: u32| i16::try_from(rng.below(span)).unwrap();
        let at = [place(1500), place(1500), place(700)];
        let lamp = object(&format!("point_light-{lamp:04}"), at);
        crowd.insert(&KINDS, lamp).unwrap();
    }
    let turn = Rotator::new(-15.0, 45.0, 0.0);
    let camera = PerspectiveCamera::new([-300.0, -300.0, 700.0], turn, 90.0).unwrap();
    let view = LevelView::new(source(&crowd), Lens::new(camera, 640, 360));
    let mut marks: Vec<_> = view.marks().iter().collect();
    marks.sort_by(|one, other| one.depth.total_cmp(&other.depth));
    let is_mark = |id: &ObjectId| view.marks().iter().any(|mark| mark.id == *id);
    let reached: Vec<&ObjectId> = marks
        .iter()
        .take(100)
        .filter(|mark| {
            let hits = view.under(mark.centre);
            let mut before = hits.iter().take_while(|hit| hit.id != mark.id);
            before.all(|hit| is_mark(&hit.id))
        })
        .map(|mark| &mark.id)
        .collect();
    let found = view.nearest_unhidden_marks(100);
    let found: Vec<&ObjectId> = found.iter().map(|mark| &mark.id).collect();
    assert_eq!(found, reached);
    assert!((10..90).contains(&found.len()), "{}", found.len());
    let quickest = |work: &dyn Fn()| {
        let times = (0..5).map(|_| {
            let start = Instant::now();
            work();
            start.elapsed()
        });
        times.min().unwrap()
    };
    let all = quickest(&|| assert!(!view.nearest_unhidden_marks(100).is_empty()));
    let one_by_one = quickest(&|| {
        for mark in &marks[..100] {
            assert!(!view.under(mark.centre).is_empty());
        }
    });
    println!("100 marks: {all:?} together, {one_by_one:?} one by one");
    assert!(all * 3 < one_by_one, "{all:?} and {one_by_one:?}");
}
