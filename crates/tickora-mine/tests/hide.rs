use tickora_audio::component::PlaySound;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::{HeardNoise, Location, Noise};
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::hide::{
    BURST_TICKS, COMES_AT_MOST, Cue, DROP_TICKS, Felt, HUNTER_AT_LEAST_TILES, SHIES_AFTER_TICKS,
    Stage, WARNS_TICKS, draw_places, perch,
};
use tickora_mine::lantern::{Lantern, Light};
use tickora_mine::{
    Command, Grid, Hide, Mine, Mode, Monster, Outcome, SCREAM_LOUDNESS, Start, Tile, power, sounds,
};

const ALONE: &str = "######################\n#S..................L#\n###################.##\n#M..................G#\n######################\n";
const PLACE: Tile = Tile { row: 1, column: 6 };
const EAST: Command = Command::Look {
    yaw: 9_000,
    pitch: 0,
};
const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};
const STOP: Command = Command::Move {
    forward: 0,
    right: 0,
};

struct Game {
    runner: Runner<Mine>,
    log: InputLog<Command>,
}

impl Game {
    fn under_it() -> Game {
        let mine = Mine::with_grid(Grid::parse(ALONE).unwrap(), Rng::from_seed(9));
        Game::of(mine.with_the_hide_at(PLACE), 9)
    }

    fn of(mine: Mine, seed: u64) -> Game {
        Game {
            runner: Runner::new(mine, seed),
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

    fn until(&mut self, stage: Stage) -> Vec<Stage> {
        let mut passed = vec![self.mine().hide().stage];
        for _ in 0..3_000 {
            if self.mine().hide().stage == stage {
                return passed;
            }
            self.runner.step(&self.log);
            let now = self.mine().hide().stage;
            if passed.last() != Some(&now) {
                passed.push(now);
            }
        }
        panic!("it never got to {stage:?}: {passed:?}");
    }

    fn screams(&self) -> bool {
        let scream = sounds::sound_bank().id(sounds::HIDE_SCREAM);
        self.mine()
            .world()
            .query::<PlaySound>()
            .into_iter()
            .any(|(_, play)| Some(play.sound) == scream)
    }
}

fn whole_mine() -> Grid {
    Grid::mine().hunting_ground()
}

fn felt(player: Location, hunter: Location) -> Felt {
    Felt {
        player,
        yaw: 0,
        lantern: None,
        below: true,
        hunter,
        hunting: false,
    }
}

fn far_apart(grid: &Grid) -> (Tile, Tile) {
    draw_places(
        &Grid::mine(),
        &power::lit_tiles(grid),
        &mut Rng::from_seed(4),
    )
    .into_iter()
    .find_map(|place| {
        let steps = grid.walking_distances(place);
        grid.tiles()
            .find(|tile| {
                grid.distance_in(&steps, *tile)
                    .is_some_and(|tiles| tiles > HUNTER_AT_LEAST_TILES + 2)
            })
            .map(|hunter| (place, hunter))
    })
    .expect("the mine is wide enough")
}

#[test]
fn a_player_who_walks_under_it_is_startled_left_dark_and_alive() {
    let mut game = Game::under_it();
    game.press(&[Command::Lamp, EAST, AHEAD]);
    assert!(game.mine().lamp_shining());
    assert_eq!(game.until(Stage::Dropping).len(), 2);
    game.until(Stage::Bursting);
    assert!(game.screams() && game.mine().lamp_shining());
    let noise = game
        .mine()
        .world()
        .query::<Noise>()
        .into_iter()
        .map(|(_, noise)| *noise)
        .max_by_key(|noise| noise.loudness)
        .unwrap();
    assert_eq!(noise.loudness, SCREAM_LOUDNESS);
    let heard: &HeardNoise = game.mine().world().get(game.mine().monster()).unwrap();
    assert_eq!(heard.loudness, SCREAM_LOUDNESS);
    let monster: &Monster = game.mine().get(game.mine().monster());
    assert_eq!(monster.mode, Mode::Patrol);
    game.until(Stage::Flying);
    assert!(!game.mine().lamp_shining());
    game.press(&[Command::Lamp, STOP]);
    assert!(game.mine().lamp_shining());
    game.press(&[Command::Lamp]);
    game.until(Stage::Away);
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    assert_eq!(game.mine().hide().comings, 1);
}

#[test]
fn it_opens_in_front_of_the_face_wherever_the_player_looks() {
    for yaw in [0, 9_000, 20_000, 31_000] {
        let mut game = Game::under_it();
        game.press(&[EAST, AHEAD]);
        game.until(Stage::Dropping);
        let turn = yaw - 9_000;
        game.press(&[
            Command::Look {
                yaw: turn,
                pitch: 0,
            },
            STOP,
        ]);
        game.until(Stage::Bursting);
        for _ in 0..12 {
            game.press(&[]);
        }
        let (eye, at) = (
            game.mine().location(game.mine().player()),
            game.mine().hide_location(),
        );
        let to = [(at.x - eye.x).to_f64(), (at.y - eye.y).to_f64()];
        let (sin, cos) = (f64::from(yaw) / 100.0).to_radians().sin_cos();
        let ahead = to[0] * cos + to[1] * sin;
        assert!((30.0..90.0).contains(&ahead), "{yaw} {to:?}");
        assert!((at.z.to_f64() - 164.0).abs() < 1.0);
    }
}

#[test]
fn a_lantern_held_on_it_sends_it_off_without_a_scream_and_a_passing_beam_does_not() {
    let mut game = Game::under_it();
    game.press(&[Command::Lamp, EAST, AHEAD]);
    while game.mine().location(game.mine().player()).y < Fx::from_int(1_500) {
        game.press(&[]);
    }
    assert_eq!(game.mine().hide().stage, Stage::Hanging);
    game.press(&[STOP, Command::Look { yaw: 0, pitch: 100 }]);
    for _ in 0..=SHIES_AFTER_TICKS {
        assert!(!game.screams());
        game.press(&[]);
    }
    assert_eq!(game.mine().hide().stage, Stage::Crawling);
    assert!(!game.until(Stage::Away).contains(&Stage::Bursting));
    assert!(game.mine().lamp_shining());
    assert_eq!(game.mine().hide().comings, 1);
}

#[test]
fn it_never_comes_during_a_hunt_and_a_hunt_that_begins_turns_it_away() {
    let grid = whole_mine();
    let (place, lair) = far_apart(&grid);
    let calm = felt(grid.centre(place), grid.centre(lair));
    let hunted = Felt {
        hunting: true,
        ..calm
    };
    let close = Felt {
        hunter: grid.centre(
            place
                .neighbours()
                .into_iter()
                .find(|t| !grid.blocks_walking(*t))
                .unwrap(),
        ),
        ..calm
    };
    let mut hide = Hide::hanging_at(place);
    let mut at = perch(&grid, place);
    for _ in 0..600 {
        for wrong in [hunted, close] {
            hide.step(&grid, &mut at, wrong);
            assert_eq!(hide.stage, Stage::Hanging);
        }
    }
    assert_eq!(hide.step(&grid, &mut at, calm), Some(Cue::LetsGo));
    for waited in 0..DROP_TICKS + BURST_TICKS - 1 {
        let (mut hide, mut at) = (hide.clone(), at);
        for _ in 0..waited {
            hide.step(&grid, &mut at, calm);
        }
        let cue = hide.step(&grid, &mut at, hunted);
        assert_ne!(cue, Some(Cue::Screams), "{waited}");
        assert_eq!(hide.stage, Stage::Flying, "{waited}");
    }
    let mut waiting = Hide::with_places(draw_places(
        &Grid::mine(),
        &power::lit_tiles(&grid),
        &mut Rng::from_seed(3),
    ));
    waiting.the_can_is_taken();
    for _ in 0..5_000 {
        waiting.step(&grid, &mut at, hunted);
        assert_eq!(waiting.stage, Stage::Away);
    }
    while waiting.stage == Stage::Away {
        waiting.step(&grid, &mut at, calm);
    }
}

fn walks_about(mut lantern: impl FnMut(&Hide, Location) -> Option<Lantern>) -> (Hide, Vec<Cue>) {
    let grid = whole_mine();
    let lamplight = power::lit_tiles(&grid);
    let places = draw_places(&Grid::mine(), &lamplight, &mut Rng::from_seed(2));
    let sealed = Location::new(Fx::from_int(-90_000), Fx::ZERO, Fx::ZERO);
    let mut hide = Hide::with_places(places);
    hide.the_can_is_taken();
    let mut at = Location::default();
    let mut cues = Vec::new();
    let open: Vec<Tile> = grid.tiles().filter(|t| !grid.blocks_walking(*t)).collect();
    for tick in 0..60_000u32 {
        let player = if hide.stage == Stage::Hanging {
            grid.centre(hide.tile)
        } else {
            grid.centre(open[tick as usize / 40 % open.len()])
        };
        let now = Felt {
            lantern: lantern(&hide, player),
            ..felt(player, sealed)
        };
        cues.extend(hide.step(&grid, &mut at, now));
    }
    (hide, cues)
}

fn screams(cues: &[Cue]) -> usize {
    cues.iter().filter(|cue| **cue == Cue::Screams).count()
}

#[test]
fn it_startles_once_and_never_comes_again() {
    let (hide, cues) = walks_about(|_, _| None);
    assert_eq!(screams(&cues), 1);
    assert_eq!((hide.comings, hide.startled), (1, true));
    assert_eq!(hide.stage, Stage::Away);
}

#[test]
fn driven_off_with_the_light_it_tries_three_times_and_gives_up() {
    let (hide, cues) = walks_about(|_, player| {
        Some(Lantern {
            light: Some(Light::Glow),
            at: player,
            yaw: 0,
            pitch: 0,
        })
    });
    assert_eq!(screams(&cues), 0);
    let shies = cues.iter().filter(|cue| **cue == Cue::Shies).count();
    assert_eq!((shies as u32, hide.comings), (COMES_AT_MOST, COMES_AT_MOST));
    assert!(!hide.startled && !hide.is_awaited());
}

#[test]
fn nobody_meets_it_before_the_first_can_and_everybody_hears_it_for_two_seconds() {
    let grid = whole_mine();
    let (place, lair) = far_apart(&grid);
    let calm = felt(grid.centre(place), grid.centre(lair));
    let mut waiting = Hide::with_places(vec![place]);
    let mut at = Location::default();
    for _ in 0..5_000 {
        assert_eq!(waiting.step(&grid, &mut at, calm), None);
        assert_eq!(waiting.stage, Stage::Away);
    }
    let mut hide = Hide::hanging_at(place);
    let mut at = perch(&grid, place);
    let mut taps = 0;
    for _ in 0..WARNS_TICKS {
        assert_eq!(hide.stage, Stage::Hanging);
        taps += u32::from(hide.step(&grid, &mut at, calm) == Some(Cue::Taps));
    }
    assert!(taps >= 3, "{taps}");
    assert_eq!(hide.step(&grid, &mut at, calm), Some(Cue::LetsGo));
}

#[test]
fn its_places_are_dark_come_from_the_seed_and_change_with_it() {
    let grid = whole_mine();
    let lamplight = power::lit_tiles(&grid);
    let places = |seed| Mine::starting(seed, Start::Surface).hide().places.clone();
    let mut drawn = std::collections::BTreeSet::new();
    for seed in 0..40 {
        let own = places(seed);
        assert_eq!(own, places(seed));
        assert!(own.len() >= 20, "{seed}: {own:?}");
        assert!(
            own.iter()
                .all(|tile| !lamplight.contains(tile) && !grid.blocks_walking(*tile))
        );
        drawn.insert(own);
    }
    assert!(drawn.len() > 35);
}

#[test]
fn the_same_seed_and_keys_give_the_same_hide() {
    let hash = |seed| {
        let mut game = Game::under_it();
        game.runner = Runner::new(
            Mine::with_grid(Grid::parse(ALONE).unwrap(), Rng::from_seed(seed))
                .with_the_hide_at(PLACE),
            seed,
        );
        game.press(&[Command::Lamp, EAST, AHEAD]);
        game.until(Stage::Away);
        (game.runner.tick(), game.runner.state_hash())
    };
    assert_eq!(hash(5), hash(5));
    assert_ne!(hash(5).1, hash(6).1);
}

#[test]
fn a_restart_lets_it_come_again() {
    let mut game = Game::under_it();
    game.press(&[EAST, AHEAD]);
    game.until(Stage::Flying);
    assert_eq!(game.mine().hide().comings, 1);
    game.press(&[Command::Restart]);
    assert_eq!(
        (game.mine().hide().comings, game.mine().hide().stage),
        (0, Stage::Away)
    );
}
