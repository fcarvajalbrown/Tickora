use std::path::Path;
use std::sync::Arc;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::Plan;
use tickora_app::paint::BEHIND_WORDS;
use tickora_audio::component::audio_rng;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mcp::Playable;
use tickora_play::Mover;
use tickora_render::{AdapterChoice, PixelRect, Renderer};

const SEED: u64 = 1;
const SIZE: (u32, u32) = (1280, 720);
const LIGHT: (&str, &str) = (r#""exposure": 0.75"#, r#""exposure": 60"#);
const DARK: (&str, &str) = (r#""exposure": 0.75"#, r#""exposure": 0.1"#);
const START: &str = "[120, 250, 0]";

struct Play {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

fn room(changes: &[(&str, &str)]) -> Play {
    let mut text = include_str!("../levels/socket_room.level.json").to_string();
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replace(from, to);
    }
    let plan = Plan::read(text.as_bytes()).unwrap();
    Play {
        runner: Runner::new(Cellar::new(Arc::new(plan), audio_rng(SEED)), SEED),
        log: InputLog::new(),
    }
}

impl Play {
    fn says(&mut self, command: Command) {
        self.log.push(self.runner.tick(), command);
        self.runner.step(&self.log);
    }

    fn overlay(&self) -> Vec<PixelRect> {
        let cellar = self.runner.sim();
        cellar.overlay(self.runner.tick(), &self.log, SIZE)
    }

    fn faces(&mut self, pitch: i32, yaw: i32) {
        let mover: Mover = *self.runner.sim().player();
        self.says(Command::Look {
            yaw: (yaw - mover.yaw + 18_000).rem_euclid(36_000) - 18_000,
            pitch: pitch - mover.pitch,
        });
    }

    fn prompt_over(&self, ground: &str) -> String {
        let prompt = self.runner.sim().prompt().unwrap();
        format!("{} over {ground}", prompt.text)
    }

    fn picture(&self, name: &str) {
        let Some(folder) = std::env::var_os("TICKORA_PLATE_PICTURES") else {
            return;
        };
        let scene = self.runner.sim().picture(self.runner.tick());
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut target = renderer.offscreen(SIZE.0, SIZE.1).unwrap();
        let display = tickora_render::Display::default();
        let view = tickora_render::ViewMode::Lit;
        let overlay = self.overlay();
        renderer
            .draw3(&mut target, &scene, &scene.camera, view, &display, &overlay)
            .unwrap();
        let image = renderer.read_offscreen(&target).unwrap();
        let file = Path::new(&folder).join(format!("{name}.png"));
        std::fs::write(file, image.to_png().unwrap()).unwrap();
    }
}

fn is_plated(rects: &[PixelRect]) -> bool {
    let (plates, letters): (Vec<&PixelRect>, Vec<&PixelRect>) =
        rects.iter().partition(|it| it.color == BEHIND_WORDS);
    let is_on_one = |letter: &&PixelRect| {
        plates.iter().any(|plate| {
            plate.x0 <= letter.x0
                && plate.x1 >= letter.x1
                && plate.y0 <= letter.y0
                && plate.y1 >= letter.y1
        })
    };
    !letters.is_empty() && letters.iter().all(is_on_one)
}

#[test]
fn a_prompt_and_a_notice_have_a_plate_over_light_and_dark_ground() {
    let mut bare: Vec<String> = Vec::new();
    for (name, ground) in [("light", LIGHT), ("dark", DARK)] {
        let mut play = room(&[ground, (START, "[340, 110, 0]")]);
        play.faces(-200, 24_900);
        let prompt = play.runner.sim().prompt().unwrap();
        assert!(prompt.usable, "{}", prompt.text);
        play.picture(&format!("prompt_over_{name}"));
        bare.extend((!is_plated(&play.overlay())).then(|| play.prompt_over(name)));

        let mut play = room(&[ground, (START, "[520, 250, 0]")]);
        play.faces(-1_000, 0);
        let notice = play.runner.sim().prompt().unwrap();
        assert!(!notice.usable, "{}", notice.text);
        play.picture(&format!("notice_over_{name}"));
        bare.extend((!is_plated(&play.overlay())).then(|| play.prompt_over(name)));
    }
    assert_eq!(bare, [""; 0]);
}
