use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use coal_mine::hud::{self, Hud};
use coal_mine::menu::View;
use coal_mine::play::{END_DELAY_TICKS, Play};
use coal_mine::screens::{self, Info, Summary};
use coal_mine::settings::{Config, Overrides, Settings};
use tickora_app::canvas::Canvas;
use tickora_app::{Device, Game as _, KeyCode, KeyInput, advance};
use tickora_mine::component::Generator;
use tickora_mine::{Dream, Eye, Language, Mine, Outcome, Start, Tile, Words, look};
use tickora_render::{
    AdapterChoice, Display, OffscreenSurface, PixelRect, Renderer, Scene3, ViewMode,
};

const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (3840, 2160)];
const TICK: Duration = Duration::from_micros(16_667);
const PATIENCE: u32 = 60 * 60 * 10;

struct Booth {
    renderer: Renderer,
    target: OffscreenSurface,
    size: (u32, u32),
    folder: PathBuf,
}

impl Booth {
    fn shoot(
        &mut self,
        name: &str,
        (scene, overlay): (Scene3, Vec<PixelRect>),
        display: Display,
        view: ViewMode,
    ) {
        self.renderer
            .draw3(
                &mut self.target,
                &scene,
                &scene.camera,
                view,
                &display,
                &overlay,
            )
            .expect("the frame draws");
        let image = self
            .renderer
            .read_offscreen(&self.target)
            .expect("the frame reads back");
        let path = self.folder.join(format!("{name}-{}.png", self.size.1));
        fs::write(&path, image.to_png().expect("the frame encodes")).expect("the folder exists");
        println!("{} rects={}", path.display(), overlay.len());
    }

    fn play(&mut self, name: &str, play: &mut Play) {
        play.stage_mut().resize(self.size.0, self.size.1);
        let picture = play.picture(self.size.0, self.size.1);
        let (display, view) = (play.display(), play.view_mode());
        self.shoot(name, picture, display, view);
    }
}

fn tap(play: &mut Play, code: KeyCode) {
    hold(play, code, true);
    hold(play, code, false);
}

fn hold(play: &mut Play, code: KeyCode, pressed: bool) {
    play.key(KeyInput {
        code,
        pressed,
        repeat: false,
        synthetic: false,
    });
}

fn run(play: &mut Play, ticks: u32) {
    for _ in 0..ticks {
        advance(play, TICK, |_, _| {});
    }
}

fn play_in_its_language() -> Play {
    let code = std::env::args().nth(3).unwrap_or_else(|| "en".to_string());
    let settings = Settings {
        language: Language::from_code(&code).expect("en or es"),
        ..Settings::default()
    };
    Play::with_config(1, Config::new(settings, Overrides::default(), None))
}

fn menu() -> Play {
    let mut play = play_in_its_language();
    play.open_menu();
    play.focus(true);
    run(&mut play, 90);
    play
}

fn menu_screens(booth: &mut Booth) {
    let mut play = menu();
    booth.play("01-title", &mut play);
    for (name, steps) in [("02-settings", 1), ("03-controls", 2), ("04-credits", 3)] {
        let mut play = menu();
        for _ in 0..steps {
            tap(&mut play, KeyCode::ArrowDown);
        }
        tap(&mut play, KeyCode::Enter);
        booth.play(name, &mut play);
    }
    let mut play = menu();
    tap(&mut play, KeyCode::Enter);
    run(&mut play, 30);
    booth.play("05-start-card", &mut play);
    run(&mut play, 6 * 60);
    booth.play("06-hints", &mut play);
    tap(&mut play, KeyCode::Escape);
    booth.play("07-pause", &mut play);
    tap(&mut play, KeyCode::KeyR);
    booth.play("08-confirm", &mut play);
    tap(&mut play, KeyCode::Escape);
    tap(&mut play, KeyCode::ArrowDown);
    tap(&mut play, KeyCode::ArrowDown);
    tap(&mut play, KeyCode::Enter);
    tap(&mut play, KeyCode::ArrowDown);
    booth.play("09-settings-in-run", &mut play);
}

fn caught_screens(booth: &mut Booth) {
    let mut play = play_in_its_language();
    play.begin_at(Start::Underground);
    play.focus(true);
    run(&mut play, 30);
    tap(&mut play, KeyCode::KeyF);
    hold(&mut play, KeyCode::ShiftLeft, true);
    hold(&mut play, KeyCode::KeyW, true);
    let mut waited = 0;
    while play.game().mine().outcome() == Outcome::Playing && waited < PATIENCE {
        run(&mut play, 1);
        waited += 1;
    }
    for (name, ticks) in [
        ("10-caught", 0),
        ("11-face", 25),
        ("12-fading", 55),
        ("13-end-caught", 120),
    ] {
        run(&mut play, ticks);
        booth.play(name, &mut play);
    }
}

fn staged(row: f64, column: f64, yaw: f64, lamp: bool) -> Scene3 {
    let mine = Mine::starting(1, Start::Underground);
    let corner = mine.grid().centre(Tile::new(row as i32, column as i32));
    let eye = Eye {
        location: [corner.x.to_f64(), corner.y.to_f64(), look::EYE_HEIGHT_CM],
        yaw,
        pitch: -6.0,
    };
    let generator: Generator = *mine.get(mine.generator());
    look::staged(&mine, 0, eye, generator, lamp)
}

fn composed_screens(booth: &mut Booth) {
    let (width, height) = booth.size;
    for (name, prompt, cans, scene) in [
        (
            "14-prompt-can",
            Words::new("E  PICK UP FUEL", "E  RECOGE EL COMBUSTIBLE"),
            1,
            staged(3.0, 2.0, 0.0, true),
        ),
        (
            "15-prompt-generator",
            Words::new(
                "HOLD E  NO POWER, CRANK IT BY HAND",
                "MANTÉN E  SIN ENERGÍA, SUBE LA JAULA A MANO",
            ),
            0,
            staged(10.0, 11.0, 270.0, true),
        ),
    ] {
        let language = play_in_its_language().settings().language;
        let mut hud = Hud::of(&Mine::new(1), language);
        hud.tick(None, 1 - cans.min(1));
        for _ in 0..20 {
            hud.tick(Some(prompt.within(language)), cans);
        }
        let mut canvas = Canvas::new(width, height);
        hud.draw(&mut canvas, hud::HINT_TICKS);
        booth.shoot(
            name,
            (scene, canvas.rects),
            Display::default(),
            ViewMode::Lit,
        );
    }
}

fn ending_screens(booth: &mut Booth) {
    let settings = play_in_its_language().settings();
    for (name, beast_fell) in [("fell", true), ("followed", false)] {
        let mine = Mine::starting(1, Start::Dream).dreaming(|dream| dream.won(beast_fell));
        for (part, end_age) in [("picture", 175), ("words", 500), ("choices", 900)] {
            let mut canvas = Canvas::new(booth.size.0, booth.size.1);
            let info = Info {
                view: View::End(Outcome::Escaped),
                selected: 0,
                in_run: true,
                settings: &settings,
                summary: Summary {
                    seconds: 754,
                    found: 3,
                    total: 4,
                    seed: 1,
                },
                end_age,
                ending: mine.dream().and_then(Dream::ending),
                device: Device::Keys,
                readout: None,
            };
            screens::draw(&mut canvas, &info);
            let scene = look::scene3(&mine, END_DELAY_TICKS + end_age, look::eye(&mine));
            booth.shoot(
                &format!("26-ending-{name}-{part}"),
                (scene, canvas.rects),
                Display::default(),
                ViewMode::Lit,
            );
        }
    }
}

fn settings_screens(booth: &mut Booth) {
    let mut play = menu();
    play.stage_mut().set_adapter(format!(
        "{} ({})",
        booth.renderer.info().name,
        booth.renderer.info().backend
    ));
    tap(&mut play, KeyCode::ArrowDown);
    tap(&mut play, KeyCode::Enter);
    for name in [
        "17-tab-graphics",
        "18-tab-display",
        "19-tab-audio",
        "20-tab-controls",
        "21-tab-engine",
    ] {
        booth.play(name, &mut play);
        tap(&mut play, KeyCode::KeyE);
    }
    tap(&mut play, KeyCode::KeyQ);
    tap(&mut play, KeyCode::ArrowRight);
    booth.play("22-engine-unlit", &mut play);
    tap(&mut play, KeyCode::ArrowRight);
    booth.play("23-engine-wireframe", &mut play);
    tap(&mut play, KeyCode::ArrowRight);
    tap(&mut play, KeyCode::ArrowDown);
    tap(&mut play, KeyCode::ArrowRight);
    tap(&mut play, KeyCode::Escape);
    tap(&mut play, KeyCode::ArrowUp);
    tap(&mut play, KeyCode::Enter);
    run(&mut play, 30);
    play.stage_mut().frame_time(TICK);
    booth.play("25-stats-start-card", &mut play);
    run(&mut play, 14 * 60);
    play.stage_mut().frame_time(TICK);
    booth.play("24-stats-in-play", &mut play);
}

fn main() {
    let only = std::env::args().nth(1);
    let folder = std::env::args().nth(2);
    let folder = folder.map_or(PathBuf::from("target/audit"), PathBuf::from);
    fs::create_dir_all(&folder).expect("the folder can be made");
    let wanted = |size: &(u32, u32)| only.as_ref().is_none_or(|h| *h == size.1.to_string());
    for size in SIZES.into_iter().filter(wanted) {
        let renderer = Renderer::new(AdapterChoice::Auto).expect("a graphics adapter");
        let target = renderer.offscreen(size.0, size.1).expect("a target");
        let mut booth = Booth {
            renderer,
            target,
            size,
            folder: folder.clone(),
        };
        menu_screens(&mut booth);
        caught_screens(&mut booth);
        composed_screens(&mut booth);
        settings_screens(&mut booth);
        ending_screens(&mut booth);
    }
}
