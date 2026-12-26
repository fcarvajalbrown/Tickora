use std::sync::Arc;

use tickora_core::fx::Fx;

use crate::math::mul_fx;
use crate::mixer::pcm_at;

pub const MUSIC: &str = "music";
pub const MOST_LAYERS: usize = 8;
pub const MOODS: usize = 3;
pub const LONGEST_WAIT_MS: u32 = 60_000;
pub const SLOWEST_BEATS: Fx = Fx::from_int(20);
pub const FASTEST_BEATS: Fx = Fx::from_int(400);
pub const MOST_BEATS_PER_BAR: u32 = 32;
const LONGEST_GOODBYE_MS: u32 = 2_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mood {
    #[default]
    Calm,
    Searched,
    Hunted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    pub left: Arc<[i32]>,
    pub right: Arc<[i32]>,
    pub rate: u32,
    pub volumes: [Fx; MOODS],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeOn {
    Beat,
    Bar,
    Points(Vec<Fx>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreDef {
    pub beats_per_minute: Fx,
    pub beats_per_bar: u32,
    pub change_on: ChangeOn,
    pub rises_after_ms: u32,
    pub rise_ms: u32,
    pub falls_after_ms: u32,
    pub fall_ms: u32,
    pub layers: Vec<Layer>,
}

impl Default for ScoreDef {
    fn default() -> ScoreDef {
        ScoreDef {
            beats_per_minute: Fx::from_int(120),
            beats_per_bar: 4,
            change_on: ChangeOn::Beat,
            rises_after_ms: 100,
            rise_ms: 1_500,
            falls_after_ms: 1_200,
            fall_ms: 5_000,
            layers: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    def: ScoreDef,
    rate: u32,
    span: u64,
    points: Vec<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct MusicCue<'a> {
    pub score: &'a Arc<Score>,
    pub mood: Mood,
}

impl Score {
    pub fn new(def: ScoreDef) -> Result<Score, String> {
        let first = def.layers.first().ok_or("has no layers")?;
        if def.layers.len() > MOST_LAYERS {
            return Err(format!(
                "has {} layers; it plays up to {MOST_LAYERS}",
                def.layers.len()
            ));
        }
        let (rate, length) = (first.rate, first.left.len());
        if rate == 0 || length == 0 {
            return Err("has a layer with no sound in it".to_string());
        }
        for (index, layer) in def.layers.iter().enumerate() {
            let its_length = layer.left.len();
            if its_length != length || layer.right.len() != length || layer.rate != rate {
                return Err(format!(
                    "layer {} has {its_length} samples at {} Hz where the first has {length} at \
                     {rate} Hz; layers play together, so they are equally long",
                    index + 1,
                    layer.rate
                ));
            }
            if layer.volumes.iter().any(|volume| *volume < Fx::ZERO) {
                return Err(format!("layer {} has a volume below 0", index + 1));
            }
        }
        if def.beats_per_minute < SLOWEST_BEATS || def.beats_per_minute > FASTEST_BEATS {
            return Err("should have from 20 to 400 beats a minute".to_string());
        }
        if !(1..=MOST_BEATS_PER_BAR).contains(&def.beats_per_bar) {
            return Err(format!(
                "should have from 1 to {MOST_BEATS_PER_BAR} beats in a bar"
            ));
        }
        let span = (length as u64) << 32;
        let points = match &def.change_on {
            ChangeOn::Points(seconds) => points(seconds, rate, span)?,
            _ => Vec::new(),
        };
        Ok(Score {
            def,
            rate,
            span,
            points,
        })
    }

    pub fn def(&self) -> &ScoreDef {
        &self.def
    }

    fn volumes(&self, mood: Mood) -> [i64; MOST_LAYERS] {
        let mut volumes = [0; MOST_LAYERS];
        for (volume, layer) in volumes.iter_mut().zip(&self.def.layers) {
            *volume = layer.volumes[mood as usize].raw();
        }
        volumes
    }

    fn beat_at_or_after(&self, position: u64, beats: u32) -> u64 {
        let pace = self.def.beats_per_minute.raw() as u128;
        let minute = (u128::from(self.rate) * 60 * u128::from(beats)) << 64;
        let count = (u128::from(position) * pace).div_ceil(minute);
        u64::try_from((count * minute).div_ceil(pace)).unwrap_or(u64::MAX)
    }

    fn way_to_change(&self, position: u64) -> u64 {
        let next = match self.def.change_on {
            ChangeOn::Beat => self.beat_at_or_after(position, 1).min(self.span),
            ChangeOn::Bar => {
                let bar = self.def.beats_per_bar;
                self.beat_at_or_after(position, bar).min(self.span)
            }
            ChangeOn::Points(_) => {
                let later = self.points.iter().find(|point| **point >= position);
                later.copied().unwrap_or(self.span + self.points[0])
            }
        };
        next - position
    }
}

fn points(seconds: &[Fx], rate: u32, span: u64) -> Result<Vec<u64>, String> {
    if seconds.is_empty() {
        return Err("changes at points but names none".to_string());
    }
    let mut points = Vec::with_capacity(seconds.len());
    for second in seconds {
        let point = i128::from(second.raw()) * i128::from(rate);
        let point = u64::try_from(point).ok().filter(|point| *point < span);
        points.push(point.ok_or_else(|| {
            format!(
                "names a point at {} seconds, outside its music",
                second.to_f64()
            )
        })?);
    }
    points.sort_unstable();
    points.dedup();
    Ok(points)
}

#[derive(Clone, Copy, Debug)]
struct Fade {
    from: [i64; MOST_LAYERS],
    to: [i64; MOST_LAYERS],
    done: i64,
    length: i64,
}

impl Fade {
    fn start(from: [i64; MOST_LAYERS], to: [i64; MOST_LAYERS], length: u64) -> Fade {
        Fade {
            from,
            to,
            done: 0,
            length: length.max(1) as i64,
        }
    }

    fn step(&mut self) {
        self.done = (self.done + 1).min(self.length);
    }

    fn is_over(&self) -> bool {
        self.done == self.length
    }

    fn gain(&self, layer: usize) -> i64 {
        let (from, to) = (self.from[layer], self.to[layer]);
        if self.is_over() {
            return to;
        }
        from + mul_fx(to - from, (self.done << 32) / self.length)
    }

    fn gains(&self) -> [i64; MOST_LAYERS] {
        std::array::from_fn(|layer| self.gain(layer))
    }
}

#[derive(Clone, Debug)]
struct Playing {
    score: Arc<Score>,
    position: u64,
    step: u64,
    mood: Mood,
    asked: Mood,
    asked_for: u64,
    wait: Option<u64>,
    leaves: bool,
    fade: Fade,
}

#[derive(Clone, Debug)]
pub(crate) struct MusicPlayer {
    rate: u32,
    playing: Option<Playing>,
}

fn samples(milliseconds: u32, rate: u32) -> u64 {
    u64::from(milliseconds) * u64::from(rate) / 1000
}

impl Playing {
    fn start(cue: &MusicCue, rate: u32) -> Playing {
        let score = Arc::clone(cue.score);
        let rise = samples(score.def.rise_ms, rate);
        Playing {
            position: 0,
            step: (u64::from(score.rate) << 32) / u64::from(rate),
            mood: cue.mood,
            asked: cue.mood,
            asked_for: 0,
            wait: None,
            leaves: false,
            fade: Fade::start([0; MOST_LAYERS], score.volumes(cue.mood), rise),
            score,
        }
    }

    fn leave(&mut self, rate: u32) {
        let goodbye = self.score.def.fall_ms.min(LONGEST_GOODBYE_MS);
        self.leaves = true;
        self.wait = None;
        let silent = [0; MOST_LAYERS];
        self.fade = Fade::start(self.fade.gains(), silent, samples(goodbye, rate));
    }

    fn come_back(&mut self, mood: Mood, rate: u32) {
        self.leaves = false;
        self.asked = mood;
        self.change(rate);
    }

    fn change(&mut self, rate: u32) {
        let def = &self.score.def;
        let length = if self.asked >= self.mood {
            def.rise_ms
        } else {
            def.fall_ms
        };
        let to = self.score.volumes(self.asked);
        self.fade = Fade::start(self.fade.gains(), to, samples(length, rate));
        self.mood = self.asked;
        self.asked_for = 0;
        self.wait = None;
    }

    fn feel(&mut self, mood: Mood, block: u64, rate: u32) {
        if mood != self.asked {
            self.asked = mood;
            self.asked_for = 0;
            self.wait = None;
        }
        if mood == self.mood || self.wait.is_some() {
            return;
        }
        let def = &self.score.def;
        let patience = if mood > self.mood {
            def.rises_after_ms
        } else {
            def.falls_after_ms
        };
        if self.asked_for >= samples(patience, rate) {
            let way = self.score.way_to_change(self.position);
            self.wait = Some(way.div_ceil(self.step.max(1)));
        }
        self.asked_for += block;
    }

    fn play_into(&mut self, into: &mut [[i64; 2]], rate: u32) {
        for frame in into {
            match self.wait {
                Some(0) => self.change(rate),
                Some(left) => self.wait = Some(left - 1),
                None => {}
            }
            self.fade.step();
            let index = (self.position >> 32) as usize;
            let fraction = self.position & 0xFFFF_FFFF;
            for (number, layer) in self.score.def.layers.iter().enumerate() {
                let gain = self.fade.gain(number);
                if gain == 0 {
                    continue;
                }
                for (side, samples) in frame.iter_mut().zip([&layer.left, &layer.right]) {
                    let value = pcm_at(samples, index, fraction, true);
                    *side += mul_fx(i64::from(value), gain);
                }
            }
            self.position += self.step;
            if self.position >= self.score.span {
                self.position %= self.score.span;
            }
        }
    }
}

impl MusicPlayer {
    pub(crate) fn new(rate: u32) -> MusicPlayer {
        MusicPlayer {
            rate,
            playing: None,
        }
    }

    pub(crate) fn play_into(&mut self, cue: Option<MusicCue>, into: &mut [[i64; 2]]) {
        let rate = self.rate;
        let has_left = |it: &Playing| it.leaves && it.fade.is_over();
        if self.playing.as_ref().is_some_and(has_left) {
            self.playing = None;
        }
        let Some(playing) = &mut self.playing else {
            self.playing = cue.map(|cue| Playing::start(&cue, rate));
            if let Some(playing) = &mut self.playing {
                playing.play_into(into, rate);
            }
            return;
        };
        match cue.filter(|cue| Arc::ptr_eq(cue.score, &playing.score)) {
            Some(cue) if playing.leaves => playing.come_back(cue.mood, rate),
            Some(cue) => playing.feel(cue.mood, into.len() as u64, rate),
            None if playing.leaves => {}
            None => playing.leave(rate),
        }
        playing.play_into(into, rate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixer::UNITY;

    const RATE: u32 = 48_000;

    fn layer(length: usize, volumes: [i32; MOODS]) -> Layer {
        let samples: Arc<[i32]> = vec![1_000_000; length].into();
        Layer {
            left: samples.clone(),
            right: samples,
            rate: RATE,
            volumes: volumes.map(|percent| Fx::from_ratio(percent.into(), 100)),
        }
    }

    fn def(change_on: ChangeOn) -> ScoreDef {
        ScoreDef {
            change_on,
            layers: vec![layer(8 * 48_000, [100, 100, 0])],
            ..ScoreDef::default()
        }
    }

    fn way(change_on: ChangeOn, sample: u64) -> u64 {
        let score = Score::new(def(change_on)).unwrap();
        (score.way_to_change(sample << 32)) >> 32
    }

    #[test]
    fn the_next_beat_bar_or_point_is_found_and_the_loop_start_counts() {
        for (sample, beat, bar) in [
            (0, 0, 0),
            (1, 23_999, 95_999),
            (24_000, 0, 72_000),
            (96_000, 0, 0),
            (383_999, 1, 1),
        ] {
            assert_eq!(way(ChangeOn::Beat, sample), beat);
            assert_eq!(way(ChangeOn::Bar, sample), bar);
        }
        let points = || ChangeOn::Points(vec![Fx::from_int(5), Fx::from_int(2)]);
        assert_eq!(way(points(), 0), 96_000);
        assert_eq!(way(points(), 96_001), 143_999);
        assert_eq!(way(points(), 240_001), 383_999 - 240_000 + 96_000);
    }

    #[test]
    fn a_tempo_that_does_not_divide_the_rate_does_not_drift() {
        let score = Score::new(ScoreDef {
            beats_per_minute: Fx::from_int(97),
            ..def(ChangeOn::Beat)
        })
        .unwrap();
        let mut position = 0;
        for beat in 1..=12_u64 {
            position += 1 << 32;
            position += score.way_to_change(position);
            let exact = beat as f64 * 60.0 * f64::from(RATE) / 97.0;
            let found = position as f64 / f64::from(1 << 16) / f64::from(1 << 16);
            assert!((found - exact).abs() < 1e-4, "{beat}: {found} {exact}");
        }
    }

    #[test]
    fn a_score_that_cannot_play_says_why() {
        let refused = |def: ScoreDef| Score::new(def).unwrap_err();
        let beat = || def(ChangeOn::Beat);
        let mut uneven = beat();
        uneven.layers.push(layer(5, [100; MOODS]));
        assert!(refused(uneven).contains("layer 2 has 5 samples"));
        assert!(refused(ScoreDef::default()).contains("no layers"));
        assert!(refused(def(ChangeOn::Points(Vec::new()))).contains("names none"));
        let late = ChangeOn::Points(vec![Fx::from_int(8)]);
        assert!(refused(def(late)).contains("at 8 seconds"));
        let mut still = beat();
        still.beats_per_minute = Fx::ZERO;
        assert!(refused(still).contains("beats a minute"));
        let mut crowded = beat();
        crowded.layers = vec![layer(5, [0; MOODS]); MOST_LAYERS + 1];
        assert!(refused(crowded).contains("up to 8"));
    }

    #[test]
    fn a_fade_starts_at_the_old_gain_and_ends_on_the_new_one() {
        let mut from = [0; MOST_LAYERS];
        let mut to = from;
        (from[0], to[1]) = (UNITY, UNITY);
        let mut fade = Fade::start(from, to, 4);
        let mut heard = Vec::new();
        for _ in 0..5 {
            fade.step();
            heard.push([0, 1].map(|layer| fade.gain(layer) * 4 / UNITY));
        }
        assert_eq!(heard, [[3, 1], [2, 2], [1, 3], [0, 4], [0, 4]]);
    }
}
