mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::{Value, json};
use support::schema::{output_schemas, validate_result};
use support::{Client, Era, Folder};
use tickora_core::debugging::{Caller, Cause, Mark, Moment, Ran, Values};
use tickora_core::path::AssetPath;
use tickora_link::{
    Answered, Debug, Debugged, Debugging, Guard, LinkFile, Listener, ManyDeletes, Opened,
    PlayOrder, Playing, Question, Questions, Request, Rule, Shared, answer,
};
use tickora_project::{
    Author, Command, Edit, Field, Hundredths, Json, Kinds, Named, ObjectId, Project, ProjectFolder,
    deletion, deletion_of_objects,
};
use tickora_script::renaming::renaming;

const SERVER: &str = env!("CARGO_BIN_EXE_tickora-mcp");
const LEVEL: &str = "levels/main.level.json";
const LAMP: &str = r#"{ "kind": "point_light", "at": [300, 0, 150], "name": "Lamp" }"#;

struct Stage {
    folder: ProjectFolder,
    project: Project,
    revision: u64,
    questions: Questions,
    guard: Guard,
    game: Playing,
}

impl Stage {
    fn does(&mut self, about: &Question) -> Result<String, String> {
        self.revision += 1;
        match about {
            Question::DeleteFile(file) if self.folder.is_only_on_the_disk(&self.project, file) => {
                self.folder.let_go([file.clone()]);
            }
            Question::DeleteFile(file) => {
                let commands = deletion(&self.project, file)?;
                let files: Vec<AssetPath> = commands.iter().map(|it| it.file.clone()).collect();
                let ran = self.project.run(Author::Agent, "Delete", commands);
                ran.map_err(|refusal| refusal.to_string())?;
                self.folder.let_go(files);
            }
            Question::Settings(set) => {
                let about = self.folder.about().with(set)?;
                self.folder.change_about(about)?;
            }
            Question::DeleteObjects { level, ids } => {
                let (name, commands) = deletion_of_objects(&self.project, level, ids)?;
                let ran = self.project.run(Author::Agent, &name, commands);
                ran.map_err(|refusal| refusal.to_string())?;
                self.guard.forget();
                return Ok(name);
            }
            Question::PlayInWindow(level) => {
                self.game = Playing {
                    is_playing: true,
                    is_in_window: true,
                    level: level.as_ref().map(ToString::to_string),
                    ..Playing::default()
                };
            }
            Question::BringBack(_) => {}
        }
        Ok("Done".to_string())
    }
}

impl Shared for Stage {
    fn project(&self) -> &Project {
        &self.project
    }

    fn revision(&self) -> u64 {
        self.revision
    }

    fn unsaved(&self) -> Vec<AssetPath> {
        self.folder.unsaved(&self.project)
    }

    fn run(&mut self, by: Author, name: &str, commands: Vec<Command>) -> Result<bool, String> {
        let ran = self.project.run(by, name, commands);
        self.revision += 1;
        ran.map(|step| step.is_some())
            .map_err(|refusal| refusal.to_string())
    }

    fn undo(&mut self) -> bool {
        self.revision += 1;
        self.project.undo().is_some()
    }

    fn redo(&mut self) -> bool {
        self.revision += 1;
        self.project.redo().is_some()
    }

    fn save(&mut self) -> Result<Vec<AssetPath>, String> {
        self.folder.save(&self.project)
    }

    fn rename(&mut self, what: Named, from: &str, to: &str) -> Result<Vec<String>, String> {
        let found = renaming(&self.project, what, from, to)?;
        let ran = self.run(Author::Agent, &found.step, found.commands)?;
        self.folder.let_go([found.old]);
        assert!(ran);
        Ok(found.by_hand)
    }
}

struct Stand {
    root: PathBuf,
    stage: Arc<Mutex<Stage>>,
    stop: Arc<AtomicBool>,
    serving: Option<JoinHandle<()>>,
}

impl Stand {
    fn open(root: &Path) -> Stand {
        let (folder, project) = ProjectFolder::open(root, Kinds::engine()).unwrap();
        let stage = Arc::new(Mutex::new(Stage {
            folder,
            project,
            revision: 0,
            questions: Questions::resting(Duration::ZERO),
            guard: Guard::default(),
            game: Playing::default(),
        }));
        let Opened::Listening(listener) = Listener::open(root, || {}).unwrap() else {
            panic!("another editor listens here");
        };
        let stop = Arc::new(AtomicBool::new(false));
        let (shared, stopped) = (stage.clone(), stop.clone());
        let serving = std::thread::spawn(move || {
            while !stopped.load(Ordering::SeqCst) {
                match listener.take() {
                    Some(asked) => {
                        let mut stage = shared.lock().unwrap();
                        let reply = match &asked.request {
                            Request::Ask { about, again } => {
                                stage.questions.ask(about, *again, |_| Ok(()))
                            }
                            Request::Play(order) => {
                                if *order != PlayOrder::Look {
                                    stage.game.is_playing = *order == PlayOrder::Start;
                                }
                                stage.game.to_json()
                            }
                            Request::Debug(asked) => debugged(asked),
                            request => {
                                let mut guard = std::mem::take(&mut stage.guard);
                                let reply = answer(&mut *stage, &mut guard, request).0;
                                stage.guard = guard;
                                reply
                            }
                        };
                        asked.answer(reply);
                    }
                    None => std::thread::sleep(Duration::from_millis(1)),
                }
            }
        });
        Stand {
            root: root.to_path_buf(),
            stage,
            stop,
            serving: Some(serving),
        }
    }

    fn close(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(serving) = self.serving.take() {
            serving.join().unwrap();
        }
    }

    fn crash(mut self) {
        let left = LinkFile::read(&self.root).unwrap().unwrap();
        self.close();
        left.write(&self.root).unwrap();
    }

    fn steps(&self) -> Vec<(Author, String)> {
        let stage = self.stage.lock().unwrap();
        let done = stage.project.done();
        done.map(|step| (step.by(), step.name().to_string()))
            .collect()
    }

    fn person(&self, name: &str, edit: Edit) {
        let file = AssetPath::new(LEVEL).unwrap();
        let mut stage = self.stage.lock().unwrap();
        let commands = vec![Command::new(&file, edit)];
        assert!(stage.run(Author::Person, name, commands).unwrap());
    }

    fn person_answers(&self, agrees: bool) {
        let mut stage = self.stage.lock().unwrap();
        let about = stage.questions.first().unwrap().about.clone();
        let answer = if agrees {
            stage
                .does(&about)
                .map_or_else(Answered::Failed, Answered::Yes)
        } else {
            Answered::No
        };
        stage.questions.settle(answer);
    }

    fn person_saves(&self) {
        let written = self.stage.lock().unwrap().save().unwrap();
        assert_eq!(written.len(), 1);
    }

    fn person_undoes(&self) {
        assert!(self.stage.lock().unwrap().undo());
    }

    fn has(&self, id: &str) -> bool {
        let file = AssetPath::new(LEVEL).unwrap();
        let stage = self.stage.lock().unwrap();
        let level = stage.project.level(&file).unwrap();
        level.object(&ObjectId::new(id).unwrap()).is_some()
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        self.close();
    }
}

fn debugged(asked: &Debugging) -> Json {
    let mark = Mark::line("levels/cellar.rhai", 3);
    let named = vec![("knocks".to_string(), "2".to_string())];
    let drawn = Mark::of_a_box("levels/cellar.graph.json", "drawn", "run-aaaa");
    let now = Moment {
        tick: 30,
        mark: mark.clone(),
        function: "knock".to_string(),
        cause: Cause::default(),
        callers: vec![Caller {
            file: drawn.file.clone(),
            function: "drawn".to_string(),
            spot: Some(drawn.spot.clone()),
        }],
        locals: named.clone(),
        kept: named.clone(),
        is_marked: true,
    };
    let ran = [1, 2, 3].map(|tick| Ran {
        object: "level".to_string(),
        event: None,
        function: Some("knock".to_string()),
        what: "runs".to_string(),
        is_mistake: false,
        tick,
        times: 1,
    });
    let stands = asked.what != Debug::Look;
    Debugged {
        is_playing: true,
        stands,
        ticks: 30,
        now: Some(&now).filter(|_| stands),
        ran: &ran,
        marks: vec![mark, drawn],
        values: Some(Values {
            kept: named,
            ..Values::default()
        }),
        ..Debugged::default()
    }
    .to_json()
}

struct Agent {
    client: Client,
    schemas: BTreeMap<String, Value>,
}

impl Agent {
    fn start(root: &Path) -> Agent {
        let mut client = Client::start(SERVER, &[], root);
        let listed = client.request(Era::Modern, "tools/list", json!({}));
        let schemas = output_schemas(&listed["tools"]);
        Agent { client, schemas }
    }

    fn with_a_saved_project(folder: &Folder) -> Agent {
        let mut agent = Agent::start(&folder.path());
        agent.done("tickora_open_project", json!({ "create": "Cellar" }));
        agent.done("tickora_save_project", json!({}));
        agent
    }

    fn done(&mut self, tool: &str, arguments: Value) -> Value {
        let result = self.client.call(Era::Modern, tool, arguments);
        assert_eq!(result["isError"], false, "{tool}: {result}");
        validate_result(&self.schemas, tool, &result).unwrap_or_else(|why| panic!("{why}"));
        result["structuredContent"].clone()
    }

    fn refused(&mut self, tool: &str, arguments: Value) -> String {
        let result = self.client.call(Era::Modern, tool, arguments);
        assert_eq!(result["isError"], true, "{tool}: {result}");
        result["content"][0]["text"].as_str().unwrap().to_string()
    }

    fn places_a_lamp(&mut self) -> (String, Value) {
        let lamp: Value = serde_json::from_str(LAMP).unwrap();
        let placed = self.done("tickora_place_object", lamp);
        (placed["object"]["id"].as_str().unwrap().to_string(), placed)
    }

    fn ids(&mut self) -> (Vec<String>, Value) {
        let listed = self.done("tickora_list_objects", json!({}));
        let objects = listed["objects"].as_array().unwrap().iter();
        let ids = objects.map(|object| object["id"].as_str().unwrap().to_string());
        (ids.collect(), listed)
    }
}

fn news(result: &Value) -> String {
    result["editor"]["news"].to_string()
}

fn on_disk(folder: &Folder) -> String {
    fs::read_to_string(folder.path().join(LEVEL)).unwrap()
}

#[test]
fn a_new_name_goes_through_the_editor_and_a_backup_waits_for_the_person() {
    let folder = Folder::new("linked-rest");
    let mut agent = Agent::with_a_saved_project(&folder);
    agent.places_a_lamp();
    agent.done("tickora_save_project", json!({}));
    let stand = Stand::open(&folder.path());
    let rag = json!({ "name": "rag", "set": { "label": "rag", "model": "a.glb" } });
    agent.done("tickora_set_item", rag);
    let to_cloth = json!({ "what": "item", "name": "rag", "to": "cloth" });
    let renamed = agent.done("tickora_rename", to_cloth.clone());
    assert_eq!(renamed["step"], "Rename rag to cloth");
    let files = ["items/cloth.item.json", "items/rag.item.json"];
    assert_eq!(renamed["changed"], json!(files));
    assert_eq!(renamed["editor"]["linked"], true);
    let last = (Author::Agent, "Rename rag to cloth".to_string());
    assert_eq!(stand.steps().last(), Some(&last));
    let why = agent.refused("tickora_rename", to_cloth);
    assert!(why.contains("not in this project"), "{why}");

    let listed = agent.done("tickora_read_backups", json!({}));
    let backup = &listed["backups"][0]["backup"];
    let mut back = json!({ "backup": backup, "wait_seconds": 0 });
    for (agrees, answer) in [(false, "no"), (true, "yes")] {
        let asked = agent.done("tickora_bring_back", back.clone());
        assert_eq!(asked["answer"], "waiting");
        stand.person_answers(agrees);
        back["question"] = asked["question"].clone();
        let heard = agent.done("tickora_bring_back", back.clone());
        assert_eq!(heard["answer"], answer);
        back.as_object_mut().unwrap().remove("question");
    }
}

#[test]
fn with_an_editor_open_the_agent_works_in_the_editor_s_list_of_steps() {
    let folder = Folder::new("linked");
    let mut agent = Agent::with_a_saved_project(&folder);
    let empty = on_disk(&folder);
    let alone = agent.done("tickora_list_objects", json!({}));
    assert!(alone.get("editor").is_none(), "{alone}");

    let stand = Stand::open(&folder.path());
    let (lamp, placed) = agent.places_a_lamp();
    assert_eq!(placed["editor"]["linked"], true);
    assert!(
        news(&placed).contains("An editor has this project open"),
        "{placed}"
    );
    assert_eq!(placed["unsaved"], json!([LEVEL]));
    assert_eq!(
        stand.steps(),
        vec![(Author::Agent, format!("Place {lamp}"))]
    );
    assert_eq!(on_disk(&folder), empty);

    let to = [100, 50, 0].map(Hundredths::whole);
    let id = ObjectId::new(&lamp).unwrap();
    stand.person("Move the lamp", Edit::Change(id, Field::At(to)));
    let (ids, listed) = agent.ids();
    assert_eq!(ids, vec![lamp.clone()]);
    assert_eq!(listed["objects"][0]["at"], json!([100, 50, 0]));
    assert_eq!(news(&listed), "[]");

    let why = agent.refused("tickora_undo", json!({}));
    assert!(
        why.contains("Move the lamp") && why.contains("only a person"),
        "{why}"
    );
    assert_eq!(stand.steps().len(), 2);
    stand.person_undoes();
    let taken = agent.done("tickora_undo", json!({}));
    assert_eq!(taken["step"], format!("Place {lamp}"));
    assert_eq!(
        (&taken["steps_to_undo"], &taken["steps_to_redo"]),
        (&json!(0), &json!(2))
    );
    assert!(!stand.has(&lamp));
    agent.done("tickora_redo", json!({}));
    assert!(stand.has(&lamp));

    let saved = agent.done("tickora_save_project", json!({}));
    assert_eq!(saved["written"], json!([LEVEL]));
    assert!(on_disk(&folder).contains(&lamp));
    let (_, listed) = agent.ids();
    assert_eq!(listed["unsaved"], json!([]));
    agent.done("tickora_level_picture", json!({}));
}

#[test]
fn unsaved_changes_of_the_agent_go_to_an_editor_that_opens_later() {
    let folder = Folder::new("handed");
    let mut agent = Agent::with_a_saved_project(&folder);
    let (lamp, placed) = agent.places_a_lamp();
    assert!(placed.get("editor").is_none());
    agent.done("tickora_set_level", json!({ "name": "Cellar by night" }));

    let stand = Stand::open(&folder.path());
    assert!(!stand.has(&lamp));
    let (ids, listed) = agent.ids();
    assert_eq!(ids, vec![lamp.clone()]);
    assert!(
        news(&listed).contains("went to the editor as one step"),
        "{listed}"
    );
    assert_eq!(listed["name"], "Cellar by night");
    assert!(stand.has(&lamp));
    let steps = stand.steps();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].0, Author::Agent);
    assert!(steps[0].1.contains("before the editor opened"));
}

#[test]
fn an_editor_opened_again_between_two_calls_is_joined() {
    let folder = Folder::new("again");
    let mut agent = Agent::with_a_saved_project(&folder);
    let mut stand = Stand::open(&folder.path());
    let (first, _) = agent.places_a_lamp();
    stand.close();
    let next = Stand::open(&folder.path());
    let (second, placed) = agent.places_a_lamp();
    assert_eq!(placed["editor"]["linked"], true, "{placed}");
    assert!(news(&placed).contains("The editor was closed"), "{placed}");
    assert!(next.has(&second));
    assert!(!next.has(&first));
}

#[test]
fn what_a_person_saved_before_a_crash_is_not_written_over_by_the_agent() {
    let folder = Folder::new("saved");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    let (lamp, _) = agent.places_a_lamp();
    let name = Field::Name("By the stairs".to_string());
    let edit = Edit::Change(ObjectId::new(&lamp).unwrap(), name);
    stand.person("Name it", edit);
    stand.person_saves();
    stand.crash();
    let why = agent.refused("tickora_save_project", json!({}));
    assert!(why.contains("another program changed"), "{why}");
    assert!(on_disk(&folder).contains("By the stairs"));
}

#[test]
fn a_closed_editor_leaves_the_files_and_a_crashed_one_leaves_its_levels_with_the_agent() {
    let folder = Folder::new("away");
    let mut agent = Agent::with_a_saved_project(&folder);
    let mut stand = Stand::open(&folder.path());
    let (first, _) = agent.places_a_lamp();
    stand.close();
    let (ids, listed) = agent.ids();
    assert!(ids.is_empty(), "{listed}");
    assert_eq!(listed["editor"]["linked"], false);
    assert!(news(&listed).contains("The editor was closed"), "{listed}");
    assert!(!on_disk(&folder).contains(&first));

    let stand = Stand::open(&folder.path());
    let (second, _) = agent.places_a_lamp();
    let lamp = ObjectId::new(&second).unwrap();
    stand.person(
        "Name it",
        Edit::Change(lamp, Field::Name("By the stairs".to_string())),
    );
    agent.ids();
    stand.crash();
    let (ids, listed) = agent.ids();
    assert_eq!(ids, vec![second.clone()]);
    assert_eq!(listed["objects"][0]["name"], "By the stairs");
    assert_eq!(listed["editor"]["linked"], false);
    assert!(
        news(&listed).contains("stopped without closing"),
        "{listed}"
    );
    assert_eq!(listed["unsaved"], json!([LEVEL]));
    let (_, quiet) = agent.ids();
    assert!(quiet.get("editor").is_none(), "{quiet}");
    agent.done("tickora_save_project", json!({}));
    assert!(on_disk(&folder).contains("By the stairs"));

    let stand = Stand::open(&folder.path());
    assert!(stand.has(&second));
    let (_, placed) = agent.places_a_lamp();
    assert_eq!(placed["editor"]["linked"], true);
    assert_eq!(stand.steps().len(), 1);
}

#[test]
fn a_kind_file_that_no_longer_fits_does_not_keep_the_agent_out_of_the_editor() {
    let folder = Folder::new("misfit");
    let root = folder.path();
    for (file, text) in [
        (
            "tickora.json",
            r#"{"format": "tickora-project 0", "name": "Mine"}"#,
        ),
        (
            LEVEL,
            r#"{"format": "tickora-level 0", "objects": [{"id": "thing-a", "kind": "thing", "at": [0, 0, 0], "set": {"doses": 7}}]}"#,
        ),
        (
            "kinds/thing.kind.json",
            r#"{"format": "tickora-kind 0", "name": "thing", "from": "nothing", "settings": [{"name": "doses", "takes": "a whole number", "min": 1, "max": 5, "default": 3}]}"#,
        ),
    ] {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let stand = Stand::open(&root);
    let mut agent = Agent::start(&root);
    agent.done("tickora_open_project", json!({}));
    let (lamp, placed) = agent.places_a_lamp();
    assert_eq!(placed["editor"]["linked"], true, "{placed}");
    assert!(stand.has(&lamp));
    assert!(stand.has("thing-a"));
}

#[test]
fn every_result_of_a_linked_tool_fits_the_schema_that_the_server_lists() {
    let folder = Folder::new("fits");
    let mut agent = Agent::with_a_saved_project(&folder);
    let _stand = Stand::open(&folder.path());
    let (lamp, _) = agent.places_a_lamp();
    for (tool, arguments) in [
        ("tickora_open_project", json!({})),
        ("tickora_describe_kind", json!({})),
        ("tickora_list_objects", json!({})),
        (
            "tickora_set_object",
            json!({ "id": lamp, "name": "By the door" }),
        ),
        ("tickora_set_level", json!({ "name": "Attic" })),
        (
            "tickora_level_picture",
            json!({ "width": 64, "height": 64 }),
        ),
        ("tickora_save_project", json!({})),
        ("tickora_delete_object", json!({ "id": lamp })),
        ("tickora_undo", json!({})),
        ("tickora_redo", json!({})),
    ] {
        let result = agent.done(tool, arguments);
        assert_eq!(result["editor"]["linked"], true, "{tool}: {result}");
    }
}

const FEAR: &str = "meters/fear.meter.json";

#[test]
fn a_file_is_deleted_only_after_the_person_said_yes() {
    let folder = Folder::new("asks-to-delete");
    let mut agent = Agent::with_a_saved_project(&folder);
    let fear = json!({ "name": "fear", "set": { "label": "Fear" } });
    agent.done("tickora_set_meter", fear);
    agent.done("tickora_save_project", json!({}));
    let stand = Stand::open(&folder.path());
    let there = || folder.path().join(FEAR).exists();
    let delete = |question: Value| {
        let mut arguments = json!({ "file": FEAR, "wait_seconds": 0 });
        if question.is_u64() {
            arguments["question"] = question;
        }
        arguments
    };
    let asked = agent.done("tickora_delete_file", delete(Value::Null));
    assert_eq!(asked["answer"], "waiting");
    assert_eq!(asked["unsaved"], json!([]));
    let number = asked["question"].clone();
    let still = agent.done("tickora_delete_file", delete(number.clone()));
    assert_eq!(still["question"], number);
    agent.done("tickora_save_project", json!({}));
    assert!(there() && stand.steps().is_empty());

    stand.person_answers(false);
    let no = agent.done("tickora_delete_file", delete(number));
    assert_eq!((&no["answer"], &no["unsaved"]), (&json!("no"), &json!([])));
    agent.done("tickora_save_project", json!({}));
    assert!(there() && stand.steps().is_empty());

    let asked = agent.done("tickora_delete_file", delete(Value::Null));
    stand.person_answers(true);
    let yes = agent.done("tickora_delete_file", delete(asked["question"].clone()));
    assert_eq!(yes["answer"], "yes");
    assert_eq!(yes["unsaved"], json!([FEAR]));
    assert!(there());
    stand.person_undoes();
    let refused = agent.refused("tickora_redo", json!({}));
    assert!(refused.contains("tickora_delete_file"), "{refused}");
    agent.done("tickora_save_project", json!({}));
    assert!(there() && stand.steps().is_empty());

    let asked = agent.done("tickora_delete_file", delete(Value::Null));
    stand.person_answers(true);
    agent.done("tickora_delete_file", delete(asked["question"].clone()));
    agent.done("tickora_save_project", json!({}));
    assert!(!there());
    let unknown = agent.refused("tickora_delete_file", delete(json!(99)));
    assert!(unknown.contains("question 99"), "{unknown}");
}

#[test]
fn after_a_crash_the_agent_can_save_and_an_agreed_deletion_is_asked_again() {
    let folder = Folder::new("crash-after-yes");
    let mut agent = Agent::with_a_saved_project(&folder);
    let fear = json!({ "name": "fear", "set": { "label": "Fear" } });
    agent.done("tickora_set_meter", fear);
    let script = json!({ "level": LEVEL, "text": "fn wake_up(me, who) {}" });
    agent.done("tickora_write_script", script);
    agent.done("tickora_save_project", json!({}));
    let attic = AssetPath::new("levels/attic.level.json").unwrap();
    fs::copy(
        folder.path().join(LEVEL),
        folder.path().join(attic.as_str()),
    )
    .unwrap();
    let stand = Stand::open(&folder.path());
    let gone = [LEVEL, "levels/main.rhai", FEAR];
    for file in [LEVEL, FEAR] {
        let delete = json!({ "file": file, "wait_seconds": 0 });
        let asked = agent.done("tickora_delete_file", delete.clone());
        stand.person_answers(true);
        let mut again = delete;
        again["question"] = asked["question"].clone();
        assert_eq!(agent.done("tickora_delete_file", again)["answer"], "yes");
    }
    let mut lamp: Value = serde_json::from_str(LAMP).unwrap();
    lamp["level"] = json!(attic.as_str());
    agent.done("tickora_place_object", lamp);
    stand.crash();
    let listed = agent.done("tickora_list_objects", json!({ "level": attic.as_str() }));
    assert!(news(&listed).contains(&gone.join(", ")), "{listed}");
    assert_eq!(listed["unsaved"], json!([attic.as_str()]));
    let saved = agent.done("tickora_save_project", json!({}));
    assert_eq!(saved["written"], json!([attic.as_str()]));
    assert!(gone.iter().all(|file| folder.path().join(file).exists()));
}

#[test]
fn a_setting_changes_only_after_the_person_said_yes_and_the_agent_waits_for_it() {
    let folder = Folder::new("asks-to-set");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    let text = || fs::read_to_string(folder.path().join("tickora.json")).unwrap();
    let before = text();
    let set = json!({ "set": { "saving": "menu" }, "wait_seconds": 30 });
    for agrees in [false, true] {
        let told = std::thread::scope(|scope| {
            let person = scope.spawn(|| {
                while stand.stage.lock().unwrap().questions.first().is_none() {
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert_eq!(text(), before);
                stand.person_answers(agrees);
            });
            let told = agent.done("tickora_set_project", set.clone());
            person.join().unwrap();
            told
        });
        assert_eq!(told["answer"], if agrees { "yes" } else { "no" });
        assert_eq!(text() == before, !agrees);
        let now = &told["settings"]["saving"];
        assert_eq!(*now, if agrees { json!("menu") } else { Value::Null });
    }
}

#[test]
fn an_agent_starts_looks_at_and_stops_play_in_the_editor() {
    let folder = Folder::new("plays");
    let mut agent = Agent::with_a_saved_project(&folder);
    let _stand = Stand::open(&folder.path());
    for (order, plays) in [
        ("look", false),
        ("start", true),
        ("look", true),
        ("stop", false),
    ] {
        let told = agent.done("tickora_play", json!({ "do": order }));
        assert_eq!(told["playing"], plays, "{order}");
    }
    for arguments in [
        json!({ "do": "stop", "in": "window" }),
        json!({ "do": "start", "level": LEVEL }),
        json!({ "do": "start", "in": "view", "question": 1 }),
        json!({ "do": "start", "in": "bed" }),
        json!({ "do": "start", "in": "window", "level": "levels/no.level.json" }),
    ] {
        agent.refused("tickora_play", arguments);
    }
    let wrong = agent.refused("tickora_play", json!({ "do": "dance" }));
    assert!(wrong.contains("start, stop or look"), "{wrong}");
}

#[test]
fn an_agent_looks_into_the_running_game_of_the_editor_and_only_there() {
    let folder = Folder::new("debugs");
    let mut agent = Agent::with_a_saved_project(&folder);
    let alone = agent.refused("tickora_debug", json!({}));
    assert!(alone.contains("tickora_play"), "{alone}");
    let told = agent.done("tickora_debug", json!({ "game": "alone" }));
    assert_eq!(
        (&told["playing"], &told["stands"], &told["now"]),
        (&json!(true), &json!(false), &Value::Null)
    );
    for wrong in [
        json!({ "game": "alone", "do": "mark", "file": "levels/main.rhai", "line": 1 }),
        json!({ "game": "alone", "do": "take_away", "file": "levels/main.rhai", "line": 1 }),
        json!({ "game": "alone", "do": "next_tick" }),
        json!({ "game": "alone", "do": "say", "say": "value a 1" }),
        json!({ "game": "theirs" }),
    ] {
        agent.refused("tickora_debug", wrong);
    }
    let _stand = Stand::open(&folder.path());
    let told = agent.done("tickora_debug", json!({ "rows": 2 }));
    assert_eq!(told["now"], Value::Null);
    let ticks: Vec<&Value> = told["ran"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| &row["tick"])
        .collect();
    assert_eq!(ticks, [&json!(3), &json!(2)]);
    let told = agent.done(
        "tickora_debug",
        json!({ "do": "next_line", "object": "door-a" }),
    );
    assert_eq!(
        (&told["now"]["line"], &told["ran"]),
        (&json!(3), &json!([]))
    );
    assert_eq!(told["now"]["called_by"][0]["box"], "run-aaaa");
    agent.refused("tickora_debug", json!({ "do": "mark", "line": 3 }));
    agent.refused("tickora_debug", json!({ "rows": 0 }));
}

#[test]
fn an_agent_plays_in_a_window_only_after_the_person_said_yes_and_stops_it() {
    let folder = Folder::new("plays-apart");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    let mut start = json!({ "do": "start", "in": "window", "level": LEVEL, "wait_seconds": 0 });
    for agrees in [false, true] {
        let asked = agent.done("tickora_play", start.clone());
        assert_eq!(
            (&asked["answer"], &asked["playing"], &asked["in"]),
            (&json!("waiting"), &json!(false), &Value::Null)
        );
        stand.person_answers(agrees);
        start["question"] = asked["question"].clone();
        let told = agent.done("tickora_play", start.clone());
        assert_eq!(told["answer"], if agrees { "yes" } else { "no" });
        assert_eq!(told["playing"], agrees);
        start.as_object_mut().unwrap().remove("question");
    }
    let looked = agent.done("tickora_play", json!({}));
    assert_eq!(
        (&looked["in"], &looked["level"]),
        (&json!("window"), &json!(LEVEL))
    );
    assert!(looked.get("answer").is_none());
    let ended = agent.done("tickora_play", json!({ "do": "stop" }));
    assert_eq!(
        (&ended["playing"], &ended["in"]),
        (&json!(false), &Value::Null)
    );
}

#[test]
fn a_new_level_a_copy_and_copied_objects_are_steps_of_the_agent_in_the_editor() {
    let folder = Folder::new("levels-linked");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    let (lamp, _) = agent.places_a_lamp();
    let store = "levels/coal_store.level.json";
    agent.done("tickora_new_level", json!({ "name": "Coal store" }));
    agent.done(
        "tickora_copy_objects",
        json!({ "level": LEVEL, "ids": [lamp], "to": store }),
    );
    let graph = "levels/coal_store.graph.json";
    let text = r#"{"format": "tickora-graph 0", "functions": {}}"#;
    let write = json!({ "level": store, "file": graph, "text": text });
    let written = agent.done("tickora_write_script", write);
    let copy = json!({ "name": "Attic", "copy_of": store });
    let made = agent.done("tickora_new_level", copy.clone());
    assert_eq!(made["editor"]["linked"], true);
    let steps = stand.steps();
    assert!(steps.iter().all(|(by, _)| *by == Author::Agent));
    let names: Vec<&str> = steps.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(
        names[1..],
        [
            "New level Coal store",
            "Copy Lamp",
            written["step"].as_str().unwrap(),
            "Save level Attic"
        ]
    );
    let listed = agent.done(
        "tickora_list_objects",
        json!({ "level": "levels/attic.level.json" }),
    );
    assert_eq!(listed["objects"][0]["name"], "Lamp");
    let copied = json!({ "file": "levels/attic.graph.json" });
    let copied = agent.done("tickora_read_script", copied);
    assert_eq!(copied["text"], text);
    assert!(
        agent
            .refused("tickora_new_level", copy)
            .contains("already there")
    );
    stand.person_undoes();
    let listed = agent.done("tickora_list_objects", json!({}));
    assert_eq!(listed["levels"], json!([store, LEVEL]));
    let saved = agent.done("tickora_save_project", json!({}));
    assert_eq!(saved["written"], json!([graph, store, LEVEL]));
    let shared = json!({ "file": "scripts/doors.rhai", "text": "fn slam() {}" });
    agent.done("tickora_write_script", shared);
    agent.done(
        "tickora_read_script",
        json!({ "file": "scripts/doors.rhai" }),
    );
}

#[test]
fn a_saved_level_that_is_taken_back_goes_unless_the_person_saved_work_into_it() {
    let folder = Folder::new("back-linked");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    let zone = AssetPath::new("levels/zone.level.json").unwrap();
    let there = || folder.path().join(zone.as_str()).exists();
    let new = json!({ "name": "Zone" });
    agent.done("tickora_new_level", new.clone());
    agent.done("tickora_save_project", json!({}));
    agent.done("tickora_undo", json!({}));
    agent.done("tickora_save_project", json!({}));
    assert!(!there());

    agent.done("tickora_new_level", new);
    let work = Command::new(&zone, Edit::NameLevel("Mine".to_string()));
    let run = |command: &Command| {
        let mut stage = stand.stage.lock().unwrap();
        stage.run(Author::Person, "Work", vec![command.clone()])
    };
    run(&work).unwrap();
    agent.done("tickora_save_project", json!({}));
    stand.person_undoes();
    agent.done("tickora_undo", json!({}));
    let told = agent.refused("tickora_save_project", json!({}));
    assert!(told.contains("tickora_delete_file"), "{told}");
    assert!(there());
    let mut delete = json!({ "file": zone.as_str(), "wait_seconds": 0 });
    let asked = agent.done("tickora_delete_file", delete.clone());
    assert_eq!(asked["answer"], "waiting");
    stand.person_answers(true);
    delete["question"] = asked["question"].clone();
    assert_eq!(agent.done("tickora_delete_file", delete)["answer"], "yes");
    agent.done("tickora_save_project", json!({}));
    assert!(!there());
}

#[test]
fn after_a_crash_a_level_that_was_taken_back_is_there_again_and_saving_works() {
    let folder = Folder::new("back-crash");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    agent.done("tickora_new_level", json!({ "name": "Zone" }));
    agent.done("tickora_save_project", json!({}));
    agent.done("tickora_undo", json!({}));
    let (lamp, _) = agent.places_a_lamp();
    stand.crash();
    let zone = "levels/zone.level.json";
    let (_, listed) = agent.ids();
    assert!(news(&listed).contains(zone), "{listed}");
    assert_eq!(listed["levels"], json!([LEVEL, zone]));
    agent.done("tickora_save_project", json!({}));
    assert!(on_disk(&folder).contains(&lamp));
    assert!(folder.path().join(zone).exists());
}

#[test]
fn a_copied_level_that_the_editor_does_not_take_leaves_the_script_of_the_person_alone() {
    let folder = Folder::new("not-taken");
    let mut agent = Agent::with_a_saved_project(&folder);
    let mine = json!({ "level": LEVEL, "text": "fn agents(me, who) {}" });
    agent.done("tickora_write_script", mine);
    agent.done("tickora_save_project", json!({}));
    let copy = json!({ "name": "Zone", "copy_of": LEVEL });
    agent.done("tickora_new_level", copy);
    let stand = Stand::open(&folder.path());
    let zone = AssetPath::new("levels/zone.level.json").unwrap();
    let script = AssetPath::new("levels/zone.rhai").unwrap();
    let text = "fn persons(me, who) {}";
    let level = Edit::CreateFile(tickora_project::Level::new("Zone"));
    let commands = vec![
        Command::new(&zone, level),
        Command::new(&script, Edit::Script(Some(text.to_string()))),
    ];
    let made = {
        let mut stage = stand.stage.lock().unwrap();
        stage.run(Author::Person, "New level", commands)
    };
    assert_eq!(made, Ok(true));
    let (_, listed) = agent.ids();
    assert!(
        news(&listed).contains("its level was not taken"),
        "{listed}"
    );
    let stage = stand.stage.lock().unwrap();
    assert_eq!(stage.project.script(&script), Some(text));
}

#[test]
fn several_objects_change_in_the_editor_as_one_step_and_not_after_the_person_deleted_one() {
    let folder = Folder::new("several-linked");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    let lamps = [agent.places_a_lamp().0, agent.places_a_lamp().0];
    let moved = json!({ "ids": lamps, "move_by": [0, 0, 20], "set": { "intensity": 3 } });
    let told = agent.done("tickora_set_object", moved.clone());
    assert_eq!(told["total"], 2);
    let name = "Set move_by, intensity of 2 objects".to_string();
    assert_eq!(stand.steps()[2..], [(Author::Agent, name)]);

    let gone = ObjectId::new(&lamps[1]).unwrap();
    stand.person("Delete the lamp", Edit::Delete(gone));
    let why = agent.refused("tickora_set_object", moved);
    assert!(why.contains(&lamps[1]), "{why}");
    assert_eq!(stand.steps().len(), 4);
    let (_, listed) = agent.ids();
    assert_eq!(listed["objects"][0]["at"], json!([300, 0, 170]));

    let kept = json!({ "ids": [lamps[0]] });
    assert_eq!(agent.done("tickora_delete_object", kept)["total"], 1);
    assert!(!stand.has(&lamps[0]));
}

#[test]
fn many_objects_are_deleted_only_after_the_person_said_yes() {
    let folder = Folder::new("many-linked");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    let set = ManyDeletes {
        rule: Rule::Ask,
        above: 2,
    };
    stand.stage.lock().unwrap().guard.many = set;
    let lamps: Vec<String> = (0..4).map(|_| agent.places_a_lamp().0).collect();
    let opened = agent.done("tickora_open_project", json!({}));
    assert_eq!(opened["many_deletes"], json!({ "rule": "ask", "above": 2 }));

    let to_hall = json!({ "ids": lamps, "folder": "Hall" });
    agent.done("tickora_set_object", to_hall);
    let mut all = json!({ "in_folder": "Hall", "wait_seconds": 0 });
    let asked = agent.done("tickora_delete_object", all.clone());
    assert_eq!(
        (&asked["answer"], &asked["step"]),
        (&json!("waiting"), &Value::Null)
    );
    assert!(stand.has(&lamps[0]));
    stand.person_answers(false);
    all["question"] = asked["question"].clone();
    let told = agent.done("tickora_delete_object", all.clone());
    assert_eq!(told["answer"], "no");

    all.as_object_mut().unwrap().remove("question");
    let asked = agent.done("tickora_delete_object", all.clone());
    stand.person_answers(true);
    all["question"] = asked["question"].clone();
    let told = agent.done("tickora_delete_object", all);
    let name = "Delete 4 objects in Main";
    assert_eq!(
        (&told["answer"], &told["step"]),
        (&json!("yes"), &json!(name))
    );
    assert!(lamps.iter().all(|lamp| !stand.has(lamp)));
}

#[test]
fn many_deletes_made_alone_do_not_slip_into_an_editor_that_opens_later() {
    let folder = Folder::new("many-later");
    let mut agent = Agent::with_a_saved_project(&folder);
    let lamps: Vec<String> = (0..4).map(|_| agent.places_a_lamp().0).collect();
    agent.done("tickora_save_project", json!({}));
    agent.done("tickora_delete_object", json!({ "ids": lamps }));
    let stand = Stand::open(&folder.path());
    stand.stage.lock().unwrap().guard.many.above = 2;
    let (left, listed) = agent.ids();
    assert_eq!(left.len(), 2, "{listed}");
    assert!(
        news(&listed).contains("the person has to agree"),
        "{listed}"
    );
}

#[test]
fn unsaved_work_of_a_crashed_editor_that_the_agent_deletes_is_in_a_backup() {
    let folder = Folder::new("crash-loss");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    let (lamp, _) = agent.places_a_lamp();
    let name = Field::Name("By the stairs".to_string());
    stand.person("Name it", Edit::Change(ObjectId::new(&lamp).unwrap(), name));
    agent.ids();
    stand.crash();
    agent.done("tickora_delete_object", json!({ "id": lamp }));
    agent.done("tickora_save_project", json!({}));
    assert!(!on_disk(&folder).contains("By the stairs"));
    let backups = tickora_project::Backups::open(&folder.path()).unwrap();
    let kept = backups.all().unwrap().into_iter();
    let kept = kept.flat_map(|backup| backup.read_files().unwrap());
    let has = |(_, bytes): (_, Vec<u8>)| String::from_utf8_lossy(&bytes).contains("By the stairs");
    assert!(kept.into_iter().any(has));
}

#[test]
fn a_no_holds_when_the_editor_has_closed() {
    let folder = Folder::new("no-and-closed");
    let mut agent = Agent::with_a_saved_project(&folder);
    let mut stand = Stand::open(&folder.path());
    let (lamp, _) = agent.places_a_lamp();
    agent.done("tickora_save_project", json!({}));
    agent.done("tickora_new_level", json!({ "name": "Attic" }));
    agent.done("tickora_save_project", json!({}));
    let mut delete = json!({ "file": LEVEL, "wait_seconds": 0 });
    let asked = agent.done("tickora_delete_file", delete.clone());
    stand.person_answers(false);
    delete["question"] = asked["question"].clone();
    assert_eq!(agent.done("tickora_delete_file", delete)["answer"], "no");
    stand.close();
    let again = json!({ "level": LEVEL, "id": lamp });
    let why = agent.refused("tickora_delete_object", again);
    assert!(why.contains("said no"), "{why}");
}

#[test]
fn an_agent_changes_nothing_of_a_crashed_editor_before_it_is_in_a_backup() {
    let folder = Folder::new("crash-no-backup");
    let mut agent = Agent::with_a_saved_project(&folder);
    let stand = Stand::open(&folder.path());
    let (lamp, _) = agent.places_a_lamp();
    let backups = folder.path().join("work/editor/backups");
    let _ = fs::remove_dir_all(&backups);
    fs::write(&backups, "in the way").unwrap();
    stand.crash();
    let delete = json!({ "id": lamp });
    let why = agent.refused("tickora_delete_object", delete.clone());
    assert!(why.contains("cannot be kept as a backup"), "{why}");
    agent.refused("tickora_save_project", json!({}));
    fs::remove_file(&backups).unwrap();
    agent.done("tickora_delete_object", delete);
    let backups = tickora_project::Backups::open(&folder.path()).unwrap();
    let kept = backups.all().unwrap().into_iter();
    let mut kept = kept.flat_map(|backup| backup.read_files().unwrap());
    let has = |(_, bytes): (_, Vec<u8>)| String::from_utf8_lossy(&bytes).contains(&lamp);
    assert!(kept.any(has));
}
