#[path = "support/lines.rs"]
mod lines;
mod support;

use tickora_core::hash::StateHasher;
use tickora_core::path::AssetPath;
use tickora_core::rng::Rng;
use tickora_project::{
    Author, Command, Edit, Field, Hundredths, Kind, Kinds, Level, Line, MOST_LINES,
    MOST_LINES_IN_LEVEL, Object, ObjectId, Project, Refusal, Type, Unit, Value,
};

const COMMANDS: usize = 10_000;
const FILES: [&str; 6] = [
    "levels/cellar.level.json",
    "levels/Cellar.level.json",
    "levels/upstairs/attic.level.json",
    "levels/señora.level.json",
    "levels/well.level.json",
    "levels/notes.txt",
];

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn cellar() -> AssetPath {
    path(FILES[0])
}

fn id(text: &str) -> ObjectId {
    ObjectId::new(text).unwrap()
}

fn lamp(name: &str) -> Object {
    Object::new(id(name), "point_light", [Hundredths::ZERO; 3])
}

fn project() -> Project {
    let mut level = Level::new("Cellar");
    level.insert(&Kinds::engine(), lamp("lamp-1")).unwrap();
    Project::new(support::kinds(), [(cellar(), level)]).unwrap()
}

fn intensity(value: f64) -> Edit {
    let setting = Field::Setting("intensity".to_string(), Some(Value::Real(value)));
    Edit::Change(id("lamp-1"), setting)
}

fn run(project: &mut Project, edits: Vec<Edit>) -> Result<bool, Refusal> {
    let commands = edits
        .into_iter()
        .map(|edit| Command::new(&cellar(), edit))
        .collect();
    project
        .run(Author::Person, "Test", commands)
        .map(|step| step.is_some())
}

fn bytes(project: &Project) -> u64 {
    let mut hasher = StateHasher::new();
    for (file, level) in project.levels() {
        hasher.write_len_prefixed(file.as_str().as_bytes());
        hasher.write_len_prefixed(level.write().as_bytes());
    }
    for (file, text) in project.scripts() {
        hasher.write_len_prefixed(file.as_str().as_bytes());
        hasher.write_len_prefixed(text.as_bytes());
    }
    hasher.finish()
}

fn text(project: &Project) -> String {
    project
        .levels()
        .map(|(file, level)| format!("{file}\n{}", level.write()))
        .collect()
}

fn any<'a, T>(rng: &mut Rng, items: impl IntoIterator<Item = &'a T>) -> Option<&'a T> {
    let items: Vec<&T> = items.into_iter().collect();
    match items.len() as u32 {
        0 => None,
        count => Some(items[rng.below(count) as usize]),
    }
}

fn random_setting(rng: &mut Rng, kind: &Kind) -> (String, Option<Value>) {
    let setting = any(rng, &kind.settings().collect::<Vec<_>>()).copied();
    let Some(setting) = setting else {
        return ("nothing".to_string(), None);
    };
    let value = match rng.below(12) {
        0 => None,
        1 => Some(Value::Real(f64::NAN)),
        2 => Some(Value::Text("../wrong".to_string())),
        _ => Some(support::value(rng, &setting.takes)),
    };
    (setting.name.clone(), value)
}

fn random_lines(rng: &mut Rng, kind: &Kind) -> Vec<Line> {
    let mut lines = lines::lines(rng, kind);
    if rng.chance(1, 12) {
        lines.push(Line::new("no_such_event", "f", false).unwrap());
    }
    lines
}

fn random_object(rng: &mut Rng, project: &Project, file: &AssetPath) -> Object {
    let kinds = project.kinds();
    let kind = any(rng, &kinds.iter().collect::<Vec<_>>())
        .copied()
        .unwrap();
    let at = support::place(rng);
    let none = Level::new("");
    let fresh = project
        .level(file)
        .unwrap_or(&none)
        .fresh_id(kind.name(), rng);
    let mut object = Object::new(fresh, kind.name(), at);
    if !rng.chance(1, 12) {
        support::fill(kinds, kind, rng, &mut object);
        object.set_on(lines::lines(rng, kind)).unwrap();
    }
    object
}

fn random_change(rng: &mut Rng, project: &Project, level: &Level) -> Edit {
    let objects: Vec<&Object> = level.objects().collect();
    let Some(object) = any(rng, &objects).copied() else {
        return Edit::Delete(id("nobody"));
    };
    let field = match rng.below(9) {
        8 => Field::On(random_lines(
            rng,
            project.kinds().get(object.kind()).unwrap(),
        )),
        0 => Field::Name(support::pick(rng, &support::NAMES).to_string()),
        1 => Field::Folder(support::pick(rng, &support::FOLDERS).to_string()),
        2 => Field::At(support::place(rng)),
        3 => Field::Turn(support::place(rng)),
        _ => {
            let kind = project.kinds().get(object.kind()).unwrap();
            let (name, value) = random_setting(rng, kind);
            Field::Setting(name, value)
        }
    };
    let ghost = rng.chance(1, 20);
    let target = if ghost {
        id("nobody")
    } else {
        object.id().clone()
    };
    Edit::Change(target, field)
}

fn random_command(rng: &mut Rng, project: &Project) -> Command {
    let files: Vec<&AssetPath> = project.levels().map(|(file, _)| file).collect();
    let file = match any(rng, &files) {
        Some(file) if !rng.chance(1, 20) => (*file).clone(),
        _ => path(support::pick(rng, &FILES)),
    };
    let none = Level::new("");
    let level = project.level(&file).unwrap_or(&none);
    let objects: Vec<&Object> = level.objects().collect();
    let edit = match rng.below(100) {
        0..=2 => {
            let level = support::random_level(project.kinds(), rng, 20);
            return Command::new(&path(support::pick(rng, &FILES)), Edit::CreateFile(level));
        }
        3 if rng.chance(1, 2) => Edit::DeleteFile,
        3 => {
            let text = rng
                .chance(3, 4)
                .then(|| format!("fn f{}() {{}}", rng.below(9)));
            let names = ["scripts/a.rhai", "scripts/A.rhai", "levels/cellar.rhai"];
            return Command::new(&path(support::pick(rng, &names)), Edit::Script(text));
        }
        4..=7 => Edit::MoveFile(path(support::pick(rng, &FILES))),
        8..=10 => Edit::NameLevel(support::pick(rng, &support::NAMES).to_string()),
        11..=13 => Edit::On(random_lines(rng, project.kinds().world())),
        14..=20 => {
            let (name, value) = random_setting(rng, project.kinds().world());
            Edit::World(name, value)
        }
        21..=40 => match any(rng, &objects) {
            Some(object) if rng.chance(1, 10) => Edit::Create((*object).clone()),
            _ => Edit::Create(random_object(rng, project, &file)),
        },
        41..=55 => match any(rng, &objects) {
            Some(object) => Edit::Delete(object.id().clone()),
            None => Edit::Delete(id("nobody")),
        },
        _ => random_change(rng, project, level),
    };
    Command::new(&file, edit)
}

struct Walk {
    project: Project,
    states: Vec<u64>,
    refused: usize,
}

fn walk(seed: u64) -> Walk {
    let mut rng = Rng::from_seed(seed);
    let kinds = support::kinds();
    let level = support::random_level(&kinds, &mut rng, 20);
    let mut project = Project::new(kinds, [(cellar(), level)]).unwrap();
    project.keep_steps(usize::MAX);
    let mut states = vec![bytes(&project)];
    let mut refused = 0;
    let mut commands = 0;
    while commands < COMMANDS {
        let group: Vec<Command> = match rng.below(4) {
            0 => (0..2 + rng.below(4))
                .map(|_| random_command(&mut rng, &project))
                .collect(),
            _ => vec![random_command(&mut rng, &project)],
        };
        let steps = project.done().len();
        let before = project
            .levels()
            .map(|(file, level)| (file.clone(), level.clone()));
        let before: Vec<_> = before.collect();
        match project.run(Author::Agent, "Random", group) {
            Ok(Some(step)) => {
                commands += step.changes().len();
                states.push(bytes(&project));
                assert_eq!(project.done().len(), steps + 1);
            }
            other => {
                refused += usize::from(other.is_err());
                let after = project.levels();
                assert!(after.eq(before.iter().map(|(file, level)| (file, level))));
                assert_eq!(bytes(&project), states[steps]);
                assert_eq!(project.done().len(), steps);
            }
        }
    }
    Walk {
        project,
        states,
        refused,
    }
}

#[test]
fn ten_thousand_random_commands_undone_give_the_first_bytes_and_redone_the_last() {
    let Walk {
        mut project,
        states,
        refused,
    } = walk(31);
    assert!(refused > 500, "{refused} refused");
    let last = text(&project);
    let kinds: std::collections::BTreeSet<String> = project
        .done()
        .flat_map(|step| step.changes())
        .map(|change| match &change.done().edit {
            Edit::Change(_, field) => format!("{field:?}"),
            Edit::On(_) => "On the level".to_string(),
            edit => format!("{edit:?}"),
        })
        .map(|text| text.split('(').next().unwrap().to_string())
        .collect();
    assert_eq!(kinds.len(), 15, "{kinds:?}");

    for state in states.iter().rev().skip(1) {
        assert!(project.undo().is_some());
        assert_eq!(bytes(&project), *state);
    }
    assert!(project.undo().is_none());
    for state in &states[1..] {
        assert!(project.redo().is_some());
        assert_eq!(bytes(&project), *state);
    }
    assert!(project.redo().is_none());
    assert_eq!(text(&project), last);
    for (_, level) in project.levels() {
        let read = Level::read(project.kinds(), level.write().as_bytes());
        assert_eq!(read.as_ref(), Ok(level));
    }
}

#[test]
fn undo_redo_and_new_steps_in_any_order_follow_one_line() {
    let mut rng = Rng::from_seed(32);
    let mut project = project();
    let mut states = vec![bytes(&project)];
    let mut now = 0;
    for _ in 0..5_000 {
        match rng.below(5) {
            0 | 1 => {
                let undone = project.undo().is_some();
                assert_eq!(undone, now > 0);
                now -= usize::from(undone);
            }
            2 => {
                let redone = project.redo().is_some();
                assert_eq!(redone, now + 1 < states.len());
                now += usize::from(redone);
            }
            _ => {
                let command = random_command(&mut rng, &project);
                if let Ok(Some(_)) = project.run(Author::Person, "Random", vec![command]) {
                    now += 1;
                    states.truncate(now);
                    states.push(bytes(&project));
                }
            }
        }
        assert_eq!(bytes(&project), states[now]);
        assert_eq!(project.done().len(), now);
        assert_eq!(project.undone().len(), states.len() - now - 1);
    }
}

#[test]
fn a_refused_command_changes_nothing_and_says_why() {
    let mut project = project();
    run(&mut project, vec![intensity(4.0)]).unwrap();
    run(&mut project, vec![intensity(5.0)]).unwrap();
    project.undo().unwrap();
    let before = project.clone();
    let lamp_1 = || id("lamp-1");
    let set = |name: &str, value| Edit::Change(lamp_1(), Field::Setting(name.to_string(), value));
    let mesh = Object::new(id("mesh-1"), "mesh", [Hundredths::ZERO; 3]);
    let typo = Object::new(id("lamp-2"), "pointlight", [Hundredths::ZERO; 3]);
    for (edit, reason) in [
        (Edit::CreateFile(Level::new("")), "is taken by"),
        (
            Edit::MoveFile(path("cellar.json")),
            "a level is a file like levels/cellar.level.json",
        ),
        (
            Edit::MoveFile(path("levels/.level.json")),
            "a level is a file like",
        ),
        (
            Edit::MoveFile(path("levels/a.level.json/b.level.json")),
            "a level is a file like",
        ),
        (
            Edit::World("fog".to_string(), Some(Value::Real(1.0))),
            "the world: the kind \"world\" has no setting \"fog\"",
        ),
        (
            Edit::World("fog_density".to_string(), Some(Value::Real(2.0))),
            "should be from 0 to 1, found 2",
        ),
        (Edit::Create(lamp("lamp-1")), "lamp-1: is already in"),
        (Edit::Create(mesh), "mesh-1: has no \"mesh\""),
        (Edit::Create(typo), "\"pointlight\" is not known here"),
        (Edit::Delete(id("lamp-9")), "lamp-9: is not in this level"),
        (
            Edit::Change(id("lamp-9"), Field::Name("x".to_string())),
            "lamp-9: is not in this level",
        ),
        (intensity(-1.0), "lamp-1: \"intensity\" should be from 0"),
        (intensity(f64::NAN), "found NaN"),
        (set("color", Some(Value::Real(1.0))), "should be a colour"),
        (set("smoke", None), "has no setting \"smoke\""),
    ] {
        for edits in [
            vec![edit.clone()],
            vec![
                Edit::NameLevel("Other".to_string()),
                Edit::Delete(lamp_1()),
                Edit::Create(lamp("lamp-1")),
                intensity(9.0),
                edit.clone(),
            ],
        ] {
            let last = edits.len() - 1;
            let refusal = run(&mut project, edits).unwrap_err();
            assert_eq!(refusal.position, last);
            let said = refusal.to_string();
            assert!(said.starts_with("levels/cellar.level.json: "), "{said}");
            assert!(said.contains(reason), "{said}");
            assert_eq!(project, before, "{said}");
        }
    }
    let nowhere = path("levels/nowhere.level.json");
    for edit in [
        Edit::DeleteFile,
        Edit::MoveFile(cellar()),
        Edit::NameLevel(String::new()),
        intensity(1.0),
        Edit::Create(lamp("lamp-3")),
    ] {
        let command = Command::new(&nowhere, edit);
        let refusal = project
            .run(Author::Agent, "Lost", vec![command])
            .unwrap_err();
        assert!(refusal.to_string().contains("no such level"), "{refusal}");
        assert_eq!(project, before);
    }
}

#[test]
fn a_step_says_who_made_it_and_holds_the_old_and_the_new_value() {
    let mut project = project();
    let command = Command::new(&cellar(), intensity(4.5));
    let step = project
        .run(Author::Agent, "Brighten the lamp", vec![command.clone()])
        .unwrap()
        .unwrap();
    assert_eq!(step.name(), "Brighten the lamp");
    assert_eq!(step.by(), Author::Agent);
    let [change] = step.changes() else {
        panic!("{step:?}");
    };
    assert_eq!(change.done(), &command);
    let old = Field::Setting("intensity".to_string(), None);
    assert_eq!(change.undone().edit, Edit::Change(id("lamp-1"), old));
}

#[test]
fn a_step_that_changes_nothing_is_not_kept_and_leaves_redo_alone() {
    let mut project = project();
    run(&mut project, vec![intensity(4.0)]).unwrap();
    project.undo().unwrap();
    let before = project.clone();
    for edits in [
        vec![],
        vec![intensity(1.0)],
        vec![
            Edit::NameLevel("Cellar".to_string()),
            Edit::MoveFile(cellar()),
        ],
    ] {
        assert_eq!(run(&mut project, edits), Ok(false));
        assert_eq!(project, before);
    }
    assert_eq!(run(&mut project, vec![intensity(2.0)]), Ok(true));
    assert_eq!(project.undone().len(), 0);
}

#[test]
fn a_preview_shows_a_change_without_making_it() {
    let project = project();
    let shown = project.preview(&cellar(), vec![intensity(3.0)]).unwrap();
    let mut changed = project.clone();
    run(&mut changed, vec![intensity(3.0)]).unwrap();
    assert_eq!(Some(&shown), changed.level(&cellar()));
    assert_ne!(Some(&shown), project.level(&cellar()));
    assert_eq!(project.done().len(), 0);
    let wrong = vec![intensity(3.0), intensity(-1.0)];
    assert!(project.preview(&cellar(), wrong).is_err());
}

#[test]
fn a_preview_takes_edits_that_build_on_each_other() {
    let project = project();
    let lamp = project.level(&cellar()).unwrap().object(&id("lamp-1"));
    let copy = lamp.unwrap().copied(id("lamp-9"));
    let named = Edit::Change(id("lamp-9"), Field::Name("Second".to_string()));
    let edits = vec![Edit::Create(copy), named];
    let shown = project.preview(&cellar(), edits).unwrap();
    let made = shown.object(&id("lamp-9")).unwrap();
    assert_eq!(made.name, "Second");
    assert_eq!(made.settings(), lamp.unwrap().settings());
    assert_eq!(made.id(), &id("lamp-9"));
    let level = project.level(&cellar()).unwrap();
    assert!(level.object(&id("lamp-9")).is_none());
}

#[test]
fn only_the_newest_steps_are_kept() {
    let mut project = project();
    project.keep_steps(3);
    for value in 2..=6 {
        run(&mut project, vec![intensity(f64::from(value))]).unwrap();
    }
    assert_eq!(project.done().len(), 3);
    while project.undo().is_some() {}
    let level = project.level(&cellar()).unwrap();
    let lamp = level.object(&id("lamp-1")).unwrap();
    assert_eq!(
        lamp.get(project.kinds(), "intensity"),
        Some(&Value::Real(3.0))
    );
    assert_eq!(project.undone().len(), 3);
}

#[test]
fn a_level_can_change_the_size_of_the_letters_in_its_file_name() {
    let mut project = project();
    let first = project.clone();
    let capital = path(FILES[1]);
    assert_eq!(
        run(&mut project, vec![Edit::MoveFile(capital.clone())]),
        Ok(true)
    );
    assert!(project.level(&capital).is_some());
    assert!(project.level(&cellar()).is_none());
    project.undo().unwrap();
    assert!(project.levels().eq(first.levels()));
}

#[test]
fn what_this_version_does_not_know_survives_delete_and_undo() {
    let text = "{\"format\": \"tickora-level 0\", \"name\": \"Old\", \"later\": 1, \"objects\": [\
        {\"id\": \"ghost-1\", \"kind\": \"ghost\", \"at\": [0, 0, 0], \"set\": {\"fear\": 1.50}, \"soul\": null},\
        {\"id\": \"lamp-1\", \"kind\": \"point_light\", \"at\": [0, 0, 0], \"set\": {\"smell\": [1, 2]}}]}";
    let kinds = Kinds::engine();
    let level = Level::read(&kinds, text.as_bytes()).unwrap();
    let first = level.write();
    let mut project = Project::new(kinds, [(cellar(), level)]).unwrap();
    let clear = Field::Setting("smell".to_string(), None);
    let steps = [
        Edit::Change(id("lamp-1"), clear),
        Edit::Change(id("ghost-1"), Field::Name("Boo".to_string())),
        Edit::Delete(id("ghost-1")),
        Edit::DeleteFile,
    ];
    for edit in steps {
        assert_eq!(run(&mut project, vec![edit]), Ok(true));
    }
    assert_eq!(project.levels().len(), 0);
    while project.undo().is_some() {}
    assert_eq!(project.level(&cellar()).unwrap().write(), first);
}

#[test]
fn objects_made_with_other_kinds_are_checked_again() {
    let mut other = support::kinds_without_a_creature();
    let range = Type::Whole { min: 0, max: 9 };
    let creature = Kind::new("creature", "Another game's")
        .has("mood", range, Unit::None, Value::Whole(1), "A number here")
        .unwrap();
    other.add(creature).unwrap();
    let mut object = Object::new(id("creature-1"), "creature", [Hundredths::ZERO; 3]);
    object.set(&other, "mood", Value::Whole(3)).unwrap();
    let mut level = Level::new("Strange");
    level.insert(&other, object.clone()).unwrap();

    let mut project = project();
    let said = run(&mut project, vec![Edit::Create(object)]).unwrap_err();
    assert!(said.to_string().contains("\"mood\" should be"), "{said}");
    let well = path("levels/well.level.json");
    let command = Command::new(&well, Edit::CreateFile(level.clone()));
    assert!(project.run(Author::Person, "Paste", vec![command]).is_err());
    let said = Project::new(support::kinds(), [(well, level)]).unwrap_err();
    assert!(said.to_string().contains("creature-1"), "{said}");
}

#[test]
fn an_edit_refuses_an_event_the_kind_lacks_but_leaves_an_old_line_alone() {
    let mut project = project();
    let before = text(&project);
    let line = |when: &str, run: &str| Line::new(when, run, true).unwrap();
    let on = |lines: Vec<Line>| Edit::Change(id("lamp-1"), Field::On(lines));
    let said = run(&mut project, vec![on(vec![line("opened", "f")])]).unwrap_err();
    assert_eq!(
        said.to_string(),
        "levels/cellar.level.json: lamp-1: waits for \"opened\", which a point_light does not have; it has lit and put_out"
    );
    let twice = vec![line("lit", "f"), Line::new("lit", "f", false).unwrap()];
    let said = run(&mut project, vec![on(twice)]).unwrap_err();
    assert!(said.to_string().contains("runs \"f\" twice when \"lit\""));
    let said = run(&mut project, vec![Edit::On(vec![line("ended", "f")])]).unwrap_err();
    assert!(said.to_string().contains("the level: waits for \"ended\""));
    let many = (0..=MOST_LINES).map(|number| line("lit", &format!("f{number}")));
    let said = run(&mut project, vec![on(many.collect())]).unwrap_err();
    assert!(said.to_string().contains("holds up to 64"), "{said}");
    assert_eq!(text(&project), before);

    let mut odd = lamp("lamp-2");
    odd.set_on(vec![line("opened", "f")]).unwrap();
    run(&mut project, vec![Edit::Create(odd)]).unwrap();
    let both = vec![line("lit", "g"), line("opened", "f")];
    let more = Edit::Change(id("lamp-2"), Field::On(both.clone()));
    assert_eq!(run(&mut project, vec![more]), Ok(true));
    let level = project.level(&cellar()).unwrap();
    assert_eq!(level.object(&id("lamp-2")).unwrap().on(), both);

    let start = Edit::On(vec![line("started", "f")]);
    assert_eq!(run(&mut project, vec![start]), Ok(true));
    let after = text(&project);
    while project.undo().is_some() {}
    assert_eq!(text(&project), before);
    while project.redo().is_some() {}
    assert_eq!(text(&project), after);
}

#[test]
fn a_level_holds_only_so_many_lines() {
    let mut project = project();
    let lines = |count: usize| -> Vec<Line> {
        let line = |number| Line::new("lit", &format!("f{number}"), false).unwrap();
        (0..count).map(line).collect()
    };
    let full = MOST_LINES_IN_LEVEL / MOST_LINES;
    let lamps = (0..full).map(|number| {
        let mut lamp = lamp(&format!("full-{number}"));
        lamp.set_on(lines(MOST_LINES)).unwrap();
        Edit::Create(lamp)
    });
    run(&mut project, lamps.collect()).unwrap();
    let one = Edit::Change(id("lamp-1"), Field::On(lines(1)));
    let said = run(&mut project, vec![one.clone()]).unwrap_err();
    assert!(said.to_string().contains("up to 4096"), "{said}");
    let fewer = Edit::Change(id("full-0"), Field::On(lines(MOST_LINES - 1)));
    assert_eq!(run(&mut project, vec![fewer, one]), Ok(true));
}

#[test]
fn commands_sent_as_one_line_of_text_do_what_the_commands_did() {
    let mut rng = Rng::from_seed(33);
    let kinds = support::kinds();
    let level = support::random_level(&kinds, &mut rng, 20);
    let mut project = Project::new(kinds, [(cellar(), level)]).unwrap();
    let (mut sent, mut changed) = (0, 0);
    for _ in 0..2_000 {
        let group: Vec<Command> = (0..1 + rng.below(3))
            .map(|_| random_command(&mut rng, &project))
            .collect();
        let line = Command::list_to_json(&group).compact();
        assert!(!line.contains('\n'), "{line}");
        let mut here = project.clone();
        let ran = here.run(Author::Agent, "Here", group);
        let ran = ran
            .map(|step| step.is_some())
            .map_err(|refusal| refusal.position);
        let read = tickora_project::Json::parse(&line)
            .map_err(|fault| fault.reason)
            .and_then(|json| Command::read_list(&project, &json));
        match read {
            Ok(commands) => {
                let mut there = project.clone();
                let far = there.run(Author::Agent, "There", commands);
                let far = far
                    .map(|step| step.is_some())
                    .map_err(|refusal| refusal.position);
                assert_eq!(ran, far, "{line}");
                assert_eq!(bytes(&here), bytes(&there), "{line}");
                sent += 1;
                changed += usize::from(ran == Ok(true));
            }
            Err(reason) => assert!(ran.is_err(), "{reason}: {line}"),
        }
        project = here;
    }
    assert!(
        sent > 1_200 && changed > 600,
        "{sent} sent, {changed} changed"
    );
}
