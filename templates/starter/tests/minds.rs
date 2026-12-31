mod talk;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use talk::{Agent, Copy, a_copy_of_the_game};
use tickora_app::Place;
use tickora_app::session::{self, Summary};
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::path::AssetPath;
use tickora_core::sim::Runner;
use tickora_editor::egui::{Event, Key, Modifiers, PointerButton};
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::panel::Panel;
use tickora_editor::picture::Screenless;
use tickora_editor::play::SESSION;
use tickora_objects::{Hidden, Watcher};
use tickora_play::mover::distance;
use tickora_render::{AdapterChoice, GraphicsDevice, Image};

const SIZE: (u32, u32) = (1280, 720);
const SEED: u64 = 5;
const HUNT: &str = "levels/hunt.level.json";
const FRAME: Duration = Duration::from_millis(25);
const FRAMES: u32 = 24;
const WAY: &str = "Where it goes, and its way";
const HUNTS: &str = "Hunter: hunts the player";

fn floors() -> String {
    let floors = (0..10).flat_map(|x| {
        (0..3).map(move |y| {
            let (east, north) = (100 + x * 200, 100 + y * 200);
            format!(
                r#"{{"id": "mesh-{x}x{y}", "kind": "mesh", "at": [{east}, {north}, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
            )
        })
    });
    floors.collect::<Vec<_>>().join(",")
}

fn creature(id: &str, name: &str, y: i32, more: &str) -> String {
    format!(
        r#"{{"id": "creature-{id}", "kind": "creature", "name": "{name}", "at": [1300, {y}, 0], "turn": [0, 180, 0],
            "set": {{"step_sound": "audio/creature_step_1.wav"{more}}}}}"#
    )
}

fn game(name: &str) -> Copy {
    let game = a_copy_of_the_game(name);
    let level = format!(
        r#"{{"format": "tickora-level 0", "objects": [{}, {}, {},
            {{"id": "start-a", "kind": "start", "at": [120, 300, 0]}},
            {{"id": "point_light-a", "kind": "point_light", "name": "Lamp", "at": [500, 300, 220],
              "set": {{"intensity": 6, "attenuation_radius": 900}}}}]}}"#,
        floors(),
        creature("a", "Hunter", 200, r#", "mind": "hunter""#),
        creature("b", "Sleeper", 500, r#", "asleep": true"#),
    );
    std::fs::write(game.0.join(HUNT), level).unwrap();
    game
}

fn editor(folder: &Path) -> Screenless {
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut project = OpenProject::open(folder).unwrap();
    project.show_level(&AssetPath::new(HUNT).unwrap()).unwrap();
    let game = LinkedGame::new::<Window>(folder);
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), SIZE)
        .unwrap()
        .with_game(Some(game));
    editor.set_frame_seconds(FRAME.as_secs_f64());
    editor.frame(Vec::new());
    editor
}

fn frames(editor: &mut Screenless, count: u32) {
    for _ in 0..count {
        editor.frame(Vec::new());
    }
}

fn stop(editor: &mut Screenless) -> Summary {
    let folder = editor.app().play().unwrap().folder().to_path_buf();
    for pressed in [true, false] {
        editor.frame(vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
    assert!(editor.app().play().is_none());
    session::load::<Command>(&folder.join(SESSION)).unwrap().1
}

fn shows(editor: &Screenless, words: &str) -> bool {
    let mut texts = editor.texts().into_iter();
    texts.any(|text| text.text.contains(words))
}

fn press(editor: &mut Screenless, words: &str) {
    let texts = editor.texts();
    let text = texts.iter().rev().find(|text| text.text == words);
    let at = text.expect(words).place.center();
    editor.frame(vec![Event::PointerMoved(at)]);
    for pressed in [true, false] {
        editor.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    frames(editor, 2);
}

fn is_of_the_way([red, green, blue, _]: [u8; 4]) -> bool {
    red > 200 && blue > 200 && green < 80
}

fn pixels_of_the_way(image: &Image) -> usize {
    let pixels = image.pixels.chunks_exact(4);
    let pixels = pixels.map(|part| [part[0], part[1], part[2], part[3]]);
    pixels.filter(|pixel| is_of_the_way(*pixel)).count()
}

fn keep(image: &Image, name: &str) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("minds-pictures");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{name}.png"));
    std::fs::write(file, image.to_png().unwrap()).unwrap();
}

fn of_the_play(editor: &Screenless) -> &Watcher {
    editor.app().play().unwrap().watcher().unwrap()
}

#[test]
fn the_editor_draws_where_the_hunter_goes_while_the_game_plays_and_changes_nothing() {
    let game = game("minds-drawn");
    let mut editor = editor(&game.0);
    editor.app_mut().play_from(SEED).unwrap();
    frames(&mut editor, FRAMES);
    assert!(editor.app().play().unwrap().watcher().is_none());
    assert!(!shows(&editor, WAY));
    let plain = editor.picture().unwrap();
    keep(&plain, "off");
    let without = stop(&mut editor);

    editor.app_mut().tools_mut().marks.minds = true;
    editor.app_mut().play_from(SEED).unwrap();
    frames(&mut editor, FRAMES);
    let watcher = of_the_play(&editor);
    let hunter = watcher.mind("Hunter").unwrap();
    assert_eq!(hunter.does, "hunts the player");
    assert_eq!(hunter.sight.hidden, None);
    assert!(
        hunter
            .sight
            .lights
            .iter()
            .any(|light| light == "his own lamp")
    );
    let goes_to = hunter.goes_to.unwrap();
    assert!(distance(goes_to, hunter.sight.player) < Fx::from_int(60));
    assert_eq!(hunter.way.last(), Some(&goes_to));
    let sleeper = watcher.mind("Sleeper").unwrap();
    assert_eq!(sleeper.sight.hidden, Some(Hidden::Asleep));
    assert!(shows(&editor, WAY) && shows(&editor, HUNTS));
    assert!(shows(&editor, "Sleeper: sleeps"));
    let drawn = editor.picture().unwrap();
    keep(&drawn, "all");
    let (before, after) = (pixels_of_the_way(&plain), pixels_of_the_way(&drawn));
    assert!(after > before + 50, "{before} {after}");
    assert_eq!(stop(&mut editor), without);
}

#[test]
fn it_is_switched_while_the_game_plays_for_one_creature_and_read_in_the_panel_when_paused() {
    let game = game("minds-panel");
    let mut editor = editor(&game.0);
    editor.app_mut().open(Panel::Minds);
    editor.app_mut().play_from(SEED).unwrap();
    frames(&mut editor, FRAMES);
    for words in [
        "Player last known",
        "seen at",
        "hunts the player",
        "it sees him",
    ] {
        assert!(shows(&editor, words), "{words}");
    }
    assert!(!shows(&editor, WAY));
    press(&mut editor, "View");
    press(&mut editor, "Creature Minds");
    assert!(editor.app().tools().marks.minds);
    frames(&mut editor, 2);
    assert!(shows(&editor, HUNTS) && shows(&editor, "Sleeper: sleeps"));
    editor.app_mut().tools_mut().marks.one_mind = true;
    editor.app_mut().minds_mut().choose("creature-a");
    frames(&mut editor, 2);
    assert!(shows(&editor, HUNTS) && !shows(&editor, "Sleeper: sleeps"));
    for _ in 0..3 {
        editor.frame(vec![Event::WindowFocused(false)]);
    }
    let ticks = editor.app().play().unwrap().ticks();
    editor.frame(vec![Event::WindowFocused(false)]);
    assert_eq!(editor.app().play().unwrap().ticks(), ticks);
    assert!(shows(&editor, HUNTS) && shows(&editor, "Player last known"));
    keep(&editor.picture().unwrap(), "one-and-panel-paused");
}

#[test]
fn an_agent_reads_and_sees_the_same_and_changes_nothing() {
    let game = game("minds-agent");
    let mut agent = Agent::start(&game.0);
    agent.call("tickora_reset", json!({ "seed": SEED, "start": "hunt" }));
    let walk = json!([{ "type": "move", "forward": 1, "right": 0 }]);
    agent.call("tickora_step", json!({ "ticks": 40, "inputs": walk }));
    let before = agent.call("tickora_state_hash", json!({}));
    let read = agent.call("tickora_creatures", json!({}));
    assert_eq!(read["tells"], true);
    assert_eq!(read["creatures"].as_array().unwrap().len(), 2);
    let one = agent.call("tickora_creatures", json!({ "creature": "Hunter" }));
    let hunter = &one["creatures"][0];
    assert_eq!(hunter["does"], "hunts the player");
    assert_eq!(hunter["player_last_known"]["how"], "seen");
    assert_eq!(hunter["sight"]["sees_the_player"], true);
    let text = hunter["text"].as_str().unwrap();
    assert!(
        text.contains("Goes to: ") && text.contains("Why: it sees him"),
        "{text}"
    );
    let noises = read["noises"].as_array().unwrap();
    assert!(
        noises.iter().any(|noise| noise["by"] == "the player"),
        "{read}"
    );
    let shot = |minds: &str, path: &str| {
        json!({ "minds": minds, "path": path, "width": 640, "height": 360,
            "location": [-250, 300, 500], "rotation": [-30, 0, 0] })
    };
    let picture = agent.call("tickora_screenshot", shot("all", "all.png"));
    let legend = picture["legend"].to_string();
    assert!(legend.contains(WAY), "{legend}");
    let bytes = std::fs::read(game.0.join("all.png")).unwrap();
    let image = Image::from_png(&bytes).unwrap();
    assert!(pixels_of_the_way(&image) > 50);
    keep(&image, "agent");
    let one = agent.call("tickora_screenshot", shot("Sleeper", "one.png"));
    assert_ne!(one["pixel_hash"], picture["pixel_hash"]);
    assert_eq!(agent.call("tickora_state_hash", json!({})), before);
}

fn milliseconds(count: u32, mut act: impl FnMut()) -> f64 {
    let began = Instant::now();
    for _ in 0..count {
        act();
    }
    began.elapsed().as_secs_f64() * 1_000.0 / f64::from(count)
}

#[test]
fn what_the_views_cost_is_measured() {
    let game = game("minds-cost");
    let place = Place {
        project: Some(&game.0),
        start: Some("hunt"),
    };
    let mut runner = Runner::new(Cellar::at(SEED, place).unwrap(), SEED);
    let log = InputLog::<Command>::new();
    let tick = milliseconds(40, || {
        runner.step(&log);
    });
    let mut watcher = Watcher::default();
    let cellar = runner.sim();
    let glance = milliseconds(1_000, || watcher.look(cellar.glance()));
    let minds = milliseconds(200, || watcher.minds = Some(cellar.minds()));
    println!("a tick {tick:.4} ms, watched {glance:.4} ms more, all minds {minds:.4} ms a frame");

    let mut editor = editor(&game.0);
    for is_on in [false, true, false, true] {
        editor.app_mut().tools_mut().marks.minds = is_on;
        editor.app_mut().play_from(SEED).unwrap();
        frames(&mut editor, 4);
        let frame = milliseconds(20, || frames(&mut editor, 1));
        println!("a frame with the view {is_on}: {frame:.2} ms");
        assert_eq!(editor.app().play().unwrap().watcher().is_some(), is_on);
        stop(&mut editor);
    }
}
