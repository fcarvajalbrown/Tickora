use tickora_audio::component::PlaySound;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_mine::creature::{mare, passing};
use tickora_mine::hide::{self, CALM_TICKS};
use tickora_mine::movement::distance;
use tickora_mine::passing::{CROSSES_TILES, HOOVES_AFTER_TICKS, HOOVES_LAST_TICKS, Stage};
use tickora_mine::{Command, Grid, Mine, Mode, Monster, Outcome, Player, Tile, look, sounds};

const CROSSROADS: &str = "############\n#....####.L#\n#.##.####.##\n#S...G.....#\n#.##.####.##\n#....####..#\n##########.#\n##########M#\n############\n";
const EAST: Command = Command::Look {
    yaw: 9_000,
    pitch: 0,
};
const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};

struct Game {
    runner: Runner<Mine>,
    log: InputLog<Command>,
}

impl Game {
    fn of(mine: Mine) -> Game {
        Game {
            runner: Runner::new(mine, 9),
            log: InputLog::new(),
        }
    }

    fn mine(&self) -> &Mine {
        self.runner.sim()
    }

    fn press(&mut self, commands: &[Command]) {
        for command in commands {
            self.log.push(self.runner.tick(), *command);
        }
        self.runner.step(&self.log);
    }

    fn hooves(&self) -> usize {
        let step = sounds::sound_bank().id(sounds::MARE_STEP);
        self.mine()
            .world()
            .query::<PlaySound>()
            .into_iter()
            .filter(|(_, play)| Some(play.sound) == step)
            .count()
    }
}

fn whole_mine_at(row: i32, column: i32) -> Mine {
    let text = include_str!("../../../specs/mine/layout.txt");
    let mut rows: Vec<Vec<u8>> = text
        .lines()
        .map(|line| line.replace(['S', 'M'], ".").into_bytes())
        .collect();
    rows[row as usize][column as usize] = b'S';
    rows[1][23] = b'L';
    rows[16][19] = b'M';
    let text: Vec<String> = rows
        .into_iter()
        .take(21)
        .map(|row| String::from_utf8(row).unwrap())
        .collect();
    let grid = Grid::parse(&(text.join("\n") + "\n#########################\n")).unwrap();
    Mine::with_grid(grid, Rng::from_seed(9))
}

#[test]
fn she_crosses_far_ahead_of_him_once_never_stops_and_leaves_nothing_behind() {
    let mut game = Game::of(whole_mine_at(8, 2).with_the_mare_due());
    game.press(&[EAST]);
    assert_eq!(game.mine().passing().stage, Stage::Due);
    game.press(&[Command::Lamp]);
    assert_eq!(game.mine().passing().stage, Stage::Crossing);
    let (mut ticks, mut shown, mut hooves) = (0, 0, 0);
    let mut was = game.mine().passing_location();
    while game.mine().passing().stage == Stage::Crossing {
        let mine = game.mine();
        let (his, hers) = (mine.location(mine.player()), mine.passing_location());
        assert!(distance(his, hers) >= Fx::from_int(CROSSES_TILES.0 * 300 - 10));
        assert!(passing::body_of(mine, 0).is_some());
        shown += u32::from(mine.grid().line_clear(&his, &hers));
        hooves += game.hooves();
        game.press(&[]);
        let now = game.mine().passing_location();
        assert!(distance(was, now) > Fx::from_int(3) || now == game.mine().passing().to);
        was = now;
        ticks += 1;
        assert!(ticks < 300);
    }
    assert!(
        (30..120).contains(&shown),
        "{shown} of {ticks} ticks in sight"
    );
    assert!(hooves >= 8, "{hooves}");
    assert!(passing::body_of(game.mine(), 0).is_none());
    for _ in 0..1_000 {
        game.press(&[]);
        assert_eq!(game.mine().passing().stage, Stage::Gone);
        assert_eq!(game.hooves(), 0);
    }
}

#[test]
fn she_does_not_cross_while_he_looks_away_or_has_no_light() {
    let mut game = Game::of(whole_mine_at(8, 2).with_the_mare_due());
    game.press(&[Command::Lamp]);
    for yaw in [0, 6_000, 6_000, 15_000] {
        game.press(&[Command::Look { yaw, pitch: 0 }]);
        assert_eq!(game.mine().passing().stage, Stage::Due);
    }
    let crossing = Grid::parse(CROSSROADS).unwrap();
    let mut dark = Game::of(Mine::with_grid(crossing, Rng::from_seed(9)).with_the_mare_due());
    for _ in 0..10 {
        dark.press(&[EAST]);
        assert_eq!(dark.mine().passing().stage, Stage::Due);
    }
}

#[test]
fn the_fright_comes_first_then_hooves_in_the_dark_and_no_hunt_for_half_a_minute() {
    let mine = whole_mine_at(8, 2).with_the_hide_at(Tile::new(8, 5));
    let mut game = Game::of(mine);
    game.press(&[Command::Lamp, EAST, AHEAD]);
    while game.mine().hide().stage != hide::Stage::Dropping {
        assert_eq!(game.mine().passing().stage, Stage::Waiting);
        game.press(&[]);
    }
    let mut first_hoof = None;
    for since in 0..CALM_TICKS {
        let monster: &Monster = game.mine().get(game.mine().monster());
        assert!(
            !matches!(monster.mode, Mode::Hunt | Mode::Investigate),
            "{since}"
        );
        if first_hoof.is_none() && game.hooves() > 0 {
            first_hoof = Some(since);
        }
        let still = Command::Move {
            forward: 0,
            right: 0,
        };
        let noisy = [Command::Lamp, still];
        game.press(if since % 100 == 0 { &noisy } else { &[] });
        assert_eq!(game.mine().outcome(), Outcome::Playing);
    }
    let first_hoof = first_hoof.expect("he hears her");
    let earliest = hide::DROP_TICKS + HOOVES_AFTER_TICKS;
    assert!(
        (earliest..earliest + 90).contains(&first_hoof),
        "{first_hoof}"
    );
    assert_eq!(game.mine().hide().calm, 0);
}

#[test]
fn the_hooves_walk_away_out_of_his_sight() {
    let mut game = Game::of(whole_mine_at(8, 2).with_the_hide_at(Tile::new(8, 2)));
    while game.mine().passing().stage != Stage::Heard {
        game.press(&[]);
        assert!(game.runner.tick() < 600);
        assert_eq!(game.mine().outcome(), Outcome::Playing);
    }
    let here = |game: &Game| {
        let mine = game.mine();
        (mine.location(mine.player()), mine.passing_location())
    };
    let (his, hers) = here(&game);
    assert!(!game.mine().grid().line_clear(&his, &hers));
    for _ in 0..HOOVES_LAST_TICKS - 1 {
        game.press(&[]);
        assert!(passing::body_of(game.mine(), 0).is_none());
    }
    let (_, last) = here(&game);
    assert!(distance(hers, last) > Fx::from_int(800));
}

#[test]
fn a_run_up_to_the_crossing_finds_nobody_there() {
    let mut game = Game::of(whole_mine_at(8, 2).with_the_mare_due());
    game.press(&[EAST, Command::Lamp, Command::Run(true), AHEAD]);
    let mut nearest = Fx::MAX;
    for _ in 0..400 {
        game.press(&[]);
        let mine = game.mine();
        let (his, hers): (Location, Location) =
            (mine.location(mine.player()), mine.passing_location());
        if passing::body_of(mine, 0).is_some() && mine.grid().line_clear(&his, &hers) {
            nearest = nearest.min(distance(his, hers));
        }
    }
    let player: &Player = game.mine().get(game.mine().player());
    assert_eq!(player.outcome, Outcome::Playing);
    assert!(nearest > Fx::from_int(500), "{nearest:?}");
}

#[test]
fn a_game_saved_at_any_moment_of_the_fright_goes_on_the_same() {
    let mut game = Game::of(whole_mine_at(8, 2).with_the_hide_at(Tile::new(8, 2)));
    game.press(&[EAST, Command::Lamp]);
    let (mut stages, mut loaded) = (Vec::new(), Vec::new());
    for tick in 0..1_200 {
        let relit = !game.mine().lamp_shining() && tick % 50 == 0;
        game.press(if relit { &[Command::Lamp] } else { &[] });
        let now = (game.mine().hide().stage, game.mine().passing().stage);
        if stages.last() == Some(&now) {
            continue;
        }
        stages.push(now);
        let origin = Origin {
            game: "mine",
            start: None,
            seed: 9,
        };
        let bytes = game.runner.save(origin, &game.log).unwrap().to_bytes();
        let save = Save::from_bytes(&bytes.unwrap()).unwrap();
        let (mut again, log) = Runner::load(whole_mine_at(8, 2), &save).unwrap();
        assert_eq!(again.state_hash(), game.runner.state_hash());
        for _ in 0..200 {
            again.step(&log);
        }
        loaded.push((again.tick(), again.state_hash()));
    }
    for (tick, hash) in loaded {
        let mut known = InputLog::new();
        for event in game.log.events().iter().filter(|e| e.tick < tick - 200) {
            known.push(event.tick, event.input);
        }
        let mut whole = Runner::new(whole_mine_at(8, 2).with_the_hide_at(Tile::new(8, 2)), 9);
        while whole.tick() < tick {
            whole.step(&known);
        }
        assert_eq!(whole.state_hash(), hash);
    }
    let last = stages.last().unwrap().1;
    assert!(stages.len() >= 7 && last == Stage::Gone, "{stages:?}");
}

#[test]
fn a_scene_left_to_be_reposed_shows_her_passing_as_the_posed_one_does() {
    let mut game = Game::of(whole_mine_at(8, 2).with_the_mare_due());
    game.press(&[EAST]);
    game.press(&[Command::Lamp]);
    for tick in 0..20 {
        game.press(&[]);
        let mine = game.mine();
        let body = passing::body_of(mine, tick);
        assert!(body.is_some());
        let eye = look::eye(mine);
        let posed = look::scene3_supplied(mine, tick, eye, look::Supply::of(true));
        let mut left = look::scene3_to_repose(mine, tick, eye, look::Supply::of(true));
        assert_ne!(posed, left);
        mare::repose(&mut left, None);
        passing::join(&mut left, body);
        let mut reposed = posed;
        mare::repose(&mut reposed, None);
        passing::join(&mut reposed, body);
        assert!(left == reposed, "tick {tick}");
    }
}
