use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tickora_core::input::{InputCodec, InputLog, log_of};
use tickora_core::save::{Save, SaveError};
use tickora_core::sim::{Loaded, Opened, Origin, Runner, Sim};
use tickora_render::Scene3;
use winit::keyboard::KeyCode;

use crate::crash;
use crate::game::{Action, KeyInput, Preferences};
use crate::pacing::Pacer;
use crate::pad::{Device, Sticks};
use crate::readout::{FrameTimes, Readout};
use crate::recorder::Recorder;
use crate::report::{note, tell};
use crate::session::{self, Summary};

pub const SAVE_EVERY: Duration = Duration::from_secs(10);
pub const DARK_AFTER: Duration = Duration::from_millis(300);

pub struct Stage<S: Sim<Input: InputCodec>> {
    seed: u64,
    start: Option<String>,
    level: Option<u64>,
    runner: Runner<S>,
    broke: Option<String>,
    refused: Option<String>,
    changed: Option<u64>,
    log: InputLog<S::Input>,
    encoded: Vec<u8>,
    pacer: Pacer,
    record: Option<Recorder>,
    size: (u32, u32),
    focused: bool,
    grabbed: bool,
    started: bool,
    paused: bool,
    unpausable: bool,
    recorded_ticks: Option<u64>,
    frame_times: FrameTimes,
    adapter: String,
    device: Device,
    sticks: Sticks,
    leaving_for: Duration,
    has_just_loaded: bool,
    pub preferences: Preferences,
}

impl<S: Sim<Input: InputCodec>> Stage<S> {
    pub fn new(sim: S, seed: u64) -> Self {
        Stage {
            seed,
            start: None,
            level: None,
            runner: Runner::new(sim, seed),
            broke: None,
            refused: None,
            changed: None,
            log: InputLog::new(),
            encoded: Vec::new(),
            pacer: Pacer::default(),
            record: None,
            size: (1280, 720),
            focused: false,
            grabbed: false,
            started: false,
            paused: true,
            unpausable: false,
            recorded_ticks: None,
            frame_times: FrameTimes::default(),
            adapter: String::new(),
            device: Device::default(),
            sticks: Sticks::default(),
            leaving_for: Duration::ZERO,
            has_just_loaded: false,
            preferences: Preferences::default(),
        }
    }

    pub fn started_at(mut self, start: impl Into<String>) -> Self {
        self.start = Some(start.into());
        self
    }

    pub(crate) fn built_from(&mut self, level: Option<u64>) {
        self.level = level;
    }

    pub fn start(&self) -> Option<&str> {
        self.start.as_deref()
    }

    pub fn sim(&self) -> &S {
        self.runner.sim()
    }

    pub fn sim_mut(&mut self) -> &mut S {
        self.runner.sim_mut()
    }

    pub(crate) fn was_changed(&mut self) {
        self.changed.get_or_insert(self.runner.tick());
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn ticks(&self) -> u64 {
        self.runner.tick()
    }

    pub fn log(&self) -> &InputLog<S::Input> {
        &self.log
    }

    pub fn state_hash(&self) -> u64 {
        self.runner.state_hash()
    }

    pub fn summary(&self) -> Summary {
        Summary {
            level: self.level,
            broke: self.broke.clone(),
            changed: self.changed,
            ..Summary::of(&self.runner, self.seed, self.start())
        }
    }

    pub fn to_save(&self, game: &str) -> Result<Save, SaveError> {
        let origin = Origin {
            game,
            start: self.start(),
            seed: self.seed,
        };
        self.runner
            .save_with(origin, log_of(self.log.len(), &self.encoded))
    }

    pub fn load(&mut self, sim: S, save: &Save) -> Result<Loaded, SaveError> {
        let Opened {
            runner,
            log,
            loaded,
        } = Runner::open(sim, save)?;
        tell_how_it_loaded(&loaded);
        self.save();
        self.runner = runner;
        self.broke = None;
        self.changed = self.changed.map(|_| 0);
        if self.runner.began_at() > 0 {
            self.changed = Some(0);
        }
        self.take_log(log);
        self.seed = save.seed;
        if self.start != save.start {
            self.start.clone_from(&save.start);
            self.level = None;
        }
        let number = |path: &Path| path.file_stem()?.to_str()?.parse().ok();
        if let Some(record) = &mut self.record {
            let folder = record.path().parent().unwrap_or(Path::new(""));
            let next = number(record.path()).map_or(0, |number: u64| number + 1);
            let path = session::new_path(folder, next);
            crash::recorded_to(&path);
            record.go_on_in(path);
        }
        self.restart_clock();
        Ok(loaded)
    }

    pub fn follow_recording(&mut self, sim: S, log: InputLog<S::Input>, saved: &Summary) {
        self.runner = Runner::new(sim, saved.seed);
        self.take_log(log);
        self.seed = saved.seed;
        self.start.clone_from(&saved.start);
        self.level = saved.level;
        self.recorded_ticks = Some(saved.ticks);
        if let Some(record) = &mut self.record {
            record.start_over();
        }
        self.restart_clock();
    }

    fn take_log(&mut self, log: InputLog<S::Input>) {
        self.encoded = log.encoded_from(0);
        self.log = log;
    }

    pub fn recording_ended(&self) -> bool {
        self.recorded_ticks
            .is_some_and(|ticks| self.ticks() >= ticks)
    }

    pub fn play_on(&mut self) -> bool {
        let ended = self.recording_ended();
        if ended {
            self.recorded_ticks = None;
        }
        ended
    }

    pub fn step(&mut self, commands: impl IntoIterator<Item = S::Input>) {
        if self.recorded_ticks.is_none() {
            let first = self.log.len();
            for command in commands {
                match command.refusal() {
                    None => self.log.push(self.runner.tick(), command),
                    Some(reason) => self.refuse(reason),
                }
            }
            self.log.encode_from(first, &mut self.encoded);
        }
        let stepped = catch_unwind(AssertUnwindSafe(|| self.runner.step(&self.log)));
        if let Err(panic) = stepped {
            self.broke = Some(session::reason(&*panic));
            resume_unwind(panic);
        }
    }

    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    fn refuse(&mut self, reason: String) {
        if self.refused.as_ref() != Some(&reason) {
            tell(format!(
                "a command was refused at tick {}: {reason}",
                self.runner.tick()
            ));
            self.refused = Some(reason);
        }
    }

    pub fn ticks_due(&mut self, elapsed: Duration) -> u32 {
        let due = self.pacer.advance(elapsed);
        let Some(ticks) = self.recorded_ticks else {
            return due;
        };
        let left = ticks.saturating_sub(self.ticks());
        due.min(u32::try_from(left).unwrap_or(u32::MAX))
    }

    pub fn alpha(&self) -> f64 {
        self.pacer.alpha()
    }

    pub fn restart_clock(&mut self) {
        self.pacer = Pacer::default();
        self.leaving_for = Duration::ZERO;
    }

    pub fn darkness(&self) -> f64 {
        (self.leaving_for.as_secs_f64() / DARK_AFTER.as_secs_f64()).min(1.0)
    }

    pub(crate) fn has_shown_the_dark(&mut self, elapsed: Duration) -> bool {
        let is_dark = self.leaving_for >= DARK_AFTER;
        self.leaving_for += elapsed;
        is_dark
    }

    pub(crate) fn has_loaded(&mut self) {
        self.restart_clock();
        self.has_just_loaded = true;
    }

    pub(crate) fn played_for(&mut self, elapsed: Duration) -> Duration {
        if std::mem::take(&mut self.has_just_loaded) {
            Duration::ZERO
        } else {
            elapsed
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.size = (width, height);
        }
    }

    pub fn device(&self) -> Device {
        self.device
    }

    pub fn set_device(&mut self, device: Device) {
        self.device = device;
    }

    pub fn sticks(&self) -> Sticks {
        self.sticks
    }

    pub fn set_sticks(&mut self, sticks: Sticks) {
        self.sticks = sticks;
    }

    pub fn focused(&self) -> bool {
        self.focused
    }

    pub fn set_focused(&mut self, focused: bool) -> bool {
        self.focused = focused;
        let first = focused && !self.started;
        self.started |= focused;
        first
    }

    pub fn grabbed(&self) -> bool {
        self.grabbed
    }

    pub fn set_grabbed(&mut self, grabbed: bool) {
        self.grabbed = grabbed;
    }

    pub fn never_pause(&mut self) {
        self.unpausable = true;
        self.paused = false;
    }

    pub fn never_pauses(&self) -> bool {
        self.unpausable
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn pause(&mut self) {
        self.paused = true;
        self.grabbed = false;
    }

    pub fn resume(&mut self) {
        self.paused = false;
        self.restart_clock();
    }

    pub fn running(&self) -> bool {
        self.unpausable || (self.focused && !self.paused)
    }

    pub fn focus(&mut self, focused: bool) -> bool {
        let first = self.set_focused(focused);
        if !focused {
            self.pause();
        }
        if first {
            self.resume();
        }
        first
    }

    pub fn escape(&mut self, input: KeyInput) -> Option<Action> {
        if input.code != KeyCode::Escape {
            return None;
        }
        if !input.pressed || !input.is_fresh() {
            return Some(Action::Stay);
        }
        Some(if self.paused {
            self.resume();
            Action::TakeMouse
        } else {
            self.pause();
            Action::ReleaseMouse
        })
    }

    pub fn record_to(&mut self, path: PathBuf) {
        self.record_with(Recorder::new(path));
    }

    fn record_with(&mut self, recorder: Recorder) {
        crash::recorded_to(recorder.path());
        self.record = Some(recorder);
        self.save();
    }

    pub fn save(&mut self) {
        if self.record.is_none() {
            return;
        }
        let summary = self.summary();
        if let Some(record) = &mut self.record {
            record.save(self.log.len(), &self.encoded, &summary);
        }
    }

    pub fn save_if_due(&mut self, now: Instant) {
        let due = self
            .record
            .as_ref()
            .is_some_and(|record| now.saturating_duration_since(record.saved) >= SAVE_EVERY);
        if due {
            self.save();
        }
    }

    pub fn set_adapter(&mut self, adapter: String) {
        self.adapter = adapter;
    }

    pub fn frame_time(&mut self, elapsed: Duration) {
        self.frame_times.add(elapsed);
    }

    pub(crate) fn measured(&self) -> Readout {
        let (frame_ms, worst_ms) = self.frame_times.mean_and_worst();
        Readout {
            frame_ms,
            worst_ms,
            tick: self.ticks(),
            ..Readout::default()
        }
    }

    pub fn readout(&self, scene: &Scene3) -> Readout {
        let (frame_ms, worst_ms) = self.frame_times.mean_and_worst();
        Readout {
            frame_ms,
            worst_ms,
            tick: self.ticks(),
            adapter: self.adapter.clone(),
            state_hash: self.state_hash(),
            ..Readout::default()
        }
        .count(scene)
    }
}

impl<S: Sim<Input: InputCodec>> Drop for Stage<S> {
    fn drop(&mut self) {
        self.save();
    }
}

fn tell_how_it_loaded(loaded: &Loaded) {
    match loaded {
        Loaded::Exactly => {}
        Loaded::Differently => note("the save comes back in another state than it was saved in"),
        Loaded::WithProgress { why, told } => {
            note(format!("the save is loaded with its progress only: {why}"));
            for one in told {
                note(one);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;

    use tickora_core::save::file::write_beside;

    use super::*;
    use crate::toy::{Push, Steps};

    #[test]
    fn a_followed_recording_plays_its_own_inputs_and_stops_at_its_end() {
        let mut played = Stage::new(Steps(0), 5);
        played.step([Push]);
        for _ in 0..8 {
            played.step([]);
        }
        let saved = played.summary();
        let log = InputLog::from_bytes(&played.log().to_bytes()).unwrap();
        let mut stage = Stage::new(Steps(0), 1);
        stage.follow_recording(Steps(0), log, &saved);
        while !stage.recording_ended() {
            for _ in 0..stage.ticks_due(Duration::from_millis(50)) {
                stage.step([Push, Push]);
            }
        }
        assert_eq!(stage.log().len(), 1);
        assert_eq!(stage.summary(), saved);
        assert_eq!(stage.ticks_due(Duration::from_millis(50)), 0);
    }

    #[test]
    fn a_player_takes_over_where_a_recording_ends_and_not_before() {
        let mut played = Stage::new(Steps(0), 5);
        played.step([Push]);
        played.step([]);
        let mut stage = Stage::new(Steps(0), 5);
        stage.follow_recording(Steps(0), InputLog::new(), &played.summary());
        stage.step([]);
        assert!(!stage.play_on());
        stage.step([]);
        assert!(stage.play_on());
        stage.step([Push]);
        assert_eq!((stage.ticks(), stage.log().len()), (3, 1));
        assert!(stage.ticks_due(Duration::from_millis(50)) > 0);
        let again = session::replay(Steps(0), stage.log(), 5, 3);
        assert_eq!(again.replay_hash().hash, stage.summary().replay_hash);
    }

    #[test]
    fn a_loaded_game_is_recorded_as_a_session_of_its_own() {
        let folder = std::env::temp_dir().join(format!("tickora-stage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut stage = Stage::new(Steps(0), 5);
        stage.record_to(folder.join("7.tkil"));
        for _ in 0..10 {
            stage.step([Push]);
        }
        let save = stage.to_save("toy").unwrap();
        assert_eq!(save.inputs, stage.log().to_bytes());
        for _ in 0..30 {
            stage.step([Push]);
        }
        stage.load(Steps(0), &save).unwrap();
        assert_eq!((stage.ticks(), stage.log().len()), (10, 10));
        stage.step([Push]);
        let wanted = stage.summary();
        drop(stage);
        let ticks = |name: &str| session::load::<Push>(&folder.join(name)).unwrap();
        assert_eq!(ticks("7.tkil").1.ticks, 40);
        let (log, summary) = ticks("8.tkil");
        assert_eq!(summary, wanted);
        assert_eq!(log.len(), 11);
        let again = session::replay(Steps(0), &log, summary.seed, summary.ticks);
        assert_eq!(again.replay_hash().hash, summary.replay_hash);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_disk_that_does_not_answer_never_holds_up_the_ticks() {
        let folder = std::env::temp_dir().join(format!("tickora-slow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let path = folder.join("1.tkil");
        let (answer, answered) = mpsc::channel::<()>();
        let writes = Arc::new(AtomicUsize::new(0));
        let counted = writes.clone();
        let recorder = Recorder::writing_with(path.clone(), move |path, bytes| {
            let _ = answered.recv_timeout(Duration::from_secs(20));
            counted.fetch_add(1, Ordering::SeqCst);
            write_beside(path, bytes)
        });
        let mut stage = Stage::new(Steps(0), 5);
        stage.record_with(recorder);
        for period in 1..=4 {
            for _ in 0..600 {
                stage.step([Push]);
            }
            stage.save_if_due(Instant::now() + SAVE_EVERY * period);
        }
        assert_eq!(stage.ticks(), 2_400);
        assert_eq!(writes.load(Ordering::SeqCst), 0);
        drop(answer);
        let (summary, log) = (stage.summary(), stage.log().to_bytes());
        drop(stage);
        let (written, saved) = session::load::<Push>(&path).unwrap();
        assert_eq!((written.to_bytes(), saved), (log, summary));
        assert!(writes.load(Ordering::SeqCst) < 8);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
