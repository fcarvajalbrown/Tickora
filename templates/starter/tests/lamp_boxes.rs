use std::path::PathBuf;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::game::Window;
use starter_game::look;
use tickora_app::{Options, Picture, Place, Running};
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mcp::Playable;
use tickora_render::{AdapterChoice, Display, OffscreenSurface, Renderer, Scene3, ViewMode};

const SEED: u64 = 1;
const SIZE: (u32, u32) = (320, 180);
const SECOND_LEVEL: &str = "levels/two.level.json";
const FOG: &str = r#", "world": {"fog_density": 0.5, "fog_start": 0, "fog_end": 2000}"#;

fn lamp(settings: &str) -> String {
    format!(
        r#"{{"id": "point_light-a", "kind": "point_light", "name": "Bulb", "at": [700, 300, 200], "set": {{"attenuation_radius": 500{settings}}}}}"#
    )
}

fn exit_to(level: &str) -> String {
    format!(
        r#"{{"id": "exit-a", "kind": "exit", "at": [560, 300, 150], "set": {{"leads_to": "levels/{level}.level.json"}}}}"#
    )
}

fn project(name: &str, levels: &[(&str, &str, String)]) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let floors = [100, 300, 500, 700].map(|x| {
        format!(
            r#"{{"id": "mesh-{x}", "kind": "mesh", "at": [{x}, 300, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
        )
    });
    let start = r#"{"id": "start-a", "kind": "start", "at": [500, 300, 0]}"#;
    for (level, on, more) in levels {
        let text = format!(
            r#"{{"format": "tickora-level 0"{on}, "objects": [{}, {start}, {more}]}}"#,
            floors.join(",")
        );
        std::fs::write(root.join(format!("levels/{level}.level.json")), text).unwrap();
    }
    let about = r#"{"format": "tickora-project 0", "name": "Boxes"}"#;
    std::fs::write(root.join("tickora.json"), about).unwrap();
    root
}

fn everything(root: &std::path::Path) -> Picture {
    let options = Options {
        project: Some(root.to_path_buf()),
        start: Some("one".to_string()),
        skip_menu: true,
        ..Options::default()
    };
    let mut game = Running::<Window>::start(SEED, &options).unwrap();
    game.everything(SIZE.0, SIZE.1)
}

struct Screen {
    renderer: Renderer,
    target: OffscreenSurface,
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

impl Screen {
    fn open(root: &std::path::Path) -> Screen {
        let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
        let mut target = renderer.offscreen(SIZE.0, SIZE.1).unwrap();
        let everything = everything(root);
        renderer
            .preload_offscreen(&mut target, &everything.scene, &everything.display)
            .unwrap();
        let place = Place {
            project: Some(root),
            start: Some("one"),
        };
        Screen {
            renderer,
            target,
            runner: Runner::new(Cellar::at(SEED, place).unwrap(), SEED),
            log: InputLog::new(),
        }
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn scene(&self) -> Scene3 {
        self.runner.sim().picture(self.runner.tick())
    }

    fn pipelines_built(&mut self) -> u32 {
        let scene = self.scene();
        self.renderer
            .draw3(
                &mut self.target,
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )
            .unwrap();
        self.target.cost().pipelines_created
    }
}

#[test]
fn a_boxed_lamp_that_a_script_lights_builds_no_pipeline() {
    let on = r#", "on": [{"when": "started", "run": "begin"}]"#;
    let dark = lamp(r#", "lit": false, "in_box": true"#);
    let root = project("a_box_by_script", &[("one", on, dark)]);
    let script = r#"
fn begin(me, who) { after(1, "light"); }
fn light(me, who) { object("Bulb").light(); }
"#;
    std::fs::write(root.join("levels/one.rhai"), script).unwrap();
    let mut screen = Screen::open(&root);
    assert!(!screen.scene().has_lamp_boxes());
    assert_eq!(screen.pipelines_built(), 0);
    screen.wait(120);
    assert!(screen.scene().has_lamp_boxes());
    assert_eq!(screen.pipelines_built(), 0);
}

#[test]
fn a_boxed_lamp_behind_an_exit_builds_no_pipeline() {
    let levels = [
        ("one", "", exit_to("two")),
        ("two", FOG, lamp(r#", "in_box": true"#)),
    ];
    let mut screen = Screen::open(&project("a_box_behind_an_exit", &levels));
    assert_eq!(screen.pipelines_built(), 0);
    screen.log.push(screen.runner.tick(), Command::Use);
    screen.wait(2);
    assert_eq!(screen.runner.sim().plan().file().as_str(), SECOND_LEVEL);
    assert!(screen.scene().has_lamp_boxes());
    assert!(screen.scene().fog.active());
    assert_eq!(screen.pipelines_built(), 0);
}

#[test]
fn every_level_behind_an_exit_tells_ahead_what_it_needs() {
    let levels = [
        ("one", "", exit_to("two")),
        ("two", "", exit_to("three")),
        ("three", FOG, lamp("")),
    ];
    let root = project("levels_without_a_box", &levels);
    assert_eq!(everything(&root).scene.levels_ahead.len(), 2);
}

fn light_at(kind: &str, number: usize, [x, y]: [i32; 2], settings: &str) -> String {
    format!(
        r#"{{"id": "{kind}-{number}", "kind": "{kind}", "at": [{x}, {y}, 200], "set": {{{settings}}}}}"#
    )
}

#[test]
fn a_lamp_whose_box_is_out_of_view_leaves_its_place_and_its_shadow_to_others() {
    const NEXT_DOOR: usize = 13;
    let boxed = r#""in_box": true, "box_size": [100, 100, 100]"#;
    let mut lights = Vec::new();
    for number in 0..NEXT_DOOR {
        let at = [100, 270 + 5 * number as i32];
        lights.push(light_at("point_light", number, at, boxed));
    }
    for number in 0..2 {
        let casts = format!(r#"{boxed}, "cast_shadows": true"#);
        lights.push(light_at("spot_light", number, [100, 300], &casts));
    }
    lights.push(light_at("point_light", NEXT_DOOR, [950, 300], ""));
    let casts = r#""cast_shadows": true"#;
    lights.push(light_at("spot_light", NEXT_DOOR, [950, 300], casts));
    let root = project("boxes_next_door", &[("one", "", lights.join(","))]);
    let place = Place {
        project: Some(&root),
        start: Some("one"),
    };
    let cellar = Cellar::at(SEED, place).unwrap();
    let mut eye = look::eye(&cellar);
    eye.picture = Some(SIZE);
    let scene = look::scene(&cellar, 0, eye);
    assert!(!scene.has_lamp_boxes());
    assert!(scene.lights.iter().any(|light| light.location[0] == 950.0));
    let mut spots = scene.spots.iter();
    let ahead = spots.find(|spot| spot.location[0] == 950.0);
    assert!(ahead.unwrap().cast_shadows);
}

#[test]
fn every_light_made_from_a_lamp_in_a_box_stays_in_that_box() {
    let shade = r#""in_box": true, "model": "meshes/things/hanging_lamp.glb""#;
    let hanging = r#"{"id": "spot_light-1", "kind": "spot_light", "at": [700, 300, 200], "turn": [-90, 0, 0], "set": {"in_box": true}}"#;
    let lamps = [
        light_at("point_light", 0, [700, 300], shade),
        hanging.to_string(),
    ];
    let root = project("lights_of_one_box", &[("one", "", lamps.join(","))]);
    let place = Place {
        project: Some(&root),
        start: Some("one"),
    };
    let cellar = Cellar::at(SEED, place).unwrap();
    let scene = look::scene(&cellar, 0, look::eye(&cellar));
    let points = scene.lights.iter().map(|it| (it.location, it.kept_in));
    let spots = scene.spots.iter().map(|it| (it.location, it.kept_in));
    let of_lamps = points.chain(spots).filter(|(at, _)| at[0] == 700.0);
    let boxes: Vec<_> = of_lamps.map(|(_, kept_in)| kept_in).collect();
    assert_eq!(boxes.len(), 4);
    assert!(boxes.iter().all(Option::is_some), "{boxes:?}");
}
