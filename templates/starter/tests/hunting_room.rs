use std::f64::consts::PI;
use std::process::Command as Process;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_audio::{Levels, Mood};
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_mcp::Playable;
use tickora_play::Mover;
use tickora_play::minds::CreatureMind;

const LEVEL: &str = "hunting_room";
const SEEDS: std::ops::RangeInclusive<u64> = 1..=4;
const LOOP_TICKS: usize = 48;
const SAMPLES_OF_A_TICK: usize = 800;
const OUT_OF_THE_PASSAGE: [[f64; 2]; 2] = [[-380.0, 700.0], [200.0, 700.0]];
const BACK_INTO_HIDING: [[f64; 2]; 2] = [[-380.0, 700.0], [-380.0, 440.0]];
const LONGEST_TICKS: u32 = 7_200;
const MOST_TICKS_OF_A_HUNT: u32 = 3_600;

struct Hunt {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
    music: Vec<(Mood, Vec<f64>)>,
    mixer: tickora_audio::Mixer,
}

fn gap(from: [f64; 2], to: [f64; 2]) -> f64 {
    (to[0] - from[0]).hypot(to[1] - from[1])
}

impl Hunt {
    fn new(seed: u64) -> Hunt {
        let cellar = Cellar::at(seed, Place::named(LEVEL)).unwrap_or_else(|why| panic!("{why}"));
        let mut mixer = Cellar::mixer();
        mixer.set_levels(Levels {
            effects: 0,
            voices: 0,
            ..Levels::FULL
        });
        Hunt {
            runner: Runner::new(cellar, seed),
            log: InputLog::new(),
            music: Vec::new(),
            mixer,
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn at(&self) -> [f64; 2] {
        let feet: Location = *self.cellar().player();
        [feet.x.to_f64(), feet.y.to_f64()]
    }

    fn mind(&self) -> CreatureMind {
        self.cellar().minds().remove(0)
    }

    fn does(&mut self, commands: &[Command]) {
        for command in commands {
            self.log.push(self.runner.tick(), *command);
        }
        self.runner.step(&self.log);
        let block = Cellar::sound(&mut self.mixer, self.runner.sim());
        let heard = block.frames.iter().map(|frame| f64::from(frame[0]));
        self.music.push((self.runner.sim().mood(), heard.collect()));
    }

    fn walks(&mut self, way: &[[f64; 2]], runs: bool) {
        self.does(&[Command::Run(runs)]);
        for to in way {
            let mut ticks = 0;
            while gap(self.at(), *to) > 20.0 {
                let [x, y] = self.at();
                let wanted = (to[1] - y).atan2(to[0] - x) * 18_000.0 / PI;
                let yaw = wanted as i32 - self.cellar().player::<Mover>().yaw;
                let yaw = (yaw + 18_000).rem_euclid(36_000) - 18_000;
                let ahead = Command::Move {
                    forward: 1,
                    right: 0,
                };
                self.does(&[Command::Look { yaw, pitch: 0 }, ahead]);
                ticks += 1;
                assert!(
                    ticks < 600,
                    "he never gets to {to:?}, he is at {:?}",
                    self.at()
                );
            }
        }
        self.does(&[Command::Move {
            forward: 0,
            right: 0,
        }]);
    }

    fn waits_for(&mut self, mood: Mood, longest: u32) {
        for _ in 0..longest {
            if self.cellar().mood() == mood {
                return;
            }
            self.does(&[]);
        }
        panic!("{mood:?} never comes; it {}", self.mind().does);
    }

    fn whole(seed: u64) -> Hunt {
        let mut hunt = Hunt::new(seed);
        assert_eq!(hunt.cellar().mood(), Mood::Calm);
        hunt.does(&[]);
        for _ in 0..240 {
            hunt.does(&[]);
        }
        assert_eq!(hunt.cellar().mood(), Mood::Calm, "it finds him in hiding");
        hunt.walks(&OUT_OF_THE_PASSAGE, false);
        hunt.waits_for(Mood::Hunted, LONGEST_TICKS);
        hunt.walks(&BACK_INTO_HIDING, true);
        hunt.waits_for(Mood::Searched, MOST_TICKS_OF_A_HUNT);
        hunt.waits_for(Mood::Calm, LONGEST_TICKS);
        for _ in 0..600 {
            hunt.does(&[]);
        }
        assert_eq!(hunt.cellar().outcome(), Outcome::Playing);
        hunt
    }

    fn loops_of(&self, mood: Mood) -> Vec<Vec<f64>> {
        let long_enough = 10 * LOOP_TICKS;
        let mut loops = Vec::new();
        for start in (long_enough..self.music.len()).step_by(LOOP_TICKS) {
            let around = self.music.get(start - long_enough..start + LOOP_TICKS);
            let Some(around) = around else { continue };
            if around.iter().all(|(felt, _)| *felt == mood) {
                let heard = around[long_enough..].iter();
                loops.push(heard.flat_map(|(_, heard)| heard.clone()).collect());
            }
        }
        loops
    }
}

fn loudness(heard: &[f64]) -> f64 {
    let sum: f64 = heard.iter().map(|sample| sample * sample).sum();
    (sum / heard.len() as f64).sqrt()
}

fn likeness(one: &[f64], other: &[f64]) -> f64 {
    let product: f64 = one.iter().zip(other).map(|(one, other)| one * other).sum();
    product / (one.len() as f64 * loudness(one) * loudness(other))
}

#[test]
fn the_hunter_finds_him_loses_him_searches_and_goes_back_to_its_round() {
    for seed in SEEDS {
        let hunt = Hunt::whole(seed);
        let mut moods: Vec<Mood> = hunt.music.iter().map(|(mood, _)| *mood).collect();
        moods.dedup();
        let first = |mood| moods.iter().position(|felt| *felt == mood).unwrap();
        assert_eq!(moods[0], Mood::Calm, "seed {seed}");
        let hunted = first(Mood::Hunted);
        let after = &moods[hunted..];
        assert!(after.contains(&Mood::Searched), "seed {seed}: {moods:?}");
        assert!(after.contains(&Mood::Calm), "seed {seed}: {moods:?}");
    }
}

#[test]
fn the_music_has_another_layer_in_a_hunt_and_is_louder_the_nearer_the_danger() {
    let mut hunt = Hunt::new(1);
    for _ in 0..720 {
        hunt.does(&[]);
    }
    hunt.walks(&OUT_OF_THE_PASSAGE, false);
    hunt.waits_for(Mood::Hunted, LONGEST_TICKS);
    let round = [
        [330.0, 200.0],
        [900.0, 200.0],
        [900.0, 1_200.0],
        [330.0, 1_200.0],
    ];
    for _ in 0..2 {
        hunt.walks(&round, true);
    }
    let [calm, hunted] = [Mood::Calm, Mood::Hunted].map(|mood| hunt.loops_of(mood));
    let (calm, later, hunted) = (&calm[0], &calm[1], &hunted[0]);
    assert_eq!(calm.len(), LOOP_TICKS * SAMPLES_OF_A_TICK);
    assert!(loudness(calm) > 0.0);
    println!(
        "calm {} hunted {} alike {} {}",
        loudness(calm),
        loudness(hunted),
        likeness(calm, later),
        likeness(calm, hunted)
    );
    assert!(loudness(hunted) > 2.0 * loudness(calm));
    assert!(likeness(calm, later) > 0.999);
    assert!(likeness(calm, hunted) < 0.95);
}

#[test]
fn the_music_of_a_search_lies_between_the_two() {
    let hunt = Hunt::whole(1);
    let heard: Vec<f64> = [Mood::Calm, Mood::Searched]
        .map(|mood| {
            let loops = hunt.loops_of(mood);
            let last = loops
                .last()
                .unwrap_or_else(|| panic!("too little {mood:?}"));
            loudness(last)
        })
        .into();
    println!("calm {} searched {}", heard[0], heard[1]);
    assert!(heard[1] > 1.5 * heard[0], "{heard:?}");
}

#[test]
fn the_scenario_of_the_hunting_room_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/hunting_room.json"])
        .output()
        .expect("the scenario runner starts");
    let said = [run.stdout, run.stderr].map(|text| String::from_utf8_lossy(&text).into_owned());
    assert!(run.status.success(), "{}", said.concat());
}
