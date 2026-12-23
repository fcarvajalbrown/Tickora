use tickora_core::input::InputLog;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::{Command, Mine, Outcome};

const TICKS: u64 = 12_000;

fn main() {
    let seeds: u64 = std::env::args()
        .nth(1)
        .and_then(|seeds| seeds.parse().ok())
        .unwrap_or(40);
    for seed in 0..seeds {
        let mut choice = Rng::from_seed(seed ^ 0x5eed);
        let mut runner = Runner::new(Mine::new(seed), seed);
        let mut log = InputLog::new();
        for tick in 0..TICKS {
            if runner.sim().outcome() != Outcome::Playing {
                break;
            }
            if tick.is_multiple_of(45) {
                log.push(tick, command(&mut choice));
                log.push(tick, command(&mut choice));
            }
            runner.step(&log);
        }
        let hash = runner.replay_hash();
        println!(
            "seed {seed} ticks {} replay {:016x} state {:016x} {}",
            hash.ticks,
            hash.hash,
            runner.state_hash(),
            runner.sim().outcome().name()
        );
    }
}

fn command(choice: &mut Rng) -> Command {
    match choice.below(10) {
        0..=2 => Command::Move {
            forward: choice.below(3) as i8 - 1,
            right: choice.below(3) as i8 - 1,
        },
        3 => Command::Run(choice.chance(1, 3)),
        4 | 5 => Command::Look {
            yaw: choice.below(4) as i32 * 9_000,
            pitch: 0,
        },
        6 => Command::Lamp,
        7 | 8 => Command::Use,
        _ => Command::Wind(choice.chance(1, 4)),
    }
}
