mod hall;

use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::sync::Arc;
use std::time::{Duration, Instant};

use hall::hall;
use starter_game::cellar::{Cellar, Wanted};
use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::level::Plan;
use starter_game::parts::Outcome;
use tickora_app::front::{BY_HAND, CHECKPOINT, CHECKPOINT_BEFORE, Pick};
use tickora_app::{
    Action, Game, KeyCode, KeyInput, Options, PadButton, PadInput, Place, Saves, advance,
};
use tickora_audio::component::audio_rng;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_core::save::{PROGRESS, Save};
use tickora_core::sim::{Origin, Runner};
use tickora_mcp::Playable;
use tickora_project::Saving;

const SEEDS: u64 = 24;
const LONGEST: u32 = 3_000;
const TICKS_AFTER: u64 = 600;
const CHILD: &str = "STARTER_SAVE_CHILD";
const THINGS: [&str; 7] = [
    r#"{"id": "save_place-a", "kind": "save_place", "at": [1100, 380, 150]}"#,
    r#"{"id": "checkpoint-a", "kind": "checkpoint", "at": [1100, 500, 0], "set": {"size": [400, 100, 400]}}"#,
    r#"{"id": "door-a", "kind": "door", "at": [900, 900, 0], "turn": [0, 90, 0], "set": {"model": "meshes/door_leaf.glb"}}"#,
    r#"{"id": "exit-a", "kind": "exit", "at": [500, 1700, 100]}"#,
    r#"{"id": "lamp_oil-a", "kind": "lamp_oil", "at": [700, 900, 0], "set": {"model": "meshes/flask.glb"}}"#,
    r#"{"id": "lamp_oil-b", "kind": "lamp_oil", "at": [1100, 1300, 0], "set": {"model": "meshes/flask.glb"}}"#,
    r#"{"id": "mesh-a", "kind": "mesh", "at": [700, 1300, 0], "set": {"mesh": "meshes/crates.glb"}}"#,
];

fn furnished(with_crates: bool, saving: Saving) -> Plan {
    let count = THINGS.len() - usize::from(!with_crates);
    let things: Vec<String> = THINGS[..count].iter().map(ToString::to_string).collect();
    let objects = hall(&things).join(",");
    let text =
        format!(r#"{{"format": "tickora-level 0", "name": "Hall", "objects": [{objects}]}}"#);
    let mut plan = Plan::read(text.as_bytes()).unwrap();
    plan.saving = saving;
    plan
}

fn pressed(seed: u64, tick: u64) -> Option<Command> {
    let mut rng = Rng::new(seed.wrapping_mul(7_919) ^ tick, 21);
    if !rng.chance(1, 25) {
        return None;
    }
    Some(match rng.below(24) {
        0..=8 => Command::Move {
            forward: 1,
            right: rng.below(3) as i8 - 1,
        },
        9..=15 => Command::Look {
            yaw: rng.below(18_000) as i32 - 9_000,
            pitch: 0,
        },
        16 => Command::Run(rng.chance(1, 2)),
        17 => Command::Lamp,
        18 => Command::Restart,
        _ => Command::Use,
    })
}

struct Play {
    seed: u64,
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

impl Play {
    fn cellar(seed: u64) -> Cellar {
        match seed % 3 {
            0 => Cellar::at(seed, Place::default()).unwrap(),
            other => {
                let plan = furnished(other == 1, Saving::Places);
                Cellar::new(Arc::new(plan), audio_rng(seed))
            }
        }
    }

    fn new(seed: u64) -> Play {
        let ticks = u64::from(Rng::new(seed, 4).below(LONGEST));
        let mut play = Play {
            seed,
            runner: Runner::new(Play::cellar(seed), seed),
            log: InputLog::new(),
        };
        play.go_on(ticks);
        play
    }

    fn loaded(bytes: &[u8]) -> Play {
        let save = Save::from_bytes(bytes).unwrap();
        let (runner, log) = Runner::load(Play::cellar(save.seed), &save).unwrap();
        assert_eq!(runner.state_hash(), save.state_hash, "seed {}", save.seed);
        Play {
            seed: save.seed,
            runner,
            log,
        }
    }

    fn saved(&self) -> Save {
        let origin = Origin {
            game: "test",
            start: None,
            seed: self.seed,
        };
        self.runner.save(origin, &self.log).unwrap()
    }

    fn go_on(&mut self, ticks: u64) {
        for _ in 0..ticks {
            if let Some(command) = pressed(self.seed, self.runner.tick()) {
                self.log.push(self.runner.tick(), command);
            }
            self.runner.step(&self.log);
        }
    }

    fn end(mut self) -> String {
        self.go_on(TICKS_AFTER);
        let (hash, state) = (self.runner.replay_hash(), self.runner.state_hash());
        format!("{} {hash:?} {state:016x}\n", self.seed)
    }
}

fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_game_saved_at_any_tick_goes_on_the_same_in_a_fresh_process() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    let folder = folder("random_saves");
    let mut wanted = String::new();
    for seed in 0..SEEDS {
        let play = Play::new(seed);
        let bytes = play.saved().to_bytes().unwrap();
        std::fs::write(folder.join(format!("{seed}.tksave")), bytes).unwrap();
        wanted += &play.end();
    }
    let child = Process::new(std::env::current_exe().unwrap())
        .args(["--exact", "the_other_process_goes_on"])
        .env(CHILD, &folder)
        .output()
        .unwrap();
    assert!(child.status.success(), "{child:?}");
    let found = std::fs::read_to_string(folder.join("ends.txt")).unwrap();
    assert_eq!(found, wanted);
}

#[test]
fn the_other_process_goes_on() {
    let Some(folder) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let ends: String = (0..SEEDS)
        .map(|seed| std::fs::read(folder.join(format!("{seed}.tksave"))).unwrap())
        .map(|bytes| Play::loaded(&bytes).end())
        .collect();
    std::fs::write(folder.join("ends.txt"), ends).unwrap();
}

#[test]
fn a_level_whose_walls_or_solid_things_changed_refuses_the_save() {
    let refused = |from: Plan, to: Plan| {
        let runner = Runner::new(Cellar::new(Arc::new(from), audio_rng(1)), 1);
        let save = runner.save(Origin::default(), &InputLog::new()).unwrap();
        let other = Cellar::new(Arc::new(to), audio_rng(1));
        Runner::load(other, &save).err().unwrap().to_string()
    };
    let without = furnished(false, Saving::Places);
    let solids = refused(without, furnished(true, Saving::Places));
    assert!(solids.contains("have changed since"), "{solids}");
}

#[test]
fn a_checkpoint_saves_once_and_a_save_place_each_time_it_is_used() {
    for saving in Saving::ALL {
        let cellar = Cellar::new(Arc::new(furnished(false, saving)), audio_rng(1));
        let (mut runner, mut log) = (Runner::new(cellar, 1), InputLog::new());
        let mut wanted = Vec::new();
        let mut near_the_place = false;
        let start: Location = *runner.sim().player();
        for tick in 0..60 {
            if tick == 0 {
                log.push(0, Command::Lamp);
                log.push(
                    0,
                    Command::Move {
                        forward: 1,
                        right: 0,
                    },
                );
            }
            let prompt = runner.sim().prompt();
            if prompt.is_some_and(|prompt| prompt.text == "save the game") {
                near_the_place = true;
                log.push(tick, Command::Use);
            }
            runner.step(&log);
            wanted.extend_from_slice(runner.sim().wanted_saves());
        }
        assert_ne!(start, *runner.sim().player::<Location>());
        let by_itself = wanted.iter().filter(|one| **one == Wanted::Checkpoint);
        assert_eq!(by_itself.count(), 1, "{saving:?}");
        assert_eq!(near_the_place, saving == Saving::Places);
        assert_eq!(wanted.contains(&Wanted::ByHand), saving == Saving::Places);
    }
}

fn key(game: &mut Window, code: KeyCode) -> Action {
    let mut last = Action::Stay;
    for pressed in [true, false] {
        let action = game.key(KeyInput {
            code,
            pressed,
            repeat: false,
            synthetic: false,
        });
        if pressed {
            last = action;
        }
    }
    last
}

fn run(game: &mut Window, frames: u32) -> usize {
    let mut restarts = 0;
    for _ in 0..frames {
        advance(game, Duration::from_millis(17), |_, restarted| {
            restarts += usize::from(restarted);
        });
    }
    restarts
}

fn window(data: &Path) -> Window {
    let options = Options {
        data: Some(data.to_path_buf()),
        skip_menu: true,
        ..Options::default()
    };
    let mut game = Window::new(3, &options);
    game.focus(true);
    game
}

#[test]
fn the_menu_loads_a_save_and_the_game_goes_on_from_there() {
    let data = folder("window");
    let mut game = window(&data);
    run(&mut game, 50);
    let saves = Saves::new(&data, Window::NAME);
    let there = game.stage().to_save(Window::NAME).unwrap();
    saves.write(CHECKPOINT, &there).unwrap();
    key(&mut game, KeyCode::KeyF);
    run(&mut game, 200);
    assert_ne!(game.stage().state_hash(), there.state_hash);
    assert_eq!(key(&mut game, KeyCode::Escape), Action::ReleaseMouse);
    assert_eq!(
        game.offers(),
        [
            Pick::Continue,
            Pick::Load,
            Pick::Settings,
            Pick::Controls,
            Pick::Restart,
            Pick::MainMenu,
            Pick::Quit
        ]
    );
    key(&mut game, KeyCode::ArrowDown);
    key(&mut game, KeyCode::Enter);
    assert_eq!(game.offers(), [Pick::Open(CHECKPOINT.into()), Pick::Back]);
    assert_eq!(key(&mut game, KeyCode::Enter), Action::TakeMouse);
    assert_eq!(game.stage().state_hash(), there.state_hash);
    assert_eq!(game.stage().ticks(), there.tick);
    assert_eq!(run(&mut game, 20), 1);
    assert!(game.stage().ticks() > there.tick);
}

#[test]
fn a_damaged_save_is_refused_by_name_and_the_game_is_untouched() {
    let data = folder("damaged");
    let mut game = window(&data);
    run(&mut game, 50);
    let saves = Saves::new(&data, Window::NAME);
    let there = game.stage().to_save(Window::NAME).unwrap();
    saves.write(BY_HAND, &there).unwrap();
    let mut bytes = std::fs::read(saves.path(BY_HAND)).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(saves.path(BY_HAND), &bytes).unwrap();
    run(&mut game, 50);
    let before = game.stage().state_hash();
    key(&mut game, KeyCode::Escape);
    assert_eq!(game.said(), None);
    for code in [KeyCode::ArrowDown, KeyCode::Enter, KeyCode::Enter] {
        assert_eq!(key(&mut game, code), Action::Stay);
    }
    assert!(game.said().is_some_and(|said| said.contains("damaged")));
    assert_eq!(game.stage().state_hash(), before);
    assert!(game.stage().paused());
    assert_eq!(std::fs::read(saves.path(BY_HAND)).unwrap(), bytes);
}

#[test]
fn the_menu_quits() {
    let mut game = window(&folder("quit"));
    run(&mut game, 5);
    key(&mut game, KeyCode::Escape);
    key(&mut game, KeyCode::ArrowUp);
    assert_eq!(key(&mut game, KeyCode::Enter), Action::Stay);
    assert_eq!(game.offers(), [Pick::No, Pick::Yes]);
    key(&mut game, KeyCode::ArrowDown);
    assert_eq!(key(&mut game, KeyCode::Enter), Action::Quit);
}

fn until_it_says(game: &mut Window, wanted: &str) -> String {
    let asked = Instant::now();
    while asked.elapsed() < Duration::from_secs(60) {
        run(game, 1);
        if let Some(said) = game.said().filter(|said| said.contains(wanted)) {
            return said.to_string();
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("the game never said {wanted:?}, only {:?}", game.said());
}

fn words_at_the_top(game: &Window) -> usize {
    let overlay = game.draw(640, 360).overlay;
    overlay.iter().filter(|word| word.y1 < 360 / 4).count()
}

fn use_the_save_place(game: &mut Window) {
    let facing = Command::Look {
        yaw: 3_000,
        pitch: -4_400,
    };
    game.stage_mut().step([facing]);
    let press = |game: &mut Window, code, pressed| {
        game.key(KeyInput {
            code,
            pressed,
            repeat: false,
            synthetic: false,
        })
    };
    press(game, KeyCode::KeyW, true);
    run(game, 130);
    press(game, KeyCode::KeyW, false);
    let prompt = game.stage().sim().prompt().unwrap();
    assert_eq!(prompt.text, "save the game");
    assert_eq!(game.said(), None);
    press(game, KeyCode::KeyE, true);
}

#[test]
fn using_the_save_place_writes_a_file_that_loads_back() {
    let data = folder("by_hand");
    let mut game = window(&data);
    let saves = Saves::new(&data, Window::NAME);
    use_the_save_place(&mut game);
    assert!(!saves.path(BY_HAND).exists());
    assert_eq!(words_at_the_top(&game), 0);
    assert_eq!(until_it_says(&mut game, "aved"), "Saved.");
    assert!(words_at_the_top(&game) > 0);
    let save = saves.read(BY_HAND).unwrap();
    let place = Place {
        start: save.start.as_deref(),
        ..Place::default()
    };
    let cellar = Cellar::at(save.seed, place).unwrap();
    let (runner, _) = Runner::load(cellar, &save).unwrap();
    assert_eq!(runner.state_hash(), save.state_hash);
}

#[test]
fn a_save_that_cannot_be_written_tells_the_player_and_the_game_goes_on() {
    let data = folder("no_room");
    std::fs::write(data.join("saves"), "a file where the folder should be").unwrap();
    let mut game = window(&data);
    use_the_save_place(&mut game);
    assert_eq!(words_at_the_top(&game), 0);
    let said = until_it_says(&mut game, "aved");
    assert!(
        said.starts_with("Not saved: ") && said.contains("hand.tksave"),
        "{said}"
    );
    assert!(words_at_the_top(&game) > 0);
    let before = game.stage().ticks();
    run(&mut game, 5);
    assert!(game.stage().ticks() > before);
}

#[test]
fn a_save_that_ends_while_the_game_is_paused_appears_in_the_menu() {
    let mut game = window(&folder("paused"));
    use_the_save_place(&mut game);
    run(&mut game, 1);
    key(&mut game, KeyCode::Escape);
    assert_eq!(until_it_says(&mut game, "aved"), "Saved.");
    key(&mut game, KeyCode::ArrowDown);
    key(&mut game, KeyCode::Enter);
    assert_eq!(game.offers(), [Pick::Open(BY_HAND.into()), Pick::Back]);
}

#[test]
fn a_save_from_before_a_change_and_without_progress_is_refused_in_plain_words() {
    let data = folder("before_a_change");
    let mut game = window(&data);
    let runner = Runner::new(
        Cellar::new(Arc::new(furnished(true, Saving::Places)), audio_rng(1)),
        1,
    );
    let origin = Origin {
        game: Window::NAME,
        start: None,
        seed: 1,
    };
    let mut old = runner.save(origin, &InputLog::new()).unwrap();
    old.parts.forget(PROGRESS);
    refuses_in_the_menu(&data, &mut game, &old);
}

#[test]
fn a_save_from_when_levels_had_letters_is_refused_whole() {
    let data = folder("with_letters");
    let mut game = window(&data);
    run(&mut game, 50);
    let mut old = game.stage().to_save(Window::NAME).unwrap();
    assert!(Runner::load(Cellar::start(old.seed), &old).is_ok());
    for name in ["door", "flask", "gait", "stalker"] {
        let nobody: [u32; 0] = [];
        old.parts
            .put(&format!("component {name}"), &nobody)
            .unwrap();
    }
    let refused = Runner::load(Cellar::start(old.seed), &old).err().unwrap();
    let reason = "the save holds component door, which this game does not have";
    assert_eq!(refused.to_string(), reason);
    old.parts.forget(PROGRESS);
    refuses_in_the_menu(&data, &mut game, &old);
}

fn refuses_in_the_menu(data: &Path, game: &mut Window, old: &Save) {
    Saves::new(data, Window::NAME).write(BY_HAND, old).unwrap();
    run(game, 5);
    let before = game.stage().state_hash();
    key(game, KeyCode::Escape);
    for code in [KeyCode::ArrowDown, KeyCode::Enter, KeyCode::Enter] {
        assert_eq!(key(game, code), Action::Stay);
    }
    assert_eq!(
        game.said(),
        Some("This save is from before the level or the game was changed, so it cannot be loaded.")
    );
    assert_eq!(game.stage().state_hash(), before);
}

#[test]
fn a_use_is_given_back_when_the_disk_refuses_the_save_and_a_replay_agrees() {
    let project = folder("one_use");
    std::fs::create_dir_all(project.join("levels")).unwrap();
    let about = r#"{"format": "tickora-project 0", "name": "One use"}"#;
    std::fs::write(project.join("tickora.json"), about).unwrap();
    let level = r#"{"format": "tickora-level 0", "objects": [
        {"id": "mesh-a", "kind": "mesh", "at": [100, 100, 0], "set": {"mesh": "meshes/floor.glb"}},
        {"id": "save_place-a", "kind": "save_place", "at": [180, 100, 150], "set": {"times": 1}},
        {"id": "start-a", "kind": "start", "at": [100, 100, 0]}]}"#;
    std::fs::write(project.join("levels/hall.level.json"), level).unwrap();
    let data = project.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("saves"), "a file where the folder should be").unwrap();
    let options = Options {
        data: Some(data.clone()),
        project: Some(project.clone()),
        skip_menu: true,
        ..Options::default()
    };
    let mut game = Window::new(3, &options);
    game.focus(true);
    let offered = |game: &Window| game.stage().sim().prompt().unwrap().text.to_string();
    run(&mut game, 5);
    assert_eq!(offered(&game), "save the game");
    key(&mut game, KeyCode::KeyE);
    let said = until_it_says(&mut game, "aved");
    assert!(said.starts_with("Not saved: "), "{said}");
    run(&mut game, 5);
    assert_eq!(offered(&game), "save the game");

    std::fs::remove_file(data.join("saves")).unwrap();
    key(&mut game, KeyCode::KeyE);
    assert_eq!(until_it_says(&mut game, "Saved."), "Saved.");
    run(&mut game, 5);
    assert_eq!(offered(&game), "it has burned out");

    let place = Place {
        project: Some(&project),
        start: None,
    };
    let mut replay = Runner::new(Cellar::at(3, place).unwrap(), 3);
    replay.run(game.stage().log(), game.stage().ticks());
    assert_eq!(replay.state_hash(), game.stage().state_hash());
}

fn corridor_to_a_creature(name: &str, saving: Saving, checkpoints: &[i32]) -> PathBuf {
    let project = folder(name);
    std::fs::create_dir_all(project.join("levels")).unwrap();
    let about = format!(
        r#"{{"format": "tickora-project 0", "name": "Corridor", "saving": "{}"}}"#,
        saving.name()
    );
    std::fs::write(project.join("tickora.json"), about).unwrap();
    let floors = [100, 300, 500, 700, 900].into_iter().flat_map(|x| {
        [100, 300, 500].map(|y| {
            format!(
                r#"{{"id": "mesh-{x}x{y}", "kind": "mesh", "at": [{x}, {y}, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
            )
        })
    });
    let things = [
        r#"{"id": "start-a", "kind": "start", "at": [100, 300, 0]}"#,
        r#"{"id": "creature-a", "kind": "creature", "at": [800, 300, 0], "set": {"catches_at": 200, "prowl_speed": 0, "search_speed": 0, "hunt_speed": 0, "hears_to": 0, "sees_lit_to": 0, "sees_dark_to": 0}}"#,
    ];
    let checkpoints = checkpoints.iter().map(|x| {
        format!(
            r#"{{"id": "checkpoint-{x}", "kind": "checkpoint", "at": [{x}, 300, 100], "set": {{"size": [100, 400, 300]}}}}"#
        )
    });
    let things = things.map(str::to_string).into_iter();
    let objects: Vec<String> = floors.chain(things).chain(checkpoints).collect();
    let level = format!(
        r#"{{"format": "tickora-level 0", "objects": [{}]}}"#,
        objects.join(",")
    );
    std::fs::write(project.join("levels/corridor.level.json"), level).unwrap();
    project
}

fn walks_until(game: &mut Window, is_there: impl Fn(&Window) -> bool) {
    let walk = |game: &mut Window, pressed| {
        game.key(KeyInput {
            code: KeyCode::KeyW,
            pressed,
            repeat: false,
            synthetic: false,
        })
    };
    walk(game, true);
    for _ in 0..600 {
        if is_there(game) {
            walk(game, false);
            run(game, 2);
            return;
        }
        run(game, 1);
    }
    let at: Location = *game.stage().sim().player();
    panic!("the player never came there: {at:?}");
}

fn walks_to(game: &mut Window, x: i32) {
    walks_until(game, |game| {
        let at: Location = *game.stage().sim().player();
        at.x >= Fx::from_int(x)
    });
}

fn walks_to_the_creature_and_opens_the_menu(game: &mut Window) {
    walks_until(game, |game| game.stage().sim().outcome() == Outcome::Caught);
    key(game, KeyCode::Escape);
    assert!(game.stage().paused());
}

fn loads_the_checkpoint(game: &mut Window) {
    key(game, KeyCode::ArrowDown);
    key(game, KeyCode::Enter);
    assert_eq!(game.offers(), [Pick::Open(CHECKPOINT.into()), Pick::Back]);
    assert_eq!(key(game, KeyCode::Enter), Action::TakeMouse);
}

#[test]
fn a_checkpoint_one_step_from_the_creature_offers_the_one_before_after_two_deaths() {
    let project = corridor_to_a_creature("corridor", Saving::Places, &[300, 500]);
    let data = project.join("data");
    let options = Options {
        data: Some(data.clone()),
        project: Some(project),
        skip_menu: true,
        ..Options::default()
    };
    let mut game = Window::new(3, &options);
    game.focus(true);
    let saves = Saves::new(&data, Window::NAME);
    let before = Pick::Open(CHECKPOINT_BEFORE.into());

    walks_to(&mut game, 300);
    assert_eq!(until_it_says(&mut game, "aved"), "Saved.");
    let first = saves.read(CHECKPOINT).unwrap();
    assert!(!saves.path(CHECKPOINT_BEFORE).exists());
    key(&mut game, KeyCode::Escape);
    loads_the_checkpoint(&mut game);

    for by_controller in [false, true] {
        walks_to(&mut game, 500);
        assert_eq!(until_it_says(&mut game, "aved"), "Saved.");
        let newest = saves.read(CHECKPOINT).unwrap().tick;
        assert_ne!(newest, first.tick);
        assert_eq!(saves.read(CHECKPOINT_BEFORE).unwrap().tick, first.tick);

        walks_to_the_creature_and_opens_the_menu(&mut game);
        for _ in 0..2 {
            assert_eq!(game.offers()[0], Pick::Continue);
            loads_the_checkpoint(&mut game);
            assert_eq!(game.stage().ticks(), newest);
            walks_to_the_creature_and_opens_the_menu(&mut game);
        }
        assert_eq!(game.offers()[0], before);
        let action = if by_controller {
            game.pad(PadInput {
                button: PadButton::South,
                pressed: true,
                by_stick: false,
            })
        } else {
            key(&mut game, KeyCode::Enter)
        };
        assert_eq!(action, Action::TakeMouse);
        assert_eq!(game.stage().ticks(), first.tick);
        assert_eq!(game.stage().state_hash(), first.state_hash);
        assert!(!game.offers().contains(&before));
        assert_eq!(saves.read(CHECKPOINT).unwrap().tick, newest);
    }
}

fn chooses(game: &mut Window, wanted: Pick) -> Action {
    let offers = game.offers();
    let row = offers.iter().position(|pick| *pick == wanted);
    for _ in 0..row.unwrap_or_else(|| panic!("no {wanted:?} in {offers:?}")) {
        key(game, KeyCode::ArrowDown);
    }
    key(game, KeyCode::Enter)
}

#[test]
fn a_checkpoint_of_another_game_is_never_the_one_before() {
    for is_started_again in [false, true] {
        let name = format!("another_game_{is_started_again}");
        let project = corridor_to_a_creature(&name, Saving::Menu, &[500]);
        let data = project.join("data");
        let begin = |skip_menu: bool| {
            let options = Options {
                data: Some(data.clone()),
                project: Some(project.clone()),
                skip_menu,
                ..Options::default()
            };
            let mut game = Window::new(3, &options);
            game.focus(true);
            game
        };
        let saves = Saves::new(&data, Window::NAME);
        let mut game = begin(true);
        walks_to(&mut game, 500);
        assert_eq!(until_it_says(&mut game, "aved"), "Saved.");
        let of_another = saves.read(CHECKPOINT).unwrap().tick;

        key(&mut game, KeyCode::Escape);
        chooses(&mut game, Pick::Restart);
        chooses(&mut game, Pick::Yes);
        run(&mut game, 20);
        key(&mut game, KeyCode::Escape);
        chooses(&mut game, Pick::Save);
        assert_eq!(until_it_says(&mut game, "Saved."), "Saved.");
        key(&mut game, KeyCode::Escape);
        if is_started_again {
            drop(game);
            game = begin(false);
            assert_eq!(game.offers()[0], Pick::Continue);
        } else {
            key(&mut game, KeyCode::Escape);
        }
        chooses(&mut game, Pick::Load);
        let by_hand = Pick::Open(BY_HAND.into());
        assert_eq!(chooses(&mut game, by_hand), Action::TakeMouse);

        walks_to(&mut game, 500);
        assert_eq!(until_it_says(&mut game, "aved"), "Saved.");
        let newest = saves.read(CHECKPOINT).unwrap().tick;
        assert_ne!(newest, of_another);
        assert!(!saves.path(CHECKPOINT_BEFORE).exists());
        walks_to_the_creature_and_opens_the_menu(&mut game);
        for _ in 0..2 {
            chooses(&mut game, Pick::Load);
            let last = Pick::Open(CHECKPOINT.into());
            assert_eq!(chooses(&mut game, last), Action::TakeMouse);
            assert_eq!(game.stage().ticks(), newest);
            walks_to_the_creature_and_opens_the_menu(&mut game);
        }
        assert_eq!(game.offers()[0], Pick::Continue);
        let before = Pick::Open(CHECKPOINT_BEFORE.into());
        assert!(!game.offers().contains(&before));
    }
}
