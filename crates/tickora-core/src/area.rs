use crate::fx::Fx;
use crate::hash::StateHasher;
use crate::noise::Location;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AreaBox {
    pub min: Location,
    pub max: Location,
}

impl AreaBox {
    pub const fn new(min: Location, max: Location) -> AreaBox {
        AreaBox { min, max }
    }

    pub fn contains(&self, at: &Location) -> bool {
        let within = |low: Fx, value: Fx, high: Fx| low <= value && value < high;
        within(self.min.x, at.x, self.max.x)
            && within(self.min.y, at.y, self.max.y)
            && within(self.min.z, at.z, self.max.z)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fade {
    from: Fx,
    to: Fx,
    elapsed: u32,
    ticks: u32,
}

impl Fade {
    pub const fn settled(value: Fx) -> Fade {
        Fade {
            from: value,
            to: value,
            elapsed: 0,
            ticks: 0,
        }
    }

    pub fn aim(&mut self, to: Fx, ticks: u32) {
        if to == self.to {
            return;
        }
        *self = if ticks == 0 {
            Fade::settled(to)
        } else {
            Fade {
                from: self.value(),
                to,
                elapsed: 0,
                ticks,
            }
        };
    }

    pub fn step(&mut self) {
        if self.is_settled() {
            return;
        }
        self.elapsed += 1;
        if self.elapsed == self.ticks {
            *self = Fade::settled(self.to);
        }
    }

    pub fn value(&self) -> Fx {
        if self.is_settled() {
            return self.to;
        }
        let share = Fx::from_ratio(i64::from(self.elapsed), i64::from(self.ticks));
        self.from + (self.to - self.from) * share
    }

    pub const fn target(&self) -> Fx {
        self.to
    }

    pub const fn is_settled(&self) -> bool {
        self.ticks == 0
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        self.from.hash_into(hasher);
        self.to.hash_into(hasher);
        hasher.write_u32(self.elapsed);
        hasher.write_u32(self.ticks);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exposure {
    pub exposure: Fx,
    pub white_point: Fx,
    pub fade_ticks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExposureArea {
    pub volume: AreaBox,
    pub priority: i32,
    pub settings: Exposure,
}

fn settings_at<'a>(at: &Location, level: &'a Exposure, areas: &'a [ExposureArea]) -> &'a Exposure {
    areas
        .iter()
        .filter(|area| area.volume.contains(at))
        .reduce(|best, area| {
            if area.priority > best.priority {
                area
            } else {
                best
            }
        })
        .map_or(level, |area| &area.settings)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExposureState {
    exposure: Fade,
    white_point: Fade,
}

impl ExposureState {
    pub fn settled(at: &Location, level: &Exposure, areas: &[ExposureArea]) -> ExposureState {
        let settings = settings_at(at, level, areas);
        ExposureState {
            exposure: Fade::settled(settings.exposure),
            white_point: Fade::settled(settings.white_point),
        }
    }

    pub fn step(&mut self, at: &Location, level: &Exposure, areas: &[ExposureArea]) {
        let settings = settings_at(at, level, areas);
        self.exposure.aim(settings.exposure, settings.fade_ticks);
        self.white_point
            .aim(settings.white_point, settings.fade_ticks);
        self.exposure.step();
        self.white_point.step();
    }

    pub fn exposure(&self) -> Fx {
        self.exposure.value()
    }

    pub fn white_point(&self) -> Fx {
        self.white_point.value()
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        self.exposure.hash_into(hasher);
        self.white_point.hash_into(hasher);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(value: i32) -> Fx {
        Fx::from_int(value)
    }

    fn at(x: i32, y: i32, z: i32) -> Location {
        Location::new(fx(x), fx(y), fx(z))
    }

    fn cube(low: i32, high: i32) -> AreaBox {
        AreaBox::new(at(low, low, low), at(high, high, high))
    }

    fn settings(exposure: i32, fade_ticks: u32) -> Exposure {
        Exposure {
            exposure: fx(exposure),
            white_point: fx(10 + exposure),
            fade_ticks,
        }
    }

    fn area(volume: AreaBox, priority: i32, settings: Exposure) -> ExposureArea {
        ExposureArea {
            volume,
            priority,
            settings,
        }
    }

    fn digest(write: impl Fn(&mut StateHasher)) -> u64 {
        let mut hasher = StateHasher::new();
        write(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn a_box_holds_its_low_faces_and_not_its_high_ones() {
        let volume = cube(0, 100);
        assert!(volume.contains(&at(50, 50, 50)));
        assert!(volume.contains(&at(0, 0, 0)));
        assert!(volume.contains(&at(0, 50, 99)));
        for outside in [
            at(100, 50, 50),
            at(50, 100, 50),
            at(50, 50, 100),
            at(100, 100, 100),
            at(-1, 50, 50),
        ] {
            assert!(!volume.contains(&outside), "{outside:?}");
        }
        let edge = Location::new(fx(100) - Fx::EPSILON, fx(0), fx(0));
        assert!(volume.contains(&edge));
    }

    #[test]
    fn touching_boxes_never_both_hold_a_point() {
        let left = AreaBox::new(at(0, 0, 0), at(100, 100, 100));
        let right = AreaBox::new(at(100, 0, 0), at(200, 100, 100));
        for x in 0..200 {
            let point = at(x, 40, 40);
            assert!(left.contains(&point) != right.contains(&point), "{x}");
        }
    }

    #[test]
    fn an_inverted_or_flat_box_holds_nothing() {
        assert!(!cube(100, 0).contains(&at(50, 50, 50)));
        assert!(!cube(50, 50).contains(&at(50, 50, 50)));
    }

    #[test]
    fn a_fade_hits_its_start_middle_and_end_exactly() {
        let mut fade = Fade::settled(fx(1));
        fade.aim(fx(3), 90);
        assert_eq!(fade.value(), fx(1));
        for _ in 0..45 {
            fade.step();
        }
        assert_eq!(fade.value(), fx(2));
        for _ in 45..90 {
            fade.step();
        }
        assert_eq!(fade.value(), fx(3));
        assert!(fade.is_settled());
        fade.step();
        assert_eq!(fade.value(), fx(3));
    }

    #[test]
    fn reversing_halfway_never_jumps_more_than_a_ticks_share() {
        let mut fade = Fade::settled(fx(1));
        let share = Fx::from_ratio(2, 30) + Fx::from_raw(4);
        let mut previous = fade.value();
        for tick in 0..90 {
            match tick {
                0 => fade.aim(fx(3), 30),
                13 => fade.aim(fx(1), 30),
                21 => fade.aim(fx(3), 30),
                _ => {}
            }
            assert_eq!(fade.value(), previous);
            fade.step();
            assert!((fade.value() - previous).abs() <= share, "{tick}");
            previous = fade.value();
        }
        assert_eq!(previous, fx(3));
    }

    #[test]
    fn aiming_at_the_same_target_keeps_the_fade_running() {
        let mut fade = Fade::settled(fx(0));
        for _ in 0..10 {
            fade.aim(fx(5), 10);
            fade.step();
        }
        assert_eq!(fade, Fade::settled(fx(5)));
    }

    #[test]
    fn zero_ticks_jumps_at_once() {
        let mut fade = Fade::settled(fx(1));
        fade.aim(fx(4), 60);
        fade.step();
        fade.aim(fx(2), 0);
        assert_eq!(fade, Fade::settled(fx(2)));
        assert_eq!(fade.target(), fx(2));
    }

    #[test]
    fn a_finished_fade_hashes_like_one_that_never_moved() {
        let mut fade = Fade::settled(fx(1));
        fade.aim(fx(2), 3);
        let moving = digest(|hasher| fade.hash_into(hasher));
        for _ in 0..3 {
            fade.step();
        }
        let done = digest(|hasher| fade.hash_into(hasher));
        assert_ne!(moving, done);
        assert_eq!(
            done,
            digest(|hasher| Fade::settled(fx(2)).hash_into(hasher))
        );
    }

    #[test]
    fn the_highest_priority_wins_and_ties_go_to_the_first() {
        let level = settings(1, 10);
        let areas = [
            area(cube(0, 100), 0, settings(2, 10)),
            area(cube(0, 100), 5, settings(3, 10)),
            area(cube(0, 100), 5, settings(4, 10)),
            area(cube(0, 10), 9, settings(5, 10)),
        ];
        let chosen = |point: Location| ExposureState::settled(&point, &level, &areas).exposure();
        assert_eq!(chosen(at(50, 50, 50)), fx(3));
        assert_eq!(chosen(at(5, 5, 5)), fx(5));
        assert_eq!(chosen(at(500, 0, 0)), fx(1));
    }

    #[test]
    fn entering_uses_the_areas_time_and_leaving_the_levels() {
        let level = settings(1, 20);
        let areas = [area(cube(0, 100), 0, settings(3, 10))];
        let (inside, outside) = (at(50, 50, 50), at(-50, 50, 50));
        let mut state = ExposureState::settled(&outside, &level, &areas);
        for _ in 0..9 {
            state.step(&inside, &level, &areas);
        }
        assert_ne!(state.exposure(), fx(3));
        state.step(&inside, &level, &areas);
        assert_eq!((state.exposure(), state.white_point()), (fx(3), fx(13)));
        for _ in 0..19 {
            state.step(&outside, &level, &areas);
        }
        assert_ne!(state.exposure(), fx(1));
        state.step(&outside, &level, &areas);
        assert_eq!((state.exposure(), state.white_point()), (fx(1), fx(11)));
    }

    #[test]
    fn a_state_starts_settled_where_it_stands() {
        let level = settings(1, 20);
        let areas = [area(cube(0, 100), 0, settings(3, 10))];
        let inside = at(50, 50, 50);
        let start = ExposureState::settled(&inside, &level, &areas);
        let mut state = start;
        state.step(&inside, &level, &areas);
        assert_eq!(state, start);
        assert_eq!(state.exposure(), fx(3));
        let elsewhere = ExposureState::settled(&at(-1, 0, 0), &level, &areas);
        assert_ne!(
            digest(|hasher| state.hash_into(hasher)),
            digest(|hasher| elsewhere.hash_into(hasher))
        );
    }
}
