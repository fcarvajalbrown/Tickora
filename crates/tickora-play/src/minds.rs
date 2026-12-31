use std::collections::{BTreeMap, VecDeque};

use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::mover::distance;

pub const NOISES_LAST_TICKS: u64 = 60;
pub const MOST_NOISES: usize = 64;
const TICKS_PER_SECOND: f64 = 60.0;
const CM_PER_METRE: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    Player,
    Creature,
    Thing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoiseMade {
    pub at: Location,
    pub loudness: Fx,
    pub carries_cm: Fx,
    pub by: Maker,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sensed {
    pub creature: String,
    pub sees_him_at: Option<Location>,
    pub hears: Option<NoiseMade>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Glance {
    pub level: String,
    pub tick: u64,
    pub noises: Vec<NoiseMade>,
    pub creatures: Vec<Sensed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hidden {
    Asleep,
    TooFar,
    BehindSomething,
    NotAhead,
    InAHidingSpot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sight {
    pub ahead: [i32; 2],
    pub cosine_squared: (u16, u16),
    pub reach_cm: i32,
    pub is_lit: bool,
    pub lights: Vec<String>,
    pub player: Location,
    pub away_cm: Fx,
    pub hidden: Option<Hidden>,
    pub notices_percent: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatureMind {
    pub id: String,
    pub name: String,
    pub at: Location,
    pub is_asleep: bool,
    pub does: String,
    pub why: String,
    pub goes_to: Option<Location>,
    pub way: Vec<Location>,
    pub is_cut_off: bool,
    pub sight: Sight,
    pub hears_to_cm: Fx,
    pub leaves_alone: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Seen,
    Heard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastKnown {
    pub at: Location,
    pub how: How,
    pub tick: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Watcher {
    pub minds: Option<Vec<CreatureMind>>,
    level: String,
    since: u64,
    tick: Option<u64>,
    last_known: BTreeMap<String, LastKnown>,
    heard: BTreeMap<String, (u64, NoiseMade)>,
    noises: VecDeque<(u64, NoiseMade)>,
}

impl Maker {
    pub fn name(self) -> &'static str {
        match self {
            Maker::Player => "the player",
            Maker::Creature => "a creature",
            Maker::Thing => "a thing",
        }
    }
}

impl How {
    pub fn name(self) -> &'static str {
        match self {
            How::Seen => "seen",
            How::Heard => "heard",
        }
    }
}

impl Hidden {
    pub fn why(self) -> &'static str {
        match self {
            Hidden::Asleep => "it sleeps",
            Hidden::TooFar => "too far for the light he stands in",
            Hidden::BehindSomething => "something is between",
            Hidden::NotAhead => "not where it looks",
            Hidden::InAHidingSpot => "he hides, and no light gives him away",
        }
    }
}

impl CreatureMind {
    pub fn title(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }

    pub fn is_called(&self, name: &str) -> bool {
        self.id == name || self.name == name
    }

    pub fn way_cm(&self) -> Fx {
        let mut long = Fx::ZERO;
        let mut from = self.at;
        for to in &self.way {
            long += distance(from, *to);
            from = *to;
        }
        long
    }

    fn sees(&self) -> String {
        let away = metres(self.sight.away_cm);
        match self.sight.hidden {
            None => format!(
                "the player, {away} away, noticed {}%",
                self.sight.notices_percent
            ),
            Some(Hidden::Asleep) => "nobody: it sleeps".to_string(),
            Some(hidden) => format!("nobody: the player is {away} away, {}", hidden.why()),
        }
    }

    fn light(&self) -> String {
        let reach = metres(Fx::from_int(self.sight.reach_cm));
        let lights = self.sight.lights.join(", ");
        match (self.sight.is_lit, lights.is_empty()) {
            (false, _) => format!("the player is in the dark, seen up to {reach}"),
            (true, true) => format!("the player is lit, seen up to {reach}"),
            (true, false) => format!("the player is lit by {lights}, seen up to {reach}"),
        }
    }

    fn goes(&self) -> String {
        let Some(to) = self.goes_to else {
            return "nowhere".to_string();
        };
        if self.is_cut_off {
            return format!("{}, but no way leads there now", place(to));
        }
        if self.way.is_empty() {
            return "nowhere: it is there".to_string();
        }
        format!("{}, {} to walk", place(to), metres(self.way_cm()))
    }
}

fn place(at: Location) -> String {
    let [x, y, z] = [at.x, at.y, at.z].map(|part| part.to_f64().round() as i64);
    format!("{x}, {y}, {z}")
}

fn metres(cm: Fx) -> String {
    format!("{:.1} m", cm.to_f64() / CM_PER_METRE)
}

fn seconds(ticks: u64) -> String {
    format!("{:.1} s", ticks as f64 / TICKS_PER_SECOND)
}

pub fn percent(share: Fx) -> i64 {
    (share.to_f64() * 100.0).round() as i64
}

impl NoiseMade {
    pub fn told(&self) -> String {
        format!(
            "a noise of {} at {}, {}% loud, heard up to {}",
            self.by.name(),
            place(self.at),
            percent(self.loudness),
            metres(self.carries_cm)
        )
    }
}

impl Watcher {
    pub fn look(&mut self, glance: Glance) {
        let is_later = self.tick.is_some_and(|tick| tick < glance.tick);
        if !is_later || self.level != glance.level {
            *self = Watcher {
                level: glance.level,
                since: glance.tick,
                minds: self.minds.take(),
                ..Watcher::default()
            };
        }
        let tick = glance.tick;
        self.tick = Some(tick);
        for sensed in glance.creatures {
            let heard_him = sensed.hears.filter(|noise| noise.by == Maker::Player);
            let seen = sensed.sees_him_at.map(|at| (at, How::Seen));
            let known = seen.or(heard_him.map(|noise| (noise.at, How::Heard)));
            if let Some((at, how)) = known {
                let known = LastKnown { at, how, tick };
                self.last_known.insert(sensed.creature.clone(), known);
            }
            if let Some(noise) = sensed.hears {
                self.heard.insert(sensed.creature, (tick, noise));
            }
        }
        self.noises
            .extend(glance.noises.into_iter().map(|noise| (tick, noise)));
        let is_old = |made: &(u64, NoiseMade)| tick - made.0 >= NOISES_LAST_TICKS;
        while self.noises.front().is_some_and(is_old) || self.noises.len() > MOST_NOISES {
            self.noises.pop_front();
        }
    }

    pub fn mind(&self, creature: &str) -> Option<&CreatureMind> {
        let mut minds = self.minds.iter().flatten();
        minds.find(|mind| mind.is_called(creature))
    }

    pub fn last_known(&self, creature: &str) -> Option<LastKnown> {
        self.last_known.get(creature).copied()
    }

    pub fn last_heard(&self, creature: &str) -> Option<(u64, NoiseMade)> {
        self.heard.get(creature).copied()
    }

    pub fn noises(&self) -> impl Iterator<Item = &(u64, NoiseMade)> {
        self.noises.iter()
    }

    pub fn ticks_since(&self, tick: u64) -> u64 {
        self.tick.unwrap_or(tick).saturating_sub(tick)
    }

    pub fn tells(&self, mind: &CreatureMind) -> Vec<(&'static str, String)> {
        let ago = |tick: u64| match self.ticks_since(tick) {
            0 => "now".to_string(),
            ticks => format!("{} ago", seconds(ticks)),
        };
        let watched = seconds(self.ticks_since(self.since));
        let nothing = |what: &str| format!("{what} in the {watched} it was watched");
        let hears = self.last_heard(&mind.id).map_or_else(
            || nothing("nothing"),
            |(tick, noise)| format!("{}, {}", noise.told(), ago(tick)),
        );
        let known = self.last_known(&mind.id).map_or_else(
            || nothing("never"),
            |known| {
                format!(
                    "{} at {}, {}",
                    known.how.name(),
                    place(known.at),
                    ago(known.tick)
                )
            },
        );
        let mut rows = vec![
            ("Does", mind.does.clone()),
            ("Why", mind.why.clone()),
            ("Goes to", mind.goes()),
            ("Sees", mind.sees()),
            ("Light", mind.light()),
            ("Heard last", hears),
            ("Player last known", known),
            ("Stands at", place(mind.at)),
        ];
        if !mind.leaves_alone.is_empty() {
            rows.push(("Leaves alone", mind.leaves_alone.join(", ")));
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIS_STEP: NoiseMade = NoiseMade {
        at: at(500),
        loudness: Fx::ONE,
        carries_cm: Fx::from_int(1_800),
        by: Maker::Player,
    };

    const fn at(x: i32) -> Location {
        Location::new(Fx::from_int(x), Fx::ZERO, Fx::ZERO)
    }

    fn glance(tick: u64, sees_him_at: Option<Location>, hears: Option<NoiseMade>) -> Glance {
        Glance {
            level: "levels/a.level.json".to_string(),
            tick,
            noises: hears.into_iter().collect(),
            creatures: vec![Sensed {
                creature: "it".to_string(),
                sees_him_at,
                hears,
            }],
        }
    }

    #[test]
    fn it_remembers_where_the_player_was_seen_or_heard_last() {
        let mut watcher = Watcher::default();
        watcher.look(glance(5, Some(at(100)), Some(HIS_STEP)));
        let seen = watcher.last_known("it").unwrap();
        assert_eq!((seen.at, seen.how, seen.tick), (at(100), How::Seen, 5));
        watcher.look(glance(6, None, Some(HIS_STEP)));
        watcher.look(glance(9, None, None));
        let heard = watcher.last_known("it").unwrap();
        assert_eq!((heard.at, heard.how), (at(500), How::Heard));
        assert_eq!(watcher.ticks_since(heard.tick), 3);
        let thing = NoiseMade {
            at: at(900),
            by: Maker::Thing,
            ..HIS_STEP
        };
        watcher.look(glance(10, None, Some(thing)));
        assert_eq!(watcher.last_known("it"), Some(heard));
        assert_eq!(watcher.last_heard("it"), Some((10, thing)));
    }

    #[test]
    fn a_noise_is_kept_for_a_second_and_never_too_many() {
        let mut watcher = Watcher::default();
        watcher.look(glance(1, None, Some(HIS_STEP)));
        watcher.look(glance(NOISES_LAST_TICKS, None, None));
        assert_eq!(watcher.noises().count(), 1);
        watcher.look(glance(NOISES_LAST_TICKS + 1, None, None));
        assert_eq!(watcher.noises().count(), 0);
        let loud = Glance {
            noises: vec![HIS_STEP; MOST_NOISES * 2],
            ..glance(100, None, None)
        };
        watcher.look(loud);
        assert_eq!(watcher.noises().count(), MOST_NOISES);
    }

    #[test]
    fn a_new_level_or_an_earlier_tick_forgets_what_was_before() {
        let elsewhere = |tick: u64| Glance {
            level: "levels/b.level.json".to_string(),
            ..glance(tick, None, None)
        };
        for next in [elsewhere(6), glance(0, None, None), glance(5, None, None)] {
            let mut watcher = Watcher::default();
            watcher.look(glance(5, Some(at(100)), Some(HIS_STEP)));
            watcher.look(next);
            assert_eq!(watcher.last_known("it"), None);
            assert_eq!(watcher.last_heard("it"), None);
            assert_eq!(watcher.noises().count(), 0);
        }
    }
}
