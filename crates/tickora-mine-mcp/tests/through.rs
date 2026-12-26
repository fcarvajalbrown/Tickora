use std::time::Instant;

use coal_mine::menu::{Item, Tab, View};
use coal_mine::play::{END_DELAY_TICKS, Play};
use coal_mine::screens::choices_at;
use coal_mine::settings::Field;
use tickora_app::pictures::{Screen, Showing, Shown, tap};
use tickora_app::session::Summary;
use tickora_app::{Game, KeyCode, Options, Running};
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mine::grid::{DOOR, HAND_LAMPS};
use tickora_mine::sim::{GIVE_WAY_TICKS, LAST_WARNING_TICKS};
use tickora_mine::words::{Ending, SHE_FELL, SHE_FOLLOWED};
use tickora_mine::{Command, Language, Mine, Outcome, Start, Tile, Tools};
use tickora_mine_mcp::bots::dreamer::{Dreamer, MOST_TICKS};
use tickora_mine_mcp::bots::{Bot, careless};

const WEAK: Tile = Tile { row: 12, column: 2 };
const SEEDS: std::ops::Range<u64> = 0..400;
const LOOKED_AT: u64 = 30;
const SMALLEST: (u32, u32) = (16, 16);
const NIGHTS_TRIED_FIRST: [u64; 4] = [0, 1, 6, 158];
const SHOWING: Showing = Showing {
    size: (160, 90),
    every: 120,
    around: 12,
    flat_for: 60,
};

type Fits = fn(&Take) -> bool;

struct Take {
    seed: u64,
    start: Start,
    log: InputLog<Command>,
    summary: Summary,
    outcome: Outcome,
    ending: Option<Ending>,
}

impl Take {
    fn of(seed: u64, start: Start, runner: &Runner<Mine>, log: &InputLog<Command>) -> Take {
        let ending = runner.sim().dream().and_then(|dream| dream.ending());
        let mut summary = Summary::of(runner, seed, Some(start.name()));
        summary.ticks += END_DELAY_TICKS + choices_at(ending) + LOOKED_AT;
        Take {
            seed,
            start,
            log: log.clone(),
            summary,
            outcome: runner.sim().story(),
            ending,
        }
    }

    fn by(bot: &Bot) -> Take {
        Take::of(bot.seed, bot.start, &bot.runner, &bot.log)
    }

    fn follow(&self, running: &mut Running<Play>) {
        let sim = Mine::supplied(self.seed, self.start, Tools::ALL);
        running
            .game_mut()
            .stage_mut()
            .follow_recording(sim, self.log.clone(), &self.summary);
    }

    fn opened(&self) -> Running<Play> {
        let options = Options {
            start: Some(self.start.name().to_string()),
            ..Options::default()
        };
        let mut running = Running::<Play>::start(self.seed, &options).unwrap();
        running.focus(true);
        running.hold_mouse(true);
        self.follow(&mut running);
        running
    }
}

fn down_and_out(seed: u64) -> Option<Bot> {
    let mut bot = Bot::starting(seed, Start::Surface);
    let grid = bot.mine().grid().clone();
    let door = grid.marked(DOOR)[0];
    bot.follow(Tile::new(door.row, door.column + 1));
    bot.follow(grid.marked(HAND_LAMPS)[0]);
    bot.use_it();
    bot.follow(grid.way_down().expect("the mine has a way down"));
    bot.escape();
    (bot.mine().outcome() == Outcome::Escaped).then_some(bot)
}

fn slept_through(mut dreamer: Dreamer) -> Dreamer {
    while dreamer.dream().outcome() == Outcome::Playing && dreamer.runner.tick() < MOST_TICKS {
        dreamer.step();
    }
    dreamer
}

fn whole_game() -> Take {
    SEEDS
        .filter_map(down_and_out)
        .find_map(|mut bot| {
            while bot.mine().dream().is_none() {
                bot.runner.step(&bot.log);
            }
            let mut dreamer = Dreamer::new(bot.seed);
            (dreamer.runner, dreamer.log) = (bot.runner, bot.log);
            let dreamer = slept_through(dreamer);
            let take = Take::of(bot.seed, Start::Surface, &dreamer.runner, &dreamer.log);
            take.ending.is_some().then_some(take)
        })
        .expect("some seed is won from the lamp room to the morning")
}

fn nights() -> Vec<(&'static str, Take)> {
    let mut wanted: Vec<(&str, Fits)> = vec![
        ("caught in the dream", |take| {
            take.outcome == Outcome::Caught
        }),
        ("fallen in the dream", |take| {
            take.outcome == Outcome::Fallen
        }),
        ("out by dropping her", |take| take.ending == Some(SHE_FELL)),
        ("out by slipping past", |take| {
            take.ending == Some(SHE_FOLLOWED)
        }),
    ];
    let mut found = Vec::new();
    for seed in NIGHTS_TRIED_FIRST.into_iter().chain(SEEDS) {
        let dreamer = slept_through(Dreamer::new(seed));
        let take = Take::of(seed, Start::Dream, &dreamer.runner, &dreamer.log);
        if let Some(at) = wanted.iter().position(|(_, fits)| fits(&take)) {
            println!("{} is seed {seed}", wanted[at].0);
            found.push((wanted.remove(at).0, take));
        }
        if wanted.is_empty() {
            return found;
        }
    }
    let missing: Vec<&str> = wanted.iter().map(|(name, _)| *name).collect();
    panic!("no seed ends the night {missing:?}");
}

fn left_in_the_lamp_room() -> Take {
    let mut bot = Bot::starting(1, Start::Surface);
    bot.wait(u64::from(GIVE_WAY_TICKS + LAST_WARNING_TICKS) + 10);
    Take::by(&bot)
}

fn caught() -> Take {
    let bot = SEEDS
        .map(careless)
        .find(|bot| bot.mine().outcome() == Outcome::Caught)
        .expect("some seed catches a runner");
    Take::by(&bot)
}

fn crushed() -> Take {
    let under_the_roof = |seed| {
        let mut bot = Bot::new(seed);
        bot.follow(Tile::new(WEAK.row + 1, WEAK.column));
        bot.set_run(true);
        bot.step_to(WEAK);
        bot.halt();
        bot.wait(120);
        bot
    };
    let bot = SEEDS
        .map(under_the_roof)
        .find(|bot| bot.mine().outcome() == Outcome::Crushed)
        .expect("some seed brings the roof down");
    Take::by(&bot)
}

fn part(running: &Running<Play>) -> (View, Outcome, &'static str, bool) {
    let play = running.game();
    let mine = play.game().mine();
    let tick = play.game().ticks();
    let place = match mine.dream() {
        Some(dream) if dream.shows_the_last_picture(tick).is_some() => "the last picture",
        Some(dream) if dream.is_arriving() => "the dream begins",
        Some(dream) if dream.is_dark() => "the dream is dark",
        Some(dream) if dream.gate_is_open() => "the gate is open",
        Some(_) => "the dream",
        None if mine.falls_asleep(tick) > 0.0 => "falling asleep",
        None if mine.on_surface() => "the surface",
        None if mine.cage_is_here() => "the lift is here",
        None if mine.cage_is_coming() => "the lift comes",
        None => "the mine",
    };
    (play.view(), mine.story(), place, mine.lamps_powered())
}

fn told(name: &str, since: Instant, shown: &Shown) {
    println!(
        "{name}: {} of {} pictures drawn, {} parts, flat for {} ticks at most, {:.1} s",
        shown.drawn,
        shown.asked,
        shown.parts.len(),
        shown.longest_flat,
        since.elapsed().as_secs_f64()
    );
}

fn passed_through(shown: &Shown, words: &str) {
    assert!(
        shown.parts.iter().any(|part| part.contains(words)),
        "{words} was never drawn: {:?}",
        shown.parts
    );
}

fn watched(screen: &mut Screen, name: &str, take: &Take) -> Shown {
    let since = Instant::now();
    let mut running = take.opened();
    let ends = take.summary.ticks;
    let shown = screen
        .play(&mut running, ends + LOOKED_AT, |running, frame| {
            if frame == ends {
                assert!(running.game_mut().stage_mut().play_on());
                tap(running, KeyCode::KeyR);
            }
            part(running)
        })
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    told(name, since, &shown);
    let outcome = format!("End({:?})", take.outcome);
    passed_through(&shown, &outcome);
    assert_eq!(running.game().view(), View::Playing, "{name}");
    assert!(running.game().game().ticks_since_end() == 0, "{name}");
    shown
}

#[derive(Clone, Copy, Debug)]
enum Do {
    Open(Item),
    Turn(Field, KeyCode),
    NextTab,
    Back,
    Wait,
}

impl Do {
    fn act(self, running: &mut Running<Play>) {
        match self {
            Do::Open(item) => {
                select(running, item);
                tap(running, KeyCode::Enter);
            }
            Do::Turn(field, code) => {
                select(running, Item::Set(field));
                tap(running, code);
            }
            Do::NextTab => {
                tap(running, KeyCode::KeyE);
            }
            Do::Back => {
                tap(running, KeyCode::Escape);
            }
            Do::Wait => {}
        }
    }
}

fn select(running: &mut Running<Play>, item: Item) {
    let items = running.game().view().items();
    for _ in items {
        if running.game().selected() == Some(item) {
            return;
        }
        tap(running, KeyCode::ArrowDown);
    }
    panic!("{item:?} is not in {:?}", running.game().view());
}

fn every_value(field: Field) -> Vec<Do> {
    let (up, down) = match field {
        Field::Language => (0, 0),
        Field::Brightness => (5, 10),
        Field::Sensitivity | Field::Volume | Field::FrameLimit => (1, 2),
        _ => (3, 3),
    };
    let turns = |code, count| vec![Do::Turn(field, code); count];
    let mut turned = turns(KeyCode::ArrowRight, up);
    turned.extend(turns(KeyCode::ArrowLeft, down));
    turned.extend(turns(KeyCode::ArrowRight, down - up));
    turned
}

fn every_setting() -> Vec<Do> {
    let mut tour = vec![Do::Open(Item::Settings)];
    for tab in Tab::ALL {
        for item in tab.items() {
            if let Item::Set(field) = item {
                tour.extend(every_value(*field));
            }
        }
        tour.push(Do::NextTab);
    }
    tour.push(Do::Back);
    tour
}

fn every_page() -> Vec<Do> {
    let mut tour = Vec::new();
    let look_at = |item| [Do::Open(item), Do::Back];
    tour.extend(look_at(Item::Controls));
    tour.extend(look_at(Item::Credits));
    tour.extend(every_setting());
    tour.push(Do::Open(Item::Start));
    tour.extend([Do::Wait; 40]);
    tour.push(Do::Back);
    tour.extend(look_at(Item::Controls));
    tour.extend([
        Do::Open(Item::Settings),
        Do::NextTab,
        Do::NextTab,
        Do::NextTab,
        Do::NextTab,
        Do::Turn(Field::Stats, KeyCode::ArrowRight),
        Do::Back,
        Do::Back,
    ]);
    tour.extend([Do::Wait; 5]);
    tour.push(Do::Back);
    tour.extend(look_at(Item::Restart));
    tour.extend(look_at(Item::Quit));
    tour.extend([Do::Open(Item::MainMenu), Do::Open(Item::Yes)]);
    tour
}

fn in_both_languages() -> Vec<Do> {
    let mut tour = every_page();
    tour.extend([
        Do::Open(Item::Settings),
        Do::NextTab,
        Do::Turn(Field::Language, KeyCode::ArrowRight),
        Do::Back,
    ]);
    tour.extend(every_page());
    tour
}

fn toured(screen: &mut Screen, showing: Showing, tour: &[Do]) {
    let size = showing.size;
    let since = Instant::now();
    let mut running = Running::<Play>::start(1, &Options::default()).unwrap();
    running.focus(true);
    assert_eq!(running.game().view(), View::Title);
    screen.show(showing).unwrap();
    let mut spoken = Vec::new();
    let shown = screen
        .play(&mut running, tour.len() as u64, |running, frame| {
            tour[frame as usize].act(running);
            let language = running.game().settings().language;
            if !spoken.contains(&language) {
                spoken.push(language);
            }
            (part(running), language)
        })
        .unwrap_or_else(|error| panic!("the menus at {size:?}: {error}"));
    told(&format!("the menus at {size:?}"), since, &shown);
    assert_eq!(spoken, [Language::English, Language::Spanish]);
    for words in [
        "Title", "Pause", "Controls", "Credits", "Restart", "Leave", "Quit",
    ] {
        passed_through(&shown, words);
    }
    for tab in Tab::ALL {
        passed_through(&shown, &format!("Settings({tab:?})"));
    }
    assert_eq!(running.game().view(), View::Title);
}

#[test]
fn every_page_and_setting_is_drawn_in_both_languages_and_in_a_tiny_window() {
    let mut screen = Screen::open(SHOWING).unwrap();
    let tour = in_both_languages();
    let every_value = Showing {
        every: 1,
        ..SHOWING
    };
    toured(&mut screen, every_value, &tour);
    let every_page = Showing {
        size: SMALLEST,
        around: 1,
        ..SHOWING
    };
    toured(&mut screen, every_page, &tour);
}

#[test]
fn a_bot_plays_the_whole_mine_while_it_is_drawn() {
    let since = Instant::now();
    let take = whole_game();
    println!(
        "seed {} is won in {} ticks, found in {:.1} s",
        take.seed,
        take.summary.ticks,
        since.elapsed().as_secs_f64()
    );
    let mut screen = Screen::open(SHOWING).unwrap();
    let shown = watched(&mut screen, "the whole game", &take);
    for words in [
        "the surface",
        "the mine",
        "the lift comes",
        "the lift is here",
        "falling asleep",
        "the dream begins",
        "the last picture",
    ] {
        passed_through(&shown, words);
    }
}

#[test]
fn every_other_ending_and_death_is_drawn_and_the_game_starts_again_after_it() {
    let since = Instant::now();
    let mut takes = vec![
        ("left in the lamp room", left_in_the_lamp_room()),
        ("caught in the mine", caught()),
        ("crushed in the mine", crushed()),
    ];
    println!("the mine found in {:.1} s", since.elapsed().as_secs_f64());
    takes.extend(nights());
    println!("found in {:.1} s", since.elapsed().as_secs_f64());
    let mut screen = Screen::open(SHOWING).unwrap();
    for (name, take) in &takes {
        watched(&mut screen, name, take);
    }
}
