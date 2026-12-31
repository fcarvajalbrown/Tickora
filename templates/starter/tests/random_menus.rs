use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use starter_game::cellar::Cellar;
use starter_game::game::Window;
use tickora_app::front::{BY_HAND, CHECKPOINT, Pick};
use tickora_app::pad::Axis;
use tickora_app::session;
use tickora_app::{
    ButtonInput, Game, KeyCode, KeyInput, MouseButton, MouseScrollDelta, Names, Options, PadButton,
    PadEvent, Place, Running, Saves,
};
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;

const LEVELS: [&str; 5] = [
    "cellar",
    "workshop",
    "machine_room",
    "small_room",
    "graph_room",
];
const SEEDS: u64 = 4;
const FIRST_SEED_THAT_SAVES_FROM_THE_MENU: u64 = 3;
const FRAMES: u32 = 9_000;
const ONE_TICK: Duration = Duration::from_nanos(16_666_667);
const FRAMES_BETWEEN_HASHES: u32 = 60;
const LONGEST_WRITE: Duration = Duration::from_secs(30);
const LEAST_SAVES: u32 = 50;
const LEAST_LOADS: u32 = 100;
const SIZE: (u32, u32) = (640, 360);
const KEYS: [KeyCode; 18] = [
    KeyCode::KeyW,
    KeyCode::KeyW,
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::ShiftLeft,
    KeyCode::KeyF,
    KeyCode::KeyE,
    KeyCode::KeyR,
    KeyCode::Tab,
    KeyCode::KeyJ,
    KeyCode::KeyQ,
    KeyCode::Escape,
    KeyCode::Enter,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowRight,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Played {
    ticks: u64,
    saves: u32,
    loads: u32,
    replay_hash: u64,
}

struct Presser {
    running: Running<Window>,
    saves: Saves,
    rng: Rng,
    hashes: BTreeMap<u64, u64>,
    played: Played,
}

fn tap(running: &mut Running<Window>, code: KeyCode) {
    for pressed in [true, false] {
        running.key(KeyInput {
            code,
            pressed,
            repeat: false,
            synthetic: false,
        });
    }
}

impl Presser {
    fn presses(&mut self) {
        let (running, rng) = (&mut self.running, &mut self.rng);
        let is_pressed = rng.chance(3, 5);
        let part = |rng: &mut Rng| rng.below(201) as f32 / 100.0 - 1.0;
        match rng.below(20) {
            0..=6 => {
                running.key(KeyInput {
                    code: KEYS[rng.below(KEYS.len() as u32) as usize],
                    pressed: is_pressed,
                    repeat: rng.chance(1, 10),
                    synthetic: false,
                });
            }
            7..=9 => {
                let button = if rng.chance(3, 4) {
                    MouseButton::Left
                } else {
                    MouseButton::Right
                };
                running.button(ButtonInput {
                    button,
                    pressed: is_pressed,
                });
            }
            10 => running.wheel(MouseScrollDelta::LineDelta(0.0, part(rng) * 3.0)),
            11 => running.pointer(rng.below(SIZE.0).into(), rng.below(SIZE.1).into()),
            12..=14 => {
                let button = PadButton::ALL[rng.below(PadButton::ALL.len() as u32) as usize];
                running.pad(0, PadEvent::Button(button, is_pressed));
            }
            15 | 16 => {
                let axes = [Axis::MoveRight, Axis::MoveUp, Axis::LookRight, Axis::LookUp];
                let axis = axes[rng.below(4) as usize];
                running.pad(0, PadEvent::Axis(axis, part(rng)));
            }
            17 if rng.chance(1, 6) => {
                running.pad(0, PadEvent::Unplugged);
                running.pad(0, PadEvent::PluggedIn(Names::Xbox));
            }
            18 if rng.chance(1, 6) => {
                running.focus(false);
                running.focus(true);
            }
            _ => running.hold_mouse(true),
        }
    }

    fn opens_the_menu(&mut self) -> bool {
        tap(&mut self.running, KeyCode::Escape);
        tap(&mut self.running, KeyCode::Escape);
        self.running.game_mut().stage_mut().resume();
        tap(&mut self.running, KeyCode::Escape);
        if !self.running.game().stage().paused() {
            tap(&mut self.running, KeyCode::Escape);
        }
        self.running.game().stage().paused()
    }

    fn chooses(&mut self, wanted: &Pick) -> bool {
        let offers = self.running.game().offers();
        let Some(row) = offers.iter().position(|pick| pick == wanted) else {
            return false;
        };
        for _ in 0..row {
            tap(&mut self.running, KeyCode::ArrowDown);
        }
        tap(&mut self.running, KeyCode::Enter);
        true
    }

    fn saves_by_hand(&mut self) -> Result<(), String> {
        if !self.opens_the_menu() || !self.chooses(&Pick::Save) {
            return Ok(());
        }
        if self.running.game().said().is_none() {
            return Ok(());
        }
        let started = Instant::now();
        while self.running.game().said() != Some("Saved.") {
            if started.elapsed() > LONGEST_WRITE {
                let said = self.running.game().said();
                return Err(format!("chose Save and the menu says {said:?}"));
            }
            thread::sleep(Duration::from_millis(1));
            self.running.frame(ONE_TICK);
        }
        self.played.saves += 1;
        Ok(())
    }

    fn loads(&mut self) -> Result<(), String> {
        if !self.opens_the_menu() || !self.chooses(&Pick::Load) {
            return Ok(());
        }
        let offers = self.running.game().offers().into_iter();
        let mut names: Vec<String> = offers
            .filter_map(|pick| match pick {
                Pick::Open(name) => Some(name),
                _ => None,
            })
            .collect();
        if names.is_empty() {
            return Ok(());
        }
        let count = u32::try_from(names.len()).unwrap();
        let name = names.swap_remove(self.rng.below(count) as usize);
        let save = self.saves.read(&name)?;
        self.chooses(&Pick::Open(name.clone()));
        let game = self.running.game();
        let stage = game.stage();
        if stage.paused() {
            let said = game.said();
            return Err(format!("{name} was not loaded, the menu says {said:?}"));
        }
        if (stage.ticks(), stage.state_hash()) != (save.tick, save.state_hash) {
            return Err(format!(
                "{name} of tick {} loaded as another state",
                save.tick
            ));
        }
        self.hashes.clear();
        self.played.loads += 1;
        Ok(())
    }

    fn waits_for_what_the_game_wrote(&mut self) -> Result<(), String> {
        let stage = self.running.game().stage();
        if stage.sim().wanted_saves().is_empty() {
            return Ok(());
        }
        let tick = stage.ticks();
        let is_there = |name| self.saves.read(name).is_ok_and(|save| save.tick == tick);
        let started = Instant::now();
        while !is_there(CHECKPOINT) && !is_there(BY_HAND) {
            if started.elapsed() > LONGEST_WRITE {
                return Err("the game wanted a save and none was written".to_string());
            }
            thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }

    fn plays(&mut self) -> Result<(), String> {
        self.running.focus(true);
        for frame in 0..FRAMES {
            if self.rng.chance(1, 5) {
                self.presses();
            }
            match self.rng.below(600) {
                0 => self.saves_by_hand()?,
                1 | 2 => self.loads()?,
                _ => {}
            }
            self.running.mouse(
                f64::from(self.rng.below(41)) - 20.0,
                f64::from(self.rng.below(21)) - 10.0,
            );
            if self.running.game().stage().paused() && self.rng.chance(1, 120) {
                self.running.game_mut().stage_mut().resume();
            }
            let before = self.running.game().stage().ticks();
            self.running.frame(ONE_TICK);
            if self.running.game().stage().ticks() != before {
                self.waits_for_what_the_game_wrote()?;
            }
            if frame.is_multiple_of(40) {
                let _ = self.running.draw(SIZE.0, SIZE.1);
            }
            if frame.is_multiple_of(FRAMES_BETWEEN_HASHES) {
                let stage = self.running.game().stage();
                self.hashes.insert(stage.ticks(), stage.state_hash());
            }
        }
        Ok(())
    }

    fn replays(&mut self, project: Option<&Path>, level: &str) -> Result<(), String> {
        let stage = self.running.game().stage();
        let start = stage.start().unwrap_or(level).to_string();
        let place = Place {
            project,
            start: Some(&start),
        };
        let whole = session::replay(
            Cellar::at(stage.seed(), place)?,
            stage.log(),
            stage.seed(),
            stage.ticks(),
        );
        self.played.ticks = stage.ticks();
        self.played.replay_hash = stage.summary().replay_hash;
        if whole.replay_hash().hash == self.played.replay_hash {
            return Ok(());
        }
        let mut again = Runner::new(Cellar::at(stage.seed(), place)?, stage.seed());
        let apart = self.hashes.iter().find(|&(&tick, &hash)| {
            again.run(stage.log(), tick - again.tick());
            again.state_hash() != hash
        });
        let apart = apart.map_or(stage.ticks(), |(&tick, _)| tick);
        Err(format!("the replay is apart by tick {apart}"))
    }
}

fn folder(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("random_menus_{name}"));
    let _ = std::fs::remove_dir_all(&path);
    path
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn a_starter_that_saves_from_the_menu(name: &str) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"));
    let project = folder(name);
    for part in ["levels", "items", "languages"] {
        copy(&from.join(part), &project.join(part));
    }
    let about = std::fs::read_to_string(from.join("tickora.json")).unwrap();
    let about = about.replacen('{', "{\n  \"saving\": \"menu\",", 1);
    std::fs::write(project.join("tickora.json"), about).unwrap();
    project
}

fn play(project: Option<&Path>, level: &str, seed: u64, name: &str) -> Result<Played, String> {
    let data = folder(&format!("{name}_data"));
    let options = Options {
        start: Some(level.to_string()),
        project: project.map(Path::to_path_buf),
        skip_menu: true,
        data: Some(data.clone()),
        ..Options::default()
    };
    let mut presser = Presser {
        running: Running::<Window>::start(seed, &options)?,
        saves: Saves::new(&data, Window::NAME),
        rng: Rng::new(seed, 91),
        hashes: BTreeMap::new(),
        played: Played::default(),
    };
    let result = catch_unwind(AssertUnwindSafe(|| {
        presser.plays()?;
        presser.replays(project, level)
    }));
    let tick = presser.running.game().stage().ticks();
    let failed = |reason: &str| format!("level {level}, seed {seed}, tick {tick}: {reason}");
    match result {
        Ok(Ok(())) => Ok(presser.played.clone()),
        Ok(Err(reason)) => Err(failed(&reason)),
        Err(_) => Err(failed("panic, told above")),
    }
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "too slow without optimisation, the release jobs run it"
)]
fn whatever_is_pressed_the_window_saves_loads_and_its_recording_replays() {
    let project = a_starter_that_saves_from_the_menu("project");
    let project = project.as_path();
    let results: Vec<(String, Result<Played, String>)> = thread::scope(|scope| {
        let playing = LEVELS.map(|level| {
            scope.spawn(move || {
                let seeds = 1..=SEEDS;
                seeds
                    .map(|seed| {
                        let own = (seed >= FIRST_SEED_THAT_SAVES_FROM_THE_MENU).then_some(project);
                        let name = format!("{level}_{seed}");
                        let result = play(own, level, seed, &name);
                        (format!("level {level}, seed {seed}"), result)
                    })
                    .collect::<Vec<_>>()
            })
        });
        playing
            .into_iter()
            .flat_map(|one| one.join().unwrap())
            .collect()
    });
    let (mut saves, mut loads, mut wrong) = (0, 0, Vec::new());
    for (who, result) in results {
        match result {
            Ok(played) => {
                let Played {
                    ticks,
                    saves: saved,
                    loads: loaded,
                    ..
                } = played;
                println!("{who}: {ticks} ticks, {saved} saves, {loaded} loads");
                saves += saved;
                loads += loaded;
            }
            Err(reason) => wrong.push(reason),
        }
    }
    println!("{saves} saves and {loads} loads through the menu");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(saves >= LEAST_SAVES, "only {saves} saves through the menu");
    assert!(loads >= LEAST_LOADS, "only {loads} loads through the menu");
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "too slow without optimisation, the release jobs run it"
)]
fn the_same_seed_presses_the_same_and_ends_the_same() {
    let project = a_starter_that_saves_from_the_menu("twice_project");
    let once = play(Some(&project), "small_room", 3, "once").unwrap();
    let again = play(Some(&project), "small_room", 3, "again").unwrap();
    assert_eq!(once, again);
}
