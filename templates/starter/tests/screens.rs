use std::path::{Path, PathBuf};
use std::time::Duration;

use starter_game::cellar::Cellar;
use starter_game::game::Window;
use starter_game::{level, screens};
use tickora_app::front::Pick;
use tickora_app::input::HUNDREDTHS_PER_COUNT;
use tickora_app::pictures::{FONT_WITH_MANY_LETTERS, hold, tap};
use tickora_app::settings::{FILE, Field};
use tickora_app::{
    Action, ButtonInput, Game, KeyCode, MouseButton, MouseScrollDelta, Names, Options, PadButton,
    PadEvent, Place, Running, Words,
};
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_objects::{Journal, MeterStates, OnScreen, Pack};
use tickora_play::Mover;
use tickora_project::{Gives, Hundredths, Item, Meter, Pair};
use tickora_render::{AdapterChoice, Renderer};

const SEED: u64 = 7;
const PICTURES: &str = "STARTER_SCREENS";
const SIZE: (u32, u32) = (960, 540);
const NOTE: [f64; 3] = [20.0, 480.0, 130.0];
const TO_THE_STORE: [f64; 3] = [100.0, 5.0, 105.0];
const OIL_FLASK: [f64; 3] = [380.0, 110.0, 5.0];
const EMPTY_FLASK: [f64; 3] = [220.0, 110.0, 5.0];
const HASH_ON_EVERY_SYSTEM: u64 = 9_480_208_836_517_900_660;

struct Bot {
    running: Running<Window>,
    renderer: Option<(Renderer, PathBuf)>,
    pictures: usize,
}

fn renderer() -> Option<(Renderer, PathBuf)> {
    let folder = PathBuf::from(std::env::var_os(PICTURES)?);
    std::fs::create_dir_all(&folder).unwrap();
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    Some((renderer, folder))
}

impl Bot {
    fn new(options: &Options) -> Bot {
        let mut running = Running::<Window>::start(SEED, options).unwrap();
        let action = running.focus(true);
        running.hold_mouse(action == Action::TakeMouse);
        running.draw(SIZE.0, SIZE.1);
        Bot {
            running,
            renderer: renderer(),
            pictures: 0,
        }
    }

    fn game(&self) -> &Window {
        self.running.game()
    }

    fn cellar(&self) -> &Cellar {
        self.game().stage().sim()
    }

    fn settle(&mut self, action: Action) {
        match action {
            Action::TakeMouse => self.running.hold_mouse(true),
            Action::ReleaseMouse => self.running.hold_mouse(false),
            Action::Stay | Action::Quit => {}
        }
    }

    fn wait(&mut self, ticks: u64) {
        let until = self.game().stage().ticks() + ticks;
        for _ in 0..ticks * 4 + 200 {
            if self.game().stage().ticks() >= until {
                return;
            }
            let action = self.running.frame(Duration::from_millis(10));
            self.settle(action);
        }
        panic!("the game stands still");
    }

    fn presses(&mut self, codes: &[KeyCode]) {
        for code in codes {
            let action = tap(&mut self.running, *code);
            self.settle(action);
            if self.game().running() {
                self.wait(2);
            }
        }
    }

    fn pushes(&mut self, buttons: &[PadButton]) {
        for button in buttons {
            for pressed in [true, false] {
                let event = PadEvent::Button(*button, pressed);
                let action = self.running.pad(0, event);
                self.settle(action);
            }
            self.wait(2);
        }
    }

    fn clicks(&mut self, x: f64, y: f64) {
        let at = |share: f64, size: u32| share * f64::from(size);
        self.running.pointer(at(x, SIZE.0), at(y, SIZE.1));
        for pressed in [true, false] {
            let button = MouseButton::Left;
            let action = self.running.button(ButtonInput { button, pressed });
            self.settle(action);
        }
        self.wait(2);
    }

    fn away(&self, to: [f64; 3]) -> [f64; 3] {
        let eye = self.cellar().eye();
        let eye = [eye.x, eye.y, eye.z].map(|part| part.to_f64());
        [to[0] - eye[0], to[1] - eye[1], to[2] - eye[2]]
    }

    fn looks_at(&mut self, to: [f64; 3]) {
        let [x, y, z] = self.away(to);
        let mover: &Mover = self.cellar().player();
        let yaw = y.atan2(x).to_degrees() * 100.0 - f64::from(mover.yaw);
        let yaw = (yaw + 18_000.0).rem_euclid(36_000.0) - 18_000.0;
        let pitch = z.atan2(x.hypot(y)).to_degrees() * 100.0 - f64::from(mover.pitch);
        let counts = [yaw, -pitch].map(|turn| (turn / HUNDREDTHS_PER_COUNT).round());
        assert!(self.game().stage().grabbed(), "nobody holds the mouse");
        self.running.mouse(counts[0], counts[1]);
        self.wait(2);
    }

    fn walks_to(&mut self, to: [f64; 3], until: f64) {
        self.looks_at([to[0], to[1], 165.0]);
        hold(&mut self.running, KeyCode::KeyW, true);
        for _ in 0..400 {
            let [x, y, _] = self.away(to);
            if x.hypot(y) < until {
                break;
            }
            self.wait(1);
        }
        hold(&mut self.running, KeyCode::KeyW, false);
        self.looks_at(to);
    }

    fn uses(&mut self, prompt: &str) {
        let offered = self.cellar().prompt().map(|it| it.text.to_string());
        assert_eq!(offered.as_deref(), Some(prompt));
        self.presses(&[KeyCode::KeyE]);
    }

    fn pack(&self) -> Vec<(String, u32)> {
        let rows = self.cellar().player::<Pack>().rows().iter();
        rows.map(|row| (row.item.clone(), row.count)).collect()
    }

    fn on_screen(&self) -> Option<OnScreen> {
        self.cellar().on_screen()
    }

    fn picture(&mut self, name: &str) {
        self.picture_of(name, SIZE);
    }

    fn picture_of(&mut self, name: &str, size: (u32, u32)) {
        let picture = self.running.draw(size.0, size.1);
        self.pictures += 1;
        if let Some((renderer, folder)) = &self.renderer {
            let mut target = renderer.offscreen(size.0, size.1).unwrap();
            let (scene, camera) = (&picture.scene, &picture.scene.camera);
            let (view, display) = (picture.view, &picture.display);
            renderer
                .draw3(&mut target, scene, camera, view, display, &picture.overlay)
                .unwrap();
            let image = renderer.read_offscreen(&target).unwrap();
            let file = folder.join(format!("{:02}_{name}.png", self.pictures));
            std::fs::write(file, image.to_png().unwrap()).unwrap();
        }
    }

    fn replays(&self, options: &Options) -> u64 {
        let stage = self.game().stage();
        let place = Place {
            project: options.project.as_deref(),
            start: options.start.as_deref(),
        };
        let mut again = Runner::new(Cellar::at(SEED, place).unwrap(), SEED);
        again.run(stage.log(), stage.ticks());
        assert_eq!(again.state_hash(), stage.state_hash());
        stage.state_hash()
    }
}

fn folder(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    for inside in ["levels", "items", "meters", "data"] {
        std::fs::create_dir_all(root.join(inside)).unwrap();
    }
    root
}

fn copy_of_the_starter(name: &str) -> PathBuf {
    let root = folder(name);
    let from = Path::new(env!("CARGO_MANIFEST_DIR"));
    for inside in ["levels", "items"] {
        for file in std::fs::read_dir(from.join(inside)).unwrap() {
            let file = file.unwrap();
            std::fs::copy(file.path(), root.join(inside).join(file.file_name())).unwrap();
        }
    }
    let about = r#"{"format": "tickora-project 0", "name": "The Store Room",
        "first_level": "levels/small_room.level.json", "saving": "menu"}"#;
    std::fs::write(root.join("tickora.json"), about).unwrap();
    root
}

fn options(root: &Path) -> Options {
    Options {
        project: Some(root.to_path_buf()),
        data: Some(root.join("data")),
        ..Options::default()
    }
}

fn a_copy_in_spanish_too(name: &str) -> PathBuf {
    let root = copy_of_the_starter(name);
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("languages");
    std::fs::create_dir_all(root.join("languages")).unwrap();
    std::fs::copy(from.join("es.json"), root.join("languages/es.json")).unwrap();
    let about = std::fs::read_to_string(root.join("tickora.json")).unwrap();
    let about = about.replace("The Store Room", "Starter Game");
    std::fs::write(root.join("tickora.json"), about).unwrap();
    root
}

fn language(bot: &Bot) -> String {
    bot.game().front().settings.shown(Field::Language)
}

fn reads_the_note(bot: &mut Bot, options: &Options, pictures: &str) -> u64 {
    bot.presses(&[KeyCode::Enter]);
    bot.walks_to(NOTE, 110.0);
    bot.picture(&format!("prompt_{pictures}"));
    bot.uses("read the letter");
    bot.picture(&format!("note_{pictures}"));
    bot.presses(&[KeyCode::KeyE, KeyCode::Tab]);
    bot.picture(&format!("pack_{pictures}"));
    bot.presses(&[KeyCode::Tab, KeyCode::KeyJ]);
    bot.picture(&format!("journal_{pictures}"));
    bot.presses(&[KeyCode::KeyJ]);
    bot.replays(options)
}

#[test]
fn the_language_is_changed_in_the_settings_and_kept_and_never_changes_the_hash() {
    use KeyCode::{ArrowDown, ArrowRight, ArrowUp, Enter, Escape};
    let root = a_copy_in_spanish_too("in_spanish");
    let options = options(&root);
    let mut bot = Bot::new(&options);
    assert_eq!(language(&bot), "English");
    let title = |bot: &mut Bot| bot.running.draw(SIZE.0, SIZE.1).overlay;
    let in_english = title(&mut bot);
    let hash_in_english = reads_the_note(&mut bot, &options, "in_english");
    drop(bot);

    let mut bot = Bot::new(&options);
    bot.presses(&[ArrowDown, ArrowDown, Enter, ArrowUp, ArrowUp, ArrowRight]);
    assert_eq!(language(&bot), "Espa\u{f1}ol");
    bot.picture("settings_in_spanish");
    bot.presses(&[Escape, ArrowDown, Enter]);
    bot.picture("controls_in_spanish");
    bot.presses(&[Escape, ArrowUp, ArrowUp, ArrowUp]);
    bot.picture("title_in_spanish");
    let in_spanish = title(&mut bot);
    assert_ne!(in_spanish, in_english);
    drop(bot);

    let mut bot = Bot::new(&options);
    assert_eq!(language(&bot), "Espa\u{f1}ol");
    assert_eq!(title(&mut bot), in_spanish);
    let words = bot.game().front().words();
    assert_eq!(words.of("Settings"), "Ajustes");
    assert_eq!(words.of("take the door key"), "tomar la llave de la puerta");
    let hash_in_spanish = reads_the_note(&mut bot, &options, "in_spanish");
    assert_eq!(hash_in_spanish, hash_in_english);
    assert_eq!(bot.game().front().words().missed(), [""; 0]);
}

const IN_ANY_LETTERS: &str = "\u{c5}ngstr\u{f6}m, o\u{f9}, \u{141}\u{f3}d\u{17a}, \u{395}\u{3bb}\u{3bb}\u{3ac}\u{3b4}\u{3b1}, \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}";
const SAID: &str = "Do not come down here. The lamp is all that is left.";
const HEARD: &str = "Water runs behind the wall.";

fn a_copy_that_speaks(name: &str) -> PathBuf {
    let root = a_copy_in_spanish_too(name);
    std::fs::create_dir_all(root.join("fonts")).unwrap();
    let file = "Inter-Medium.ttf";
    std::fs::write(root.join("fonts").join(file), FONT_WITH_MANY_LETTERS).unwrap();
    let about = std::fs::read_to_string(root.join("tickora.json")).unwrap();
    let named = format!("{IN_ANY_LETTERS}\", \"font\": \"fonts/{file}");
    std::fs::write(
        root.join("tickora.json"),
        about.replace("Starter Game", &named),
    )
    .unwrap();
    let level = root.join("levels/small_room.level.json");
    let text = std::fs::read_to_string(&level).unwrap();
    let sound = |id: &str, more: &str| {
        format!(
            r#"{{"id": "{id}", "kind": "sound", "at": [100, 100, 100], "set": {{"sound": "audio/cellar.wav", "starts_playing": true, {more}}}}},"#
        )
    };
    let voice = sound(
        "sound-voice",
        &format!(r#""reach": 0, "subtitle": "{SAID}""#),
    );
    let water = sound(
        "sound-water",
        &format!(r#""reach": 0, "speech": false, "subtitle": "{HEARD}""#),
    );
    let objects = "\"objects\": [";
    assert!(text.contains(objects));
    let text = text.replacen(objects, &format!("{objects}{voice}{water}"), 1);
    std::fs::write(&level, text).unwrap();
    let spanish = root.join("languages/es.json");
    let text = std::fs::read_to_string(&spanish).unwrap();
    let words = "\"words\": {";
    let more = format!(
        "{words}\"{SAID}\": \"No bajes. La l\u{e1}mpara es todo lo que queda.\", \"{HEARD}\": \"Corre agua detr\u{e1}s del muro.\","
    );
    std::fs::write(&spanish, text.replacen(words, &more, 1)).unwrap();
    root
}

#[test]
fn the_language_is_written_in_any_font_and_size_and_a_voice_is_read_while_it_plays() {
    const LARGE: (u32, u32) = (1280, 720);
    let root = a_copy_that_speaks("any_font");
    let (font, mistakes) = level::font(Some(&root));
    assert_eq!(mistakes, [""; 0]);
    assert!(IN_ANY_LETTERS.chars().all(|letter| font.has(letter)));
    let options = options(&root);
    let mut bot = Bot::new(&options);
    bot.picture_of("title_in_any_letters", LARGE);
    let turn = |bot: &mut Bot, field: Field, times: i32| {
        for _ in 0..times {
            bot.running.game_mut().front_mut().settings.turn(field, 1);
        }
    };
    bot.presses(&[KeyCode::Enter]);
    bot.wait(20);
    let subtitles = bot.cellar().subtitles();
    let read: Vec<(&str, bool)> = subtitles
        .iter()
        .map(|it| (it.text.as_str(), it.is_speech))
        .collect();
    assert_eq!(read, [(SAID, true), (HEARD, false)]);
    let overlay = |bot: &mut Bot| bot.running.draw(LARGE.0, LARGE.1).overlay.len();
    let speech = overlay(&mut bot);
    bot.picture_of("a_voice_is_read", LARGE);
    turn(&mut bot, Field::Subtitles, 1);
    let both = overlay(&mut bot);
    bot.picture_of("sounds_are_read_too", LARGE);
    turn(&mut bot, Field::Subtitles, 1);
    let off = overlay(&mut bot);
    assert!(off < speech && speech < both, "{off} {speech} {both}");
    turn(&mut bot, Field::Subtitles, 1);
    turn(&mut bot, Field::Language, 1);
    turn(&mut bot, Field::TextSize, 3);
    bot.picture_of("a_voice_in_spanish_at_the_largest_size", LARGE);
    bot.presses(&[KeyCode::Escape]);
    bot.picture_of("pause_at_the_largest_size", LARGE);
    bot.presses(&[KeyCode::ArrowDown, KeyCode::ArrowDown, KeyCode::ArrowDown]);
    bot.presses(&[KeyCode::Enter]);
    bot.picture_of("settings_at_the_largest_size", LARGE);
    bot.presses(&[KeyCode::Escape, KeyCode::ArrowDown, KeyCode::Enter]);
    bot.picture_of("controls_at_the_largest_size", LARGE);
    bot.presses(&[KeyCode::Escape, KeyCode::Escape]);
    bot.walks_to(NOTE, 110.0);
    bot.uses("read the letter");
    bot.picture_of("note_at_the_largest_size", LARGE);
    bot.presses(&[KeyCode::KeyE]);
    for _ in 0..200 {
        if bot.cellar().subtitles().is_empty() {
            break;
        }
        bot.wait(10);
    }
    assert_eq!(bot.cellar().subtitles(), []);
    bot.replays(&options);
}

#[test]
fn a_font_that_cannot_be_used_is_named_and_the_built_in_one_is_shown() {
    let root = a_copy_that_speaks("no_font");
    std::fs::write(root.join("fonts/Inter-Medium.ttf"), "nothing").unwrap();
    let (font, mistakes) = level::font(Some(&root));
    assert!(std::ptr::eq(font, tickora_app::Font::built_in()));
    assert_eq!(
        mistakes,
        ["fonts/Inter-Medium.ttf is not a TTF or OTF font"]
    );
    std::fs::remove_file(root.join("fonts/Inter-Medium.ttf")).unwrap();
    let (_, mistakes) = level::font(Some(&root));
    assert!(mistakes[0].starts_with("fonts/Inter-Medium.ttf cannot be read"));
}

#[test]
fn a_missing_word_is_shown_in_the_first_language_and_named_and_a_language_is_one_file() {
    const TEXT: &str = "The key is in the dark corner.";
    let root = a_copy_in_spanish_too("one_word_less");
    let (languages, before) = level::languages(Some(&root));
    let names: Vec<&str> = languages.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["English", "Espa\u{f1}ol"]);
    let words = screens::words();
    let mut words = words.iter();
    assert_eq!(
        words.find(|text| !languages[1].words.contains_key(*text)),
        None
    );

    let file = root.join("languages/es.json");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace(TEXT, "Nobody says this.")).unwrap();
    let (languages, mut after) = level::languages(Some(&root));
    after.retain(|mistake| !before.contains(mistake));
    let named = format!("languages/es.json has no words for {TEXT:?}");
    assert_eq!(after, [named]);
    let words = Words::new(&languages, 1);
    assert_eq!(words.of(TEXT), TEXT);
    assert_eq!(words.missed(), [TEXT]);

    let french = r#"{"format": "tickora-words 0", "name": "Fran\u00e7ais", "words": {}}"#;
    std::fs::write(root.join("languages/fr.json"), french).unwrap();
    let mut bot = Bot::new(&options(&root));
    bot.presses(&[KeyCode::ArrowDown, KeyCode::ArrowDown, KeyCode::Enter]);
    bot.presses(&[KeyCode::ArrowUp, KeyCode::ArrowUp, KeyCode::ArrowLeft]);
    assert_eq!(language(&bot), "Fran\u{e7}ais");
}

#[test]
fn a_bot_goes_through_every_screen_and_finds_its_setting_after_a_restart() {
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape, KeyJ, Tab};
    let root = copy_of_the_starter("every_screen");
    let options = options(&root);
    let mut bot = Bot::new(&options);
    assert!(bot.game().front().is_title() && !bot.game().stage().grabbed());
    assert_eq!(bot.game().offers()[0], Pick::NewGame);
    bot.picture("title");
    bot.presses(&[ArrowDown, ArrowDown, Enter, ArrowLeft]);
    bot.presses(&[ArrowDown, ArrowDown, ArrowDown, ArrowDown, ArrowRight]);
    bot.presses(&[ArrowDown, ArrowRight]);
    bot.picture("settings");
    bot.presses(&[Escape, ArrowDown, Enter]);
    bot.picture("controls");
    bot.presses(&[Escape, ArrowUp, ArrowUp, ArrowUp, Enter]);
    assert_eq!(bot.game().front().settings.shown(Field::Volume), "9");
    assert!(bot.game().stage().grabbed());

    bot.presses(&[KeyJ]);
    assert_eq!(bot.on_screen(), Some(OnScreen::Journal));
    bot.presses(&[KeyJ]);
    bot.walks_to(NOTE, 110.0);
    bot.uses("read the letter");
    bot.picture("note");
    bot.presses(&[KeyCode::KeyE]);
    bot.walks_to([140.0, 300.0, 100.0], 60.0);
    bot.walks_to(TO_THE_STORE, 80.0);
    bot.uses("go into the store room");
    bot.wait(2);
    bot.walks_to(OIL_FLASK, 100.0);
    bot.uses("take the flask of oil");
    bot.walks_to(EMPTY_FLASK, 100.0);
    bot.uses("take the empty flask");
    let both = [("oil_flask".to_string(), 1), ("empty_flask".to_string(), 1)];
    assert_eq!(bot.pack(), both);

    bot.presses(&[Tab]);
    assert_eq!(bot.on_screen(), Some(OnScreen::Pack));
    assert!(!bot.game().stage().grabbed());
    let at: Location = *bot.cellar().player();
    hold(&mut bot.running, KeyCode::KeyW, true);
    bot.wait(20);
    hold(&mut bot.running, KeyCode::KeyW, false);
    assert_eq!(*bot.cellar().player::<Location>(), at);
    bot.presses(&[ArrowDown]);
    bot.picture("pack");
    bot.presses(&[Enter]);
    assert_eq!(bot.on_screen(), None);
    assert_eq!(
        bot.cellar().message().map(|(text, _)| text),
        Some("The lamp here burns already.")
    );
    bot.presses(&[Tab, ArrowDown, ArrowRight, ArrowRight, Enter]);
    assert_eq!(bot.pack(), both[..1]);
    bot.picture("dropped_from_the_pack");
    bot.presses(&[Escape]);
    assert!(bot.game().stage().grabbed() && !bot.game().stage().paused());
    let lies = bot.cellar().things().objects().dropped()[0].at;
    bot.looks_at([lies.x, lies.y, lies.z].map(|part| part.to_f64()));
    bot.picture("it_lies_on_the_floor");
    bot.uses("take the empty flask");
    assert_eq!(bot.pack(), both);

    bot.presses(&[KeyJ]);
    bot.picture("journal");
    bot.presses(&[Enter]);
    assert_eq!(bot.on_screen(), Some(OnScreen::Page(0)));
    bot.picture("page_read_again");
    bot.presses(&[Escape, Escape]);
    assert_eq!(bot.on_screen(), None);
    assert_eq!(bot.cellar().player::<Journal>().pages().len(), 1);

    bot.presses(&[Escape]);
    bot.picture("pause");
    bot.presses(&[ArrowDown, Enter]);
    let until = std::time::Instant::now() + Duration::from_secs(20);
    while bot.game().said() != Some("Saved.") {
        assert!(std::time::Instant::now() < until, "{:?}", bot.game().said());
        std::thread::sleep(Duration::from_millis(2));
        bot.running.frame(Duration::ZERO);
    }
    bot.presses(&[ArrowUp, ArrowUp, ArrowUp, Enter]);
    assert_eq!(bot.game().offers(), [Pick::No, Pick::Yes]);
    bot.picture("asked_once");
    let hash = bot.replays(&options);
    let saved = bot.game().stage().ticks();
    drop(bot);

    let mut bot = Bot::new(&options);
    let front = bot.game().front();
    assert_eq!(front.settings.shown(Field::Volume), "9");
    assert_eq!(front.settings.shown(Field::Headphones), "On");
    assert_eq!(front.settings.shown(Field::Brightness), "+1");
    assert_eq!(bot.game().offers()[0], Pick::Continue);
    bot.picture("title_with_a_save");
    let action = tap(&mut bot.running, Enter);
    assert_eq!(action, Action::TakeMouse);
    assert_eq!(bot.game().stage().ticks(), saved);
    assert_eq!(bot.pack(), both);
    assert!(root.join("data").join(FILE).exists());
    assert_eq!(hash, HASH_ON_EVERY_SYSTEM, "{hash}");
}

fn first_aid(name: &str) -> PathBuf {
    let root = folder(name);
    let floors = [100, 300].map(|x| {
        format!(
            r#"{{"id": "mesh-{x}", "kind": "mesh", "at": [{x}, 100, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
        )
    });
    let level = format!(
        r#"{{"format": "tickora-level 0", "on": [{{"when": "started", "run": "started"}}], "objects": [{},
        {{"id": "item-a", "kind": "item", "at": [200, 100, 0], "set": {{"item": "cloth", "count": 5}}}},
        {{"id": "note-a", "kind": "note", "name": "Long letter", "at": [200, 100, 60],
          "set": {{"model": "meshes/flask.glb", "stays": true, "text": ["One.", "[new_page]", "Two.", "[new_page]", "Three."]}}}},
        {{"id": "start-a", "kind": "start", "at": [100, 100, 0]}}]}}"#,
        floors.join(",")
    );
    let script = r#"fn started(me, who) {
    set("had_none", !has("cloth"));
    give("bandage", 9);
    set("bandages", count_of("bandage"));
    take_away("bandage", 9);
    set("left", count_of("bandage"));
    object("item-a").give();
    if has("cloth") { object("item-a").take_away(); }
}"#;
    let mut cloth = Item::new("piece of cloth", "meshes/flask.glb");
    cloth.at_most = 6;
    let mut bandage = Item::new("bandage", "meshes/flask.glb");
    bandage.at_most = 3;
    bandage.made_from = vec![Pair::new(["cloth", "cloth"], &[]).unwrap()];
    bandage.gives = vec![Gives {
        meter: "health".to_string(),
        by: Hundredths::whole(35),
    }];
    let mut health = Meter::new("Health");
    health.starts_at = Hundredths::whole(50);
    let about = r#"{"format": "tickora-project 0", "name": "First aid"}"#;
    for (file, text) in [
        ("tickora.json", about.to_string()),
        ("levels/hall.level.json", level),
        ("levels/hall.rhai", script.to_string()),
        ("items/cloth.item.json", cloth.write()),
        ("items/bandage.item.json", bandage.write()),
        ("meters/health.meter.json", health.write()),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
    root
}

#[test]
fn a_controller_and_the_mouse_combine_and_use_and_turn_the_sheets_of_a_letter() {
    let root = first_aid("first_aid");
    let options = Options {
        skip_menu: true,
        ..options(&root)
    };
    let mut bot = Bot::new(&options);
    bot.wait(3);
    assert_eq!(bot.pack(), []);
    bot.looks_at([200.0, 100.0, 5.0]);
    bot.uses("take the piece of cloth");
    bot.running.pad(0, PadEvent::PluggedIn(Names::Xbox));
    bot.pushes(&[PadButton::Select, PadButton::Right, PadButton::South]);
    bot.picture("combine");
    bot.pushes(&[PadButton::South]);
    assert_eq!(
        bot.pack(),
        [("cloth".to_string(), 3), ("bandage".to_string(), 1)]
    );
    bot.pushes(&[PadButton::East]);
    assert_eq!(bot.on_screen(), None);

    bot.presses(&[KeyCode::Tab]);
    bot.clicks(0.12, 0.36);
    bot.clicks(0.10, 0.82);
    assert_eq!(bot.pack(), [("cloth".to_string(), 3)]);
    let health = |bot: &Bot| {
        let meters = bot.cellar().player::<MeterStates>();
        meters.get("health").unwrap().value()
    };
    assert_eq!(health(&bot), Hundredths::whole(85));
    bot.presses(&[KeyCode::Tab]);

    bot.looks_at([200.0, 100.0, 60.0]);
    bot.uses("read the letter");
    bot.picture("first_sheet");
    let first = bot.running.draw(SIZE.0, SIZE.1).overlay;
    bot.running.wheel(MouseScrollDelta::LineDelta(0.0, -1.0));
    bot.picture("second_sheet");
    let second = bot.running.draw(SIZE.0, SIZE.1).overlay;
    assert_ne!(first, second);
    bot.pushes(&[PadButton::Right, PadButton::South]);
    bot.pushes(&[PadButton::North, PadButton::South]);
    assert_eq!(bot.on_screen(), Some(OnScreen::Page(0)));
    for _ in 0..3 {
        bot.clicks(0.5, 0.5);
    }
    assert_eq!(bot.on_screen(), Some(OnScreen::Journal));
    let trace = bot.cellar().things().objects().trace();
    let mistakes: Vec<&str> = trace
        .filter(|it| it.is_mistake)
        .map(|it| it.what.as_str())
        .collect();
    assert_eq!(mistakes, [""; 0]);
    bot.replays(&options);
}
