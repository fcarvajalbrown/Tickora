use tickora_core::path::AssetPath;
use tickora_project::{
    Author, Command, Edit, Field, Hundredths, Kinds, Level, Object, ObjectId, Project, Saving,
    Value, script_of,
};
use tickora_script::check;
use tickora_script::rows::{Row, Whom};
use tickora_script::wiring::{Change, Happening, Lost, Owner, Steps, Wiring, find, keeping_names};

const DOOR: &str = "door-aaaa";
const LAMP: &str = "point_light-aaaa";
const TRIGGER: &str = "trigger-aaaa";
const OTHER: &str = "trigger-bbbb";

struct Room {
    project: Project,
    file: AssetPath,
}

fn id(text: &str) -> ObjectId {
    ObjectId::new(text).unwrap()
}

fn object(id_text: &str, name: &str) -> Object {
    let kind = id_text.split('-').next().unwrap();
    let mut object = Object::new(id(id_text), kind, [Hundredths::ZERO; 3]);
    object.name = name.to_string();
    object
}

fn told(name: &str, action: &str) -> Row {
    Row::Do {
        whom: Whom::Object(name.to_string()),
        action: action.to_string(),
    }
}

fn seconds(count: i64) -> Row {
    Row::Wait(Hundredths::new(count).unwrap())
}

impl Room {
    fn new(script: &str) -> Room {
        let kinds = Kinds::engine();
        let mut level = Level::new("Room");
        for (id, name) in [
            (DOOR, "Cellar door"),
            (LAMP, "Lamp"),
            (TRIGGER, "Half way"),
            (OTHER, ""),
        ] {
            let mut object = object(id, name);
            if id == DOOR {
                let model = Value::Text("meshes/door.glb".to_string());
                object.set(&kinds, "model", model).unwrap();
            }
            level.insert(&kinds, object).unwrap();
        }
        let file = AssetPath::new("levels/room.level.json").unwrap();
        let scripts = (!script.is_empty()).then(|| (script_of(&file).unwrap(), script.to_string()));
        let project = Project::new(kinds, [(file.clone(), level)]).unwrap();
        let project = project.with_scripts(scripts).unwrap();
        Room { project, file }
    }

    fn owner(name: &str) -> Owner {
        Owner::Object(id(name))
    }

    fn wiring(&self) -> Wiring<'_> {
        Wiring::of(&self.project, &self.file).unwrap()
    }

    fn change(&mut self, owner: &str, change: Change) {
        let commands = self.wiring().commands(&Room::owner(owner), change).unwrap();
        self.run(commands);
    }

    fn run(&mut self, commands: Vec<Command>) {
        let commands = keeping_names(&self.project, commands);
        self.project
            .run(Author::Person, "A step", commands)
            .unwrap();
    }

    fn edit(&mut self, edits: Vec<Edit>) {
        let commands = edits.into_iter().map(|edit| Command::new(&self.file, edit));
        self.run(commands.collect());
    }

    fn rename(&mut self, name: &str, to: &str) {
        let field = Field::Name(to.to_string());
        self.edit(vec![Edit::Change(id(name), field)]);
    }

    fn happenings(&self, owner: &str) -> Vec<Happening> {
        self.wiring().happenings(&Room::owner(owner))
    }

    fn rows(&self, owner: &str) -> Vec<Row> {
        match self.happenings(owner).remove(0).steps {
            Steps::Rows(rows) => rows,
            other => panic!("{other:?}"),
        }
    }

    fn script(&self) -> String {
        let script = self.project.script(&script_of(&self.file).unwrap());
        script.unwrap_or_default().to_string()
    }

    fn bytes(&self) -> (String, String) {
        let level = self.project.level(&self.file).unwrap();
        (level.write(), self.script())
    }

    fn mistakes(&self) -> Vec<String> {
        let checked = check(&self.project, &self.file, Saving::Places);
        let found = checked.found.iter().map(ToString::to_string);
        let expected = |it: &String| it.contains("cannot be won") || it.starts_with(OTHER);
        found.filter(|it| !expected(it)).collect()
    }

    fn with_the_dark() -> Room {
        let mut room = Room::new("");
        room.change(
            TRIGGER,
            Change::Add {
                when: "entered".to_string(),
            },
        );
        let rows = vec![
            told("Lamp", "put_out"),
            seconds(150),
            told("Cellar door", "shut"),
            Row::Say("It is \"dark\".".to_string()),
        ];
        room.change(TRIGGER, Change::Steps { place: 0, rows });
        room
    }
}

#[test]
fn an_event_and_its_steps_become_a_line_and_two_functions_that_pass_the_check() {
    let room = Room::with_the_dark();
    assert_eq!(
        room.script(),
        "fn half_way_entered(me, who) {\n    object(\"Lamp\").put_out();\n    after(1.5, \"half_way_entered_2\");\n}\n\nfn half_way_entered_2(me, who) {\n    object(\"Cellar door\").shut();\n    say(\"It is \\\"dark\\\".\");\n}\n"
    );
    assert_eq!(room.rows(TRIGGER).len(), 4);
    assert_eq!(room.mistakes(), Vec::<String>::new());
    let links = room.wiring().links();
    let links = links
        .iter()
        .map(|link| (link.action.as_str(), link.to.as_str()));
    assert_eq!(
        links.collect::<Vec<_>>(),
        [("put_out", LAMP), ("shut", DOOR)]
    );
}

#[test]
fn each_change_is_one_step_that_undo_takes_back_whole() {
    let mut room = Room::with_the_dark();
    let before = room.bytes();
    let shorter = vec![told("Lamp", "light")];
    for change in [
        Change::Steps {
            place: 0,
            rows: shorter,
        },
        Change::Once {
            place: 0,
            once: true,
        },
        Change::Remove { place: 0 },
        Change::Add {
            when: "left".to_string(),
        },
        Change::Separate { place: 0 },
    ] {
        let done = room.project.done().count();
        room.change(TRIGGER, change);
        assert_ne!(room.bytes(), before);
        assert_eq!(room.project.done().count(), done + 1);
        room.project.undo().unwrap();
        assert_eq!(room.bytes(), before);
    }
}

#[test]
fn a_wait_that_goes_takes_its_second_function_with_it() {
    let mut room = Room::with_the_dark();
    let rows = room.rows(TRIGGER);
    let rows: Vec<Row> = rows
        .into_iter()
        .filter(|row| !matches!(row, Row::Wait(_)))
        .collect();
    room.change(TRIGGER, Change::Steps { place: 0, rows });
    assert!(!room.script().contains("half_way_entered_2"));
    room.change(TRIGGER, Change::Remove { place: 0 });
    assert_eq!(room.script(), "");
    assert!(room.happenings(TRIGGER).is_empty());
}

#[test]
fn steps_that_others_run_too_stay_and_can_be_separated() {
    let mut room = Room::with_the_dark();
    let left = Change::Add {
        when: "left".to_string(),
    };
    room.change(OTHER, left);
    let run = "half_way_entered".to_string();
    room.change(OTHER, Change::Run { place: 0, run });
    assert!(!room.script().contains("trigger_left"));
    let happening = room.happenings(OTHER).remove(0);
    assert_eq!(happening.also_run_by, [Room::owner(TRIGGER)]);
    let script = room.script();
    room.change(OTHER, Change::Remove { place: 0 });
    assert_eq!(room.script(), script);
    room.project.undo().unwrap();
    room.change(OTHER, Change::Separate { place: 0 });
    assert_eq!(room.rows(OTHER), room.rows(TRIGGER));
    room.change(
        OTHER,
        Change::Steps {
            place: 0,
            rows: Vec::new(),
        },
    );
    assert_eq!(room.rows(TRIGGER).len(), 4);
}

#[test]
fn a_function_written_by_hand_is_shown_as_text_and_never_rewritten() {
    let text =
        "fn n(me, who) {\n    if object(\"Lamp\").is_lit { object(\"Cellar door\").shut(); }\n}\n";
    let mut room = Room::new(text);
    room.change(
        TRIGGER,
        Change::Add {
            when: "entered".to_string(),
        },
    );
    let run = "n".to_string();
    room.change(TRIGGER, Change::Run { place: 0, run });
    let happening = room.happenings(TRIGGER).remove(0);
    assert_eq!(
        happening.steps,
        Steps::Text {
            file: "levels/room.rhai".to_string(),
            line: Some(1)
        }
    );
    assert_eq!(room.script(), text);
    let steps = Change::Steps {
        place: 0,
        rows: Vec::new(),
    };
    let wiring = room.wiring();
    assert!(wiring.commands(&Room::owner(TRIGGER), steps).is_err());
    assert_eq!(wiring.links().len(), 1);
    room.change(TRIGGER, Change::Separate { place: 0 });
    assert!(room.script().starts_with(text));
    assert!(
        room.script()
            .contains("fn half_way_entered(me, who) {\n    if")
    );
    room.change(TRIGGER, Change::Remove { place: 0 });
    assert!(room.script().contains("fn half_way_entered"));
}

#[test]
fn a_script_that_cannot_be_read_is_told_and_not_changed() {
    let room = Room::new("fn a(me, who) { ");
    let wiring = room.wiring();
    let add = Change::Add {
        when: "entered".to_string(),
    };
    let reason = wiring.commands(&Room::owner(TRIGGER), add).unwrap_err();
    assert!(
        reason.starts_with("levels/room.rhai line 1 cannot be read"),
        "{reason}"
    );
}

#[test]
fn a_renamed_object_keeps_what_was_wired_to_it_and_one_undo_takes_both_back() {
    let mut room = Room::with_the_dark();
    let before = room.bytes();
    room.rename(LAMP, "Corner \"lamp\"");
    assert_eq!(room.rows(TRIGGER)[0], told("Corner \"lamp\"", "put_out"));
    assert_eq!(room.mistakes(), Vec::<String>::new());
    room.project.undo().unwrap();
    assert_eq!(room.bytes(), before);
    room.rename(LAMP, "");
    assert_eq!(room.rows(TRIGGER)[0], told(LAMP, "put_out"));
}

#[test]
fn a_second_object_of_the_same_name_does_not_take_the_wire() {
    let mut room = Room::with_the_dark();
    room.edit(vec![Edit::Create(object("point_light-bbbb", "Lamp"))]);
    assert_eq!(room.rows(TRIGGER)[0], told(LAMP, "put_out"));
    assert_eq!(room.mistakes(), Vec::<String>::new());
}

#[test]
fn what_is_missing_is_told_in_plain_words() {
    let mut room = Room::with_the_dark();
    let trouble = |room: &Room| {
        let (wiring, rows) = (room.wiring(), room.rows(TRIGGER));
        wiring.trouble(&Room::owner(TRIGGER), &rows[0])
    };
    assert_eq!(trouble(&room), None);
    room.edit(vec![Edit::Delete(id(LAMP))]);
    assert_eq!(
        trouble(&room).unwrap(),
        "Nothing in this level is called \"Lamp\". Choose another."
    );
    room.edit(vec![
        Edit::Create(object("point_light-bbbb", "Lamp")),
        Edit::Create(object("point_light-cccc", "Lamp")),
    ]);
    assert_eq!(
        trouble(&room).unwrap(),
        "2 objects are called \"Lamp\". Choose the one you mean."
    );
    let level = room.project.level(&room.file).unwrap();
    assert_eq!(find(level, "Lamp").unwrap_err(), Lost::Several(2));
    let rows = vec![told("Cellar door", "put_out")];
    room.change(TRIGGER, Change::Steps { place: 0, rows });
    assert_eq!(
        trouble(&room).unwrap(),
        "\"Cellar door\" is a door and cannot put out. Choose another."
    );
}
