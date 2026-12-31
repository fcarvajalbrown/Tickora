use std::path::PathBuf;
use std::process::Command as Process;

use starter_game::cellar::Cellar;
use starter_game::look::{self, Eye};
use tickora_app::Place;
use tickora_core::sim::Runner;
use tickora_render::{AdapterChoice, Display, Image, Material, Renderer, Scene3, ViewMode};

const SEED: u64 = 1;
const LEVEL: &str = "glass_room";
const SIZE: (u32, u32) = (960, 540);
const GLASS: [&str; 3] = ["glass", "bottle_glass", "dirty_glass"];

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
    let mut scene = look::scene(room().sim(), 0, eye);
    scene.post.grain = 0.0;
    scene
}

fn draw(scene: &Scene3) -> Image {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let (width, height) = SIZE;
    let display = Display::default();
    renderer
        .render3(scene, &scene.camera, ViewMode::Lit, &display, width, height)
        .unwrap()
        .0
}

fn keep(image: &Image, name: &str) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("glass-room");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{name}.png"));
    std::fs::write(file, image.to_png().unwrap()).unwrap();
}

fn apart(one: &Image, other: &Image) -> f64 {
    let pairs = one.pixels.iter().zip(&other.pixels);
    let sum: f64 = pairs.map(|(a, b)| f64::from(a.abs_diff(*b))).sum();
    sum / one.pixels.len() as f64
}

#[test]
fn everything_in_the_room_is_shown_without_a_warning() {
    let game = room();
    let warnings = &game.sim().plan().parts().warnings;
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn the_room_behind_the_glass_wall_is_seen_through_it() {
    let scene = from([170.0, 230.0, 165.0], 0.0, -8.0);
    let through = draw(&scene);
    keep(&through, "from_the_start");
    let mut shut = scene.clone();
    for name in GLASS {
        shut.materials.insert(name.to_string(), Material::MATTE);
    }
    let shut = draw(&shut);
    keep(&shut, "were_it_solid");
    let mut open = scene;
    let is_glass = |name: &str| GLASS.contains(&name);
    open.instances.retain(|instance| {
        let mut parts = instance.mesh.primitives.iter();
        !parts.any(|part| is_glass(&part.material))
    });
    let open = draw(&open);
    keep(&open, "were_it_gone");
    let (clear, hidden) = (apart(&through, &open), apart(&shut, &open));
    assert!(clear * 2.0 < hidden, "{clear} {hidden}");
    assert!(clear > 0.05, "{clear}");
}

#[test]
fn the_glass_things_are_drawn_from_every_side() {
    for (name, at, yaw, pitch) in [
        ("the_table", [515.0, 200.0, 125.0], 12.0, -18.0),
        ("the_table_from_behind", [720.0, 235.0, 125.0], 180.0, -14.0),
        ("the_dirty_pane", [690.0, 330.0, 140.0], -62.0, -10.0),
        ("along_the_glass", [400.0, 360.0, 160.0], -80.0, -4.0),
        ("out_of_the_dark", [560.0, 440.0, 165.0], 215.0, -6.0),
    ] {
        let image = draw(&from(at, yaw, pitch));
        keep(&image, name);
        let brightest = image.pixels.chunks_exact(4).map(|it| it[0]).max();
        assert!(brightest > Some(60), "{name}: {brightest:?}");
    }
}

#[test]
fn the_scenario_of_the_glass_room_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/glass_room.json"])
        .output()
        .expect("the scenario runner starts");
    let said = [run.stdout, run.stderr].map(|text| String::from_utf8_lossy(&text).into_owned());
    assert!(run.status.success(), "{}", said.concat());
}
