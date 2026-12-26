use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_play::seeker::{Act, Did};
use tickora_play::senses::{self, arriving};
use tickora_play::{
    Body, Cell, Ear, Grid, Legend, Place, Seeker, SeekerTuning, SensesTuning, Sound, Tile,
};

const CELLS: [Cell; 2] = [Cell::wall(b'#'), Cell::open(b'.')];
const GALLERY: &str = "\
############
#..........#
####.#######
####.#######
####.#######
############";

const SENSES: SensesTuning = SensesTuning {
    hears_to_cm: 2_400,
    acts_above: 10,
    exact_above: 60,
    listens_better: 400,
    runs_duller: 50,
    misplaced_by_one_in: 8,
    feels_lit_cm: 1_500,
    feels_dark_cm: 240,
    sure_within_cm: 500,
};
const TUNING: SeekerTuning = SeekerTuning {
    senses: SENSES,
    prowl_cm_per_tick: Fx::from_int(4),
    search_cm_per_tick: Fx::from_int(5),
    hunt_cm_per_tick: Fx::from_int(5),
    stride_cm: 160,
    catch_cm: 110,
    notice_full: 30,
    notice_fades: 2,
    stands_for_a_glimpse_every: 600,
    rear_ticks: 45,
    knock_ticks: 60,
    knocks: 3,
    listen_ticks: 90,
    give_up_ticks: 2_400,
    spread_every: 30,
    draws_among: 4,
    rears_again_after: u32::MAX,
    knocks_on_its_rounds: true,
    mild_after_search: 0,
    breath_rests: 0,
    quiet_on_its_rounds: (0, 0),
    hush_before_a_knock: (0, 0),
    skips_stops_percent: 0,
    sweep_spots: 2,
    stay_tiles: 3,
    stay_ticks: 1_800,
    leave_tiles: 8,
};
const CREEP: u32 = 8;
const WALK: u32 = 25;

struct Trial {
    grid: Grid,
    seeker: Seeker,
    at: Location,
    tuning: SeekerTuning,
}

impl Trial {
    fn new(seed: u64) -> Trial {
        let legend = Legend::new(&CELLS, b'#', 300).unwrap();
        let grid = Grid::parse(legend, GALLERY).unwrap();
        let start = Tile::new(1, 1);
        Trial {
            at: grid.centre(start),
            seeker: Seeker::at(start, Rng::new(seed, 7)),
            tuning: TUNING,
            grid,
        }
    }

    fn tick(&mut self, body: Body, sounds: &[Sound]) -> Did {
        let felt = senses::feel(
            &SENSES,
            &self.grid,
            self.at,
            self.seeker.ear(),
            body,
            sounds,
            &mut self.seeker.dice,
        );
        let did = self
            .seeker
            .step(&self.tuning, &self.grid, self.at, felt, None);
        self.at = did.to;
        did
    }

    fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        self.seeker.hash_into(&mut hasher);
        hasher.finish()
    }

    fn dark_at(&self, row: i32, column: i32) -> Body {
        Body {
            at: self.grid.centre(Tile::new(row, column)),
            lit: false,
        }
    }

    fn until(&mut self, body: Body, act: Act, most: u32) {
        for _ in 0..most {
            if self.seeker.act == act {
                return;
            }
            self.tick(body, &[]);
        }
        panic!("it never came to {}", act.name());
    }
}

#[test]
fn it_never_listens_without_three_knocks_first() {
    let mut trial = Trial::new(3);
    let far = trial.dark_at(5, 11);
    let mut knocks = 0;
    let mut listens = 0;
    let mut before = trial.seeker.act;
    for _ in 0..6_000 {
        let did = trial.tick(far, &[]);
        knocks += u32::from(did.knocked);
        let now = trial.seeker.act;
        if now == Act::Listen && before != Act::Listen {
            assert_eq!(knocks, 3);
            knocks = 0;
            listens += 1;
        }
        before = now;
    }
    assert!(listens >= 3, "it listened {listens} times");
}

#[test]
fn hearing_is_one_sum_of_loudness_distance_and_the_ear() {
    assert!(arriving(&SENSES, Ear::Plain, CREEP, 0) <= SENSES.acts_above);
    assert!(arriving(&SENSES, Ear::Listening, CREEP, 900) > SENSES.acts_above);
    assert!(arriving(&SENSES, Ear::Listening, CREEP, 1_700) <= SENSES.acts_above);
    assert!(arriving(&SENSES, Ear::Plain, WALK, 1_300) > SENSES.acts_above);
    assert!(arriving(&SENSES, Ear::Plain, WALK, 1_500) <= SENSES.acts_above);
    assert!(arriving(&SENSES, Ear::Running, WALK, 300) <= arriving(&SENSES, Ear::Plain, WALK, 300));
}

#[test]
fn a_still_quarry_in_the_dark_beside_its_way_is_passed() {
    let mut trial = Trial::new(5);
    let hidden = trial.dark_at(3, 4);
    let far_end = Sound {
        at: trial.grid.centre(Tile::new(1, 6)),
        loudness: 70,
    };
    trial.tick(hidden, &[far_end]);
    assert_eq!(trial.seeker.act, Act::Answer);
    for _ in 0..2_000 {
        trial.tick(hidden, &[]);
        assert!(!trial.seeker.sure);
        if trial.seeker.act == Act::Listen {
            break;
        }
    }
    assert_eq!(trial.seeker.act, Act::Listen);
    assert_eq!(trial.grid.tile_of(trial.at), Tile::new(1, 6));
}

#[test]
fn creeping_is_heard_only_while_it_listens() {
    let mut trial = Trial::new(9);
    let hidden = trial.dark_at(4, 4);
    let creep = Sound {
        at: trial.grid.centre(Tile::new(1, 4)),
        loudness: CREEP,
    };
    trial.until(hidden, Act::Knock, 10);
    trial.tick(hidden, &[creep]);
    assert_eq!(trial.seeker.act, Act::Knock);
    trial.until(hidden, Act::Listen, 100);
    trial.tick(hidden, &[creep]);
    assert_eq!(trial.seeker.act, Act::Answer);
    assert!(!trial.seeker.sure);
}

#[test]
fn a_noise_near_it_makes_it_rear_and_it_cannot_catch_before() {
    let mut trial = Trial::new(11);
    let beside = trial.dark_at(1, 2);
    let step = Sound {
        at: beside.at,
        loudness: WALK,
    };
    let did = trial.tick(trial.dark_at(4, 4), &[step]);
    assert!(did.reared);
    assert_eq!(trial.seeker.act, Act::Rear);
    let mut waited = 0;
    while !trial.seeker.may_catch() {
        assert!(
            !trial
                .seeker
                .catches(&TUNING, &trial.grid, trial.at, trial.at)
        );
        trial.tick(trial.dark_at(4, 4), &[step]);
        waited += 1;
        assert!(waited <= TUNING.rear_ticks + 1);
    }
    assert!(waited >= TUNING.rear_ticks);
}

#[test]
fn losing_it_begins_a_search_that_ends_by_itself() {
    let mut trial = Trial::new(13);
    let gone = trial.dark_at(5, 11);
    let step = Sound {
        at: trial.grid.centre(Tile::new(1, 5)),
        loudness: WALK,
    };
    trial.tick(gone, &[step]);
    let mut gave_up = false;
    let mut searched = false;
    for _ in 0..4_000 {
        let did = trial.tick(gone, &[]);
        searched |= trial.seeker.searches();
        gave_up |= did.gave_up;
        if gave_up {
            break;
        }
    }
    assert!(searched && gave_up);
    assert!(!trial.seeker.searches());
    assert!(trial.seeker.belief.is_empty());
}

#[test]
fn where_an_unsensed_quarry_stands_changes_nothing_in_the_mind() {
    let mut one = Trial::new(17);
    let mut other = Trial::new(17);
    for _ in 0..600 {
        one.tick(one.dark_at(5, 11), &[]);
        other.tick(other.dark_at(5, 0), &[]);
        assert_eq!(one.hash(), other.hash());
        assert_eq!(one.at, other.at);
    }
}

#[test]
fn a_saved_mind_goes_on_as_the_one_it_was_copied_from() {
    let mut trial = Trial::new(19);
    let far = trial.dark_at(5, 11);
    for _ in 0..500 {
        trial.tick(far, &[]);
    }
    let mut copy = Trial {
        grid: trial.grid.clone(),
        seeker: trial.seeker.clone(),
        at: trial.at,
        tuning: trial.tuning,
    };
    for _ in 0..500 {
        trial.tick(far, &[]);
        copy.tick(far, &[]);
    }
    assert_eq!(trial.hash(), copy.hash());
}

#[test]
fn no_breath_comes_soon_after_the_last_and_no_catch_without_one() {
    let mut trial = Trial::new(23);
    trial.tuning.breath_rests = 600;
    trial.tuning.rears_again_after = 150;
    let mut last_breath = None;
    let mut breaths = 0;
    for tick in 0..20_000_u32 {
        let steps = tick % 700 < 240;
        let gone = trial.dark_at(5, 11);
        let step = Sound {
            at: trial.grid.centre(Tile::new(4, 4)),
            loudness: 70,
        };
        let did = trial.tick(
            gone,
            if steps {
                std::slice::from_ref(&step)
            } else {
                &[]
            },
        );
        if did.reared {
            assert!(last_breath.is_none_or(|last| tick - last >= 600));
            last_breath = Some(tick);
            breaths += 1;
        }
        if trial.seeker.may_catch() {
            assert!(last_breath.is_some());
        }
        if last_breath != Some(tick) && trial.seeker.act == Act::Rear {
            assert!(tick - last_breath.unwrap() <= trial.tuning.rear_ticks);
        }
    }
    assert!(breaths >= 3, "{breaths} breaths");
}

#[test]
fn its_touch_stays_light_for_a_while_after_a_search() {
    let mut trial = Trial::new(13);
    trial.tuning.mild_after_search = 300;
    let gone = trial.dark_at(5, 11);
    let step = Sound {
        at: trial.grid.centre(Tile::new(1, 5)),
        loudness: WALK,
    };
    trial.tick(gone, &[step]);
    while !trial.tick(gone, &[]).gave_up {}
    let mut light = 0;
    while trial.seeker.touches_lightly() {
        trial.tick(gone, &[]);
        light += 1;
    }
    assert_eq!(light, 300);
}

#[test]
fn on_its_rounds_it_is_quiet_for_a_drawn_time_between_knockings() {
    let mut trial = Trial::new(29);
    trial.tuning.quiet_on_its_rounds = (900, 2_400);
    let far = trial.dark_at(5, 11);
    let mut begins = Vec::new();
    let mut before = trial.seeker.act;
    for tick in 0..30_000_u32 {
        trial.tick(far, &[]);
        if trial.seeker.act == Act::Knock && before != Act::Knock {
            begins.push(tick);
        }
        before = trial.seeker.act;
    }
    let gaps: Vec<u32> = begins.windows(2).map(|two| two[1] - two[0]).collect();
    assert!(gaps.len() >= 8);
    assert!(
        gaps.iter().all(|gap| (900..=2_402).contains(gap)),
        "{gaps:?}"
    );
    assert!(gaps.iter().max().unwrap() - gaps.iter().min().unwrap() > 300);
}
