use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tickora_core::path::AssetPath;
use tickora_link::{
    Client, Failed, Found, Guard, LinkFile, Listener, Made, Opened, Request, Shared, What, answer,
};
use tickora_project::{
    Author, Command, Edit, Field, Hundredths, Kinds, Level, Object, ObjectId, Project,
};

struct Desk {
    project: Project,
    revision: u64,
    saved: usize,
}

impl Shared for Desk {
    fn project(&self) -> &Project {
        &self.project
    }

    fn revision(&self) -> u64 {
        self.revision
    }

    fn unsaved(&self) -> Vec<AssetPath> {
        let changed = self.project.done().len() != self.saved;
        changed.then(file).into_iter().collect()
    }

    fn run(&mut self, by: Author, name: &str, commands: Vec<Command>) -> Result<bool, String> {
        let ran = self.project.run(by, name, commands);
        let ran = ran
            .map(|step| step.is_some())
            .map_err(|refusal| refusal.to_string())?;
        self.revision += u64::from(ran);
        Ok(ran)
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
        self.saved = self.project.done().len();
        Ok(vec![file()])
    }
}

fn file() -> AssetPath {
    AssetPath::new("levels/cellar.level.json").unwrap()
}

fn id(text: &str) -> ObjectId {
    ObjectId::new(text).unwrap()
}

fn lamp(name: &str) -> Command {
    let lamp = Object::new(id(name), "point_light", [Hundredths::ZERO; 3]);
    Command::new(&file(), Edit::Create(lamp))
}

fn moved(name: &str, x: i16) -> Command {
    let at = [Hundredths::whole(x), Hundredths::ZERO, Hundredths::ZERO];
    Command::new(&file(), Edit::Change(id(name), Field::At(at)))
}

fn desk() -> Desk {
    let project = Project::new(Kinds::engine(), [(file(), Level::new("Cellar"))]).unwrap();
    Desk {
        project,
        revision: 0,
        saved: 0,
    }
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("tickora-link-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn listen(folder: &Folder) -> (Listener, Arc<AtomicUsize>) {
    let woken = Arc::new(AtomicUsize::new(0));
    let count = woken.clone();
    let wake = move || {
        count.fetch_add(1, Ordering::SeqCst);
    };
    match Listener::open(folder.path(), wake).unwrap() {
        Opened::Listening(listener) => (listener, woken),
        Opened::Taken => panic!("nobody else listens here"),
    }
}

fn link(folder: &Folder) -> Client {
    match Client::find(folder.path()) {
        Found::Linked(client) => client,
        Found::Nothing => panic!("there is no link file"),
        Found::Dead(reason) => panic!("{reason}"),
    }
}

fn serving<T: Send>(
    listener: &Listener,
    desk: &mut Desk,
    asks: impl FnOnce() -> T + Send,
) -> (T, Vec<Made>) {
    std::thread::scope(|scope| {
        let asking = scope.spawn(asks);
        let mut made = Vec::new();
        let began = Instant::now();
        while !asking.is_finished() {
            assert!(began.elapsed() < Duration::from_secs(30), "the link hangs");
            match listener.take() {
                Some(asked) => {
                    let (reply, did) = answer(desk, &mut Guard::default(), &asked.request);
                    made.extend(did);
                    asked.answer(reply);
                }
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        }
        (asking.join().unwrap(), made)
    })
}

fn silent(port: u16, sent: &[u8]) -> bool {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream.write_all(sent).unwrap();
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    answer.is_empty()
}

#[test]
fn a_stranger_gets_no_answer_and_the_right_secret_gets_in() {
    let folder = Folder::new("stranger");
    let (listener, _) = listen(&folder);
    let port = listener.port();
    let file = LinkFile::read(folder.path()).unwrap().unwrap();
    assert_eq!(file.port, port);
    assert_eq!(file.secret.len(), 64);
    let wrong = format!("{{\"tickora_link\":1,\"secret\":\"{}\"}}\n", "0".repeat(64));
    assert!(silent(port, wrong.as_bytes()));
    assert!(silent(
        port,
        b"POST / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n{}\n"
    ));
    assert!(silent(port, b"{\"ask\":\"state\"}\n"));
    assert!(silent(port, &vec![b'a'; 10_000]));
    assert!(silent(port, b""));
    assert_eq!(listener.links(), 0);
    assert!(listener.take().is_none());
    let other = LinkFile {
        secret: "f".repeat(64),
        ..file.clone()
    };
    assert!(Client::connect(&other).is_err());
    let client = Client::connect(&file).unwrap();
    assert_eq!(listener.links(), 1);
    drop(client);
}

#[test]
fn a_stranger_that_sends_its_first_line_slowly_is_closed_too() {
    let folder = Folder::new("slow");
    let (listener, _) = listen(&folder);
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, listener.port())).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let began = Instant::now();
    loop {
        assert!(began.elapsed() < Duration::from_secs(6), "it is still open");
        if stream.write_all(b"a").is_err() {
            break;
        }
        match stream.read(&mut [0u8; 8]) {
            Ok(0) => break,
            Ok(_) => panic!("a stranger got an answer"),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Err(error) if error.kind() == ErrorKind::TimedOut => {}
            Err(_) => break,
        }
    }
}

#[test]
fn another_secret_each_time_and_the_file_goes_with_the_listener() {
    let folder = Folder::new("file");
    let (listener, _) = listen(&folder);
    let first = LinkFile::read(folder.path()).unwrap().unwrap();
    let ignored = folder.path().join("work/editor/.gitignore");
    assert_eq!(std::fs::read_to_string(ignored).unwrap(), "*\n");
    assert!(matches!(
        Listener::open(folder.path(), || {}).unwrap(),
        Opened::Taken
    ));
    assert_eq!(
        LinkFile::read(folder.path()).unwrap().as_ref(),
        Some(&first)
    );
    drop(listener);
    assert_eq!(LinkFile::read(folder.path()).unwrap(), None);
    assert!(matches!(Client::find(folder.path()), Found::Nothing));
    let (_listener, _) = listen(&folder);
    let second = LinkFile::read(folder.path()).unwrap().unwrap();
    assert_ne!(first.secret, second.secret);
}

#[test]
fn a_link_file_left_by_a_dead_editor_is_found_dead_and_written_over() {
    let folder = Folder::new("dead");
    let left = LinkFile {
        port: 1,
        secret: "a".repeat(64),
        process: 1,
    };
    left.write(folder.path()).unwrap();
    assert!(matches!(Client::find(folder.path()), Found::Dead(_)));
    let (_listener, _) = listen(&folder);
    assert!(matches!(Client::find(folder.path()), Found::Linked(_)));
}

#[test]
fn the_agent_makes_steps_reads_the_person_s_and_takes_back_only_its_own() {
    let folder = Folder::new("steps");
    let (listener, woken) = listen(&folder);
    let mut desk = desk();
    let mut client = link(&folder);

    let (first, _) = serving(&listener, &mut desk, || client.state(None).unwrap());
    let content = first.content.clone().unwrap();
    assert_eq!(content.levels.len(), 1);
    assert_eq!((first.done, first.undone), (0, 0));
    let (again, _) = serving(&listener, &mut desk, || client.state(Some(first.revision)));
    assert_eq!(again.unwrap().content, None);

    let (ran, made) = serving(&listener, &mut desk, || {
        client.run("Place lamp-a", &[lamp("lamp-a")]).unwrap()
    });
    assert!(ran.0);
    assert_eq!(made[0].what, What::Ran);
    assert_eq!(made[0].touched, vec![(file(), Some(id("lamp-a")))]);
    let step = desk.project.done().next_back().unwrap();
    assert_eq!((step.by(), step.name()), (Author::Agent, "Place lamp-a"));
    assert_eq!(ran.1.unsaved, vec![file()]);
    assert!(woken.load(Ordering::SeqCst) > 0);

    desk.run(Author::Person, "Move lamp-a", vec![moved("lamp-a", 250)])
        .unwrap();
    let (seen, _) = serving(&listener, &mut desk, || client.state(Some(ran.1.revision)));
    let seen = seen.unwrap().content.unwrap();
    let level = Level::read(desk.project.kinds(), seen.levels[0].1.as_bytes()).unwrap();
    assert_eq!(
        level.object(&id("lamp-a")).unwrap().at[0],
        Hundredths::whole(250)
    );

    let (refused, made) = serving(&listener, &mut desk, || client.undo());
    let Err(Failed::Refused(why)) = refused else {
        panic!("the agent took back a person's step");
    };
    assert!(
        why.contains("Move lamp-a") && why.contains("only a person"),
        "{why}"
    );
    assert!(made.is_empty());
    assert_eq!(desk.project.done().len(), 2);

    assert!(desk.undo());
    let (taken, made) = serving(&listener, &mut desk, || client.undo().unwrap());
    assert_eq!(taken.step, "Place lamp-a");
    assert_eq!(taken.levels, vec![file().to_string()]);
    assert_eq!(made[0].what, What::Undid);
    assert_eq!(desk.project.level(&file()).unwrap().objects().len(), 0);
    let (redone, _) = serving(&listener, &mut desk, || client.redo().unwrap());
    assert_eq!((redone.state.done, redone.state.undone), (1, 1));
    let (refused, _) = serving(&listener, &mut desk, || client.redo());
    assert!(matches!(refused, Err(Failed::Refused(_))));

    let (saved, _) = serving(&listener, &mut desk, || client.save().unwrap());
    assert_eq!(saved.0, vec![file().to_string()]);
    assert!(saved.1.unsaved.is_empty());
}

#[test]
fn a_command_that_no_longer_fits_changes_nothing_and_says_why() {
    let folder = Folder::new("fits");
    let (listener, _) = listen(&folder);
    let mut desk = desk();
    let mut client = link(&folder);
    serving(&listener, &mut desk, || {
        client.run("Place lamp-a", &[lamp("lamp-a")]).unwrap()
    });
    let delete = Command::new(&file(), Edit::Delete(id("lamp-a")));
    desk.run(Author::Person, "Delete lamp-a", vec![delete])
        .unwrap();
    let before = desk.project.clone();
    let both = [lamp("lamp-b"), moved("lamp-a", 100)];
    let (refused, made) = serving(&listener, &mut desk, || client.run("Two", &both));
    let Err(Failed::Refused(why)) = refused else {
        panic!("a command on a deleted object ran");
    };
    assert!(why.contains("lamp-a"), "{why}");
    assert!(made.is_empty());
    assert!(desk.project == before);
    let (twice, _) = serving(&listener, &mut desk, || {
        client.run("Place lamp-b", &[lamp("lamp-b")]).unwrap();
        client.run("Place lamp-b", &[lamp("lamp-b")])
    });
    assert!(matches!(twice, Err(Failed::Refused(_))));
    assert_eq!(desk.project.level(&file()).unwrap().objects().len(), 1);
}

#[test]
fn a_change_that_takes_long_is_never_called_unmade() {
    let folder = Folder::new("long");
    let (listener, _) = listen(&folder);
    let mut desk = desk();
    let mut client = link(&folder);
    std::thread::scope(|scope| {
        let asking = scope.spawn(|| client.run("Place lamp-a", &[lamp("lamp-a")]));
        let began = Instant::now();
        let asked = loop {
            assert!(
                began.elapsed() < Duration::from_secs(5),
                "nothing was asked"
            );
            match listener.take() {
                Some(asked) => break asked,
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        };
        std::thread::sleep(Duration::from_millis(9_300));
        let (reply, _) = answer(&mut desk, &mut Guard::default(), &asked.request);
        asked.answer(reply);
        assert!(asking.join().unwrap().unwrap().0);
    });
    assert_eq!(desk.project.done().len(), 1);
}

#[test]
fn each_side_goes_on_when_the_other_goes_away() {
    let folder = Folder::new("away");
    let (listener, _) = listen(&folder);
    let mut desk = desk();
    let mut client = link(&folder);
    serving(&listener, &mut desk, || {
        client.run("Place lamp-a", &[lamp("lamp-a")]).unwrap()
    });
    drop(client);
    let began = Instant::now();
    while listener.links() > 0 {
        assert!(began.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(desk.project.done().len(), 1);
    assert!(desk.undo());

    let mut client = link(&folder);
    drop(listener);
    assert!(matches!(client.state(None), Err(Failed::Lost(_))));
    assert!(matches!(Client::find(folder.path()), Found::Nothing));
}

#[test]
fn an_agent_does_no_step_again_that_takes_a_file_away() {
    let script = AssetPath::new("levels/cellar.rhai").unwrap();
    let mut desk = desk();
    let write = Command::new(&script, Edit::Script(Some("fn a(me, who) {}".to_string())));
    desk.run(Author::Person, "Write", vec![write]).unwrap();
    for (by, why) in [
        (Author::Agent, "tickora_delete_file"),
        (Author::Outside, "only a person may"),
        (Author::Person, "only a person may"),
    ] {
        let delete = Command::new(&script, Edit::Script(None));
        desk.run(by, "Delete", vec![delete]).unwrap();
        assert!(desk.undo());
        let (told, made) = answer(&mut desk, &mut Guard::default(), &Request::Redo);
        assert!(told.compact().contains(why), "{by:?}: {}", told.compact());
        assert_eq!(made, None);
        assert!(desk.project.script(&script).is_some());
        assert!(desk.redo(), "a person still may");
        assert!(desk.project.script(&script).is_none());
        assert!(desk.undo());
    }
}

#[test]
fn an_agent_takes_no_file_away_without_the_question_and_writes_over_none() {
    let path = |text: &str| AssetPath::new(text).unwrap();
    let (script, graph) = (path("levels/cellar.rhai"), path("levels/cellar.graph.json"));
    let (item, attic) = (
        path("items/fuse.item.json"),
        path("levels/attic.level.json"),
    );
    let mut desk = desk();
    let held = [
        Command::new(&script, Edit::Script(Some("fn a(me, who) {}".to_string()))),
        Command::new(&graph, Edit::Script(Some("{}".to_string()))),
        Command::new(&item, Edit::Text(Some("{}".to_string()))),
    ];
    desk.run(Author::Person, "Write", held.to_vec()).unwrap();
    let before = desk.project.clone();
    let create = |file: &AssetPath| Command::new(file, Edit::CreateFile(Level::new("Empty")));
    let delete = Command::new(&file(), Edit::DeleteFile);
    let asks_first = [
        vec![delete.clone()],
        vec![create(&attic), delete.clone()],
        vec![delete, create(&file())],
        vec![Command::new(&file(), Edit::MoveFile(attic.clone()))],
        vec![Command::new(&script, Edit::Script(None))],
        vec![Command::new(&graph, Edit::Script(None))],
        vec![Command::new(&item, Edit::Text(None))],
    ];
    let taken = [
        vec![create(&file())],
        vec![create(&path("levels/Cellar.level.json"))],
    ];
    let folder = Folder::new("takes-away");
    let (listener, _) = listen(&folder);
    let mut client = link(&folder);
    serving(&listener, &mut desk, || {
        for (lists, why) in [
            (&asks_first[..], "tickora_delete_file"),
            (&taken[..], "is taken by"),
        ] {
            for commands in lists {
                let Err(Failed::Refused(told)) = client.run("Take away", commands) else {
                    panic!("{commands:?} went through");
                };
                assert!(told.contains(why), "{commands:?}: {told}");
            }
        }
        assert!(client.run("New", &[create(&attic)]).unwrap().0);
        assert_eq!(client.undo().unwrap().step, "New");
    });
    let texts = |project: &Project| {
        let levels = project
            .levels()
            .map(|(file, level)| (file.clone(), level.write()));
        let scripts = project
            .scripts()
            .map(|(file, _)| (file.clone(), String::new()));
        let texts = project
            .texts()
            .map(|(file, _)| (file.clone(), String::new()));
        levels.chain(scripts).chain(texts).collect::<Vec<_>>()
    };
    assert_eq!(texts(&desk.project), texts(&before));
    assert_eq!(desk.project.done().len(), 1);
}
