use std::cell::{Cell, RefCell};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs};

use tickora_app::Sound;
use tickora_app::pacing::Pacer;
use tickora_app::unheard::Unheard;
use tickora_audio::component::{self, audio_rng};
use tickora_audio::format::FULL_SCALE;
use tickora_audio::{
    Attenuation, AudioFormat, Block, Echo, Envelope, Listener, MixGraph, Mixer, SoundBank,
    SoundDef, SoundId, Source, SubmixId, Surroundings, TakeHistory, Variation, wav,
};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

const USAGE: &str = "sound_card <folder with WAV files> [seconds]\n\
    Plays to the real sound device without a sound: every frame is measured and replaced by silence.";
const AROUND: [&str; 2] = ["cellar", "creature_breath"];
const STEPS: [&str; 3] = ["step_walk_1", "step_walk_2", "step_walk_3"];
const TICKS_PER_STEP: u32 = 32;
const FRAME: Duration = Duration::from_nanos(16_666_667);
const LOOK_EVERY: Duration = Duration::from_millis(1);
const AWAY: Duration = Duration::from_secs(2);
const AFTERWARDS: Duration = Duration::from_secs(5);

const HALL: Echo = Echo {
    ring_ms: 1_800,
    dullness: Fx::from_raw(3 << 30),
    amount: Fx::from_raw(1 << 31),
    delay_ms: 20,
    fade_ms: 1_000,
};

static SOUNDS: OnceLock<Arc<SoundBank>> = OnceLock::new();

struct Hall {
    world: World,
    takes: RefCell<TakeHistory>,
    ticks: u32,
    last_made: Cell<[i32; 2]>,
    largest_step_made: Cell<i32>,
}

impl Hall {
    fn new(bank: &SoundBank) -> Result<Hall, Box<dyn Error>> {
        let mut world = World::new();
        world.register::<Location>();
        component::register(&mut world);
        let ears = world.spawn();
        world.insert(ears, Listener::default())?;
        for name in AROUND {
            let id = bank.id(name).ok_or("a sound is missing")?;
            let source = world.spawn();
            let emitter = component::emitter(bank, &mut audio_rng(1), id)?;
            world.insert(source, emitter)?;
            world.insert(source, Location::new(Fx::from_int(300), Fx::ZERO, Fx::ZERO))?;
        }
        Ok(Hall {
            world,
            takes: RefCell::default(),
            ticks: 0,
            last_made: Cell::default(),
            largest_step_made: Cell::default(),
        })
    }

    fn step(&mut self, bank: &SoundBank) -> Result<(), String> {
        component::clear(&mut self.world);
        if self.ticks.is_multiple_of(TICKS_PER_STEP) {
            let which = self.ticks / TICKS_PER_STEP % STEPS.len() as u32;
            let sound = SoundId(AROUND.len() as u32 + which);
            let at = Location::new(Fx::from_int(150), Fx::ZERO, Fx::ZERO);
            let takes = self.takes.get_mut();
            component::play(&mut self.world, bank, &mut audio_rng(1), takes, sound, at)?;
        }
        self.ticks += 1;
        Ok(())
    }
}

fn render(mixer: &mut Mixer, hall: &Hall) -> Block {
    let around = Surroundings {
        echo: Some(HALL),
        ..Surroundings::default()
    };
    let block = mixer.render_in(&hall.world, &around);
    let mut before = hall.last_made.get();
    let mut largest = hall.largest_step_made.get();
    for frame in &block.frames {
        for (now, before) in frame.iter().zip(before) {
            largest = largest.max((now - before).abs());
        }
        before = *frame;
    }
    hall.last_made.set(before);
    hall.largest_step_made.set(largest);
    block
}

fn fresh() -> Option<Sound<Hall>> {
    let bank = SOUNDS.get()?.clone();
    let mixer = Mixer::new(AudioFormat::DEFAULT, bank, MixGraph::default()).ok()?;
    Some(Sound {
        mixer: mixer.ramped(),
        render,
    })
}

fn bank(folder: &Path) -> Result<SoundBank, String> {
    let mut bank = SoundBank::new();
    for name in AROUND.into_iter().chain(STEPS) {
        let file = folder.join(format!("{name}.wav"));
        let bytes = fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        let recording = wav::read_recording(&bytes)?;
        let sound = SoundDef {
            source: Source::Pcm {
                samples: recording.samples,
                rate: recording.rate,
            },
            envelope: Envelope::default(),
            variation: Variation::default(),
            attenuation: Attenuation::Linear {
                inner_radius: Fx::from_int(200),
                falloff_distance: Fx::from_int(3_000),
            },
            submix: SubmixId::MASTER,
        };
        bank.add(name, sound)?;
    }
    Ok(bank)
}

struct Test {
    sound: Unheard<Hall>,
    hall: Hall,
    pacer: Pacer,
    last_frame: Instant,
    rate: f64,
}

impl Test {
    fn play(&mut self, name: &str, lasts: Duration, mut restarts: bool) -> Result<(), String> {
        let bank = SOUNDS.get().ok_or("there is no sound")?;
        let began = Instant::now();
        let (underruns, dropped) = (self.sound.underruns(), self.sound.dropped());
        let mut silent = self.sound.told().silent_blocks;
        let silent_before = silent;
        let mut last_silence = Duration::ZERO;
        let (mut shortest, mut longest) = (usize::MAX, 0);
        let mut next = began;
        while began.elapsed() < lasts {
            let now = Instant::now();
            if now >= next {
                let elapsed = now - self.last_frame;
                self.last_frame = now;
                for _ in 0..self.pacer.advance(elapsed) {
                    self.hall.step(bank)?;
                    self.sound.tick(&self.hall, restarts);
                    restarts = false;
                    let waiting = self.sound.waiting();
                    shortest = shortest.min(waiting);
                    longest = longest.max(waiting);
                }
                next = (next + FRAME).max(now);
            }
            let silent_now = self.sound.told().silent_blocks;
            if silent_now > silent {
                silent = silent_now;
                last_silence = began.elapsed();
            }
            sleep(LOOK_EVERY);
        }
        let milliseconds = |frames: usize| frames as f64 * 1_000.0 / self.rate;
        println!(
            "{name}: {} underruns, {} frames dropped, {} silent blocks, the last after {} ms, {:.0} to {:.0} ms waiting, {:.0} at the end",
            self.sound.underruns() - underruns,
            self.sound.dropped() - dropped,
            silent - silent_before,
            last_silence.as_millis(),
            milliseconds(shortest),
            milliseconds(longest),
            milliseconds(self.sound.waiting()),
        );
        Ok(())
    }

    fn tell(&self) {
        let made = self.hall.largest_step_made.get() as f32 / FULL_SCALE as f32;
        println!(
            "{:?}\nlargest step from one frame to the next as it was mixed: {made}",
            self.sound.told()
        );
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let folder = PathBuf::from(arguments.next().ok_or(USAGE)?);
    let seconds = arguments.next().map_or(Ok(60), |text| text.parse());
    let seconds: u64 = seconds.map_err(|_| USAGE)?;
    let made = Arc::new(bank(&folder)?);
    let bank = SOUNDS.get_or_init(|| made);
    let hall = Hall::new(bank)?;
    let sound = Unheard::open(fresh)?;
    println!("{}", sound.device());
    let mut test = Test {
        rate: f64::from(sound.rate()),
        sound,
        hall,
        pacer: Pacer::default(),
        last_frame: Instant::now(),
    };
    test.play("start", AFTERWARDS, false)?;
    test.play("steady", Duration::from_secs(seconds), false)?;
    test.tell();
    test.sound.pause();
    sleep(AWAY);
    test.last_frame = Instant::now();
    test.play("after a pause", AFTERWARDS, false)?;
    test.play("after a restart", AFTERWARDS, true)?;
    sleep(AWAY);
    test.play("after a stall", AFTERWARDS, false)?;
    test.tell();
    Ok(())
}
