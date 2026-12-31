mod talk;

use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;
use starter_game::game::Window;
use talk::{Agent, a_copy_of_the_game};
use tickora_core::path::AssetPath;
use tickora_editor::game::LinkedGame;
use tickora_editor::layout::LayoutFile;
use tickora_editor::open::OpenProject;
use tickora_editor::panel::Panel;
use tickora_editor::picture::Screenless;
use tickora_render::{AdapterChoice, GraphicsDevice};

const LEVEL: &str = "levels/state_room.level.json";
const LEGS: &str = "legs";
const SEED: u64 = 1;
const SIZE: (u32, u32) = (1600, 900);
const FRAME: Duration = Duration::from_millis(25);
const MOST_FRAMES: u32 = 4_000;

fn editor(folder: &std::path::Path) -> Screenless {
    let graphics = GraphicsDevice::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut project = OpenProject::open(folder).unwrap();
    project.show_level(&AssetPath::new(LEVEL).unwrap()).unwrap();
    let game = LinkedGame::new::<Window>(folder);
    let mut editor = Screenless::new(&graphics, LayoutFile::none(), Some(project), SIZE)
        .unwrap()
        .with_game(Some(game));
    editor.set_frame_seconds(FRAME.as_secs_f64());
    editor.do_not_wait_for_small_pictures();
    editor.app_mut().close(Panel::Terminal);
    editor.app_mut().close(Panel::ContentBrowser);
    editor.app_mut().open(Panel::Graph);
    editor.app_mut().graph_mut().show_function(None, LEGS);
    for _ in 0..6 {
        editor.frame(Vec::new());
    }
    editor
}

fn keep(editor: &mut Screenless, name: &str) {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("state-machine-panel");
    std::fs::create_dir_all(&folder).unwrap();
    let picture = editor.picture().unwrap().to_png().unwrap();
    std::fs::write(folder.join(format!("{name}.png")), picture).unwrap();
}

fn until_lit(editor: &mut Screenless, id: &str) {
    for _ in 0..MOST_FRAMES {
        if editor.app().graph().is_lit(LEGS, id) {
            return;
        }
        editor.frame(Vec::new());
    }
    panic!("{id} is never lit");
}

#[test]
fn the_state_that_plays_is_lit_in_the_panel_while_the_game_plays() {
    let game = a_copy_of_the_game("states");
    let mut editor = editor(&game.0);
    let mistakes = |editor: &Screenless, id: &str| -> Vec<String> {
        let told = editor.app().graph().mistakes_of(id);
        told.into_iter().map(str::to_string).collect()
    };
    for id in ["play-still", "play-walk", "play-run", "ask-fast"] {
        assert_eq!(mistakes(&editor, id), Vec::<String>::new());
        assert!(!editor.app().graph().is_lit(LEGS, id));
    }
    keep(&mut editor, "not-playing");
    editor.app_mut().play_from(SEED).unwrap();
    until_lit(&mut editor, "play-walk");
    for _ in 0..30 {
        editor.frame(Vec::new());
    }
    assert!(!editor.app().graph().is_lit(LEGS, "play-still"));
    keep(&mut editor, "walks");
    until_lit(&mut editor, "play-run");
    assert!(editor.app().graph().is_lit(LEGS, "ask-fast"));
    keep(&mut editor, "begins-to-run");
}

#[test]
fn an_agent_reads_a_state_machine_changes_it_and_is_told_what_is_wrong() {
    let game = a_copy_of_the_game("states-agent");
    let mut agent = Agent::start(&game.0);
    agent.call("tickora_open_project", json!({}));
    let (level, file) = (LEVEL, "levels/state_room.graph.json");
    let asked = json!({ "level": level, "file": file });
    let read = agent.call("tickora_read_script", asked.clone());
    let text = read["text"].as_str().unwrap().to_string();
    assert!(text.contains("\"play\": \"run\""), "{read}");
    let slower = text.replace("\"to\": 320", "\"to\": 350");
    let written = json!({ "level": level, "file": file, "text": slower });
    let answer = agent.call("tickora_write_script", written);
    assert_eq!(answer["mistakes"], json!([]), "{answer}");
    let wrong = slower.replace("\"blend\": 0.3", "\"say\": \"Hello.\"");
    let written = json!({ "level": level, "file": file, "text": wrong });
    let answer = agent.call("tickora_write_script", written);
    let told = answer["mistakes"].to_string();
    assert!(told.contains("has no place in a state machine"), "{answer}");
}
