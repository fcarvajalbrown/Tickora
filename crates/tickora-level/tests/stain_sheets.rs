use std::path::Path;

use tickora_assets::{AssetSet, Folder};
use tickora_render::Paints;
use tickora_render::marks::Rules;

const RULES: &str = include_str!("../examples/stains/gallery.marks.json");

fn sheets() -> AssetSet {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/gen/stains");
    AssetSet::load_what_works(&Folder::open(&folder).unwrap())
}

#[test]
fn every_sheet_has_its_picture_and_its_bumps() {
    let sheets = sheets();
    assert_eq!(sheets.decals.len(), 18);
    for (name, look) in &sheets.decals {
        let image = &sheets.textures[name].image;
        assert!(image.width.max(image.height) <= 1024, "{name}");
        let [columns, rows] = look.cells;
        assert_eq!(
            (image.width % columns, image.height % rows),
            (0, 0),
            "{name}"
        );
        if sheets.normal_maps.contains_key(name) {
            assert_eq!(look.paints, Paints::Covers, "{name}");
        }
    }
}

#[test]
fn the_rules_of_the_gallery_use_only_sheets_that_are_there() {
    let sheets = sheets();
    let rules = Rules::parse("gallery.marks.json", RULES).unwrap();
    assert!(rules.rules.len() > 15);
    for rule in &rules.rules {
        let look = sheets.decals.get(&rule.material);
        let look = look.unwrap_or_else(|| panic!("{}: {}", rule.name, rule.material));
        let [columns, rows] = look.cells;
        assert!(rule.cell.is_none_or(|cell| cell < columns * rows));
    }
}
