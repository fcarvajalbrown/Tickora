use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mine::{Command, Eye, Mine, Outcome, Start, Tile, look};

const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};
const SHAFT: &str = "######\n#FSL##\n##G###\n#M####\n######\n";

fn walk(commands: &[(u64, Command)], ticks: u64) -> Runner<Mine> {
    let mut log = InputLog::new();
    for (tick, command) in commands {
        log.push(*tick, *command);
    }
    let mut runner = Runner::new(Mine::starting(7, Start::Underground), 7);
    runner.run(&log, ticks);
    runner
}

#[test]
fn walking_covers_a_tile_in_75_ticks_and_running_in_40() {
    let start = walk(&[], 1);
    let from = start.sim().location(start.sim().player());
    for (commands, ticks) in [
        (vec![(0, AHEAD)], 75),
        (vec![(0, Command::Run(true)), (0, AHEAD)], 40),
    ] {
        let run = walk(&commands, ticks);
        let to = run.sim().location(run.sim().player());
        assert_eq!(to.x - from.x, Fx::from_int(300));
        assert_eq!(to.y, from.y);
    }
}

#[test]
fn rock_stops_the_player_and_lets_them_slide_along_it() {
    let into_rock = walk(
        &[
            (
                0,
                Command::Look {
                    yaw: -9_000,
                    pitch: 0,
                },
            ),
            (0, AHEAD),
        ],
        100,
    );
    let mine = into_rock.sim();
    let at = mine.location(mine.player());
    assert_eq!(at.y, Fx::from_int(3 * 300 + 35));
    let slanted = walk(
        &[
            (
                0,
                Command::Look {
                    yaw: -4_500,
                    pitch: 0,
                },
            ),
            (0, AHEAD),
        ],
        100,
    );
    let mine = slanted.sim();
    let slid = mine.location(mine.player());
    assert_eq!(slid.y, Fx::from_int(3 * 300 + 35));
    assert!(slid.x > at.x + Fx::from_int(200));
}

#[test]
fn reaching_the_lift_wins_and_restart_begins_again() {
    let grid = tickora_mine::Grid::parse(SHAFT).unwrap();
    assert_eq!(grid.find(b'L'), [Tile::new(1, 3)]);
    let back = Command::Move {
        forward: -1,
        right: 0,
    };
    let stop = Command::Move {
        forward: 0,
        right: 0,
    };
    let west = Command::Look {
        yaw: -9_000,
        pitch: 0,
    };
    let mut log = InputLog::new();
    for (tick, command) in [
        (0, west),
        (0, AHEAD),
        (40, stop),
        (40, Command::Use),
        (41, back),
        (81, stop),
        (81, Command::Use),
        (82, back),
        (157, stop),
        (157, Command::Use),
        (1_800, Command::Restart),
    ] {
        log.push(tick, command);
    }
    let mine = Mine::with_grid(grid, tickora_core::rng::Rng::from_seed(1));
    let mut runner = Runner::new(mine, 1);
    runner.run(&log, 1_600);
    assert_eq!(runner.sim().outcome(), Outcome::Playing);
    runner.run(&log, 200);
    assert_eq!(runner.sim().outcome(), Outcome::Escaped);
    runner.run(&log, 1);
    assert_eq!(runner.sim().outcome(), Outcome::Playing);
    let again = runner.sim().location(runner.sim().player());
    assert_eq!(again.y, Fx::from_int(2 * 300 + 150));
}

#[test]
fn drawing_the_mine_does_not_change_it() {
    let runner = walk(&[(0, AHEAD)], 30);
    let before = runner.state_hash();
    let eye: Eye = look::eye(runner.sim());
    let scene = look::scene3(runner.sim(), 30, eye);
    assert!(!scene.instances.is_empty());
    assert_eq!(runner.state_hash(), before);
}
