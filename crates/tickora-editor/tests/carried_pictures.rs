#[path = "../examples/shared/cellar.rs"]
mod cellar;
mod common;
#[path = "shared/hands.rs"]
#[allow(dead_code)]
mod hands;

use common::Folder;
use egui::Rect;
use hands::Hands;
use tickora_core::path::AssetPath;
use tickora_editor::carried::Thing;
use tickora_editor::settings::SettingsFile;

const SIZE: (u32, u32) = (1920, 1400);
const RAG: &str = "items/oily_rag.item.json";
const TORCH: &str = "items/torch.item.json";
const BROKEN: &str = "items/stick.item.json";
const FEAR: &str = "meters/fear.meter.json";
const FILES: [(&str, &str); 4] = [
    (
        RAG,
        r#"{
    "format": "tickora-item 0",
    "label": "Oily rag",
    "text": "It smells of the lamp room.",
    "model": "meshes/flask.glb",
    "gives": [{"meter": "fear", "by": -20}],
    "made_from": [{"of": ["stick", "torch"], "keeps": ["torch"]}]
}
"#,
    ),
    (
        TORCH,
        r#"{
    "format": "tickora-item 0",
    "label": "Torch",
    "model": "meshes/flask.glb",
    "made_from": [{"of": ["oily_rag", "stick"]}]
}
"#,
    ),
    (BROKEN, "{\n    \"label\": Stick\n}\n"),
    (
        FEAR,
        r#"{
    "format": "tickora-meter 0",
    "label": "Fear",
    "moves": [{"while": "in_the_dark", "by": 0.5}],
    "marks": [{"at": 90, "run": "too_dark"}],
    "shows": [{"effect": "dark_edges", "from": 40, "to": 90}]
}
"#,
    ),
];

fn room(name: &str) -> (Folder, Hands) {
    let folder = Folder::new(name);
    cellar::write(folder.path()).unwrap();
    for (file, text) in FILES {
        let path = folder.file(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let hands = Hands::with(Some(folder.path()), SettingsFile::default(), SIZE);
    (folder, hands)
}

fn open(hands: &mut Hands, thing: Thing, file: &str) {
    let file = AssetPath::new(file).unwrap();
    hands.editor.app_mut().open_carried(thing, Some(file));
    hands.idle(8);
}

fn is_in_the_picture(hands: &Hands, words: &str) {
    let texts = hands.editor.texts();
    let found = texts.iter().find(|shown| shown.text.contains(words));
    let place = found.unwrap_or_else(|| panic!("no {words:?} in {:?}", hands.all_texts()));
    let (width, height) = (SIZE.0 as f32, SIZE.1 as f32);
    let whole = Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(width, height));
    assert!(
        whole.contains_rect(place.place),
        "{words}: {:?}",
        place.place
    );
}

#[test]
fn the_panels_of_items_and_meters_are_drawn() {
    let (_folder, mut hands) = room("carried-pictures");
    open(&mut hands, Thing::Item, RAG);
    is_in_the_picture(&hands, "Oily rag");
    hands.keep_picture("panel-item");
    hands.choose(&["Delete"]);
    is_in_the_picture(&hands, "Delete oily_rag?");
    is_in_the_picture(&hands, &format!("It is named in {TORCH}"));
    hands.keep_picture("panel-item-delete");
    hands.choose(&["Cancel"]);
    open(&mut hands, Thing::Item, BROKEN);
    is_in_the_picture(&hands, "Line 2");
    hands.keep_picture("panel-item-broken");
    open(&mut hands, Thing::Meter, FEAR);
    is_in_the_picture(&hands, "Starts At");
    hands.keep_picture("panel-meter");
}
