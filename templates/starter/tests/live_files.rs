use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use starter_game::added;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::level::home;
use tickora_app::{Place, session};
use tickora_core::input::InputLog;
use tickora_core::path::AssetPath;
use tickora_core::sim::Runner;
use tickora_editor::egui::{Event, Key, Modifiers};
use tickora_editor::fields::Target;
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::picture::Screenless;
use tickora_editor::play::{CHANGED, SESSION};
use tickora_project::{Author, Edit, Field, Hundredths, Kinds, Object, ObjectId, Value};
use tickora_render::{AdapterChoice, GraphicsDevice, Image};

const SIZE: (u32, u32) = (960, 540);
const SEED: u64 = 5;
const FRAME: Duration = Duration::from_millis(25);
const ABOUT_A_SECOND: usize = 48;
const SIDE: u32 = 1_024;
const LEVEL: &str = "one_wall";
const MATERIAL: &str = "assets/materials/paint.material.json";
const PICTURE: &str = "assets/textures/paint.png";
const MODEL: &str = "assets/meshes/plank.glb";
const SOUND: &str = "assets/audio/hum.wav";
const RATE: u32 = 48_000;
const RED: [u8; 3] = [220, 20, 20];
const BLUE: [u8; 3] = [20, 20, 220];
const WHITE: [u8; 3] = [255; 3];

const ONE_WALL: &str = r#"{
  "format": "tickora-level 0",
  "name": "One wall",
  "world": {"ambient": [2, 2, 2]},
  "objects": [
    {"id": "start-a", "kind": "start", "at": [100, 100, 0]},
    {"id": "mesh-floor", "kind": "mesh", "at": [100, 100, 0], "set": {"mesh": "meshes/floor.glb"}},
    {"id": "mesh-wall", "kind": "mesh", "at": [200, 100, 0], "turn": [0, 180, 0],
     "set": {"mesh": "meshes/plank.glb", "material": "materials/paint.material.json"}},
    {"id": "sound-hum", "kind": "sound", "at": [100, 100, 100],
     "set": {"sound": "audio/hum.wav", "loop": true, "starts_playing": true}}
  ]
}"#;

type Saved = (&'static str, Vec<u8>);

struct Desk {
    folder: PathBuf,
    editor: Screenless,
}

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, copy) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy_all(&path, &copy);
        } else {
            std::fs::copy(&path, &copy).unwrap();
        }
    }
}

fn material(color: [f32; 3]) -> String {
    let [red, green, blue] = color;
    format!(
        r#"{{"format": "tickora-material", "version": 0, "color": [{red}, {green}, {blue}], "color_picture": "textures/paint.png", "rough": 0.9}}"#
    )
}

fn painted([red, green, blue]: [u8; 3]) -> Vec<u8> {
    let texel = |at: u32| [red, green, blue.saturating_sub((at % 8) as u8), 255];
    let image = Image {
        width: SIDE,
        height: SIDE,
        pixels: (0..SIDE * SIDE).flat_map(texel).collect(),
    };
    image.to_png().unwrap()
}

fn tone(level: i16, seconds: u32) -> Vec<u8> {
    let count = RATE * seconds;
    let bytes = count * 2;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + bytes).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1u16, 1].map(u16::to_le_bytes).concat());
    wav.extend([RATE, RATE * 2].map(u32::to_le_bytes).concat());
    wav.extend([2u16, 16].map(u16::to_le_bytes).concat());
    wav.extend(b"data");
    wav.extend(bytes.to_le_bytes());
    wav.extend((0..count).flat_map(|_| level.to_le_bytes()));
    wav
}

impl Desk {
    fn new(name: &str) -> Desk {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("live-{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        copy_all(&home().join("assets"), &folder.join("assets"));
        std::fs::create_dir_all(folder.join("levels")).unwrap();
        let about = format!(
            r#"{{"format": "tickora-project 0", "name": "Live", "first_level": "levels/{LEVEL}.level.json"}}"#
        );
        std::fs::write(folder.join("tickora.json"), about).unwrap();
        let level = folder.join(format!("levels/{LEVEL}.level.json"));
        std::fs::write(level, ONE_WALL).unwrap();
        std::fs::write(folder.join(MATERIAL), material([1.0; 3])).unwrap();
        std::fs::write(folder.join(PICTURE), painted(RED)).unwrap();
        std::fs::write(folder.join(SOUND), tone(4_000, 2)).unwrap();
        std::fs::copy(folder.join("assets/meshes/wall_a.glb"), folder.join(MODEL)).unwrap();
        let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
        let project = OpenProject::open(&folder).unwrap();
        let game = LinkedGame::new::<Window>(&folder).adding(added::to_the_level);
        let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), SIZE)
            .unwrap()
            .with_game(Some(game));
        editor.set_frame_seconds(FRAME.as_secs_f64());
        let mut desk = Desk { folder, editor };
        desk.wait(8);
        desk
    }

    fn wait(&mut self, frames: usize) {
        for _ in 0..frames {
            self.editor.frame(Vec::new());
        }
    }

    fn write(&self, file: &str, bytes: impl AsRef<[u8]>) {
        std::fs::write(self.folder.join(file), bytes).unwrap();
    }

    fn play(&mut self) {
        self.editor.app_mut().play_from(SEED).unwrap();
        self.wait(8);
    }

    fn ticks(&self) -> u64 {
        self.editor.app().play().unwrap().ticks()
    }

    fn colour(&self) -> [u8; 3] {
        let app = self.editor.app();
        let place = app.play().map_or(app.view().place(), |play| play.place());
        let middle = place.unwrap().center();
        let image = self.editor.picture().unwrap();
        let mut sums = [0u32; 3];
        for (x, y) in (0..256).map(|at| (at % 16, at / 16)) {
            let texel = image.pixel(middle.x as u32 + x, middle.y as u32 + y);
            for (sum, part) in sums.iter_mut().zip(texel) {
                *sum += u32::from(part);
            }
        }
        sums.map(|sum| (sum / 256) as u8)
    }

    fn shows(&self, words: &str) -> usize {
        let texts = self.editor.texts();
        texts.iter().filter(|it| it.text.contains(words)).count()
    }

    fn stop(&mut self) {
        for pressed in [true, false] {
            self.editor.frame(vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        assert!(self.editor.app().play().is_none());
    }
}

fn is_mostly(colour: [u8; 3], channel: usize) -> bool {
    let others = (0..3).filter(|other| *other != channel);
    others
        .into_iter()
        .all(|other| u32::from(colour[channel]) > 2 * u32::from(colour[other]) + 10)
}

fn follows_each_kind_of_picture(desk: &mut Desk) {
    assert!(is_mostly(desk.colour(), 0), "{:?}", desk.colour());
    desk.write(PICTURE, painted(BLUE));
    desk.wait(ABOUT_A_SECOND);
    assert!(is_mostly(desk.colour(), 2), "{:?}", desk.colour());
    assert_eq!(desk.shows("Read textures/paint.png again"), 1);

    desk.write(PICTURE, painted(WHITE));
    desk.write(MATERIAL, material([0.05, 1.0, 0.05]));
    desk.wait(ABOUT_A_SECOND);
    assert!(is_mostly(desk.colour(), 1), "{:?}", desk.colour());

    let whole = painted(BLUE);
    desk.write(MATERIAL, material([1.0; 3]));
    desk.wait(ABOUT_A_SECOND);
    let white = desk.colour();
    desk.write(PICTURE, &whole[..whole.len() / 2]);
    desk.wait(ABOUT_A_SECOND);
    let still = desk.colour().into_iter().zip(white);
    assert!(still.into_iter().all(|(now, then)| now.abs_diff(then) < 8));
    assert!(desk.shows("the last good one is used") > 0);
    desk.write(PICTURE, whole);
    desk.wait(ABOUT_A_SECOND);
    assert!(is_mostly(desk.colour(), 2), "{:?}", desk.colour());

    desk.write(MATERIAL, "{\"format\": \"tickora-mat");
    desk.wait(2 * ABOUT_A_SECOND);
    assert!(is_mostly(desk.colour(), 2), "{:?}", desk.colour());
    assert!(desk.shows("the last good one is used") > 0);
    desk.write(MATERIAL, material([1.0; 3]));
    desk.wait(ABOUT_A_SECOND);
}

#[test]
fn pictures_and_materials_change_in_the_running_game_which_goes_on() {
    let mut desk = Desk::new("pictures");
    desk.play();
    let (began, folder) = (desk.ticks(), desk.editor.app().play().unwrap().folder());
    let folder = folder.to_path_buf();
    follows_each_kind_of_picture(&mut desk);
    let play = desk.editor.app().play().unwrap();
    assert_eq!(play.folder(), folder);
    assert!(play.ticks() > began + 200);
    let sent = play.pictures_sent();
    assert_eq!(sent, 0);
    desk.stop();
    let (_, summary) = session::load::<Command>(&folder.join(SESSION)).unwrap();
    assert!(summary.changed.is_some_and(|tick| tick > 0));
}

#[test]
fn pictures_and_materials_change_in_the_view_without_a_game() {
    let mut desk = Desk::new("view");
    let mut camera = desk.editor.app().view().camera().unwrap();
    camera.location = [100.0, 100.0, 150.0];
    camera.rotation = tickora_render::Rotator::default();
    desk.editor.app_mut().view_mut().stand_at(camera);
    desk.wait(4);
    follows_each_kind_of_picture(&mut desk);
}

#[test]
fn a_model_is_seen_at_once_and_is_solid_from_the_next_play() {
    let mut desk = Desk::new("model");
    desk.play();
    let wall = ObjectId::new("mesh-wall").unwrap();
    desk.editor
        .app_mut()
        .select(Some(Target::Object(wall.clone())));
    let place = Place {
        project: Some(&desk.folder.clone()),
        start: Some(LEVEL),
    };
    let way = |place: Place| {
        let mut runner = Runner::new(Cellar::at(SEED, place).unwrap(), SEED);
        let mut log = InputLog::new();
        log.push(
            0,
            Command::Move {
                forward: 1,
                right: 0,
            },
        );
        for _ in 0..120 {
            runner.step(&log);
        }
        runner.sim().eye().x.to_f64()
    };
    let before = way(place);
    let flask = std::fs::read(desk.folder.join("assets/meshes/flask.glb")).unwrap();
    let old = std::fs::read(desk.folder.join(MODEL)).unwrap();

    desk.write(MODEL, &old[..old.len() / 2]);
    desk.wait(ABOUT_A_SECOND);
    assert!(is_mostly(desk.colour(), 0));
    assert!(desk.shows("the last good one is used") > 0);

    desk.write(MODEL, flask);
    desk.wait(ABOUT_A_SECOND);
    assert!(!is_mostly(desk.colour(), 0), "{:?}", desk.colour());
    assert!(desk.shows("what is solid") > 0);
    assert!(way(place) > before + 20.0);

    let flask = desk.colour();
    std::fs::remove_file(desk.folder.join(MODEL)).unwrap();
    desk.wait(ABOUT_A_SECOND);
    let still = desk.colour().into_iter().zip(flask);
    assert!(still.into_iter().all(|(now, then)| now.abs_diff(then) < 8));
    assert!(desk.shows("plank.glb: was deleted; the last good one is used") > 0);
    assert!(desk.editor.app().play().is_some());
    desk.stop();
    desk.wait(ABOUT_A_SECOND);
    let project = desk.editor.app().project().unwrap();
    let file = AssetPath::new("meshes/plank.glb").unwrap();
    assert!(project.assets().set().mesh_in(&file).is_err());
}

#[test]
fn a_deleted_picture_and_material_stay_until_the_game_ends() {
    let mut desk = Desk::new("deleted");
    desk.play();
    assert!(is_mostly(desk.colour(), 0), "{:?}", desk.colour());
    std::fs::remove_file(desk.folder.join(PICTURE)).unwrap();
    desk.wait(ABOUT_A_SECOND);
    assert!(is_mostly(desk.colour(), 0), "{:?}", desk.colour());
    assert!(desk.shows("paint.png: was deleted; the last good one is used") > 0);

    std::fs::remove_file(desk.folder.join(MATERIAL)).unwrap();
    desk.wait(2 * ABOUT_A_SECOND);
    assert!(is_mostly(desk.colour(), 0), "{:?}", desk.colour());
    assert!(desk.shows("It stays as it was until the game ends") > 0);
    let file = AssetPath::new(MATERIAL).unwrap();
    let text = |desk: &Desk| {
        let project = desk.editor.app().project().unwrap();
        project.text(&file).map(str::to_string)
    };
    assert_eq!(text(&desk), Some(material([1.0; 3])));
    desk.stop();
    desk.wait(4 * ABOUT_A_SECOND);
    assert_eq!(text(&desk), None);
}

fn loudest(runner: &Runner<Cellar>, mixer: &mut tickora_audio::Mixer) -> i32 {
    let block = <Cellar as tickora_mcp::Playable>::sound(mixer, runner.sim());
    let frames = block.frames.iter().flatten();
    frames.map(|sample| sample.abs()).max().unwrap_or(0)
}

#[test]
fn a_sound_that_is_playing_is_heard_as_its_new_file() {
    let mut desk = Desk::new("sound");
    std::fs::remove_file(desk.folder.join("assets/audio/cellar.wav")).unwrap();
    desk.wait(ABOUT_A_SECOND);
    desk.play();
    let folder = desk.folder.clone();
    let place = Place {
        project: Some(&folder),
        start: Some(LEVEL),
    };
    let mut runner = Runner::new(Cellar::at(SEED, place).unwrap(), SEED);
    let mut unchanged = Runner::new(Cellar::at(SEED, place).unwrap(), SEED);
    let mut mixer = <Cellar as tickora_mcp::Playable>::mixer();
    let log = InputLog::new();
    let mut hear = |runner: &mut Runner<Cellar>| {
        let mut most = 0;
        for _ in 0..30 {
            runner.step(&log);
            most = loudest(runner, &mut mixer);
        }
        most
    };
    let quiet = hear(&mut runner);
    assert!(quiet > 0);
    desk.write(SOUND, tone(16_000, 1));
    desk.wait(ABOUT_A_SECOND);
    let loud = hear(&mut runner);
    assert!(loud > 3 * quiet, "{quiet} {loud}");
    let whole = tone(8_000, 1);
    desk.write(SOUND, &whole[..20]);
    desk.wait(ABOUT_A_SECOND);
    assert_eq!(hear(&mut runner), loud);
    std::fs::remove_file(folder.join(SOUND)).unwrap();
    desk.wait(ABOUT_A_SECOND);
    assert_eq!(hear(&mut runner), loud);
    assert!(desk.shows("hum.wav: was deleted; the last good one is used") > 0);
    for _ in 0..120 {
        unchanged.step(&log);
    }
    assert_eq!(runner.state_hash(), unchanged.state_hash());
    desk.stop();
    desk.wait(ABOUT_A_SECOND);
    let project = desk.editor.app().project().unwrap();
    let file = AssetPath::new("audio/hum.wav").unwrap();
    assert!(!project.assets().set().sound_files.contains(&file));
}

#[test]
fn a_material_changed_by_an_agent_is_seen_in_the_running_game() {
    let mut desk = Desk::new("agent");
    desk.play();
    let project = desk.editor.app_mut().project_mut().unwrap();
    let file = AssetPath::new(MATERIAL).unwrap();
    let text = material([0.02, 0.02, 0.02]);
    let edit = Edit::Text(Some(text));
    let command = tickora_project::Command::new(&file, edit);
    project.run(Author::Agent, "Darker", vec![command]).unwrap();
    let before = desk.colour();
    desk.wait(4);
    assert!(
        desk.colour()[0] < before[0] / 2,
        "{before:?} {:?}",
        desk.colour()
    );
}

#[test]
fn a_lamp_told_to_hang_and_its_new_model_are_seen_in_the_running_game() {
    let mut desk = Desk::new("hangs");
    let level = AssetPath::new(&format!("levels/{LEVEL}.level.json")).unwrap();
    let id = ObjectId::new("point_light-a").unwrap();
    let before_his_eyes = [150, 100, 165].map(Hundredths::whole);
    let mut lamp = Object::new(id.clone(), "point_light", before_his_eyes);
    lamp.set(&Kinds::engine(), "intensity", Value::Real(0.01))
        .unwrap();
    let run = |desk: &mut Desk, by: Author, edit: Edit| {
        let project = desk.editor.app_mut().project_mut().unwrap();
        let command = tickora_project::Command::new(&level, edit);
        assert!(project.run(by, "Lamp", vec![command]).unwrap().is_some());
        desk.wait(8);
    };
    let hangs = |hangs: bool| {
        let field = Field::Setting("hangs".to_string(), Some(Value::Flag(hangs)));
        Edit::Change(id.clone(), field)
    };
    run(&mut desk, Author::Person, Edit::Create(lamp));
    desk.play();
    assert!(is_mostly(desk.colour(), 0), "{:?}", desk.colour());

    run(&mut desk, Author::Agent, hangs(true));
    let bulb = desk.colour();
    assert!(!is_mostly(bulb, 0), "{bulb:?}");
    let model = "assets/meshes/things/hanging_lamp.glb";
    let whole = std::fs::read(desk.folder.join(model)).unwrap();
    desk.write(model, &whole[..whole.len() / 2]);
    desk.wait(ABOUT_A_SECOND);
    assert!(!is_mostly(desk.colour(), 0), "{:?}", desk.colour());
    assert!(desk.shows("the last good one is used") > 0);
    let plank = std::fs::read(desk.folder.join(MODEL)).unwrap();
    desk.write(model, plank);
    desk.wait(ABOUT_A_SECOND);
    assert!(desk.shows("Read meshes/things/hanging_lamp.glb again") > 0);
    assert!(desk.editor.app().play().is_some());

    run(&mut desk, Author::Person, hangs(false));
    assert!(is_mostly(desk.colour(), 0), "{:?}", desk.colour());
}

#[test]
fn a_table_changed_by_another_program_reaches_the_running_game() {
    const TABLE: &str = "tables/prices.csv";
    const DEARER: &str = "name,cost\nlamp,12.5\n";
    let mut desk = Desk::new("table");
    std::fs::create_dir_all(desk.folder.join("tables")).unwrap();
    desk.write(TABLE, "name,cost\nlamp,3\n");
    desk.wait(3 * ABOUT_A_SECOND);
    desk.play();
    let folder = desk.editor.app().play().unwrap().folder().join(CHANGED);
    let in_the_game = || std::fs::read_to_string(folder.join(TABLE)).ok();
    assert_eq!(in_the_game(), None);

    desk.write(TABLE, DEARER);
    desk.wait(3 * ABOUT_A_SECOND);
    assert_eq!(in_the_game().as_deref(), Some(DEARER));

    let before = desk.ticks();
    desk.write(TABLE, "name,cost\n\"lamp,4\n");
    desk.wait(3 * ABOUT_A_SECOND);
    assert_eq!(in_the_game().as_deref(), Some(DEARER));
    assert!(desk.shows("The game goes on as it was. tables/prices.csv") > 0);
    assert!(desk.ticks() > before);
}

#[test]
fn a_running_game_keeps_its_script_when_an_item_gets_another_name() {
    const RAG: &str = "items/rag.item.json";
    const CLOTH: &str = "items/cloth.item.json";
    let mut desk = Desk::new("renamed");
    let script = format!("levels/{LEVEL}.rhai");
    let gives = |name: &str| format!("fn found(me, who) {{\n    give(\"{name}\", 1);\n}}\n");
    let item = r#"{"format": "tickora-item 0", "label": "rag", "model": "meshes/flask.glb"}"#;
    let run = |desk: &mut Desk, edits: Vec<(&str, Edit)>| {
        let commands = edits.into_iter().map(|(file, edit)| {
            tickora_project::Command::new(&AssetPath::new(file).unwrap(), edit)
        });
        let project = desk.editor.app_mut().project_mut().unwrap();
        let ran = project.run(Author::Person, "Items", commands.collect());
        assert!(ran.unwrap().is_some());
        desk.wait(4);
    };
    let text = |text: &str| Edit::Text(Some(text.to_string()));
    let code = |name: &str| Edit::Script(Some(gives(name)));
    run(
        &mut desk,
        vec![(RAG, text(item)), (script.as_str(), code("rag"))],
    );
    desk.play();
    let folder = desk.editor.app().play().unwrap().folder().join(CHANGED);
    let in_the_game = || std::fs::read_to_string(folder.join(&script)).ok();

    let rename = vec![
        (RAG, Edit::Text(None)),
        (CLOTH, text(item)),
        (script.as_str(), code("cloth")),
    ];
    run(&mut desk, rename);
    assert!(desk.shows("The game goes on as it was. items/rag.item.json was renamed") > 0);
    assert_eq!(in_the_game(), None);
    let project = desk.editor.app_mut().project_mut().unwrap();
    project.undo().unwrap();
    let louder = gives("rag").replace("1", "2");
    run(
        &mut desk,
        vec![(script.as_str(), Edit::Script(Some(louder.clone())))],
    );
    assert_eq!(in_the_game(), Some(louder));
}

#[test]
#[ignore = "it measures time, which other work on the machine disturbs"]
fn how_long_a_changed_file_stops_the_game() {
    let mut desk = Desk::new("time");
    desk.editor.do_not_wait_for_small_pictures();
    desk.play();
    let flask = std::fs::read(desk.folder.join("assets/meshes/creature_body.glb")).unwrap();
    let changes: [(&str, Option<Saved>); 5] = [
        ("nothing", None),
        ("a picture of 1,024", Some((PICTURE, painted(BLUE)))),
        (
            "a material",
            Some((MATERIAL, material([0.5; 3]).into_bytes())),
        ),
        ("a model", Some((MODEL, flask))),
        ("a sound", Some((SOUND, tone(9_000, 2)))),
    ];
    for (what, change) in changes {
        let read = |desk: &Desk| {
            let project = desk.editor.app().project().unwrap();
            (project.assets_read(), project.revision())
        };
        let before = read(&desk);
        if let Some((file, bytes)) = &change {
            desk.write(file, bytes);
        }
        let (start, mut seen_after) = (Instant::now(), None);
        let mut times = Vec::new();
        while start.elapsed() < Duration::from_secs(3) {
            let frame = Instant::now();
            desk.wait(1);
            times.push(frame.elapsed().as_secs_f64() * 1_000.0);
            if read(&desk) != before {
                seen_after.get_or_insert(start.elapsed().as_secs_f64());
            }
            std::thread::sleep(FRAME.saturating_sub(frame.elapsed()));
        }
        times.sort_by(f64::total_cmp);
        let longest = &times[times.len() - 3..];
        println!(
            "{what}: usual {:.1} ms, longest {longest:.1?} ms, read after {seen_after:.2?} s",
            times[times.len() / 2]
        );
    }
}
