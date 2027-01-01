use std::collections::BTreeSet;
use std::path::PathBuf;

use tickora_level::{Lens, LevelView, NOTHING_ADDED, ProjectAssets, Source, start_camera};
use tickora_project::{Kinds, ProjectFolder};
use tickora_render::{AdapterChoice, Display, Image, Renderer, ViewMode};

const WIDTH: u32 = 480;
const HEIGHT: u32 = 270;

fn starter() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter")
}

fn draw(view: &LevelView) -> Image {
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let (scene, display) = (view.scene(), Display::default());
    renderer
        .render3(scene, &scene.camera, ViewMode::Lit, &display, WIDTH, HEIGHT)
        .unwrap()
        .0
}

#[test]
fn every_level_is_written_the_way_the_editor_writes_it() {
    let (folder, project) = ProjectFolder::open(&starter(), Kinds::engine()).unwrap();
    assert!(folder.warnings().is_empty(), "{:?}", folder.warnings());
    let first = folder.first_level(&project).unwrap();
    assert_eq!(first.as_str(), "levels/cellar.level.json");
    assert_eq!(folder.about().write(), {
        let file = starter().join("tickora.json");
        std::fs::read_to_string(file).unwrap()
    });
    let mut files = Vec::new();
    for (file, level) in project.levels() {
        let text = std::fs::read_to_string(starter().join(file.as_str())).unwrap();
        assert!(level.write() == text, "{file} is not in the usual order");
        assert_eq!(level.warnings(project.kinds()), [], "{file}");
        assert_eq!(project.way_warnings(file), [], "{file}");
        files.push(file.as_str());
    }
    assert_eq!(
        files,
        [
            "levels/breaking_room.level.json",
            "levels/cellar.level.json",
            "levels/drop_room.level.json",
            "levels/dust_room.level.json",
            "levels/empty_room.level.json",
            "levels/flooded_room.level.json",
            "levels/glass_room.level.json",
            "levels/graph_room.level.json",
            "levels/hanging_room.level.json",
            "levels/hiding_room.level.json",
            "levels/hunting_room.level.json",
            "levels/machine_room.level.json",
            "levels/mirror_room.level.json",
            "levels/rail_room.level.json",
            "levels/small_room.level.json",
            "levels/socket_room.level.json",
            "levels/stone_hall.level.json",
            "levels/store_room.level.json",
            "levels/two_floors.level.json",
            "levels/workshop.level.json"
        ]
    );
}

#[test]
fn the_empty_room_opens_without_warnings_and_draws_twice_the_same() {
    let (_, project) = ProjectFolder::open(&starter(), Kinds::engine()).unwrap();
    let mut assets = ProjectAssets::default();
    assets.refresh(&starter());
    assert_eq!(assets.problem(), None);
    let (_, room) = project
        .levels()
        .find(|(file, _)| file.as_str() == "levels/empty_room.level.json")
        .unwrap();
    let view = || {
        let source = Source {
            level: room,
            kinds: project.kinds(),
            assets: assets.set(),
            hidden: &BTreeSet::new(),
            added: &NOTHING_ADDED,
        };
        LevelView::new(
            source,
            Lens::new(start_camera(room, project.kinds()).unwrap(), WIDTH, HEIGHT),
        )
    };
    assert_eq!(view().warnings(), []);
    let (one, other) = (draw(&view()), draw(&view()));
    assert_eq!(one, other);
    let bright = |pixel: &[u8]| pixel[..3].iter().any(|part| *part > 24);
    let seen = one.pixels.chunks(4).filter(|pixel| bright(pixel)).count();
    assert!(
        seen * 2 > (WIDTH * HEIGHT) as usize,
        "{seen} pixels are lit"
    );
}
