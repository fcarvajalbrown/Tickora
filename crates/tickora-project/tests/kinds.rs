use std::fs;
use std::path::PathBuf;

use tickora_project::{
    Hundredths, Kind, Kinds, Level, Object, ObjectId, ProjectFolder, Type, Unit, Value,
};

const LEVEL: &str = "levels/cellar.level.json";
const DOOR_FILE: &str = "kinds/iron_door.kind.json";
const IRON_DOOR: &str = r#"{
  "format": "tickora-kind 0",
  "name": "iron_door",
  "help": "The heavy doors of the lower level",
  "from": "door",
  "set": {
    "model": "meshes/iron_door.glb",
    "creature": "stops",
    "swing_time": 2.5,
    "open_sound": "audio/iron_door_open.wav"
  },
  "on": [
    {"when": "tried_locked", "run": "rattle"}
  ]
}
"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let folder = std::env::temp_dir().join(format!("tickora-kinds-{}", std::process::id()));
        let scratch = Scratch(folder.join(name));
        let _ = fs::remove_dir_all(&scratch.0);
        scratch.write(
            "tickora.json",
            r#"{"format": "tickora-project 0", "name": "Mine"}"#,
        );
        scratch
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, file: &str) -> Vec<u8> {
        fs::read(self.0.join(file)).unwrap()
    }

    fn open(&self) -> (ProjectFolder, tickora_project::Project) {
        ProjectFolder::open(&self.0, Kinds::engine()).unwrap()
    }

    fn warnings(&self) -> Vec<String> {
        let (folder, _) = self.open();
        folder.warnings().iter().map(ToString::to_string).collect()
    }

    fn kind(&self, text: &str) -> Result<Kind, String> {
        let file = "kinds/thing.kind.json";
        self.write(file, text);
        let (folder, project) = self.open();
        match (project.kinds().get("thing"), folder.warnings()) {
            (Some(kind), []) => Ok(kind.clone()),
            (_, warnings) => Err(warnings[0].reason.clone()),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn whole(number: i16) -> [Hundredths; 3] {
    [Hundredths::whole(number); 3]
}

fn cellar(kinds: &Kinds) -> Level {
    let mut level = Level::new("Cellar");
    let id = ObjectId::new("iron_door-n7qe").unwrap();
    let mut door = Object::new(id, "iron_door", whole(3));
    door.set(kinds, "width", Value::Fixed(Hundredths::whole(90)))
        .unwrap();
    level.insert(kinds, door).unwrap();
    level
}

#[test]
fn a_kind_of_the_project_has_what_its_base_has_and_its_own_defaults() {
    let scratch = Scratch::new("iron_door");
    scratch.write(DOOR_FILE, IRON_DOOR);
    let (folder, project) = scratch.open();
    assert_eq!(folder.warnings(), []);
    let kinds = project.kinds();
    let (door, iron) = (kinds.get("door").unwrap(), kinds.get("iron_door").unwrap());
    assert_eq!((iron.base(), door.base()), ("door", "door"));
    assert_eq!(iron.help(), "The heavy doors of the lower level");
    assert_eq!(iron.events(), door.events());
    assert_eq!(iron.actions(), door.actions());
    assert_eq!(iron.readings(), door.readings());
    let default = |name: &str| iron.setting(name).unwrap().default.clone();
    let slow = Hundredths::new(250).map(Value::Fixed);
    assert_eq!(default("swing_time"), slow);
    assert_eq!(default("creature"), Some(Value::Text("stops".to_string())));
    assert_eq!(default("width"), door.setting("width").unwrap().default);
    let object = Object::new(ObjectId::new("a").unwrap(), "iron_door", whole(0));
    let runs: Vec<&str> = object.lines(kinds).map(|line| line.run()).collect();
    assert_eq!(runs, ["rattle"]);
}

#[test]
fn without_its_file_a_kind_is_unknown_and_the_level_stays_byte_for_byte() {
    let scratch = Scratch::new("deleted");
    scratch.write(DOOR_FILE, IRON_DOOR);
    let level = cellar(scratch.open().1.kinds()).write();
    scratch.write(LEVEL, &level);
    let (folder, project) = scratch.open();
    let file = project.levels().next().unwrap().0.clone();
    assert_eq!(project.level(&file).unwrap().warnings(project.kinds()), []);
    let copy = Scratch::new("copied");
    folder.write_copy(&project, &copy.0).unwrap();
    assert_eq!(copy.read(DOOR_FILE), IRON_DOOR.as_bytes());

    fs::remove_file(scratch.0.join(DOOR_FILE)).unwrap();
    let (mut folder, mut project) = scratch.open();
    let said = project.level(&file).unwrap().warnings(project.kinds());
    assert_eq!(said[0].reason, "is of the unknown kind \"iron_door\"");
    assert_eq!(project.level(&file).unwrap().write(), level);
    let edit = tickora_project::Edit::NameLevel("Other".to_string());
    let edit = tickora_project::Command::new(&file, edit);
    let author = tickora_project::Author::Person;
    project.run(author, "Name", vec![edit]).unwrap();
    folder.save(&project).unwrap();
    let named = level.replace("\"Cellar\"", "\"Other\"");
    assert_eq!(scratch.read(LEVEL), named.as_bytes());
    project.undo();
    folder.save(&project).unwrap();
    assert_eq!(scratch.read(LEVEL), level.as_bytes());
}

#[test]
fn a_key_a_creature_and_a_door_of_the_project_count_as_what_they_are_built_on() {
    let scratch = Scratch::new("bases");
    scratch.write(DOOR_FILE, IRON_DOOR);
    let small = |name: &str, from: &str, set: &str| {
        format!(
            r#"{{"format": "tickora-kind 0", "name": "{name}", "from": "{from}", "set": {{{set}}}}}"#
        )
    };
    scratch.write(
        "kinds/brass_key.kind.json",
        &small("brass_key", "key", r#""model": "a.glb""#),
    );
    scratch.write(
        "kinds/hound.kind.json",
        &small("hound", "creature", r#""hunt_speed": 200"#),
    );
    let (_, project) = scratch.open();
    let kinds = project.kinds();
    let mut level = Level::new("Cellar");
    let object = |id: &str, kind: &str| Object::new(ObjectId::new(id).unwrap(), kind, whole(0));
    let mut door = object("door-a", "iron_door");
    let key = Value::Text("key-a".to_string());
    door.set(kinds, "key", key).unwrap();
    door.set(kinds, "locked", Value::Flag(true)).unwrap();
    level.insert(kinds, door).unwrap();
    level.insert(kinds, object("key-a", "brass_key")).unwrap();
    assert_eq!(level.warnings(kinds), []);
    for number in 0..8 {
        let kind = ["creature", "hound"][number % 2];
        let creature = object(&format!("creature-{number}"), kind);
        level.insert(kinds, creature).unwrap();
    }
    let ninth = level.insert(kinds, object("creature-9", "hound"));
    assert!(ninth.unwrap_err().reason.contains("one too many"));
    let slow = level.warnings(kinds);
    assert_eq!(slow.len(), 4);
    assert!(slow[0].reason.contains("slower than a walking player"));
}

#[test]
fn a_kind_can_have_settings_of_its_own() {
    let scratch = Scratch::new("own");
    let text = r#"{"format": "tickora-kind 0", "name": "thing", "from": "nothing", "settings": [
        {"name": "doses", "takes": "a whole number", "min": 1, "max": 9, "default": 3, "help": "How many"},
        {"name": "reach", "takes": "a number", "unit": "centimetres", "default": 1.5},
        {"name": "mood", "takes": "the name of a choice", "choices": ["calm", "angry"]},
        {"name": "owner", "takes": "the id of an object", "kinds": ["creature"], "default": ""},
        {"name": "voice", "takes": "the path of a file", "endings": [".wav"], "default": ""}]}"#;
    let kind = scratch.kind(text).unwrap();
    assert!(!kind.is_working());
    let doses = kind.setting("doses").unwrap();
    assert_eq!(doses.takes, Type::Whole { min: 1, max: 9 });
    assert_eq!(doses.default, Some(Value::Whole(3)));
    assert_eq!(kind.setting("reach").unwrap().unit, Unit::Centimetres);
    assert_eq!(kind.setting("mood").unwrap().default, None);
    let empty = Some(Value::Text(String::new()));
    assert_eq!(kind.setting("voice").unwrap().default, empty);
}

#[test]
fn a_kind_file_with_a_mistake_is_told_and_the_project_opens() {
    let scratch = Scratch::new("mistakes");
    let kind = |rest: &str| {
        format!(r#"{{"format": "tickora-kind 0", "name": "thing", "from": "door"{rest}}}"#)
    };
    for (text, said) in [
        ("{".to_string(), "line 1"),
        (
            kind("").replace("thing", "door"),
            "door is a kind of the engine; choose another name",
        ),
        (
            kind("").replace("thing", "level"),
            "level is a word of the engine; choose another name",
        ),
        (
            kind("").replace("thing", "other"),
            "its file should be kinds/other.kind.json",
        ),
        (
            kind("").replace("\"door\"", "\"dor\""),
            "found \"dor\"; there are animated_mesh, area, arrival, box_shape, cart, checkpoint, creature, cylinder_shape",
        ),
        (
            kind("").replace("\"door\"", "\"tiles\""),
            "a map of letters, which Tickora no longer plays. Build such rooms from placed pieces",
        ),
        (
            kind(r#", "set": {"swing_time": 90}"#),
            "\"swing_time\" should be from 0.05 to 60, found 90",
        ),
        (
            kind(r#", "set": {"swing": 1}"#),
            "the kind \"thing\" has no setting \"swing\"",
        ),
        (
            kind(r#", "settings": [{"name": "width", "takes": "text"}]"#),
            "is there twice",
        ),
        (
            kind(r#", "settings": [{"name": "a", "takes": "words"}]"#),
            "the setting \"a\": \"takes\" should be one of: true or false; a whole number",
        ),
        (
            kind(r#", "on": [{"when": "entered", "run": "a"}]"#),
            "waits for \"entered\", which a thing does not have; it has opened",
        ),
        (kind(r#", "colour": 1"#), "holds an unknown \"colour\""),
    ] {
        let told = scratch.kind(&text).unwrap_err();
        assert!(told.starts_with("kinds/thing.kind.json"), "{told}");
        assert!(told.contains(said), "{told}");
    }
    assert_eq!(scratch.warnings().len(), 1);
}

const THING: &str = r#"{"id": "thing-a", "kind": "thing", "at": [0, 0, 0], "set": {"doses": 7}}"#;

fn thing_file(max: u32, more: &str) -> String {
    format!(
        r#"{{"format": "tickora-kind 0", "name": "thing", "from": "nothing", "settings": [
        {{"name": "doses", "takes": "a whole number", "min": 1, "max": {max}, "default": 3}}{more}]}}"#
    )
}

fn level_of(objects: &str) -> String {
    format!(r#"{{"format": "tickora-level 0", "objects": [{objects}]}}"#)
}

#[test]
fn a_kind_file_that_no_longer_fits_an_object_is_told_and_the_project_opens() {
    let scratch = Scratch::new("misfit");
    let file = "kinds/thing.kind.json";
    let other = "levels/attic.level.json";
    let mild = r#"{"id": "thing-b", "kind": "thing", "at": [0, 0, 0], "set": {"doses": 3}}"#;
    scratch.write(LEVEL, &level_of(THING));
    scratch.write(other, &level_of(mild));
    scratch.write(DOOR_FILE, IRON_DOOR);
    scratch.write(file, &thing_file(9, ""));
    assert_eq!(scratch.warnings(), [""; 0]);
    let mood = r#", {"name": "mood", "takes": "the name of a choice", "choices": ["calm"]}"#;
    let told = |name: &str, reason: &str| {
        format!(
            "{file} is not used, because {name} does not fit it: {reason}. Mend one of them; until then its objects are kept as they are"
        )
    };
    let low = told(LEVEL, "thing-a: \"doses\" should be from 1 to 5, found 7");
    let needs = told(
        other,
        "thing-b: has no \"mood\", which should be the name of a choice",
    );
    for (text, said) in [(thing_file(5, ""), low), (thing_file(9, mood), needs)] {
        scratch.write(file, &text);
        let (folder, project) = scratch.open();
        let warnings: Vec<String> = folder.warnings().iter().map(ToString::to_string).collect();
        assert_eq!(warnings, [said]);
        assert!(project.kinds().get("thing").is_none());
        assert!(project.kinds().get("iron_door").is_some());
        assert!(folder.unsaved(&project).is_empty());
        for (path, level) in project.levels() {
            let level = level.write();
            let doses = if path.as_str() == LEVEL { 7 } else { 3 };
            assert!(level.contains(&format!("\"doses\": {doses}")), "{level}");
        }
        let copy = Scratch::new("misfit-copy");
        folder.write_copy(&project, &copy.0).unwrap();
        assert_eq!(copy.read(file), text.as_bytes());
        assert_eq!(copy.warnings(), warnings);
    }
}

#[test]
fn a_level_that_fails_for_another_reason_still_stops_the_project() {
    let scratch = Scratch::new("not-the-kind");
    scratch.write("kinds/thing.kind.json", &thing_file(5, ""));
    for (objects, reason) in [
        (format!("{THING}, {THING}"), "thing-a: is there twice"),
        (
            format!(r#"{THING}, {{"id": "mesh-a", "kind": "mesh", "at": [0, 0, 0]}}"#),
            "mesh-a: has no \"mesh\"",
        ),
    ] {
        scratch.write(LEVEL, &level_of(&objects));
        let said = ProjectFolder::open(&scratch.0, Kinds::engine()).unwrap_err();
        assert!(said.contains(reason), "{said}");
    }
}

#[test]
fn an_object_of_a_name_the_engine_took_says_what_to_rename() {
    let scratch = Scratch::new("taken");
    let object = |kind: &str, set: &str| {
        level_of(&format!(
            r#"{{"id": "it-a", "kind": "{kind}", "at": [0, 0, 0], "set": {{{set}}}}}"#
        ))
    };
    let kind = |name: &str| {
        format!(
            "\"{name}\" is a kind of the engine now; if this object is your game's own, rename its kind here and in the game, for example to \"my_{name}\""
        )
    };
    let setting = |name: &str| {
        format!(
            "\"{name}\" is a setting of the engine now; if this one is your game's own, rename it here and in the game, for example to \"my_{name}\""
        )
    };
    for (name, set, said) in [
        ("door", "", kind("door")),
        ("key", "", kind("key")),
        ("note", "", kind("note")),
        ("sound", "", kind("sound")),
        ("lamp_oil", "", kind("lamp_oil")),
        ("animated_mesh", "", kind("animated_mesh")),
        ("trigger", r#""size": 3"#, kind("trigger")),
        ("echo_zone", r#""ring": "long""#, kind("echo_zone")),
        ("water", r#""waves": "high""#, kind("water")),
        ("stick_area", r#""time": "high""#, kind("stick_area")),
        ("zoom_area", r#""distance": "high""#, kind("zoom_area")),
        ("rope", r#""length": "high""#, kind("rope")),
        ("rail", r#""gauge": "high""#, kind("rail")),
        ("cart", r#""weight": "high""#, kind("cart")),
        ("trolley", r#""weight": "high""#, kind("trolley")),
        ("light_box", r#""bevel": "wide""#, kind("light_box")),
        ("dust", r#""amount": "thick""#, kind("dust")),
        ("particles", r#""life": "long""#, kind("particles")),
        ("exit", r#""ending": 3"#, kind("exit")),
        ("creature", r#""asleep": "deeply""#, kind("creature")),
        ("point_light", r#""model": "lamp""#, setting("model")),
        ("spot_light", r#""fade": "slow""#, setting("fade")),
        ("save_place", r#""times": "often""#, setting("times")),
        ("checkpoint", r#""once": 1"#, setting("once")),
    ] {
        scratch.write(LEVEL, &object(name, set));
        let told = ProjectFolder::open(&scratch.0, Kinds::engine()).unwrap_err();
        assert!(told.starts_with(&format!("{LEVEL}: it-a: ")), "{told}");
        assert!(told.ends_with(&said), "{told}");
        assert_eq!(scratch.read(LEVEL), object(name, set).as_bytes());
    }
    for (name, set) in [
        ("mesh", ""),
        ("point_light", r#""intensity": "strong""#),
        ("my_door", ""),
    ] {
        scratch.write(LEVEL, &object(name, set));
        if let Err(told) = ProjectFolder::open(&scratch.0, Kinds::engine()) {
            assert!(!told.contains("of the engine now"), "{told}");
        }
    }
    let mut kinds = Kinds::engine();
    let said = kinds.add(Kind::new("creature", "It hunts")).unwrap_err();
    assert_eq!(
        said,
        "there is a kind \"creature\" already; choose another name, for example \"my_creature\""
    );
}
