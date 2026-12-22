use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use coal_mine::play::{KeyInput, Play};
use tickora_mine::Outcome;
use tickora_render::{AdapterChoice, Display, OffscreenSurface, Renderer, ViewMode};
use winit::keyboard::KeyCode;

const SIZE: (u32, u32) = (1280, 720);
const TICK: Duration = Duration::from_micros(16_667);
const PATIENCE: u32 = 60 * 60 * 10;

struct Booth {
    renderer: Renderer,
    target: OffscreenSurface,
    folder: PathBuf,
}

impl Booth {
    fn shoot(&mut self, play: &Play, name: &str) {
        let (scene, overlay) = play.picture(SIZE.0, SIZE.1);
        self.renderer
            .draw3(
                &mut self.target,
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &overlay,
            )
            .expect("the frame draws");
        let image = self
            .renderer
            .read_offscreen(&self.target)
            .expect("the frame reads back");
        let path = self.folder.join(format!("{name}.png"));
        fs::write(&path, image.to_png().expect("the frame encodes")).expect("the folder exists");
        println!("{}", path.display());
    }
}

fn press(play: &mut Play, code: KeyCode) {
    play.key(KeyInput {
        code,
        pressed: true,
        repeat: false,
        synthetic: false,
    });
}

fn run(play: &mut Play, ticks: u32) {
    for _ in 0..ticks {
        play.advance(TICK, |_, _| {});
    }
}

fn main() {
    let folder = PathBuf::from("target/screens");
    fs::create_dir_all(&folder).expect("target/ is writable");
    let renderer = Renderer::new(AdapterChoice::Auto).expect("a graphics adapter");
    let target = renderer.offscreen(SIZE.0, SIZE.1).expect("a target");
    let mut booth = Booth {
        renderer,
        target,
        folder,
    };
    let mut play = Play::new(1, 1.0);
    play.focus(true);
    run(&mut play, 30);
    booth.shoot(&play, "1-hint");
    play.pause();
    booth.shoot(&play, "2-paused");
    play.resume();
    press(&mut play, KeyCode::KeyF);
    press(&mut play, KeyCode::ShiftLeft);
    press(&mut play, KeyCode::KeyW);
    let mut waited = 0;
    while play.game().mine().outcome() == Outcome::Playing && waited < PATIENCE {
        run(&mut play, 1);
        waited += 1;
    }
    for (name, ticks) in [
        ("3-caught", 0),
        ("4-turning", 7),
        ("5-face", 18),
        ("6-end", 40),
    ] {
        run(&mut play, ticks);
        booth.shoot(&play, name);
    }
}
