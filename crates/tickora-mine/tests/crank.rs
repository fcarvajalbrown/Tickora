use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::movement::{self, STATION_TUNING, WALK_CM_PER_TICK, distance};
use tickora_mine::power::START_FUEL;
use tickora_mine::{Command, Grid, Mine, Player};

const LAYOUT: &str = include_str!("../../../specs/mine/layout.txt");
const LANDING: (usize, usize) = (3, 23);
const LONGEST_WAY_TICKS: u64 = 120;
const HOLD: Command = Command::Hold(true);
const LET_GO: Command = Command::Hold(false);

fn go(forward: i8, right: i8) -> Command {
    Command::Move { forward, right }
}

struct Game {
    runner: Runner<Mine>,
    log: InputLog<Command>,
}

impl Game {
    fn standing_at(ahead_ticks: u64, aside: i8, aside_ticks: u64, yaw: i32, pitch: i32) -> Game {
        let mut rows: Vec<Vec<u8>> = LAYOUT.lines().map(|line| line.bytes().collect()).collect();
        for cell in rows.iter_mut().flatten() {
            if *cell == b'S' {
                *cell = b'.';
            }
        }
        rows[LANDING.0][LANDING.1] = b'S';
        let layout: String = rows
            .into_iter()
            .map(|row| String::from_utf8(row).unwrap() + "\n")
            .collect();
        let mine = Mine::with_grid(Grid::parse(&layout).unwrap(), Rng::from_seed(3));
        let mut game = Game {
            runner: Runner::new(mine, 3),
            log: InputLog::new(),
        };
        game.press(&[go(1, 0)]);
        game.wait(ahead_ticks - 1);
        game.press(&[go(0, aside)]);
        game.wait(aside_ticks);
        game.press(&[go(0, 0), Command::Look { yaw, pitch }]);
        game.wait(u64::from(START_FUEL) - game.runner.tick());
        assert!(
            game.mine().at_the_crank(),
            "{ahead_ticks} {aside} {aside_ticks}"
        );
        game
    }

    fn mine(&self) -> &Mine {
        self.runner.sim()
    }

    fn press(&mut self, commands: &[Command]) {
        for command in commands {
            self.log.push(self.runner.tick(), *command);
        }
        self.wait(1);
    }

    fn wait(&mut self, ticks: u64) {
        self.runner.run(&self.log, ticks);
    }

    fn at(&self) -> Location {
        self.mine().location(self.mine().player())
    }

    fn player(&self) -> Player {
        *self.mine().get(self.mine().player())
    }
}

fn everywhere() -> impl Iterator<Item = Game> {
    let places = [
        (64, 0, 1),
        (66, 1, 28),
        (66, -1, 28),
        (75, 0, 1),
        (90, 1, 28),
        (110, -1, 28),
        (110, 1, 10),
    ];
    places.into_iter().flat_map(|(ahead, aside, ticks)| {
        [(0, 0), (9_000, 4_000), (18_000, 8_000), (-7_000, -8_000)]
            .map(|(yaw, pitch)| Game::standing_at(ahead, aside, ticks, yaw, pitch))
    })
}

#[test]
fn from_anywhere_in_reach_the_player_walks_to_the_winch_and_turns_to_it_smoothly() {
    for mut game in everywhere() {
        let station = game.mine().crank_station().unwrap();
        game.press(&[HOLD]);
        let mut before = (game.at(), game.player());
        let mut ticks = 1;
        while !game.mine().crank().turning {
            assert!(ticks < LONGEST_WAY_TICKS, "from {:?}", before.0);
            game.wait(1);
            ticks += 1;
            let now = (game.at(), game.player());
            assert!(movement::free(game.mine().grid(), now.0.x, now.0.y));
            assert!(distance(before.0, now.0) <= Fx::from_int(WALK_CM_PER_TICK));
            let turned = (now.1.yaw - before.1.yaw + 18_000).rem_euclid(36_000) - 18_000;
            assert!(turned.abs() <= STATION_TUNING.turn_per_tick);
            before = now;
        }
        let (at, player) = before;
        assert_eq!((at.x, at.y), (station.at.x, station.at.y));
        assert_eq!((player.yaw, player.pitch), (station.yaw, station.pitch));
    }
}

#[test]
fn letting_go_or_moving_frees_the_player_in_the_same_tick() {
    for held in [1, 10, 20, 60, 200] {
        for moves_with_the_key_down in [false, true] {
            let mut game = Game::standing_at(100, 1, 28, 9_000, 0);
            game.press(&[HOLD]);
            game.wait(held);
            let (from, yaw) = (game.at(), game.player().yaw);
            let look = Command::Look {
                yaw: 18_000 - yaw,
                pitch: 0,
            };
            if moves_with_the_key_down {
                game.press(&[look, go(1, 0)]);
            } else {
                game.press(&[look, go(1, 0), LET_GO]);
            }
            assert_eq!(game.player().yaw, 18_000);
            assert_eq!(distance(from, game.at()), Fx::from_int(WALK_CM_PER_TICK));
            assert!(!game.mine().crank().turning && !game.mine().brace().is_engaged());
            game.wait(29);
            assert_eq!(
                distance(from, game.at()),
                Fx::from_int(30 * WALK_CM_PER_TICK)
            );
            assert_eq!(game.mine().brace().grasp, 0);
        }
    }
}

#[test]
fn the_player_may_glance_aside_while_cranking_but_not_turn_round() {
    let mut game = Game::standing_at(75, 0, 1, 0, 0);
    game.press(&[HOLD]);
    game.wait(LONGEST_WAY_TICKS);
    let station = game.mine().crank_station().unwrap();
    for (yaw, pitch, seen) in [
        (1_000, 0, (1_000, 0)),
        (
            12_000,
            9_000,
            (STATION_TUNING.glance, STATION_TUNING.glance),
        ),
        (-17_000, 0, (-STATION_TUNING.glance, STATION_TUNING.glance)),
    ] {
        game.press(&[Command::Look { yaw, pitch }]);
        let player = game.player();
        let aside = (player.yaw - station.yaw + 18_000).rem_euclid(36_000) - 18_000;
        assert_eq!((aside, player.pitch - station.pitch), seen);
        assert!(game.mine().crank().turning);
    }
}

#[test]
fn the_same_keys_take_the_same_way_to_the_winch() {
    let run = || {
        let mut game = Game::standing_at(100, 1, 28, 9_000, 4_000);
        let mut hashes = Vec::new();
        game.press(&[HOLD]);
        for tick in 0..240 {
            if tick % 50 == 20 {
                let key = if tick % 100 == 20 { LET_GO } else { HOLD };
                game.press(&[key]);
            }
            game.wait(1);
            hashes.push(game.runner.state_hash());
        }
        hashes
    };
    assert_eq!(run(), run());
}
