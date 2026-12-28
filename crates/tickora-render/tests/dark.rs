use std::fs;
use std::path::{Path, PathBuf};

use tickora_render::{Image, Tolerance, compare_brightened, golden};

const STRENGTHS: [f64; 3] = [1.5, 2.2, 3.0];
const PRESETS: [Tolerance; 3] = [Tolerance::LOW, Tolerance::MEDIUM, Tolerance::HIGH];
const PAINTED_BELOW: u8 = 16;

fn goldens() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/goldens")
}

fn creature_in_the_dark() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pictures/creature_in_the_dark")
}

fn picture(path: &Path) -> Image {
    Image::from_png(&fs::read(path).unwrap()).unwrap()
}

fn folders() -> Vec<PathBuf> {
    let inside = |folder: PathBuf| {
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
    };
    inside(goldens()).flat_map(inside).collect()
}

fn painted_black(image: &Image, below: u8) -> (Image, f64) {
    let mut painted = image.clone();
    let mut count = 0usize;
    for pixel in painted.pixels.chunks_exact_mut(4) {
        if pixel[..3].iter().all(|channel| *channel < below) {
            pixel[..3].fill(0);
            count += 1;
        }
    }
    let share = count as f64 * 4.0 / image.pixels.len() as f64;
    (painted, share)
}

#[test]
fn a_creature_painted_over_in_the_dark_is_seen_at_every_strength() {
    let golden = picture(&creature_in_the_dark().join("windows_dx12.png"));
    let (painted, share) = painted_black(&golden, PAINTED_BELOW);
    assert!((share - 0.632).abs() < 0.001, "{share}");
    for tolerance in PRESETS {
        for power in STRENGTHS {
            let seen = compare_brightened(&painted, &golden, &tolerance, power).unwrap();
            assert!(!seen.passed, "power {power}: {tolerance:?}");
        }
    }
}

#[test]
fn a_picture_check_fails_on_a_creature_painted_over_in_the_dark() {
    let folder = creature_in_the_dark();
    let golden = picture(&folder.join("windows_dx12.png"));
    let (painted, _) = painted_black(&golden, PAINTED_BELOW);
    for tolerance in PRESETS {
        let passes = |image: &Image, tolerance: &Tolerance| {
            let seen = golden::check(image, &folder, "windows_dx12", tolerance);
            seen.unwrap().passed()
        };
        let blind = Tolerance {
            sees_dark: false,
            ..tolerance
        };
        assert!(passes(&golden, &tolerance));
        assert!(!passes(&painted, &tolerance), "{tolerance:?}");
        assert!(passes(&painted, &blind), "{tolerance:?}");
    }
}

#[test]
fn a_picture_check_passes_the_pictures_of_the_other_system() {
    let mut wrong = Vec::new();
    for folder in folders() {
        for (own, other) in [
            ("windows_dx12", "linux_vulkan"),
            ("linux_vulkan", "windows_dx12"),
        ] {
            let image = picture(&folder.join(format!("{own}.png")));
            let seen = golden::check(&image, &folder, other, &Tolerance::LOW).unwrap();
            if !seen.passed() {
                wrong.push(format!("{}: {seen:?}", folder.display()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_pictures_of_both_systems_still_match_at_every_strength() {
    let mut pairs = 0;
    let mut wrong = Vec::new();
    for folder in folders() {
        let windows = picture(&folder.join("windows_dx12.png"));
        let linux = picture(&folder.join("linux_vulkan.png"));
        pairs += 1;
        for power in STRENGTHS {
            for (one, other) in [(&windows, &linux), (&linux, &windows)] {
                let seen = compare_brightened(one, other, &Tolerance::LOW, power).unwrap();
                if !seen.passed {
                    wrong.push(format!("{} at {power}: {seen:?}", folder.display()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(pairs, 50);
}

#[test]
fn a_strength_that_is_no_brightening_is_refused() {
    let golden = picture(&goldens().join("mine/monster/windows_dx12.png"));
    for power in [0.0, 0.9, f64::NAN, f64::INFINITY] {
        assert!(compare_brightened(&golden, &golden, &Tolerance::LOW, power).is_err());
    }
}
