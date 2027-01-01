use std::path::{Path, PathBuf};
use std::time::Duration;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use tickora_app::{Action, Game, KeyCode, KeyInput, Options, Place, Running, session};
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_mcp::game::{from_json, to_json};
use tickora_objects::{CreatureState, MeterStates, Pack};
use tickora_render::{AdapterChoice, Renderer};

const SEED: u64 = 3;
const FRAME: Duration = Duration::from_millis(17);

struct Typist {
    running: Running<Window>,
}

impl Typist {
    fn at(start: &str) -> Typist {
        let options = Options {
            skip_menu: true,
            start: Some(start.to_string()),
            ..Options::default()
        };
        let mut running = Running::<Window>::start(SEED, &options).unwrap();
        running.focus(true);
        running.hold_mouse(true);
        let mut typist = Typist { running };
        typist.frames(2);
        typist.press(KeyCode::Backquote);
        typist.running.text("`");
        assert!(typist.running.console().is_open());
        typist
    }

    fn frames(&mut self, count: u32) {
        for _ in 0..count {
            self.running.frame(FRAME);
        }
    }

    fn key(&mut self, code: KeyCode, pressed: bool) -> Action {
        self.running.key(KeyInput {
            code,
            pressed,
            repeat: false,
            synthetic: false,
        })
    }

    fn press(&mut self, code: KeyCode) {
        self.key(code, true);
        self.key(code, false);
    }

    fn types(&mut self, text: &str) {
        for letter in text.chars() {
            self.key(KeyCode::KeyW, true);
            self.running.text(&letter.to_string());
            self.key(KeyCode::KeyW, false);
        }
    }

    fn say(&mut self, line: &str) -> String {
        self.types(line);
        self.press(KeyCode::Enter);
        self.frames(3);
        let last = self.running.console().said().next_back();
        last.unwrap_or_default().to_string()
    }

    fn cellar(&self) -> &Cellar {
        self.running.game().stage().sim()
    }

    fn feet(&self) -> [i64; 3] {
        let feet: Location = *self.cellar().player();
        [feet.x, feet.y, feet.z].map(|it| it.floor_to_int())
    }

    fn replays(&self) {
        let stage = self.running.game().stage();
        let place = Place {
            project: None,
            start: stage.start(),
        };
        let again = Cellar::at(SEED, place).unwrap();
        let again = session::replay(again, stage.log(), SEED, stage.ticks());
        assert_eq!(again.state_hash(), stage.state_hash());
        for event in stage.log().events() {
            assert_eq!(from_json(&to_json(&event.input)), Ok(event.input));
        }
        let bytes = stage.log().to_bytes();
        let read = InputLog::<Command>::from_bytes(&bytes).unwrap();
        assert_eq!(read.events(), stage.log().events());
    }

    fn picture(&mut self, name: &str) {
        let Some(folder) = std::env::var_os("TICKORA_CONSOLE_PICTURES") else {
            return;
        };
        let size = (1280, 720);
        let picture = self.running.draw(size.0, size.1);
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut target = renderer.offscreen(size.0, size.1).unwrap();
        renderer
            .draw3(
                &mut target,
                &picture.scene,
                &picture.scene.camera,
                picture.view,
                &picture.display,
                &picture.overlay,
            )
            .unwrap();
        let image = renderer.read_offscreen(&target).unwrap();
        let file: PathBuf = Path::new(&folder).join(format!("{name}.png"));
        std::fs::write(file, image.to_png().unwrap()).unwrap();
    }
}

#[test]
fn what_is_typed_stays_in_the_console_and_the_game_runs_on() {
    let mut typist = Typist::at("flooded_room");
    let (feet, ticks) = (typist.feet(), typist.running.game().stage().ticks());
    typist.types("fre");
    typist.key(KeyCode::KeyW, true);
    typist.frames(20);
    typist.key(KeyCode::KeyW, false);
    assert_eq!(typist.running.console().line(), "fre");
    assert_eq!(typist.feet(), feet);
    assert!(typist.running.game().stage().ticks() > ticks + 10);
    typist.press(KeyCode::Tab);
    assert_eq!(typist.running.console().line(), "freeze ");
    typist.press(KeyCode::Enter);
    typist.press(KeyCode::ArrowUp);
    assert_eq!(typist.running.console().line(), "freeze");
    typist.press(KeyCode::Escape);
    assert!(!typist.running.console().is_open());
    assert!(!typist.running.game().stage().paused());
    typist.key(KeyCode::KeyW, true);
    typist.frames(20);
    assert_ne!(typist.feet(), feet);
}

#[test]
fn names_with_spaces_are_completed_in_quotes() {
    let mut typist = Typist::at("rail_room");
    typist.types("act tub");
    typist.press(KeyCode::Tab);
    let line = typist.running.console().line().to_string();
    assert!(line.starts_with("act \"Tub"), "{line}");
    typist.press(KeyCode::Escape);
    typist.press(KeyCode::Backquote);
    assert_eq!(typist.running.console().line(), line);
}

#[test]
fn a_meter_a_script_and_an_object_follow_the_console_and_the_recording_replays() {
    let mut typist = Typist::at("flooded_room");
    assert_eq!(typist.say("meter breath 40"), "breath = 40");
    let states = typist.cellar().player::<MeterStates>();
    let breath = states.get("breath").unwrap().value().to_f64();
    assert!((40.0..43.0).contains(&breath), "{breath}");
    assert_eq!(typist.say("flood"), "console_flood runs");
    typist.frames(10);
    assert!(typist.say("read Pool is_rising").ends_with("yes"));
    assert!(typist.say("act Pool fly_away").contains("cannot"));
    assert!(typist.say("objects pool").contains("Pool"));
    assert!(typist.say("lamp 50").contains("oil"));
    assert!(typist.say("nonsense").contains("no command"));
    assert!(typist.say("meter").contains("breath"));
    typist.replays();
}

#[test]
fn items_come_and_go() {
    let mut typist = Typist::at("store_room");
    assert!(typist.say("give oil_flask").starts_with("1 oil_flask"));
    let pack = |typist: &Typist| typist.cellar().player::<Pack>().count_of("oil_flask");
    assert_eq!(pack(&typist), 1);
    assert!(typist.say("take oil_flask").starts_with("1 oil_flask"));
    assert_eq!(pack(&typist), 0);
    assert!(typist.say("give a_moon").contains("no item"));
    typist.replays();
}

#[test]
fn he_flies_through_walls_goes_to_an_object_and_lands() {
    let mut typist = Typist::at("hunting_room");
    assert_eq!(typist.say("freeze"), "freeze: on");
    typist.say("go \"Round 3\"");
    let there = typist.feet();
    assert_eq!(typist.say("noclip"), "noclip: on");
    typist.press(KeyCode::Escape);
    typist.key(KeyCode::KeyW, true);
    typist.frames(240);
    typist.key(KeyCode::KeyW, false);
    let out = typist.feet();
    let far = (out[0] - there[0]).abs() + (out[1] - there[1]).abs();
    assert!(far > 1_200, "{there:?} {out:?}");
    typist.press(KeyCode::Backquote);
    typist.say("go \"Round 3\"");
    typist.say("noclip off");
    typist.frames(60);
    let back = typist.feet();
    assert!((back[0] - there[0]).abs() < 60 && (back[2] - there[2]).abs() < 5);
    typist.replays();
}

#[test]
fn frozen_creatures_stand_and_a_save_keeps_it() {
    let mut typist = Typist::at("hunting_room");
    typist.say("freeze on");
    let creature = |typist: &Typist| {
        let world = typist.cellar().what_there_is();
        let found = world.query::<CreatureState>().into_iter().next();
        *world.get::<Location>(found.unwrap().0).unwrap()
    };
    let before = creature(&typist);
    typist.frames(200);
    assert_eq!(creature(&typist), before);
    let stage = typist.running.game_mut().stage_mut();
    let save = stage.to_save(Window::NAME).unwrap();
    let hash = stage.state_hash();
    let fresh = Cellar::at(SEED, Place::named("hunting_room")).unwrap();
    stage.load(fresh, &save).unwrap();
    assert_eq!(stage.state_hash(), hash);
    typist.say("freeze off");
    typist.frames(300);
    assert_ne!(creature(&typist), before);
}

#[test]
fn time_stops_goes_in_steps_and_slows_while_the_console_works_on() {
    let mut typist = Typist::at("flooded_room");
    let ticks = |typist: &Typist| typist.running.game().stage().ticks();
    typist.say("pause");
    let stopped = ticks(&typist);
    typist.frames(30);
    assert_eq!(ticks(&typist), stopped);
    typist.say("step 7");
    assert_eq!(ticks(&typist), stopped + 7);
    assert_eq!(typist.say("meter breath 50"), "breath = 50");
    assert_eq!(ticks(&typist), stopped + 8);
    typist.say("time 0.5");
    let slow = ticks(&typist);
    typist.frames(60);
    assert!((28..=33).contains(&(ticks(&typist) - slow)));
    typist.say("time");
    let usual = ticks(&typist);
    typist.frames(60);
    assert!((58..=63).contains(&(ticks(&typist) - usual)));
    typist.replays();
}

#[test]
fn a_level_no_exit_leads_to_begins_anew_and_goes_on_from_there() {
    let mut typist = Typist::at("flooded_room");
    assert!(typist.say("level nowhere").contains("no such level"));
    typist.say("level rail_room");
    assert_eq!(
        typist.cellar().plan().file().as_str(),
        "levels/rail_room.level.json"
    );
    typist.frames(20);
    assert_eq!(typist.running.game().stage().start(), Some("rail_room"));
    typist.say("run sets_the_switch");
    assert!(typist.say("read Switch is_aside").ends_with("yes"));
    typist.replays();
}

#[test]
fn help_names_every_command_and_the_pictures_show_lines_and_statistics() {
    let mut typist = Typist::at("hunting_room");
    typist.say("help");
    let said: Vec<String> = typist
        .running
        .console()
        .said()
        .map(str::to_string)
        .collect();
    for name in ["level", "go", "give", "act", "fly", "time", "stats", "lamp"] {
        let is_there = said
            .iter()
            .any(|row| row.split([' ', ':']).next() == Some(name));
        assert!(is_there, "{name} is not in {said:?}");
    }
    typist.say("mistakes");
    typist.say("log 5");
    typist.say("go \"Round 3\"");
    typist.types("act ");
    typist.press(KeyCode::Tab);
    typist.picture("console");
    for _ in 0..4 {
        typist.press(KeyCode::Backspace);
    }
    typist.press(KeyCode::Escape);
    let plain = typist.running.draw(640, 360).overlay.len();
    typist.press(KeyCode::Backquote);
    typist.say("show all");
    typist.say("stats");
    typist.press(KeyCode::Escape);
    typist.frames(150);
    assert!(typist.running.draw(640, 360).overlay.len() > plain + 200);
    std::thread::sleep(Duration::from_millis(900));
    typist.picture("console_lines");
}
