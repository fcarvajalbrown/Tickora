use tickora_audio::component::{PlaySound, SoundEmitter};
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Noise;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::power::START_FUEL;
use tickora_mine::{
    AMBIENT_FAR_CM, AMBIENT_MAX_TICKS, AMBIENT_MIN_TICKS, AMBIENT_NEAR_CM, Command,
    GROWL_COOLDOWN_TICKS, Grid, Mine, Mode, Monster, Outcome, Player, SPUTTER_FUEL_TICKS, Start,
    movement, sounds,
};

const SEALED: &str =
    "################\n#S............L#\n################\n#M.....G########\n################\n";
const GALLERY: &str = "#########\n#M....SG#\n#L#######\n#########\n";
const CORNER: &str = "########\n#SL#####\n#.######\n#.M#G###\n########\n";
const DETOUR: &str = "##################\n#L.........S.....#\n################.#\n#G#.....M........#\n##################\n";
const AMBIENT: [&str; 5] = [
    sounds::CREAK,
    sounds::PEBBLES,
    sounds::DRIP,
    sounds::FAR_THUD,
    sounds::ROCK_SCRAPE,
];
const RUN_AHEAD: [Command; 3] = [
    Command::Run(true),
    Command::Look {
        yaw: 9_000,
        pitch: 0,
    },
    Command::Move {
        forward: 1,
        right: 0,
    },
];

struct Game {
    runner: Runner<Mine>,
    log: InputLog<Command>,
}

impl Game {
    fn on(layout: &str) -> Game {
        let mine = Mine::with_grid(Grid::parse(layout).unwrap(), Rng::from_seed(9));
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
        self.step();
    }

    fn step(&mut self) {
        self.runner.step(&self.log);
    }

    fn plays(&self) -> Vec<(&'static str, PlaySound)> {
        let bank = sounds::sound_bank();
        self.mine()
            .world()
            .query::<PlaySound>()
            .into_iter()
            .map(|(_, play)| (bank.name(play.sound).unwrap(), *play))
            .collect()
    }

    fn started(&self, sound: &str) -> Option<PlaySound> {
        self.plays()
            .into_iter()
            .find(|(name, _)| *name == sound)
            .map(|(_, play)| play)
    }

    fn mode(&self) -> Mode {
        self.mine().get::<Monster>(self.mine().monster()).mode
    }

    fn loops(&self) -> Vec<(&'static str, SoundEmitter)> {
        let bank = sounds::sound_bank();
        self.mine()
            .world()
            .query::<SoundEmitter>()
            .into_iter()
            .map(|(_, emitter)| (bank.name(emitter.sound).unwrap(), *emitter))
            .collect()
    }

    fn looping(&self, sound: &str) -> Option<SoundEmitter> {
        self.loops()
            .into_iter()
            .find(|(name, _)| *name == sound)
            .map(|(_, emitter)| emitter)
    }

    fn until(&mut self, ticks: u64, what: impl Fn(&Game) -> bool) -> bool {
        for _ in 0..ticks {
            self.step();
            if what(self) {
                return true;
            }
        }
        false
    }
}

#[test]
fn the_mine_sounds_every_8_to_25_seconds_near_but_not_on_the_player() {
    let mut heard = Vec::new();
    for seed in 0..8 {
        let mut runner = Runner::new(Mine::starting(seed, Start::Underground), seed);
        let log = InputLog::new();
        let mut last = 0;
        for tick in 0..6_000u64 {
            runner.step(&log);
            let mine = runner.sim();
            if mine.outcome() != Outcome::Playing {
                break;
            }
            let bank = sounds::sound_bank();
            for (_, play) in mine.world().query::<PlaySound>() {
                let name = bank.name(play.sound).unwrap();
                if !AMBIENT.contains(&name) {
                    continue;
                }
                let gap = tick - last;
                let range = u64::from(AMBIENT_MIN_TICKS)..=u64::from(AMBIENT_MAX_TICKS);
                assert!(range.contains(&gap), "seed {seed}: gap {gap}");
                last = tick;
                let apart = movement::distance(play.location, mine.location(mine.player()));
                assert!(apart >= Fx::from_int(AMBIENT_NEAR_CM));
                assert!(apart <= Fx::from_int(AMBIENT_FAR_CM));
                heard.push(name);
            }
        }
    }
    for name in AMBIENT {
        assert!(heard.contains(&name), "{name}: {heard:?}");
    }
}

#[test]
fn being_hunted_starts_a_heartbeat_that_quickens_and_a_harsher_monster() {
    let mut game = Game::on(GALLERY);
    assert!(game.looping(sounds::MONSTER_LOOP).is_some());
    game.press(&[Command::Shutter, Command::Lamp]);
    let mut beats = Vec::new();
    let mut breathed = false;
    for tick in 1..1_000u64 {
        if game.mine().outcome() != Outcome::Playing {
            break;
        }
        if game.started(sounds::HEARTBEAT).is_some() {
            beats.push(tick);
        }
        if game.mode() == Mode::Hunt && game.mine().outcome() == Outcome::Playing {
            assert!(game.looping(sounds::MONSTER_HUNT_LOOP).is_some());
            assert!(game.looping(sounds::MONSTER_LOOP).is_none());
            breathed |= game.started(sounds::BREATH).is_some();
        }
        game.step();
    }
    assert!(breathed);
    assert!(beats.len() >= 3, "{beats:?}");
    let gaps: Vec<u64> = beats.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert!(gaps.iter().all(|gap| (20..=60).contains(gap)), "{gaps:?}");
    assert!(gaps.last() <= gaps.first(), "{gaps:?}");
}

#[test]
fn breath_follows_running_and_is_held_quiet_beside_a_monster_that_has_not_noticed() {
    let mut walker = Game::on(SEALED);
    walker.press(&RUN_AHEAD[1..]);
    assert!(!walker.until(300, |game| game.started(sounds::BREATH).is_some()));
    let mut runner = Game::on(SEALED);
    runner.press(&RUN_AHEAD);
    let mut waited = 0;
    while runner.started(sounds::BREATH).is_none() {
        runner.step();
        waited += 1;
        assert!(waited < 200);
    }
    assert!(waited >= 100, "{waited}");
    let winded = runner.started(sounds::BREATH).unwrap().gain;
    assert!(runner.started(sounds::HEARTBEAT).is_none());

    let mut hidden = Game::on(CORNER);
    hidden.step();
    let held = hidden.started(sounds::BREATH).expect("held breath");
    assert_eq!(hidden.mode(), Mode::Patrol);
    assert!(held.gain <= Fx::from_ratio(1, 5));
    assert!(held.gain < winded);
}

#[test]
fn a_noise_draws_one_growl_and_giving_up_draws_an_exhale() {
    let mut game = Game::on(DETOUR);
    game.press(&RUN_AHEAD);
    let mut growls = Vec::new();
    let mut exhaled = false;
    for tick in 1..3_000u64 {
        if game.mine().outcome() != Outcome::Playing {
            break;
        }
        let before = game.mode();
        if tick == 90 {
            game.press(&[
                Command::Run(false),
                Command::Look {
                    yaw: 18_000,
                    pitch: 0,
                },
            ]);
        } else {
            game.step();
        }
        if game.started(sounds::MONSTER_GROWL).is_some() {
            assert_eq!(game.mode(), Mode::Investigate);
            assert_eq!(before, Mode::Patrol);
            growls.push(tick);
        }
        if game.started(sounds::MONSTER_EXHALE).is_some() {
            assert_eq!((before, game.mode()), (Mode::Search, Mode::Patrol));
            exhaled = true;
            break;
        }
    }
    assert!(!growls.is_empty());
    assert!(
        growls
            .windows(2)
            .all(|pair| pair[1] - pair[0] >= u64::from(GROWL_COOLDOWN_TICKS))
    );
    assert!(exhaled, "{growls:?}");
}

#[test]
fn the_generator_sputters_at_the_end_and_its_tone_falls_with_the_fuel() {
    let mut game = Game::on(SEALED);
    let full = game.looping(sounds::FUEL_TONE).expect("a tone").pitch;
    let dry = u64::from(START_FUEL);
    let mut sputters = Vec::new();
    let mut pitch = full;
    for tick in 0..dry + 300 {
        game.step();
        if game.started(sounds::SPUTTER).is_some() {
            sputters.push(tick);
        }
        if let Some(tone) = game.looping(sounds::FUEL_TONE) {
            assert!(tone.pitch <= pitch);
            pitch = tone.pitch;
        }
    }
    assert!(pitch < full);
    assert!(game.looping(sounds::FUEL_TONE).is_none());
    let first = dry - u64::from(SPUTTER_FUEL_TICKS) - 1;
    assert_eq!(sputters.first(), Some(&first));
    assert!(sputters.len() > 10);
    assert!(*sputters.last().unwrap() < dry);
}

#[test]
fn loops_fade_to_silence_under_the_end_screen_and_nothing_new_starts() {
    let mut game = Game::on(GALLERY);
    game.press(&[Command::Lamp]);
    assert!(game.until(3_000, |game| game.mine().outcome() != Outcome::Playing));
    let total = |game: &Game| {
        game.loops()
            .iter()
            .fold(0i64, |sum, (_, emitter)| sum + emitter.gain.raw())
    };
    let mut last = total(&game);
    assert!(last > 0);
    for _ in 0..150 {
        game.step();
        assert!(game.plays().is_empty());
        assert!(total(&game) <= last);
        last = total(&game);
    }
    assert!(game.loops().is_empty(), "{:?}", game.loops());
    game.press(&[Command::Restart]);
    assert!(game.looping(sounds::MINE_LOOP).is_some());
    assert!(game.looping(sounds::FUEL_TONE).is_some());
}

fn random_log(seed: u64, ticks: u64) -> InputLog<Command> {
    let mut rng = Rng::from_seed(seed);
    let mut log = InputLog::new();
    for tick in 0..ticks {
        if rng.chance(1, 20) {
            let command = match rng.below(40) {
                0..=20 => Command::Move {
                    forward: rng.below(3) as i8 - 1,
                    right: rng.below(3) as i8 - 1,
                },
                21..=24 => Command::Run(rng.chance(1, 2)),
                25..=31 => Command::Look {
                    yaw: rng.below(72_001) as i32 - 36_000,
                    pitch: 0,
                },
                32..=33 => Command::Lamp,
                34..=38 => Command::Use,
                _ => Command::Restart,
            };
            log.push(tick, command);
        }
    }
    log
}

#[test]
fn the_new_sounds_change_no_step_of_the_monster_or_the_player() {
    for seed in 0..12 {
        let log = random_log(seed, 4_000);
        let mut full = Runner::new(Mine::starting(seed, Start::Underground), seed);
        let mut silent = Mine::starting(seed, Start::Underground);
        silent.silence_soundscape();
        let mut silent = Runner::new(silent, seed);
        for tick in 0..4_000 {
            full.step(&log);
            silent.step(&log);
            let see = |mine: &Mine| {
                (
                    *mine.get::<Player>(mine.player()),
                    *mine.get::<Monster>(mine.monster()),
                    mine.location(mine.player()),
                    mine.location(mine.monster()),
                    mine.world().query::<Noise>().len(),
                )
            };
            assert_eq!(
                see(full.sim()),
                see(silent.sim()),
                "seed {seed} tick {tick}"
            );
        }
    }
}
