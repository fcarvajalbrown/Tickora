mod support;

use support::{CLAP, RATE, TONE, heard_from, left, listen, loudness_db, only_the_echo, percent};
use tickora_audio::Echo;
use tickora_audio::listen::decay::ring_seconds;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;

const PINNED: u64 = 11_607_901_913_602_319_555;

fn room(ring_ms: u32) -> Echo {
    Echo {
        ring_ms,
        dullness: Fx::ZERO,
        amount: Fx::ONE,
        delay_ms: 10,
        fade_ms: 1_000,
    }
}

fn clap_in(echo: Echo, ticks: usize) -> Vec<f64> {
    let world = heard_from(CLAP, 300);
    let dry = listen(&world, ticks, |_| None);
    only_the_echo(&listen(&world, ticks, |_| Some(echo)), &dry)
}

#[test]
fn an_echo_falls_by_sixty_decibels_in_the_time_the_zone_asks_for() {
    for (ring_ms, ticks) in [(600, 120), (1_500, 240), (3_000, 480)] {
        let measured = ring_seconds(&clap_in(room(ring_ms), ticks)).unwrap();
        let asked = f64::from(ring_ms) / 1000.0;
        assert!(
            (measured / asked - 1.0).abs() < 0.1,
            "asked for {asked} s, measured {measured} s"
        );
    }
}

#[test]
fn a_dull_room_rings_for_less_time_than_a_bright_one() {
    let dull = Echo {
        dullness: Fx::ONE,
        ..room(1_500)
    };
    let [bright, dull] = [room(1_500), dull].map(|echo| ring_seconds(&clap_in(echo, 240)).unwrap());
    assert!(dull < bright * 0.8, "{dull} {bright}");
}

#[test]
fn the_same_clap_rings_inside_the_zone_and_not_outside() {
    let world = heard_from(CLAP, 300);
    let half_a_second_later = RATE / 2..RATE * 6 / 10;
    let outside = left(&listen(&world, 60, |_| None));
    let inside = left(&listen(&world, 60, |_| Some(room(1_500))));
    assert_eq!(
        loudness_db(&outside[half_a_second_later.clone()]),
        f64::NEG_INFINITY
    );
    let tail = loudness_db(&inside[half_a_second_later]);
    assert!((-70.0..-30.0).contains(&tail), "{tail}");
}

#[test]
fn what_is_far_away_is_heard_more_through_its_echo() {
    let echo_against_sound = |away_cm: i32| {
        let world = heard_from(CLAP, away_cm);
        let dry = listen(&world, 60, |_| None);
        let echo = only_the_echo(&listen(&world, 60, |_| Some(room(800))), &dry);
        loudness_db(&echo) - loudness_db(&left(&dry))
    };
    let (near, far) = (echo_against_sound(100), echo_against_sound(1_800));
    assert!(far > near + 3.0, "{near} {far}");
}

#[test]
fn walking_through_the_edge_changes_the_echo_smoothly_and_leaves_nothing_behind() {
    let world = heard_from(TONE, 300);
    let (comes_in, goes_out, ends) = (60, 300, 420);
    let dry = listen(&world, ends, |_| None);
    let heard = listen(&world, ends, |tick| {
        (comes_in..goes_out).contains(&tick).then(|| room(1_000))
    });
    let echo = only_the_echo(&heard, &dry);
    let at = |tick: usize| tick * RATE / 60;
    assert!(echo[..at(comes_in)].iter().all(|sample| *sample == 0.0));
    assert!(echo[at(goes_out + 60)..].iter().all(|it| *it == 0.0));

    let strength = |samples: &[f64]| 10_f64.powf(loudness_db(samples) / 20.0);
    let steady = &echo[at(240)..at(300)];
    let settled = strength(steady);
    assert!(settled > 0.001, "{settled}");
    let windows: Vec<f64> = echo.chunks(RATE / 20).map(strength).collect();
    let step = |pair: &[f64]| (pair[1] - pair[0]).abs();
    let largest = windows.windows(2).map(step).fold(0.0, f64::max);
    assert!(largest < settled / 4.0, "{largest} of {settled}");

    let jump = |samples: &[f64]| samples.windows(2).map(step).fold(0.0, f64::max);
    let (moving, still) = (jump(&echo), jump(steady));
    assert!(moving < still * 1.5, "{moving} {still}");
}

#[test]
fn the_sound_of_an_echo_is_the_same_on_every_system() {
    let world = heard_from(CLAP, 300);
    let mut hasher = StateHasher::new();
    let echo = |tick: usize| {
        Some(Echo {
            dullness: percent(30),
            ..room(if tick < 30 { 700 } else { 1_900 })
        })
    };
    for [left, right] in listen(&world, 120, echo) {
        hasher.write_i32(left);
        hasher.write_i32(right);
    }
    assert_eq!(hasher.finish(), PINNED);
}
