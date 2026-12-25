use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tickora_assets::{AssetSet, Folder};
use tickora_collision::{Built, build};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_physics::{
    Channel, CollisionProfile, PhysicalMaterial, PhysicsWorld, Placement, QueryParams, Shape,
};
use tickora_project::{
    COLLISION_PROFILES, Hundredths, Kinds, Level, Object, ObjectId, PHYSICAL_MATERIALS, Value,
};
use tickora_render::MeshInstance;

const STARTER_ROOM: u64 = 414_817_642_754_801_946;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures() -> Folder {
    Folder::open(repository().join("assets/gen/render_fixtures")).unwrap()
}

fn cm(value: f64) -> Fx {
    Fx::from_ratio((value * 100.0).round() as i64, 100)
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location::new(cm(x), cm(y), cm(z))
}

fn places(values: [f64; 3]) -> [Hundredths; 3] {
    values.map(|value| Hundredths::nearest(value).unwrap())
}

struct Room {
    kinds: Kinds,
    level: Level,
    rng: Rng,
}

impl Room {
    fn new() -> Room {
        Room {
            kinds: Kinds::engine(),
            level: Level::new("Room"),
            rng: Rng::from_seed(23),
        }
    }

    fn put(
        &mut self,
        mesh: &str,
        place: [f64; 3],
        turn: [f64; 3],
        set: &[(&str, Value)],
    ) -> ObjectId {
        let id = self.level.fresh_id("mesh", &mut self.rng);
        let mut object = Object::new(id.clone(), "mesh", places(place));
        object.turn = places(turn);
        object.name = "Thing".to_string();
        let mesh = ("mesh", Value::Text(mesh.to_string()));
        for (name, value) in [mesh].iter().chain(set) {
            object.set(&self.kinds, name, value.clone()).unwrap();
        }
        self.level.insert(&self.kinds, object).unwrap();
        id
    }

    fn build(&self, assets: &Folder) -> Built {
        build(&self.level, &self.kinds, assets)
    }

    fn world(&self, assets: &Folder) -> PhysicsWorld {
        let built = self.build(assets);
        assert_eq!(built.faults, []);
        let mut world = PhysicsWorld::new();
        world.set_level(Some(built.level)).unwrap();
        world
    }
}

fn word(text: &str) -> Value {
    Value::Text(text.to_string())
}

fn on(channel: Channel) -> QueryParams<'static> {
    QueryParams::on(channel)
}

#[test]
fn the_editor_offers_the_materials_and_profiles_that_physics_knows() {
    let materials: Vec<&str> = PhysicalMaterial::names().collect();
    let profiles: Vec<&str> = CollisionProfile::names().collect();
    assert_eq!(materials, PHYSICAL_MATERIALS);
    assert_eq!(profiles, COLLISION_PROFILES);
}

#[test]
fn the_cube_of_the_audit_stops_a_body_as_wide_as_the_player() {
    for way in ["auto", "triangles", "convex", "box"] {
        let mut room = Room::new();
        let id = room.put(
            "meshes/cube.glb",
            [500.0, 0.0, 0.0],
            [0.0; 3],
            &[("collision", word(way))],
        );
        let world = room.world(&fixtures());
        let player = Shape::Capsule {
            radius: cm(35.0),
            half_height: cm(80.0),
        };
        let from = Placement::at(at(150.0, 0.0, 81.0));
        let to = at(750.0, 0.0, 81.0);
        let hit = world
            .sweep(&player, from, to, &on(Channel::Characters))
            .unwrap()
            .unwrap_or_else(|| panic!("{way}: walked through"));
        let reached = 150.0 + hit.distance.to_f64();
        assert!((reached - 415.0).abs() < 1.0, "{way}: {reached}");
        let name = world.part_name(hit.part.unwrap()).unwrap();
        assert_eq!(name, format!("{id} (Thing)"));
    }
}

#[test]
fn none_lets_everything_through_and_characters_only_lets_things_through() {
    let mut room = Room::new();
    let none = [("collision", word("none"))];
    let fence = [("collision_profile", word("characters_only"))];
    room.put("meshes/cube.glb", [200.0, 0.0, 0.0], [0.0; 3], &none);
    room.put("meshes/cube.glb", [500.0, 0.0, 0.0], [0.0; 3], &fence);
    let world = room.world(&fixtures());
    let trace = |channel| world.line_trace(at(0.0, 0.0, 50.0), at(900.0, 0.0, 50.0), &on(channel));
    let hit = trace(Channel::Characters).unwrap();
    assert!((hit.at.x.to_f64() - 450.0).abs() < 0.1, "{hit:?}");
    assert_eq!(trace(Channel::Bodies), None);
}

#[test]
fn what_is_solid_lies_where_the_picture_is() {
    let assets = fixtures();
    let set = AssetSet::load_what_works(&assets);
    let marker = set
        .mesh_in(&tickora_assets::AssetPath::new("meshes/marker.glb").unwrap())
        .unwrap();
    let mut rng = Rng::from_seed(9);
    for round in 0..60 {
        let mut pick = |most: u32| f64::from(rng.below(2 * most * 100)) / 100.0 - f64::from(most);
        let place = [pick(3_000), pick(3_000), pick(500)];
        let turn = [pick(360), pick(360), pick(360)];
        let scale = 0.5 + (pick(100).abs() / 100.0 * 100.0).round() / 100.0;
        let mut room = Room::new();
        let set = [("scale", Value::Fixed(Hundredths::nearest(scale).unwrap()))];
        room.put("meshes/marker.glb", place, turn, &set);
        let world = room.world(&assets);
        let mut drawn = MeshInstance::new(marker.clone(), place);
        drawn.rotation = tickora_render::Rotator::new(turn[0], turn[1], turn[2]);
        drawn.scale = scale;
        let model = drawn.model();
        let mut checked = 0;
        for part in &marker.primitives {
            for corners in part.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|corner| {
                    let [x, y, z] = part.positions[corners[corner] as usize].map(f64::from);
                    let [x, y, z, _] = model.apply([x, y, z, 1.0]);
                    [x, y, z]
                });
                let middle = [0, 1, 2].map(|axis| (a[axis] + b[axis] + c[axis]) / 3.0);
                let (u, v) = (
                    [0, 1, 2].map(|axis| b[axis] - a[axis]),
                    [0, 1, 2].map(|axis| c[axis] - a[axis]),
                );
                let normal = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let length = normal.iter().map(|part| part * part).sum::<f64>().sqrt();
                let out = |by: f64| {
                    let [x, y, z] = [0, 1, 2].map(|axis| middle[axis] + normal[axis] / length * by);
                    at(x, y, z)
                };
                let hit = world
                    .line_trace(out(3.0), out(-3.0), &on(Channel::Sight))
                    .unwrap_or_else(|| panic!("round {round}: nothing at {middle:?}"));
                assert!(
                    (hit.distance.to_f64() - 3.0).abs() < 0.25,
                    "round {round}: {hit:?} for {middle:?}"
                );
                checked += 1;
            }
        }
        assert_eq!(checked, 24);
    }
}

fn model(nodes: &str) -> String {
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
        "nodes":[{nodes}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],
        "buffers":[{{"uri":"cube.bin","byteLength":168}}],
        "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":96}},{{"buffer":0,"byteOffset":96,"byteLength":72}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[-0.5,-0.5,-0.5],"max":[0.5,0.5,0.5]}},
        {{"bufferView":1,"componentType":5123,"count":36,"type":"SCALAR"}}]}}"#
    )
}

fn cube_data() -> Vec<u8> {
    let corners = (0..8).flat_map(|corner| {
        [0, 1, 2].map(|axis| {
            if corner >> axis & 1 == 1 {
                0.5f32
            } else {
                -0.5
            }
        })
    });
    let sides: [[u16; 4]; 6] = [
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ];
    let indices = sides
        .iter()
        .flat_map(|[a, b, c, d]| [*a, *b, *c, *a, *c, *d]);
    corners
        .flat_map(f32::to_le_bytes)
        .chain(indices.flat_map(u16::to_le_bytes))
        .collect()
}

struct Shelf(PathBuf);

impl Shelf {
    fn new(name: &str, models: &[(&str, &str)]) -> Shelf {
        let folder =
            std::env::temp_dir().join(format!("tickora-collision-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("meshes")).unwrap();
        fs::write(folder.join("meshes/cube.bin"), cube_data()).unwrap();
        for (file, text) in models {
            fs::write(folder.join("meshes").join(file), text).unwrap();
        }
        Shelf(folder)
    }

    fn open(&self) -> Folder {
        Folder::open(&self.0).unwrap()
    }
}

impl Drop for Shelf {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn shapes_named_in_the_model_replace_its_triangles() {
    let quarter = std::f32::consts::FRAC_1_SQRT_2;
    let under = |shape: &str| model(&format!(r#"{{"mesh":0,"children":[1]}},{shape}"#));
    let long = under(r#"{"mesh":0,"name":"UBX_plank","scale":[4,1,1]}"#);
    let turned = under(&format!(
        r#"{{"mesh":0,"name":"UCP_post","scale":[1,4,1],"rotation":[0,0,{quarter},{quarter}]}}"#
    ));
    let ball = under(r#"{"mesh":0,"name":"USP_ball","scale":[4,4,4]}"#);
    let hull = under(r#"{"mesh":0,"name":"UCX_hull","scale":[4,1,1]}"#);
    let shelf = Shelf::new(
        "named",
        &[
            ("box.gltf", &long),
            ("capsule.gltf", &turned),
            ("ball.gltf", &ball),
            ("hull.gltf", &hull),
        ],
    );
    for (file, piece) in [
        ("box", "UBX_plank"),
        ("capsule", "UCP_post"),
        ("ball", "USP_ball"),
        ("hull", "UCX_hull"),
    ] {
        let mut room = Room::new();
        let mesh = format!("meshes/{file}.gltf");
        let id = room.put(&mesh, [1_000.0, 0.0, 0.0], [0.0, 90.0, 0.0], &[]);
        let world = room.world(&shelf.open());
        let ahead = world
            .line_trace(
                at(1_000.0, 900.0, 0.0),
                at(1_000.0, 0.0, 0.0),
                &on(Channel::Sight),
            )
            .unwrap();
        assert!(
            (ahead.at.y.to_f64() - 200.0).abs() < 0.1,
            "{file}: {ahead:?}"
        );
        let name = world.part_name(ahead.part.unwrap()).unwrap();
        assert_eq!(name, format!("{id} (Thing), {piece}"));
        room.level
            .object_mut(&id)
            .unwrap()
            .set(&room.kinds, "collision", word("triangles"))
            .unwrap();
        let drawn = room
            .world(&shelf.open())
            .line_trace(
                at(1_000.0, 900.0, 0.0),
                at(1_000.0, 0.0, 0.0),
                &on(Channel::Sight),
            )
            .unwrap();
        assert!(
            (drawn.at.y.to_f64() - 50.0).abs() < 0.1,
            "{file}: {drawn:?}"
        );
    }
}

#[test]
fn every_bad_object_is_named_and_the_rest_is_built() {
    let alone = |shape: &str| model(shape);
    let shelf = Shelf::new(
        "bad",
        &[
            ("good.gltf", &alone(r#"{"mesh":0}"#)),
            (
                "egg.gltf",
                &alone(r#"{"mesh":0,"name":"USP_egg","scale":[1,2,1]}"#),
            ),
            (
                "pill.gltf",
                &alone(r#"{"mesh":0,"name":"UCP_pill","scale":[1,3,2]}"#),
            ),
            (
                "sheet.gltf",
                &alone(r#"{"mesh":0,"name":"UBX_sheet","scale":[1,0,1]}"#),
            ),
            ("flat.gltf", &alone(r#"{"mesh":0,"scale":[1,0,0]}"#)),
            ("junk.gltf", "junk"),
        ],
    );
    let mut room = Room::new();
    let good = room.put("meshes/good.gltf", [0.0; 3], [0.0; 3], &[]);
    let mut wanted = BTreeSet::new();
    for (file, words) in [
        ("egg.gltf", "USP_egg: is a ball scaled more one way"),
        ("pill.gltf", "UCP_pill: is a capsule scaled more one way"),
        ("sheet.gltf", "UBX_sheet: is flat"),
        ("flat.gltf", "no triangle with an area"),
        ("junk.gltf", "junk.gltf"),
        ("gone.gltf", "does not exist"),
    ] {
        let id = room.put(&format!("meshes/{file}"), [300.0, 0.0, 0.0], [0.0; 3], &[]);
        wanted.insert((format!("{id} (Thing)"), words));
    }
    let built = room.build(&shelf.open());
    assert_eq!(built.faults.len(), wanted.len(), "{:?}", built.faults);
    for (part, words) in wanted {
        let found = built.faults.iter().find(|fault| fault.part == part);
        let reason = &found.unwrap_or_else(|| panic!("{part}")).reason;
        assert!(reason.contains(words), "{part}: {reason}");
    }
    assert_eq!(built.level.part_names(), [format!("{good} (Thing)")]);
}

#[test]
fn the_empty_room_of_the_starter_is_solid_and_builds_to_the_same_bytes() {
    let starter = repository().join("templates/starter");
    let kinds = Kinds::engine();
    let text = fs::read(starter.join("levels/empty_room.level.json")).unwrap();
    let level = Level::read(&kinds, &text).unwrap();
    let assets = Folder::open(starter.join("assets")).unwrap();
    let built = build(&level, &kinds, &assets);
    assert_eq!(built.faults, []);
    assert!(built.level.triangle_count() > 1_000);
    let fingerprint = built.level.fingerprint();
    let mut world = PhysicsWorld::new();
    world.set_level(Some(built.level)).unwrap();
    for (x, y) in [(150.0, 150.0), (400.0, 300.0), (650.0, 550.0)] {
        let hit = world
            .line_trace(at(x, y, 100.0), at(x, y, -100.0), &on(Channel::Characters))
            .unwrap();
        assert!(hit.at.z.to_f64().abs() < 12.0, "{hit:?}");
    }
    for (x, y) in [
        (-900.0, 300.0),
        (1_700.0, 300.0),
        (400.0, -900.0),
        (400.0, 1_700.0),
    ] {
        let wall = world.line_trace(
            at(400.0, 300.0, 120.0),
            at(x, y, 120.0),
            &on(Channel::Sight),
        );
        assert!(wall.is_some(), "no wall towards {x} {y}");
    }
    assert_eq!(fingerprint, STARTER_ROOM);
    let kept = fs::read(starter.join("levels/empty_room.tkc")).unwrap();
    let kept = tickora_collision::SolidFile::from_bytes(&kept).unwrap();
    let renew = "run cargo run --release -p tickora-collision -- templates/starter";
    assert_eq!(kept.level.fingerprint(), STARTER_ROOM, "{renew}");
    let stamp = tickora_collision::stamp(&level, &kinds, &assets);
    assert_eq!(kept.stamp, stamp, "{renew}");
}

#[test]
fn a_changed_level_or_model_renews_the_file_and_an_unchanged_one_does_not() {
    let shelf = Shelf::new(
        "renew",
        &[("a.gltf", &model(r#"{"mesh":0,"name":"Cube"}"#))],
    );
    let assets = shelf.open();
    let file = shelf.0.join("room.tkc");
    let mut room = Room::new();
    let opened =
        |room: &Room| tickora_collision::open(Some(&file), &room.level, &room.kinds, &assets);
    assert!(!opened(&room).renewed && !file.exists());
    room.put(
        "meshes/a.gltf",
        [0.0; 3],
        [0.0; 3],
        &[("collision", word("none"))],
    );
    assert!(!opened(&room).renewed && !file.exists());
    let id = room.put("meshes/a.gltf", [200.0, 0.0, 0.0], [0.0; 3], &[]);
    let first = opened(&room);
    assert!(first.renewed && first.notes.is_empty() && file.exists());
    let again = opened(&room);
    assert!(!again.renewed);
    assert_eq!(again.level.to_bytes(), first.level.to_bytes());

    let mut moved = room
        .level
        .objects()
        .find(|one| *one.id() == id)
        .unwrap()
        .clone();
    moved.at = places([300.0, 0.0, 0.0]);
    room.level.remove(&id).unwrap();
    room.level.insert(&room.kinds, moved).unwrap();
    let after = opened(&room);
    assert!(after.renewed && after.level.to_bytes() != first.level.to_bytes());
    assert!(!opened(&room).renewed);

    let mut data = cube_data();
    data[..4].copy_from_slice(&(-0.75f32).to_le_bytes());
    fs::write(shelf.0.join("meshes/cube.bin"), data).unwrap();
    assert!(opened(&room).renewed && !opened(&room).renewed);

    fs::write(&file, b"TKS0 cut short").unwrap();
    assert!(opened(&room).renewed && !opened(&room).renewed);
    fs::remove_file(shelf.0.join("meshes/a.gltf")).unwrap();
    let broken = opened(&room);
    assert!(broken.notes[0].contains(id.as_str()), "{:?}", broken.notes);
}
