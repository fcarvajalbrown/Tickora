use std::fs;
use std::path::PathBuf;

use tickora_core::input::InputLog;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::creature::{self, passing as passes};
use tickora_mine::hide::Stage as Hides;
use tickora_mine::passing::{HOOVES_LAST_TICKS, Stage as Passes};
use tickora_mine::{Command, Grid, Mine, Monster, Start, creature::hide, look};
use tickora_mine_mcp::bots::{Kit, Persona};
use tickora_render::{AdapterChoice, Display, Renderer, Scene3, ViewMode};

const USAGE: &str = "usage: fright_shot DIR [BOT SEED | --pinned]\n\
Plays one game of a bot, or the first game of the human-like bot that has the whole first fright, and draws it from the player's eyes: the sign, the drop, the face, the dark after it, the hooves, the mare crossing and the place where she was. \
--pinned draws the hunter under a roof that a prop was knocked out of, seen from two tiles away.";
const SIZE: (u32, u32) = (960, 540);
const SEEDS: u64 = 60;
const HELD_HALL: &str = "############\n#...SPM...LG#\n############\n";
const PINNED_AT: [u64; 5] = [1, 30, 120, 300, 345];
const PINNED_FROM_CM: i32 = 560;

struct Moments {
    at: Vec<(u64, String)>,
}

fn moments(seed: u64, log: &InputLog<Command>, last: u64) -> Option<Moments> {
    let mut runner = Runner::new(Mine::starting(seed, Start::Underground), seed);
    let mut at = Vec::new();
    let mut hangs = Hides::Away;
    let mut walks = Passes::Waiting;
    while runner.tick() < last {
        runner.step(log);
        let (tick, mine) = (runner.tick(), runner.sim());
        let (hide, passing) = (mine.hide().stage, mine.passing().stage);
        let mut note =
            |after: i64, name: &str| at.push((tick.saturating_add_signed(after), name.to_string()));
        if hide != hangs {
            match hide {
                Hides::Dropping => {
                    note(-70, "1-sign-far");
                    note(-25, "2-sign-near");
                    note(9, "3-drop");
                }
                Hides::Bursting => {
                    note(6, "4-face");
                    note(26, "5-face-later");
                }
                Hides::Flying => note(20, "6-dark-after"),
                _ => {}
            }
            hangs = hide;
        }
        if passing != walks {
            match passing {
                Passes::Heard => note(i64::from(HOOVES_LAST_TICKS) / 2, "7-hooves"),
                Passes::Crossing => {
                    for (part, after) in [30, 45, 60, 75, 90, 105].into_iter().enumerate() {
                        note(after, &format!("8-glimpse-{part}"));
                    }
                }
                Passes::Gone => note(30, "9-nobody"),
                _ => {}
            }
            walks = passing;
        }
    }
    let whole = ["4-face", "9-nobody"]
        .into_iter()
        .all(|wanted| at.iter().any(|(_, name)| name == wanted));
    at.sort();
    whole.then_some(Moments { at })
}

fn draw(seed: u64, log: &InputLog<Command>, moments: &Moments) -> Vec<(String, Scene3)> {
    let mut runner = Runner::new(Mine::starting(seed, Start::Underground), seed);
    let eye = look::eye(runner.sim()).location;
    let mut gait = hide::Gait::new(runner.sim(), 0, eye);
    let mut scenes = Vec::new();
    let last = moments.at.last().map_or(0, |(tick, _)| *tick);
    while runner.tick() < last {
        runner.step(log);
        let (tick, mine) = (runner.tick(), runner.sim());
        let eye = look::eye(mine);
        gait.step(mine, tick, eye.location);
        for (_, name) in moments.at.iter().filter(|(at, _)| *at == tick) {
            let mut scene = look::scene3(mine, tick, eye);
            hide::repose(&mut scene, gait.sample(1.0).as_ref());
            passes::join(&mut scene, passes::body_of(mine, tick));
            scenes.push((name.clone(), scene));
        }
    }
    scenes
}

fn a_game(asked: Option<(&str, u64)>) -> Result<Vec<(String, Scene3)>, String> {
    let (name, seeds) = match asked {
        Some((name, seed)) => (name, seed..seed + 1),
        None => ("human", 0..SEEDS),
    };
    let persona = Persona::named(name).ok_or(USAGE)?;
    for seed in seeds {
        let mut bot = persona.sent_in(seed, Kit::default());
        persona.play(&mut bot);
        if let Some(moments) = moments(seed, &bot.log, bot.tick()) {
            println!("{name} {seed}: {:?}", moments.at);
            return Ok(draw(seed, &bot.log, &moments));
        }
    }
    Err("no game had the whole fright".to_string())
}

fn pinned() -> Result<Vec<(String, Scene3)>, String> {
    let grid = Grid::parse(HELD_HALL)?;
    let mut runner = Runner::new(Mine::with_grid(grid, Rng::from_seed(1)), 1);
    let mut log = InputLog::new();
    let east = Command::Look {
        yaw: 9_000,
        pitch: 0,
    };
    for command in [Command::Lamp, east, Command::Use] {
        log.push(0, command);
    }
    let is_pinned = |mine: &Mine| mine.get::<Monster>(mine.monster()).is_pinned();
    let at = look::eye(runner.sim()).location;
    let mut gait = creature::Gait::new(runner.sim(), 0, at);
    let mut since = 0;
    let mut scenes = Vec::new();
    while runner.tick() < 600 {
        runner.step(&log);
        let mine = runner.sim();
        gait.step(mine, runner.tick(), look::eye(mine).location);
        if !is_pinned(mine) {
            continue;
        }
        since += 1;
        if PINNED_AT.contains(&since) {
            for (name, back) in [("far", PINNED_FROM_CM), ("near", PINNED_FROM_CM / 2)] {
                let mut eye = look::eye(mine);
                eye.location[1] = mine.location(mine.monster()).y.to_f64() - f64::from(back);
                let mut scene = look::scene3(mine, runner.tick(), eye);
                creature::repose(&mut scene, &gait.sample(1.0));
                scenes.push((format!("pinned-{name}-{since:03}"), scene));
            }
        }
    }
    Ok(scenes)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (folder, scenes) = match args[..] {
        [folder] => (folder, a_game(None)?),
        [folder, "--pinned"] => (folder, pinned()?),
        [folder, bot, seed] => (
            folder,
            a_game(Some((bot, seed.parse().map_err(|_| USAGE)?)))?,
        ),
        _ => return Err(USAGE.to_string()),
    };
    let folder = PathBuf::from(folder);
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    for (name, mut scene) in scenes {
        look::real_surfaces(&mut scene.materials);
        scene.post.smooth_edges = true;
        let (image, _) = renderer.render3(
            &scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            SIZE.0,
            SIZE.1,
        )?;
        let path = folder.join(format!("{name}.png"));
        fs::write(&path, image.to_png()?).map_err(|error| error.to_string())?;
        println!("{}", path.display());
    }
    Ok(())
}
