use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use tickora_assets::{AssetPath, AssetSet, Folder, Problem};
use tickora_audio::{Pick, Source};
use tickora_core::input::InputLog;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mcp::{demo, lighting};
use tickora_mine::creature::{self, Body};
use tickora_mine::power::HOIST_TUNING;
use tickora_mine::{Command, Grid, Mine, Tile, look, objects, sounds};
use tickora_render::{Image, Mesh, Primitive, Scene3};

const FADED_TEXTURES: [&str; 4] = ["gravel", "timber", "water", "wet"];
const SHAFT: &str = "######\n#FSL##\n##G###\n#M####\n######\n";
const RENAMED_TEXTURES: [(&str, &str); 3] =
    [("culm", "coal"), ("water", "gravel"), ("wet", "gravel")];
const CREATURE: &str = "monster_";
const MADE_IN_CODE: &str = "dust_specks";
const CREATURE_SKIN: &str = "stooper_";
const SLOPED_COPY: &str = "_mouth";
const SLEEVE_END_TRIANGLES: usize = 24;
const AT_THE_CRANK: &str = "hand_can";
const LAID_WITH_THE_KIT: [&str; 10] = [
    "near_bag",
    "near_bag_far",
    "near_cap",
    "near_cap_far",
    "near_coat",
    "near_coat_far",
    "near_dinner",
    "near_dinner_far",
    "near_shade",
    "near_shade_lining",
];
const REMADE: [&str; 11] = [
    "dress_cart_wreck",
    "dress_logs",
    "fuel_can",
    "generator",
    "generator_needle",
    "generator_wheel",
    "lift",
    "lift_crank",
    "lift_crank_handle",
    "lift_gate",
    "lift_landing",
];
const REDRESSED: [&str; 5] = ["dress_", "gallery_", "vault_", "rubble_", "weak_roof"];
const TURNED: [(&str, &str); 2] = [("beam", "timber"), ("plank", "cutwood")];
const LETTERED: &str = "dress_plaque";
const DRAPED: &str = "dress_sacking";
const UV_ROUNDING: f32 = 1e-4;
const BACK_ROUNDING_CM: f32 = 0.1;

fn folder(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/gen")
        .join(name)
}

fn loaded(name: &str) -> AssetSet {
    AssetSet::from_folder(folder(name)).unwrap()
}

fn loaded_as_it_lies(name: &str) -> AssetSet {
    let set = AssetSet::load_what_works(&Folder::open(folder(name)).unwrap()).with_normal_maps();
    assert_eq!(set.warnings().collect::<Vec<_>>(), Vec::<String>::new());
    set
}

#[test]
fn the_lighting_folder_gives_the_scene_the_lighting_host_embeds() {
    let set = loaded("lighting");
    let scene = lighting::scene3(0);
    assert_eq!(set.instances().unwrap(), scene.instances);
    for (name, frames) in &scene.gobos {
        assert_eq!(set.gobo(name).unwrap(), frames, "{name}");
    }
    assert_eq!(scene.gobos.len(), 2);
    assert_eq!(set.gobo("flicker").unwrap().len(), 4);
}

#[test]
fn a_mesh_is_also_found_by_its_file() {
    let set = loaded("render_fixtures");
    let cube = AssetPath::new("meshes/cube.glb").unwrap();
    assert!(Arc::ptr_eq(
        set.mesh_in(&cube).unwrap(),
        set.mesh("cube").unwrap()
    ));
    let lost = set.mesh_in(&AssetPath::new("meshes/lost.glb").unwrap());
    let error = lost.unwrap_err();
    assert_eq!(error.problem, Problem::Missing);
    assert_eq!(error.file, "meshes/lost.glb");
}

#[test]
fn the_arena_folders_give_what_the_arena_embeds() {
    let set = loaded("render_fixtures");
    let scene = demo::Arena::new(1).scene3();
    assert!(!scene.instances.is_empty());
    for instance in &scene.instances {
        assert_eq!(set.mesh(&instance.mesh.name).unwrap(), &instance.mesh);
    }
    for image in scene.textures.values() {
        assert_eq!(&set.texture("checker").unwrap().image, image);
    }
    let sounds = loaded("audio");
    for name in [demo::SPAWN_SOUND, demo::HIT_SOUND] {
        let bank = demo::sound_bank();
        let source = &bank.get(bank.id(name).unwrap()).unwrap().source;
        let recorded = sounds.recordings(name).unwrap();
        let samples: Vec<Arc<[i32]>> = recorded.into_iter().map(|take| take.samples).collect();
        assert_eq!(samples, takes(source), "{name}");
    }
}

fn takes(source: &Source) -> Vec<Arc<[i32]>> {
    match source {
        Source::Pcm { samples, .. } => vec![samples.clone()],
        Source::Takes { takes, .. } => takes.to_vec(),
        other => panic!("{other:?} is not recorded"),
    }
}

#[test]
fn the_mine_folder_gives_every_sound_the_mine_embeds() {
    let set = loaded("mine");
    let bank = sounds::sound_bank();
    for name in sounds::LOOPS.into_iter().chain(sounds::ONE_SHOTS) {
        let recording = match name {
            sounds::WINCH_LOOP => sounds::GENERATOR_LOOP,
            sounds::WIND_RATCHET => sounds::LAMP_CLICK,
            sounds::ROOF_GROAN => sounds::CREAK,
            sounds::SHIFT_BELL => sounds::BELL,
            sounds::ENTRANCE_CRACK => sounds::ROOF_CRACK,
            own => own,
        };
        let embedded = &bank.get(bank.id(name).unwrap()).unwrap().source;
        let source = set.sound_source(recording, Pick::NoRepeats(2)).unwrap();
        assert!(source == *embedded, "{name}");
    }
}

fn played(steps: &[(u32, Vec<Command>)]) -> Runner<Mine> {
    let grid = Grid::parse(SHAFT).unwrap();
    let mut runner = Runner::new(Mine::with_grid(grid, Rng::from_seed(1)), 1);
    let mut log = InputLog::new();
    for (count, commands) in steps {
        for &command in commands {
            log.push(runner.tick(), command);
        }
        for _ in 0..*count {
            runner.step(&log);
        }
    }
    runner
}

fn scenes_everywhere(mine: &Mine) -> Vec<Scene3> {
    let grid = mine.grid();
    let mut scenes = Vec::new();
    for open in grid.tiles().filter(|tile| !grid.blocks_walking(*tile)) {
        for heading in 0..4 {
            let at = (open.row.into(), open.column.into());
            let eye = look::eye_at(grid, at, f64::from(heading) * 90.0, 0.0);
            scenes.push(look::scene3(mine, 0, eye));
        }
    }
    scenes
}

fn mine_scenes() -> Vec<Scene3> {
    let walk = |forward| Command::Move { forward, right: 0 };
    let west = Command::Look {
        yaw: -9_000,
        pitch: 0,
    };
    let fetch_pour_and_stop = [
        (40, vec![west, Command::Lamp, walk(1)]),
        (1, vec![walk(0), Command::Use]),
        (40, vec![walk(-1)]),
        (1, vec![walk(0), Command::Use]),
        (40, vec![]),
        (5, vec![Command::Use]),
    ];
    let mut scenes = Vec::new();
    for steps in 1..=fetch_pour_and_stop.len() {
        let runner = played(&fetch_pour_and_stop[..steps]);
        let mine = runner.sim();
        scenes.push(look::scene3(mine, runner.tick(), look::eye(mine)));
    }
    let roofs: Vec<Tile> = Mine::new(7).roofs().map(|roof| roof.tile).collect();
    let fallen = roofs
        .into_iter()
        .fold(Mine::new(7), |mine, tile| mine.with_fallen_roof(tile, 5))
        .with_cage_after(HOIST_TUNING.travel_ticks);
    scenes.extend(scenes_everywhere(&fallen));
    let mine = Mine::new(7);
    scenes.extend(scenes_everywhere(&mine));
    let body = Body::of(&mine, 0, [0.0, 0.0, 170.0]);
    if let Some(scene) = scenes.last_mut() {
        creature::appear(scene, &body);
    }
    scenes
}

fn same_surface(own: &Mesh, embedded: &Mesh, set: &AssetSet) {
    let name = &own.name;
    let posed = name.starts_with("hand_");
    assert_eq!(own.primitives.len(), embedded.primitives.len(), "{name}");
    for (own, embedded) in own.primitives.iter().zip(&embedded.primitives) {
        let backless = redressed(name) && only_lost_its_back(own, embedded);
        if name.starts_with("hand_") && own.material == "hand_sleeve" {
            same_but_for_its_closed_end(name, own, embedded);
            continue;
        }
        assert!(own.indices == embedded.indices || backless, "{name}");
        assert_eq!(own.positions.len(), embedded.positions.len(), "{name}");
        assert!(posed || own.positions == embedded.positions, "{name}");
        if redressed(name) {
            assert!(own.normals == embedded.normals, "{name}");
            same_after_redressing(name, own, embedded, set);
        } else {
            let drawn = drawn_with(name, &own.material);
            assert_eq!(drawn, embedded.material, "{name}");
            assert!(own.uvs == embedded.uvs, "{name}");
            assert!(normal_image(own) == normal_image(embedded), "{name}");
        }
    }
}

fn same_thing_near_the_eye(own: &Mesh, embedded: &Mesh) {
    let name = &own.name;
    assert_eq!(own.primitives.len(), embedded.primitives.len(), "{name}");
    for (own, embedded) in own.primitives.iter().zip(&embedded.primitives) {
        assert_eq!(own.material, embedded.material, "{name}");
        assert!(own.indices == embedded.indices, "{name}");
        assert!(own.uvs == embedded.uvs, "{name}");
        assert!(
            embedded.normal_map.is_some() || own.material == "void",
            "{name}"
        );
        let in_the_hand = name == "near_can";
        assert!(in_the_hand || own.positions == embedded.positions, "{name}");
    }
}

fn same_but_for_its_closed_end(name: &str, own: &Primitive, embedded: &Primitive) {
    assert_eq!(own.material, embedded.material, "{name}");
    assert!(embedded.indices.starts_with(&own.indices), "{name}");
    assert!(embedded.uvs.starts_with(&own.uvs), "{name}");
    assert!(normal_image(own) == normal_image(embedded), "{name}");
    let more = (embedded.indices.len() - own.indices.len()) / 3;
    assert!(more == 0 || more == SLEEVE_END_TRIANGLES, "{name}: {more}");
}

fn drawn_with<'a>(name: &str, material: &'a str) -> &'a str {
    if name == "hand_lamp_flame" {
        "hand_flame"
    } else {
        material
    }
}

fn redressed(name: &str) -> bool {
    REDRESSED.iter().any(|prefix| name.starts_with(prefix))
}

fn only_lost_its_back(own: &Primitive, embedded: &Primitive) -> bool {
    let kept: BTreeSet<&[u32]> = embedded.indices.chunks_exact(3).collect();
    let faces = || own.indices.chunks_exact(3);
    let lost = faces().filter(|corners| !kept.contains(corners)).count();
    let place = |corner: u32, axis: usize| own.positions[corner as usize][axis];
    let lost_those_on = |axis: usize, level: f32| {
        faces().all(|corners| {
            let touches = corners
                .iter()
                .any(|&corner| (place(corner, axis) - level).abs() < BACK_ROUNDING_CM);
            touches != kept.contains(corners)
        })
    };
    let outermost = |axis: usize| {
        let along = || own.positions.iter().map(move |at| at[axis]);
        [
            along().fold(f32::INFINITY, f32::min),
            along().fold(f32::NEG_INFINITY, f32::max),
        ]
    };
    let whole = lost + kept.len() == own.indices.len() / 3;
    let a_back = |axis| {
        outermost(axis)
            .into_iter()
            .any(|level| lost_those_on(axis, level))
    };
    whole && (lost == 0 || (0..3).any(a_back))
}

fn normal_image(primitive: &Primitive) -> Option<&Image> {
    primitive.normal_map.as_ref().map(|map| &*map.image)
}

fn same_kit_piece(own: &Mesh, drawn: &Mesh, mine: &AssetSet) {
    let name = &own.name;
    assert_eq!(own.primitives.len(), drawn.primitives.len(), "{name}");
    for (own, drawn) in own.primitives.iter().zip(&drawn.primitives) {
        assert_eq!(own.material, drawn.material, "{name}");
        assert!(own.positions == drawn.positions, "{name}");
        assert!(own.normals == drawn.normals, "{name}");
        assert!(own.uvs == drawn.uvs, "{name}");
        match (normal_image(own), normal_image(drawn)) {
            (Some(own), drawn) => assert!(drawn == Some(own), "{name}"),
            (None, Some(drawn)) => {
                let known = mine.normal_maps.values().any(|map| **map == *drawn);
                assert!(known, "{name}");
            }
            (None, None) => {}
        }
    }
}

fn same_but_for_its_lettering(blank: &Mesh, drawn: &Mesh) {
    assert_eq!(blank.primitives.len(), drawn.primitives.len());
    for (blank, drawn) in blank.primitives.iter().zip(&drawn.primitives) {
        assert_eq!(blank.material, drawn.material);
        assert!(blank.indices == drawn.indices);
        assert!(blank.positions == drawn.positions);
        assert!(blank.normals == drawn.normals);
    }
}

fn same_but_for_its_folds(flat: &Mesh, drawn: &Mesh) {
    assert_eq!(flat.primitives.len(), drawn.primitives.len());
    for (flat, drawn) in flat.primitives.iter().zip(&drawn.primitives) {
        assert_eq!(flat.material, drawn.material);
        assert!(flat.indices == drawn.indices);
        assert!(flat.positions == drawn.positions);
    }
}

fn same_after_redressing(name: &str, own: &Primitive, embedded: &Primitive, set: &AssetSet) {
    let turned = TURNED.contains(&(own.material.as_str(), embedded.material.as_str()));
    assert!(turned || own.material == embedded.material, "{name}");
    let own_uvs = own.uvs.iter().map(|&[u, v]| match turned {
        true => [v, u],
        false => [u, v],
    });
    assert_eq!(own.uvs.len(), embedded.uvs.len(), "{name}");
    let mut slides = own_uvs
        .zip(&embedded.uvs)
        .map(|(own, embedded)| [embedded[0] - own[0], embedded[1] - own[1]]);
    let first = slides.next().unwrap_or_default();
    assert!(first[0] == 0.0 || name.contains("_wall_"), "{name}");
    assert!(first[1] == 0.0, "{name}");
    assert!(
        slides.all(|slide| (slide[0] - first[0]).abs() < UV_ROUNDING && slide[1] == 0.0),
        "{name}"
    );
    if let Some(image) = normal_image(embedded) {
        let known = set.normal_maps.values().any(|map| **map == *image);
        assert!(known, "{name}: {}", embedded.material);
    }
}

#[test]
fn the_mine_folder_gives_every_mesh_the_mine_draws() {
    let set = loaded("mine");
    let surface = loaded("surface");
    let hand = loaded_as_it_lies("hand");
    let near = loaded_as_it_lies("near");
    let mut seen_near = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut identical = BTreeSet::new();
    let mut checked = BTreeSet::new();
    let mut seen_held = BTreeSet::new();
    let mut seen_above = BTreeSet::new();
    let scenes = mine_scenes();
    for instance in scenes.iter().flat_map(|scene| &scene.instances) {
        let mesh = &instance.mesh;
        if !checked.insert(Arc::as_ptr(mesh)) {
            continue;
        }
        if mesh.name.starts_with(CREATURE) || mesh.name.ends_with(SLOPED_COPY) {
            continue;
        }
        if mesh.name.starts_with(MADE_IN_CODE) {
            continue;
        }
        if mesh.name.starts_with(LETTERED) {
            same_but_for_its_lettering(set.mesh(LETTERED).unwrap(), mesh);
            seen.insert(LETTERED);
            continue;
        }
        if mesh.name.starts_with(DRAPED) {
            same_but_for_its_folds(set.mesh(&mesh.name).unwrap(), mesh);
            seen.insert(mesh.name.as_str());
            continue;
        }
        if let Ok(own) = surface.mesh(&mesh.name) {
            same_kit_piece(own, mesh, &set);
            seen_above.insert(mesh.name.as_str());
            continue;
        }
        if let Ok(own) = hand.mesh(&mesh.name) {
            same_surface(own, mesh, &hand);
            seen_held.insert(mesh.name.as_str());
            continue;
        }
        if let Ok(own) = near.mesh(&mesh.name) {
            same_thing_near_the_eye(own, mesh);
            seen_near.insert(mesh.name.as_str());
            continue;
        }
        let own = set.mesh(&mesh.name).unwrap();
        same_surface(own, mesh, &set);
        seen.insert(mesh.name.as_str());
        if own == mesh {
            identical.insert(mesh.name.as_str());
        }
    }
    println!("{} seen, identical: {identical:?}", seen.len());
    for name in surface.meshes.keys() {
        assert!(seen_above.contains(name.as_str()), "{name} never appears");
    }
    for name in LAID_WITH_THE_KIT {
        assert!(
            near.meshes.contains_key(name),
            "{name} is not in the folder"
        );
    }
    let laid_later = |name: &&String| LAID_WITH_THE_KIT.contains(&name.as_str());
    for name in near.meshes.keys().filter(|name| !laid_later(name)) {
        assert!(seen_near.contains(name.as_str()), "{name} never appears");
    }
    for name in hand.meshes.keys().filter(|name| *name != AT_THE_CRANK) {
        assert!(seen_held.contains(name.as_str()), "{name} never appears");
    }
    let replaced = |name: &&str| hand.meshes.contains_key(*name) || REMADE.contains(name);
    let names = set.meshes.keys().map(String::as_str);
    for name in names.filter(|name| !replaced(name)) {
        assert!(seen.contains(name), "{name} never appears");
        assert!(redressed(name) || identical.contains(name), "{name}");
    }
}

#[test]
fn the_mine_objects_are_the_same_meshes_and_share_their_normal_maps() {
    let set = loaded("mine");
    let embedded = objects::load();
    for mesh in [&embedded.status_lamp, &embedded.lift] {
        assert!(set.mesh(&mesh.name).unwrap() == mesh, "{}", mesh.name);
    }
    let mut maps: Vec<&Arc<Image>> = Vec::new();
    for primitive in set.meshes.values().flat_map(|mesh| &mesh.primitives) {
        let Some(map) = &primitive.normal_map else {
            continue;
        };
        match maps.iter().find(|known| ***known == map.image) {
            Some(known) => assert!(Arc::ptr_eq(known, &map.image), "{}", primitive.material),
            None => maps.push(&map.image),
        }
    }
    for map in set.normal_maps.values() {
        let twin = maps.iter().find(|known| ***known == *map);
        assert!(twin.is_none_or(|known| Arc::ptr_eq(known, map)));
    }
    assert!(!maps.is_empty());
}

#[test]
fn the_mine_folder_gives_every_texture_the_mine_embeds() {
    let set = loaded("mine");
    let surface = loaded("surface");
    let hand = loaded_as_it_lies("hand");
    let near = loaded_as_it_lies("near");
    let mut embedded: BTreeMap<String, Arc<Image>> = BTreeMap::new();
    for scene in mine_scenes() {
        embedded.extend(scene.textures);
    }
    assert!(embedded.len() >= 18, "{}", embedded.len());
    embedded.retain(|name, _| !name.starts_with(CREATURE_SKIN));
    for (name, image) in &embedded {
        let renamed = RENAMED_TEXTURES.iter().find(|(drawn, _)| drawn == name);
        let file = renamed.map_or(name.as_str(), |(_, file)| file);
        if let Ok(own) = (surface.texture(file))
            .or_else(|_| hand.texture(file))
            .or_else(|_| near.texture(file))
        {
            assert!(own.image == *image, "{name}");
            continue;
        }
        let own = &set.texture(file).unwrap().image;
        if FADED_TEXTURES.contains(&name.as_str()) {
            assert!(faded_from(own, image), "{name}");
        } else {
            assert!(own == image, "{name}");
        }
    }
}

fn faded_from(own: &Image, faded: &Image) -> bool {
    let grey =
        |p: &[u8]| (54 * i32::from(p[0]) + 183 * i32::from(p[1]) + 19 * i32::from(p[2])) / 256;
    own.width == faded.width
        && own.height == faded.height
        && own
            .pixels
            .chunks_exact(4)
            .zip(faded.pixels.chunks_exact(4))
            .all(|(own, faded)| {
                let grey = grey(own);
                own[3] == faded[3]
                    && (0..3).all(|channel| {
                        let from = i32::from(own[channel]);
                        (from.min(grey)..=from.max(grey)).contains(&i32::from(faded[channel]))
                    })
            })
}

#[test]
fn every_file_decodes_to_the_same_content_as_through_the_engine_readers() {
    for name in ["mine", "surface", "lighting", "render_fixtures"] {
        let set = loaded(name);
        for (mesh, own) in &set.meshes {
            let bytes = fs::read(folder(name).join(format!("meshes/{mesh}.glb"))).unwrap();
            assert!(**own == Mesh::from_glb(mesh, &bytes).unwrap(), "{mesh}");
        }
        for (texture, own) in &set.textures {
            let bytes = fs::read(folder(name).join(format!("textures/{texture}.png"))).unwrap();
            assert!(*own.image == Image::from_png(&bytes).unwrap(), "{texture}");
        }
        for (map, own) in &set.normal_maps {
            let bytes = fs::read(folder(name).join(format!("normals/{map}.png"))).unwrap();
            assert!(**own == Image::from_png(&bytes).unwrap(), "{map}");
        }
    }
}

#[test]
fn surfaces_without_a_normal_map_take_the_one_with_their_name() {
    let mut set = loaded("mine");
    let before = set.clone();
    for mesh in set.meshes.values_mut() {
        for primitive in &mut Arc::make_mut(mesh).primitives {
            primitive.normal_map = None;
        }
    }
    let set = set.with_normal_maps();
    let mut mapped = 0;
    for primitive in set.meshes.values().flat_map(|mesh| &mesh.primitives) {
        let map = primitive.normal_map.as_ref();
        let expected = set.normal_maps.get(&primitive.material);
        assert_eq!(map.map(|map| &map.image), expected);
        assert!(map.is_none_or(|map| map.tangents.len() == primitive.positions.len()));
        mapped += usize::from(map.is_some());
    }
    assert!(mapped > 0);
    for (name, mesh) in &before.clone().with_normal_maps().meshes {
        for (kept, old) in mesh.primitives.iter().zip(&before.meshes[name].primitives) {
            assert!(old.normal_map.is_none() || kept.normal_map == old.normal_map);
        }
    }
}
