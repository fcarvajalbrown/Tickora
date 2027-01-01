use std::path::Path;
use std::sync::Arc;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::Plan;
use starter_game::look;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_audio::component::audio_rng;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::{Loaded, Origin, Runner};
use tickora_mcp::Playable;
use tickora_objects::{Entry, Placed, StickState};
use tickora_physics::Body;
use tickora_play::Mover;
use tickora_render::{AdapterChoice, Renderer};

const SEED: u64 = 1;
const ROOM: &str = "socket_room";
const PLATE: [i32; 2] = [300, 4];
const STAND: Command = Command::Move {
    forward: 0,
    right: 0,
};
const FORWARD: Command = Command::Move {
    forward: 1,
    right: 0,
};

struct Play {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

fn room() -> Cellar {
    Cellar::at(SEED, Place::named(ROOM)).unwrap_or_else(|error| panic!("{error}"))
}

impl Play {
    fn new() -> Play {
        Play {
            runner: Runner::new(room(), SEED),
            log: InputLog::new(),
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn says(&mut self, command: Command) {
        self.log.push(self.runner.tick(), command);
        self.runner.step(&self.log);
    }

    fn console(&mut self, line: &str) {
        let line = tickora_core::console::Line::new(line).unwrap();
        self.says(Command::Console(line));
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn feet(&self) -> [f64; 3] {
        let feet: &Location = self.cellar().player();
        [feet.x, feet.y, feet.z].map(Fx::to_f64)
    }

    fn faces(&mut self, at: [f64; 3]) {
        let eye = self.cellar().eye();
        let away = [
            at[0] - eye.x.to_f64(),
            at[1] - eye.y.to_f64(),
            at[2] - eye.z.to_f64(),
        ];
        let yaw = away[1].atan2(away[0]).to_degrees();
        let pitch = away[2].atan2(away[0].hypot(away[1])).to_degrees();
        let mover: Mover = *self.cellar().player();
        let yaw = (yaw * 100.0).round() as i32 - mover.yaw;
        self.says(Command::Look {
            yaw: (yaw + 18_000).rem_euclid(36_000) - 18_000,
            pitch: (pitch * 100.0).round() as i32 - mover.pitch,
        });
    }

    fn walks_to(&mut self, x: f64, y: f64) {
        for _ in 0..600 {
            let [now_x, now_y, _] = self.feet();
            if (x - now_x).hypot(y - now_y) < 8.0 {
                break;
            }
            let height = self.cellar().eye().z.to_f64();
            self.faces([x, y, height]);
            self.says(FORWARD);
        }
        self.says(STAND);
        let [now_x, now_y, _] = self.feet();
        assert!((x - now_x).hypot(y - now_y) < 15.0, "{now_x} {now_y}");
    }

    fn thing(&self, id: &str) -> Body {
        let world = self.cellar().what_there_is();
        let placed = world.query::<Placed>().into_iter();
        let mut named = placed.filter(|(_, placed)| placed.id == id);
        *world.get::<Body>(named.next().unwrap().0).unwrap()
    }

    fn at(&self, id: &str) -> [f64; 3] {
        let at = self.thing(id).place.at;
        [at.x, at.y, at.z].map(Fx::to_f64)
    }

    fn socket_holds(&self) -> Option<String> {
        let world = self.cellar().what_there_is();
        world.query::<StickState>()[0].1.holds.clone()
    }

    fn happened(&self, event: &str) -> usize {
        let trace = self.cellar().things().objects().trace();
        let is_it =
            |entry: &&Entry| entry.event.as_deref() == Some(event) && entry.function.is_none();
        trace.filter(is_it).count()
    }

    fn prompt(&self) -> Option<String> {
        self.cellar()
            .prompt()
            .map(|prompt| prompt.text.into_owned())
    }

    fn lifts(&mut self, id: &str) {
        let [x, y, z] = self.at(id);
        self.faces([x, y, z + 5.0]);
        self.says(Command::Use);
        assert_eq!(self.cellar().holds(), Some(id));
    }

    fn carries_to_the_socket(&mut self, aims_at: f64) {
        self.walks_to(330.0, 250.0);
        for _ in 0..90 {
            self.faces([420.0, 465.0, aims_at]);
            if self.socket_holds().is_some() {
                break;
            }
        }
        for _ in 0..90 {
            if self.socket_holds().is_some() {
                break;
            }
            self.says(FORWARD);
        }
        self.says(STAND);
    }

    fn saved_and_loaded(&self) -> Runner<Cellar> {
        let origin = Origin {
            game: "starter-game",
            start: Some(ROOM),
            seed: SEED,
        };
        let save = self.runner.save(origin, &self.log).unwrap();
        let opened = Runner::open(room(), &save).unwrap();
        assert!(matches!(opened.loaded, Loaded::Exactly));
        assert_eq!(opened.runner.state_hash(), self.runner.state_hash());
        opened.runner
    }

    fn picture(&self, name: &str) {
        let Some(folder) = std::env::var_os("TICKORA_CONSOLE_PICTURES") else {
            return;
        };
        let scene = self.cellar().picture(self.runner.tick());
        let overlay = self
            .cellar()
            .overlay(self.runner.tick(), &self.log, (1280, 720));
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut target = renderer.offscreen(1280, 720).unwrap();
        let display = tickora_render::Display::default();
        let view = tickora_render::ViewMode::Lit;
        renderer
            .draw3(&mut target, &scene, &scene.camera, view, &display, &overlay)
            .unwrap();
        let image = renderer.read_offscreen(&target).unwrap();
        let file = Path::new(&folder).join(format!("{name}.png"));
        std::fs::write(file, image.to_png().unwrap()).unwrap();
    }
}

#[test]
fn a_crate_snaps_into_the_socket_opens_the_gate_and_the_player_gets_out() {
    let mut play = Play::new();
    play.wait(5);
    play.picture("socket_room");
    play.walks_to(200.0, 300.0);
    play.lifts("loose_thing-so30");
    play.carries_to_the_socket(125.0);
    assert_eq!(play.socket_holds().as_deref(), Some("loose_thing-so30"));
    assert_eq!(play.cellar().holds(), None);
    play.runner = play.saved_and_loaded();
    play.wait(60);
    assert_eq!(play.at("loose_thing-so30"), [420.0, 465.0, 90.0]);
    assert_eq!(play.thing("loose_thing-so30").velocity, Location::default());
    play.picture("socket_full");
    play.runner = play.saved_and_loaded();
    play.wait(120);
    assert_eq!(play.at("loose_thing-so30"), [420.0, 465.0, 90.0]);
    play.walks_to(300.0, 250.0);
    play.faces([600.0, 250.0, 100.0]);
    play.picture("gate");
    play.walks_to(520.0, 250.0);
    play.walks_to(750.0, 250.0);
    play.faces([870.0, 250.0, 105.0]);
    play.says(Command::Use);
    play.wait(5);
    assert_eq!(play.cellar().outcome(), Outcome::Escaped);
    let mut again = Runner::new(room(), SEED);
    again.run(&play.log, play.runner.tick());
    assert_eq!(again.state_hash(), play.runner.state_hash());
}

#[test]
fn a_thing_that_does_not_fit_stays_loose_and_the_gate_stays_shut() {
    let mut play = Play::new();
    play.walks_to(300.0, 300.0);
    play.lifts("loose_thing-so31");
    play.carries_to_the_socket(125.0);
    play.wait(30);
    assert_eq!(play.socket_holds(), None);
    assert_eq!(play.cellar().holds(), Some("loose_thing-so31"));
    assert_eq!(play.happened("went_in"), 0);
}

#[test]
fn the_crate_is_taken_out_again_does_not_snap_back_and_goes_in_a_second_time() {
    let mut play = Play::new();
    play.walks_to(200.0, 300.0);
    play.lifts("loose_thing-so30");
    play.carries_to_the_socket(125.0);
    play.wait(60);
    play.walks_to(400.0, 388.0);
    play.faces([420.0, 465.0, 110.0]);
    assert_eq!(play.prompt().as_deref(), Some("pick up"));
    play.says(Command::Use);
    assert_eq!(play.cellar().holds(), Some("loose_thing-so30"));
    play.wait(20);
    assert_eq!(play.socket_holds(), None);
    assert_eq!(play.happened("came_out"), 1);
    play.carries_to_the_socket(95.0);
    assert_eq!(play.socket_holds().as_deref(), Some("loose_thing-so30"));
    play.wait(60);
    play.console("act Socket let_out");
    play.wait(20);
    assert_eq!(play.socket_holds(), None);
    play.runner = play.saved_and_loaded();
}

#[test]
fn an_update_of_the_game_keeps_the_crate_in_its_socket() {
    let mut play = Play::new();
    play.walks_to(200.0, 300.0);
    play.lifts("loose_thing-so30");
    play.carries_to_the_socket(125.0);
    play.wait(60);
    let parts = tickora_core::sim::Sim::progress(play.cellar()).unwrap();
    let mut told = Vec::new();
    let next = tickora_core::sim::Sim::with_progress(&room(), parts.unwrap(), &mut told).unwrap();
    assert_eq!(told, [""; 0]);
    let mut next = Runner::new(next, SEED);
    next.run(&InputLog::new(), 5);
    play.runner = next;
    assert_eq!(play.socket_holds().as_deref(), Some("loose_thing-so30"));
    assert_eq!(play.at("loose_thing-so30"), [420.0, 465.0, 90.0]);
}

#[test]
fn the_view_comes_near_the_plate_looks_at_it_and_goes_back() {
    let mut play = Play::new();
    let [x, y] = PLATE.map(f64::from);
    play.walks_to(340.0, 110.0);
    play.faces([x, y, 148.0]);
    assert_eq!(play.prompt().as_deref(), Some("look at the plate"));
    play.picture("zoom_before");
    let (feet, usual) = (play.feet(), look::FIELD_OF_VIEW);
    play.says(Command::Use);
    play.wait(15);
    let half = look::view_width(play.cellar(), usual);
    assert!(half < usual && half > 50.0, "{half}");
    play.runner = play.saved_and_loaded();
    play.wait(40);
    let eye = play.cellar().eye();
    let eye = [eye.x, eye.y, eye.z].map(Fx::to_f64);
    for (is, wanted) in eye.into_iter().zip([300.0, 79.0, 148.0]) {
        assert!((is - wanted).abs() < 0.1, "{eye:?}");
    }
    assert_eq!(look::view_width(play.cellar(), usual), 50.0);
    assert_eq!(play.feet(), feet);
    let yaw = |play: &Play| play.cellar().player::<Mover>().yaw.rem_euclid(36_000);
    assert_eq!(yaw(&play), 27_000);
    play.picture("zoom_near");
    assert!((yaw(&play) - 27_000).abs() <= 600, "{}", yaw(&play));
    play.says(Command::Look {
        yaw: 6_000,
        pitch: 0,
    });
    play.wait(30);
    assert!((yaw(&play) - 27_000).abs() <= 600, "{}", yaw(&play));
    assert_eq!(play.prompt().as_deref(), Some("step back"));
    play.saved_and_loaded();
    assert_eq!(play.happened("came_near"), 1);
    play.says(Command::Use);
    play.wait(45);
    assert_eq!(look::view_width(play.cellar(), usual), usual);
    assert_eq!(play.happened("went_back"), 1);
    play.says(Command::Use);
    play.wait(45);
    play.says(FORWARD);
    play.wait(45);
    assert_eq!(look::view_width(play.cellar(), usual), usual);
    assert!(play.cellar().things().objects().near().is_none());
    play.runner = play.saved_and_loaded();
}

fn changed(changes: &[(&str, &str)]) -> Play {
    let mut text = include_str!("../levels/socket_room.level.json").to_string();
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replace(from, to);
    }
    let plan = Plan::read(text.as_bytes()).unwrap();
    let cellar = Cellar::new(Arc::new(plan), audio_rng(SEED));
    Play {
        runner: Runner::new(cellar, SEED),
        log: InputLog::new(),
    }
}

#[test]
fn a_look_or_an_action_brings_the_view_near_and_it_goes_back_by_itself() {
    let looks = (
        r#""prompt": "look at the plate""#,
        r#""starts_by": "look", "lasts": 1, "look_time": 0.5"#,
    );
    let mut play = changed(&[looks]);
    let near = |play: &Play| play.cellar().things().objects().near().is_some();
    play.walks_to(340.0, 110.0);
    play.faces([300.0, 400.0, 148.0]);
    play.wait(60);
    assert!(!near(&play));
    play.faces([300.0, 4.0, 148.0]);
    play.wait(20);
    assert!(!near(&play));
    play.wait(15);
    assert!(near(&play));
    play.wait(140);
    assert_eq!(play.happened("went_back"), 1);
    play.wait(120);
    assert!(!near(&play));
    play.faces([300.0, 400.0, 148.0]);
    play.wait(5);
    play.faces([300.0, 4.0, 148.0]);
    play.wait(40);
    assert!(near(&play));

    let by_action = (
        r#""prompt": "look at the plate""#,
        r#""starts_by": "action""#,
    );
    let mut play = changed(&[by_action]);
    play.wait(5);
    play.console("act Plate zoom_in");
    play.wait(40);
    assert!(near(&play));
    play.console("act Plate zoom_out");
    play.wait(40);
    assert!(!near(&play));
}

#[test]
fn a_name_decides_what_fits_a_thing_keeps_its_turn_and_may_have_to_stay() {
    let fits = r#""fits": "loose_thing-so30""#;
    let by_name = r#""fits_named": "crate", "turns": false, "lets_out": false"#;
    let mut play = changed(&[(fits, by_name)]);
    play.walks_to(200.0, 300.0);
    let before = play.thing("loose_thing-so30").place.turn;
    play.lifts("loose_thing-so30");
    play.carries_to_the_socket(125.0);
    assert_eq!(play.socket_holds().as_deref(), Some("loose_thing-so30"));
    play.wait(60);
    let stuck = play.thing("loose_thing-so30").place.turn;
    assert_ne!(stuck, tickora_physics::Rotation::default());
    assert_ne!(stuck, before);
    play.walks_to(400.0, 388.0);
    play.faces([420.0, 465.0, 110.0]);
    assert_eq!(play.prompt(), None);
    play.says(Command::Use);
    assert_eq!(play.cellar().holds(), None);

    let mut play = changed(&[(fits, by_name)]);
    play.console("act Socket switch_off");
    play.walks_to(200.0, 300.0);
    play.lifts("loose_thing-so30");
    play.carries_to_the_socket(125.0);
    assert_eq!(play.socket_holds(), None);
}
