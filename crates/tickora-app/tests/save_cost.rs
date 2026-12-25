use std::path::Path;
use std::time::{Duration, Instant};

use tickora_app::stage::SAVE_EVERY;
use tickora_app::{Saves, Stage};
use tickora_core::hash::StateHasher;
use tickora_core::input::{InputCodec, InputEvent};
use tickora_core::rng::Rng;
use tickora_core::save::{Parts, SaveError, file::write_beside};
use tickora_core::sim::Sim;

const TICKS_IN_AN_HOUR: u32 = 60 * 60 * 60;
const TICKS_BETWEEN_SAVES: u32 = 600;

struct Turn(i32, i32);

impl InputCodec for Turn {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(2);
        out.extend_from_slice(&self.0.to_le_bytes());
        out.extend_from_slice(&self.1.to_le_bytes());
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let number = |from: usize| {
            Some(i32::from_le_bytes(
                bytes.get(from..from + 4)?.try_into().ok()?,
            ))
        };
        Some(Turn(number(1)?, number(5)?))
    }
}

struct Looking(i64);

impl Sim for Looking {
    type Input = Turn;

    fn step(&mut self, _: u64, inputs: &[InputEvent<Turn>], _: &mut Rng) {
        self.0 += inputs
            .iter()
            .map(|event| i64::from(event.input.0))
            .sum::<i64>();
    }

    fn hash_state(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.0 as u64);
    }

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
        parts.put("looking", &self.0)
    }

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
        self.0 = parts.take("looking")?;
        Ok(())
    }
}

fn timed(work: impl FnOnce()) -> f64 {
    let began = Instant::now();
    work();
    began.elapsed().as_secs_f64() * 1000.0
}

fn show(what: &str, mut times: Vec<f64>) {
    times.sort_by(f64::total_cmp);
    let (middle, worst) = (times[times.len() / 2], times[times.len() - 1]);
    println!("{what}: median {middle:.2} ms, worst {worst:.2} ms");
}

fn play(stage: &mut Stage<Looking>, ticks: u32) {
    for tick in 0..ticks {
        stage.step([Turn(tick as i32 % 90, 4)]);
    }
}

#[test]
#[ignore = "a measurement, to be read by a person"]
fn what_saving_costs_the_thread_of_the_game_after_two_hours() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("save_cost");
    let _ = std::fs::remove_dir_all(&folder);
    let mut stage = Stage::new(Looking(0), 1);
    stage.record_to(folder.join("1.tkil"));
    play(&mut stage, 2 * TICKS_IN_AN_HOUR);
    let mut now = Instant::now() + SAVE_EVERY;
    stage.save_if_due(now);
    let mut saves = Saves::new(&folder, "looking");
    let (mut recording, mut saving, mut waiting) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..20 {
        play(&mut stage, TICKS_BETWEEN_SAVES);
        now += 2 * SAVE_EVERY;
        recording.push(timed(|| stage.save_if_due(now)));
        saving.push(timed(|| {
            saves.write_behind("hand", stage.to_save("looking").unwrap());
        }));
        std::thread::sleep(Duration::from_millis(50));
        let whole = stage.log().to_bytes();
        waiting.push(timed(|| write_beside(&folder.join("old"), &whole).unwrap()));
    }
    println!("{} bytes", stage.log().to_bytes().len());
    show("the recording, handed over", recording);
    show("the player's save, handed over", saving);
    show("the same bytes, waiting for the disk", waiting);
    drop((stage, saves));
    std::fs::remove_dir_all(&folder).unwrap();
}
