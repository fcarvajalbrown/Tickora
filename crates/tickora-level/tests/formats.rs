use tickora_project::{Chain, MATERIAL_FOLDER};
use tickora_render::surface::{MATERIAL_FORMAT, MATERIAL_VERSION};

#[test]
fn a_conversion_knows_the_format_of_a_material_that_the_renderer_reads() {
    let chain = Chain::engine();
    let material = chain.sorts().iter().find(|it| it.folder == MATERIAL_FOLDER);
    let material = material.unwrap();
    assert_eq!(material.format, MATERIAL_FORMAT);
    assert_eq!(u64::from(material.newest), MATERIAL_VERSION);
}
