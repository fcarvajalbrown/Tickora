use std::path::PathBuf;
use std::process::Command as Process;

use starter_game::cellar::Cellar;
use starter_game::look::{self, Eye};
use tickora_app::Place;
use tickora_core::sim::Runner;
use tickora_render::{AdapterChoice, Display, Image, Renderer, Scene3, ViewMode};

const SEED: u64 = 1;
const LEVEL: &str = "mirror_room";
const SIZE: (u32, u32) = (960, 540);
const MIRROR_X: f64 = 596.0;
const LAMP: [f64; 3] = [80.0, 380.0, 176.0];
const EYE: [f64; 3] = [220.0, 300.0, 165.0];
const AROUND_THE_LAMP: i32 = 24;

fn room() -> Runner<Cellar> {
    let cellar = Cellar::at(SEED, Place::named(LEVEL)).unwrap_or_else(|error| panic!("{error}"));
    Runner::new(cellar, SEED)
}

fn from(at: [f64; 3], yaw: f64, pitch: f64) -> Scene3 {
    let eye = Eye {
        at,
        yaw,
        pitch,
        movement: 1.0,
    };
    let mut scene = look::scene(room().sim(), 90, eye);
    scene.post.grain = 0.0;
    scene
}

fn draw(scene: &Scene3, mirrors: bool) -> Image {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let (width, height) = SIZE;
    let display = Display {
        mirrors,
        ..Display::default()
    };
    renderer
        .render3(scene, &scene.camera, ViewMode::Lit, &display, width, height)
        .unwrap()
        .0
}

fn keep(image: &Image, name: &str) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mirror-room");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{name}.png"));
    std::fs::write(file, image.to_png().unwrap()).unwrap();
}

fn brightest_near(image: &Image, [x, y]: [f64; 2]) -> u8 {
    let mut most = 0;
    for down in -AROUND_THE_LAMP..=AROUND_THE_LAMP {
        for across in -AROUND_THE_LAMP..=AROUND_THE_LAMP {
            let (column, row) = (x as i32 + across, y as i32 + down);
            let at = (row as u32 * image.width + column as u32) as usize * 4;
            most = most.max(image.pixels[at + 1]);
        }
    }
    most
}

#[test]
fn the_mirror_on_the_wall_shows_the_lamp_opposite() {
    let scene = from(EYE, 0.0, 0.0);
    let (width, height) = SIZE;
    let [_, y, z] = LAMP;
    let behind = [2.0 * MIRROR_X - LAMP[0], y, z, 1.0];
    let clip = scene.camera.view_projection(width, height).apply(behind);
    let place = [
        (0.5 + 0.5 * clip[0] / clip[3]) * f64::from(width),
        (0.5 - 0.5 * clip[1] / clip[3]) * f64::from(height),
    ];
    let (with, without) = (draw(&scene, true), draw(&scene, false));
    keep(&with, "from_the_start");
    keep(&without, "mirrors_switched_off");
    let (lamp, dull) = (
        brightest_near(&with, place),
        brightest_near(&without, place),
    );
    assert!(lamp > 200, "{lamp} at {place:?}");
    assert!(dull < lamp - 60, "{dull} {lamp}");
}

#[test]
fn the_mirrors_are_drawn_from_near_and_far_and_aslant() {
    for (name, at, yaw, pitch) in [
        ("close_to_the_dirty_mirror", [520.0, 340.0, 165.0], 0.0, 0.0),
        ("along_the_wall", [470.0, 520.0, 165.0], -40.0, 0.0),
        ("the_clean_mirror", [330.0, 190.0, 165.0], -80.0, -4.0),
        ("both_mirrors", [240.0, 420.0, 165.0], -46.0, -2.0),
        ("the_lamp_itself", [420.0, 300.0, 165.0], 180.0, 0.0),
    ] {
        let image = draw(&from(at, yaw, pitch), true);
        keep(&image, name);
        let brightest = image.pixels.chunks_exact(4).map(|it| it[0]).max();
        assert!(brightest > Some(60), "{name}: {brightest:?}");
    }
}

#[test]
fn the_scenario_of_the_mirror_room_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/mirror_room.json"])
        .output()
        .expect("the scenario runner starts");
    let said = [run.stdout, run.stderr].map(|text| String::from_utf8_lossy(&text).into_owned());
    assert!(run.status.success(), "{}", said.concat());
}
