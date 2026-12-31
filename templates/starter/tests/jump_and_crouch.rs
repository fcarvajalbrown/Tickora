mod hall;

use std::path::PathBuf;
use std::process::Command as Process;
use std::sync::Arc;
use std::time::Duration;

use hall::hall;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::{Key, Window};
use starter_game::level::Plan;
use starter_game::parts::Gait;
use starter_game::{look, tuning};
use tickora_app::bindings::Press;
use tickora_app::settings::Field;
use tickora_app::{
    Device, Game, KeyCode, KeyInput, Names, Options, PadButton, PadEvent, Place, Running,
};
use tickora_audio::component::audio_rng;
use tickora_core::fx::Fx;
use tickora_core::input::{InputCodec, InputLog};
use tickora_core::noise::{Location, Noise};
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_objects::{CreatureState, Placed};
use tickora_physics::{CharacterMovement, Size};
use tickora_play::Mover;

const SEED: u64 = 1;
const LEVEL: &str = "drop_room";
const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};
const STAND: Command = Command::Move {
    forward: 0,
    right: 0,
};
const IN_THE_PASSAGE: f64 = 1_060.0;
const ONE_TICK: Duration = Duration::from_millis(17);

fn shape(id: &str, at: [i32; 3], size: [i32; 3]) -> String {
    format!(
        r#"{{"id": "box_shape-{id}", "kind": "box_shape", "at": {at:?}, "set": {{"size": {size:?}}}}}"#
    )
}

fn plan(objects: &[String]) -> Plan {
    let objects = objects.join(",");
    let text =
        format!(r#"{{"format": "tickora-level 0", "name": "Test", "objects": [{objects}]}}"#);
    Plan::read(text.as_bytes()).unwrap_or_else(|error| panic!("{error}"))
}

fn open_ground(more: &[String]) -> Vec<String> {
    let start = r#"{"id": "start-a", "kind": "start", "at": [0, 0, 0]}"#.to_string();
    let floor = shape("floor", [0, 0, -20], [4_000, 4_000, 20]);
    [start, floor].into_iter().chain(more.to_vec()).collect()
}

fn drop_room() -> Cellar {
    Cellar::at(SEED, Place::named(LEVEL)).unwrap_or_else(|error| panic!("{error}"))
}

struct Play {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

impl Play {
    fn of(cellar: Cellar) -> Play {
        Play {
            runner: Runner::new(cellar, SEED),
            log: InputLog::new(),
        }
    }

    fn on(objects: &[String]) -> Play {
        Play::of(Cellar::new(Arc::new(plan(objects)), audio_rng(SEED)))
    }

    fn says(&mut self, command: Command) {
        self.log.push(self.runner.tick(), command);
        self.wait(1);
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn movement(&self) -> CharacterMovement {
        *self.cellar().player()
    }

    fn feet(&self) -> [f64; 3] {
        let feet: &Location = self.cellar().player();
        [feet.x, feet.y, feet.z].map(Fx::to_f64)
    }

    fn eyes(&self) -> f64 {
        self.cellar().eye().z.to_f64()
    }

    fn loudest(&self) -> Fx {
        let noises = self.cellar().what_there_is().query::<Noise>();
        let loudness = noises.iter().map(|(_, noise)| noise.loudness);
        loudness.max().unwrap_or(Fx::ZERO)
    }

    fn loudest_of(&mut self, ticks: u32) -> Fx {
        let heard = (0..ticks).map(|_| {
            self.wait(1);
            self.loudest()
        });
        heard.max().unwrap_or(Fx::ZERO)
    }

    fn sees_him(&self) -> bool {
        let creatures = self.cellar().what_there_is().query::<CreatureState>();
        creatures[0].1.stalker.sees_quarry
    }

    fn waits_until(&mut self, x: f64) {
        for _ in 0..900 {
            if self.feet()[0] >= x {
                return;
            }
            self.wait(1);
        }
        panic!("he stands at {:?}", self.feet());
    }

    fn goes_over_the_drop(&mut self) {
        self.says(Command::Run(true));
        self.says(AHEAD);
        self.waits_until(372.0);
        self.says(Command::Jump);
        self.waits_until(700.0);
        self.says(Command::Run(false));
        self.waits_until(860.0);
        self.says(STAND);
        self.wait(60);
    }

    fn goes_to(&mut self, x: f64) {
        self.says(AHEAD);
        self.waits_until(x);
        self.says(STAND);
    }
}

fn in_the_passage() -> Play {
    let mut play = Play::of(drop_room());
    play.goes_over_the_drop();
    play.says(Command::Crouch(true));
    play.goes_to(IN_THE_PASSAGE);
    play
}

#[test]
fn he_goes_over_a_drop_and_through_a_low_passage() {
    let mut play = Play::of(drop_room());
    assert!((play.feet()[2] - 150.0).abs() < 0.5);
    play.goes_over_the_drop();
    assert!(play.feet()[2].abs() < 0.5, "{:?}", play.feet());
    play.says(AHEAD);
    play.wait(120);
    assert!(play.feet()[0] < 935.0, "he walks in upright");
    play.says(Command::Crouch(true));
    play.wait(60);
    assert!(play.feet()[0] > 960.0, "{:?}", play.feet());
    play.wait(240);
    play.says(Command::Crouch(false));
    play.wait(60);
    assert!(play.feet()[0] > 1_200.0, "{:?}", play.feet());
    assert_eq!(play.movement().size, Size::Standing);
}

#[test]
fn the_scenario_of_the_drop_room_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/drop_room.json"])
        .output()
        .expect("the scenario runner starts");
    let said = [run.stdout, run.stderr].map(|text| String::from_utf8_lossy(&text).into_owned());
    assert!(run.status.success(), "{}", said.concat());
}

#[test]
fn he_jumps_over_a_gap_that_he_falls_into_when_he_walks() {
    let lowest = |jumps: bool| {
        let mut play = Play::of(drop_room());
        play.says(Command::Run(jumps));
        play.says(AHEAD);
        let mut lowest = f64::MAX;
        while play.feet()[0] < 700.0 && play.runner.tick() < 600 {
            if jumps && play.feet()[0] > 370.0 && play.movement().on_ground() {
                play.says(Command::Jump);
            } else {
                play.wait(1);
            }
            lowest = lowest.min(play.feet()[2]);
        }
        lowest
    };
    assert!(lowest(true) > 140.0);
    assert!(lowest(false) < 1.0);
}

#[test]
fn he_stays_down_while_something_is_above_him_and_jumps_neither() {
    let mut play = in_the_passage();
    play.says(Command::Crouch(false));
    play.wait(60);
    assert!(!play.cellar().player::<Mover>().crouching);
    assert_eq!(play.movement().size, Size::Crouching);
    play.says(Command::Crouch(true));
    play.says(Command::Jump);
    play.wait(5);
    assert!(play.feet()[2].abs() < 0.5 && play.movement().on_ground());
    assert!(play.cellar().player::<Mover>().crouching);
    play.goes_to(1_250.0);
    assert_eq!(play.movement().size, Size::Crouching);
    play.says(Command::Crouch(false));
    assert_eq!(play.movement().size, Size::Standing);
}

#[test]
fn who_jumps_while_he_crouches_stands_up_first() {
    let mut play = Play::on(&open_ground(&[]));
    play.wait(5);
    play.says(Command::Crouch(true));
    play.wait(60);
    play.says(Command::Jump);
    assert!(!play.movement().on_ground());
    assert_eq!(play.movement().size, Size::Standing);
    assert!(!play.cellar().player::<Mover>().crouching);
    let highest = (0..60).map(|_| {
        play.wait(1);
        play.feet()[2]
    });
    let highest = highest.fold(0.0, f64::max);
    assert!((40.0..48.0).contains(&highest), "{highest}");
}

#[test]
fn a_save_made_while_he_crouches_under_a_roof_goes_on_the_same() {
    let mut play = in_the_passage();
    let now = play.runner.tick();
    play.log.push(now + 30, Command::Crouch(false));
    play.log.push(now + 40, AHEAD);
    let origin = Origin {
        game: "starter",
        start: Some(LEVEL),
        seed: SEED,
    };
    let save = play.runner.save(origin, &play.log).unwrap();
    let save = Save::from_bytes(&save.to_bytes().unwrap()).unwrap();
    let (mut loaded, _) = Runner::load(drop_room(), &save).unwrap();
    let movement: &CharacterMovement = loaded.sim().player();
    assert_eq!(movement.size, Size::Crouching);
    assert!(loaded.sim().player::<Mover>().crouching);
    for _ in 0..200 {
        assert_eq!(loaded.state_hash(), play.runner.state_hash());
        loaded.step(&play.log);
        play.wait(1);
    }
    assert_eq!(play.movement().size, Size::Standing);
}

#[test]
fn a_new_start_and_a_command_read_back_know_both() {
    for command in [Command::Jump, Command::Crouch(true), Command::Crouch(false)] {
        let mut bytes = Vec::new();
        command.encode(&mut bytes);
        assert_eq!(Command::decode(&bytes), Some(command));
    }
    let mut play = Play::on(&open_ground(&[]));
    play.says(Command::Crouch(true));
    play.wait(60);
    play.says(Command::Restart);
    play.wait(1);
    assert_eq!(play.movement().size, Size::Standing);
}

#[test]
fn crouched_steps_are_slower_and_quieter_and_running_changes_neither() {
    let walks = |commands: &[Command]| {
        let mut play = Play::on(&open_ground(&[]));
        play.wait(5);
        for command in commands {
            play.says(*command);
        }
        play.wait(30);
        let from = play.feet()[0];
        let loudness = play.loudest_of(100);
        (play.feet()[0] - from, loudness)
    };
    let crouches = Command::Crouch(true);
    let (crouched, quiet) = walks(&[crouches, AHEAD]);
    let (hurried, as_quiet) = walks(&[crouches, Command::Run(true), AHEAD]);
    let (walked, louder) = walks(&[AHEAD]);
    let (ran, loudest) = walks(&[Command::Run(true), AHEAD]);
    assert!((crouched - 200.0).abs() < 3.0, "{crouched}");
    assert!((hurried - crouched).abs() < 0.1, "{hurried}");
    assert!((walked - 400.0).abs() < 3.0 && (ran - 800.0).abs() < 3.0);
    assert_eq!(
        [quiet, as_quiet, louder, loudest],
        [
            tuning::CROUCHED_LOUDNESS,
            tuning::CROUCHED_LOUDNESS,
            tuning::WALK_LOUDNESS,
            tuning::RUN_LOUDNESS
        ]
    );
}

#[test]
fn a_landing_is_heard_by_how_far_he_fell() {
    let falls = |height: i32| {
        let stand = shape("stand", [0, 0, 0], [200, 200, height]);
        let mut objects = open_ground(&[stand]);
        objects[0] = format!(r#"{{"id": "start-a", "kind": "start", "at": [0, 0, {height}]}}"#);
        let mut play = Play::on(&objects);
        play.wait(5);
        play.says(AHEAD);
        while play.movement().on_ground() {
            play.wait(1);
        }
        play.log.push(play.runner.tick(), STAND);
        play.loudest_of(90)
    };
    let mut jump = Play::on(&open_ground(&[]));
    jump.wait(5);
    jump.says(Command::Jump);
    let jump = jump.loudest_of(60);
    let [low, high, highest] = [150, 220, 600].map(falls);
    let nearly = |a: Fx, b: Fx| (a.to_f64() - b.to_f64()).abs() < 0.03;
    assert!(nearly(jump, tuning::SOFT_LANDING_LOUDNESS), "{jump:?}");
    assert!(jump < low && low < high && high < highest);
    assert!(nearly(highest, tuning::HARD_LANDING_LOUDNESS));
    assert!(low < tuning::RUN_LOUDNESS && high < tuning::RUN_LOUDNESS);
}

#[test]
fn his_eyes_and_his_lamp_go_down_and_up_smoothly() {
    let mut play = Play::on(&open_ground(&[]));
    play.wait(5);
    let lamp = |play: &Play| {
        let scene = look::scene(play.cellar(), 0, look::eye(play.cellar()));
        scene.spots.last().unwrap().location[2]
    };
    let (eyes, light) = (play.eyes(), lamp(&play));
    let mut before = eyes;
    for (crouches, ends_at) in [(true, eyes - 70.0), (false, eyes)] {
        play.says(Command::Crouch(crouches));
        for _ in 0..60 {
            let now = play.eyes();
            assert!((now - before).abs() < 2.3, "{before} {now}");
            assert!((lamp(&play) - light - (now - eyes)).abs() < 0.01);
            before = now;
            play.wait(1);
        }
        assert!((play.eyes() - ends_at).abs() < 0.01);
    }
}

#[test]
fn what_he_holds_goes_down_with_him() {
    let crate_ahead = r#"{"id": "loose_thing-a", "kind": "loose_thing", "at": [110, 0, 0],
        "set": {"model": "meshes/loose_crate.glb", "physical_material": "wood", "size": [40, 40, 40], "weight": 9}}"#;
    let mut play = Play::on(&open_ground(&[crate_ahead.to_string()]));
    let looks = |pitch| Command::Look { yaw: 0, pitch };
    play.wait(30);
    play.says(looks(-5_200));
    play.says(Command::Use);
    assert!(play.cellar().holds().is_some());
    play.says(looks(4_200));
    play.wait(90);
    let height = |play: &Play| {
        let cellar = play.cellar();
        let mut placed = cellar.what_there_is().query::<Placed>().into_iter();
        let (entity, _) = placed.find(|it| it.1.id == "loose_thing-a").unwrap();
        cellar.physics().body(entity).unwrap().place.at.z.to_f64()
    };
    let before = height(&play);
    play.says(Command::Crouch(true));
    play.wait(120);
    assert!(play.cellar().holds().is_some());
    let sunk = before - height(&play);
    assert!((55.0..85.0).contains(&sunk), "{sunk}");
}

#[test]
fn a_creature_sees_him_over_a_wall_he_crouches_behind_only_if_it_can_look_down_on_him() {
    let wall = |height| shape("low", [1_000, 370, 0], [1_600, 20, height]);
    let sees = |crouches: bool, more: &[String]| {
        let mut play = Play::on(&hall(more));
        if crouches {
            play.says(Command::Crouch(true));
            play.wait(40);
        }
        (0..400).any(|_| {
            play.wait(1);
            play.sees_him()
        })
    };
    assert!(sees(false, &[wall(150)]));
    assert!(!sees(true, &[wall(150)]));
    assert!(sees(true, &[wall(110)]));
    assert!(sees(true, &[]));
}

fn window(more: impl FnOnce(&mut Window)) -> Running<Window> {
    let options = Options {
        skip_menu: true,
        start: Some("empty_room".to_string()),
        ..Options::default()
    };
    let mut running = Running::<Window>::start(3, &options).unwrap();
    more(running.game_mut());
    running.focus(true);
    running.hold_mouse(true);
    running
}

fn key(running: &mut Running<Window>, code: KeyCode, pressed: bool) {
    running.key(KeyInput {
        code,
        pressed,
        repeat: false,
        synthetic: false,
    });
}

fn frames(running: &mut Running<Window>, count: u32) {
    for _ in 0..count {
        running.frame(ONE_TICK);
    }
}

fn gait(running: &Running<Window>) -> Gait {
    running.game().stage().sim().gait()
}

fn is_in_the_air(running: &Running<Window>) -> bool {
    let movement: &CharacterMovement = running.game().stage().sim().player();
    !movement.on_ground()
}

#[test]
fn one_press_crouches_and_the_next_stands_up_and_so_do_running_and_a_jump() {
    let mut running = window(|_| {});
    let taps = |running: &mut Running<Window>, code| {
        key(running, code, true);
        frames(running, 3);
        key(running, code, false);
        frames(running, 3);
    };
    frames(&mut running, 5);
    taps(&mut running, KeyCode::ControlLeft);
    assert_eq!(gait(&running), Gait::Crouching);
    taps(&mut running, KeyCode::ControlLeft);
    assert_eq!(gait(&running), Gait::Walking);

    taps(&mut running, KeyCode::ControlLeft);
    key(&mut running, KeyCode::KeyW, true);
    frames(&mut running, 5);
    assert_eq!(gait(&running), Gait::Crouching);
    key(&mut running, KeyCode::ShiftLeft, true);
    frames(&mut running, 5);
    assert_eq!(gait(&running), Gait::Running);
    key(&mut running, KeyCode::ShiftLeft, false);
    key(&mut running, KeyCode::KeyW, false);

    taps(&mut running, KeyCode::ControlLeft);
    key(&mut running, KeyCode::Space, true);
    frames(&mut running, 3);
    assert!(is_in_the_air(&running));
    frames(&mut running, 60);
    assert_eq!(gait(&running), Gait::Walking);
    assert!(!is_in_the_air(&running));
}

#[test]
fn a_setting_makes_him_crouch_only_while_the_key_is_held() {
    let mut running = window(|game| game.front_mut().settings.turn(Field::HoldToCrouch, 1));
    frames(&mut running, 5);
    key(&mut running, KeyCode::ControlLeft, true);
    frames(&mut running, 40);
    assert_eq!(gait(&running), Gait::Crouching);
    key(&mut running, KeyCode::ControlLeft, false);
    frames(&mut running, 3);
    assert_eq!(gait(&running), Gait::Walking);
}

#[test]
fn a_controller_jumps_and_crouches_in_both_layouts() {
    for (layout, jump) in [(0, PadButton::RightShoulder), (1, PadButton::South)] {
        let mut controls = tickora_app::Controls::<Key>::default();
        controls.lay_out(layout);
        assert_eq!(controls.layout(), Some(layout));
        assert_eq!(controls.act(Press::Pad(jump)), Some(Key::Jump));
        let crouch = Press::Pad(PadButton::East);
        assert_eq!(controls.act(crouch), Some(Key::Crouch));
        assert_eq!(controls.shown(Key::Crouch, Device::Keys), "Left control");
    }
    let mut running = window(|_| {});
    running.pad(0, PadEvent::PluggedIn(Names::Xbox));
    frames(&mut running, 5);
    for pressed in [true, false] {
        running.pad(0, PadEvent::Button(PadButton::East, pressed));
        frames(&mut running, 3);
    }
    assert_eq!(gait(&running), Gait::Crouching);
    running.pad(0, PadEvent::Button(PadButton::RightShoulder, true));
    frames(&mut running, 3);
    assert!(is_in_the_air(&running));
}

#[test]
fn the_choice_to_hold_is_kept_for_the_next_start() {
    let data = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("hold_to_crouch");
    let _ = std::fs::remove_dir_all(&data);
    let open = || {
        Window::new(
            3,
            &Options {
                data: Some(data.clone()),
                ..Options::default()
            },
        )
    };
    let mut game = open();
    assert_eq!(game.front().settings.shown(Field::HoldToCrouch), "Off");
    game.front_mut().settings.turn(Field::HoldToCrouch, 1);
    drop(game);
    assert_eq!(open().front().settings.shown(Field::HoldToCrouch), "On");
}
