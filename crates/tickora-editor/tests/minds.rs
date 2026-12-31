#[path = "../examples/shared/cellar.rs"]
mod cellar;
#[allow(dead_code)]
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use common::Folder;
use hands::Hands;
use tickora_editor::layout::Layout;
use tickora_editor::marks::Marks;
use tickora_editor::panel::Panel;
use tickora_editor::remembered::Left;
use tickora_editor::settings::SettingsFile;
use tickora_editor::tools::Tools;

const SIZE: (u32, u32) = (1280, 960);

#[test]
fn the_view_is_off_at_first_switched_in_the_menu_and_says_when_it_draws() {
    let folder = Folder::new("minds-menu");
    cellar::write(folder.path()).unwrap();
    let mut hands = Hands::with(Some(folder.path()), SettingsFile::default(), SIZE);
    hands.idle(3);
    assert_eq!(hands.app().tools().marks, Marks::default());
    assert!(!hands.app().is_open(Panel::Minds));
    let says = "What creatures sense and plan is drawn while the game plays here";
    assert!(!hands.shows(says));
    hands.choose(&["View", "Creature Minds"]);
    hands.choose(&["View", "Only the Chosen Creature"]);
    let marks = hands.app().tools().marks;
    assert!(marks.minds && marks.one_mind);
    hands.idle(2);
    assert!(hands.shows(says));
    hands.editor.app_mut().open(Panel::Minds);
    hands.idle(2);
    assert!(hands.shows("Play the level here to see what its creatures sense and plan"));
}

#[test]
fn the_view_and_the_panel_are_remembered() {
    let mut tools = Tools::default();
    tools.marks.minds = true;
    tools.marks.one_mind = true;
    let written = serde_json::to_string(&Left::of(&tools, None)).unwrap();
    let mut again = Tools::default();
    let left: Left = serde_json::from_str(&written).unwrap();
    left.give_back(&mut again);
    assert_eq!(again.marks, tools.marks);
    let old = written.replace(r#","minds":true,"one_mind":true"#, "");
    assert_ne!(old, written);
    serde_json::from_str::<Left>(&old)
        .unwrap()
        .give_back(&mut again);
    assert_eq!(again.marks, Marks::default());
    let layout = Layout::default().with(Panel::Minds);
    assert_eq!(Layout::read(&layout.write()), Ok(layout.clone()));
    assert!(layout.write().contains("\"minds\""));
}
