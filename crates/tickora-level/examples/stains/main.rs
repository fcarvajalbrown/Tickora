use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use tickora_assets::{AssetSet, Folder};
use tickora_core::rng::Rng;
use tickora_render::decal::{Reached, bumps_picture_name, cell_of};
use tickora_render::marks::{self, Area, Layout, Place, Rules, Surface, Thing, off_surface};
use tickora_render::math::Vec3;
use tickora_render::{
    AdapterChoice, DecalBox, Display, Effect, FrameCost, Mesh, MeshInstance, OffscreenSurface,
    PerspectiveCamera, PointLight, Post, Primitive, Renderer, Rotator, Sampling, Scene3, SpotLight,
    Ssao, Stain, ViewMode,
};

const USAGE: &str = "stains look|cost PIECES SHEETS RULES GAME OUT\n\
PIECES holds the meshes, pictures and materials of the target corner, SHEETS the stain sheets of tools/stain_sheets, RULES is a .marks.json file, GAME is assets/gen/mine and OUT the folder for the pictures. No window opens.";
const TILE: f64 = 300.0;
const EYE: f64 = 160.0;
const WARM: [f32; 3] = [1.0, 0.73, 0.43];
const BULB: [f32; 3] = [1.0, 0.92, 0.72];
const WARM_UP: usize = 30;
const ROUNDS: usize = 150;
const WOOD: [f32; 4] = [0.34, 0.31, 0.27, 1.0];

const CORNER: [(&[&str], &[&str]); 4] = [
    (
        &["look_floor_rock_end_a", "look_roof_shale_a"],
        &[
            "look_set_leaning_a",
            "look_set_split_post_a",
            "look_set_leaning_b",
        ],
    ),
    (
        &["look_floor_rock_a", "look_roof_shale_lamp"],
        &["look_set_bent_cap_a", "look_set_leaning_c"],
    ),
    (
        &["look_floor_rock_b", "look_roof_shale_break"],
        &[
            "look_set_bent_cap_b",
            "look_broken_cap",
            "look_set_split_post_b",
        ],
    ),
    (
        &["look_floor_rock_end_b", "look_roof_shale_b"],
        &[
            "look_set_leaning_c",
            "look_set_split_post_a",
            "look_set_leaning_a",
        ],
    ),
];

const LEVELS: [&str; 3] = ["", "_mid", "_far"];
const RAIL_CM: f64 = 30.0;
const SLEEPER_CM: f64 = 75.0;
const WAY_CM: f64 = 25.0;
const HIP_CM: f64 = 95.0;
const SAME_NAIL_CM: f32 = 9.0;

struct Piece {
    id: String,
    instance: MeshInstance,
    levels: Vec<Arc<Mesh>>,
}

type Pieces = Vec<Piece>;

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

struct Shelf {
    pieces: AssetSet,
    sheets: AssetSet,
    game: AssetSet,
}

impl Shelf {
    fn open(paths: &[PathBuf]) -> Result<Shelf, String> {
        let read = |path: &Path| {
            let start = Instant::now();
            let folder = Folder::open(path).map_err(|e| e.to_string())?;
            let set = AssetSet::load_what_works(&folder).with_normal_maps();
            let took = start.elapsed().as_secs_f64() * 1e3;
            println!("{} read in {took:.0} ms", path.display());
            Ok::<_, String>(set)
        };
        Ok(Shelf {
            pieces: read(&paths[0])?,
            sheets: read(&paths[1])?,
            game: read(&paths[3])?,
        })
    }

    fn put(&self, name: &str, at: Vec3, yaw: f64) -> Result<MeshInstance, String> {
        let found = self.pieces.mesh(name).or_else(|_| self.game.mesh(name));
        let mesh = found.map_err(|e| e.to_string())?;
        let mut instance = MeshInstance::new(mesh.clone(), at);
        instance.rotation.yaw = yaw;
        if name.contains("_set_") || name.contains("_cap") {
            instance.color = Some(WOOD);
        }
        Ok(instance)
    }

    fn piece(&self, tile: usize, name: &str, at: Vec3, yaw: f64) -> Result<Piece, String> {
        let instance = self.put(name, at, yaw)?;
        let base = name.trim_end_matches("_mid");
        let simpler = LEVELS.iter().filter_map(|ending| {
            let level = format!("{base}{ending}");
            let found = self.pieces.mesh(&level).ok().cloned();
            found.filter(|mesh| mesh.triangle_count() < instance.mesh.triangle_count())
        });
        let levels = std::iter::once(instance.mesh.clone()).chain(simpler);
        Ok(Piece {
            id: format!("{tile}/{name}/{:.0}/{:.0}", at[0], at[1]),
            levels: levels.collect(),
            instance,
        })
    }

    fn corner(&self) -> Result<Pieces, String> {
        let mut placed = Vec::new();
        let mut walls = b'a';
        for (tile, (flat, sets)) in CORNER.iter().enumerate() {
            let along = tile as f64 * TILE;
            for side in [-1.0, 1.0] {
                let name = format!("look_wall_shale_low_{}_mid", char::from(walls));
                placed.push(self.piece(
                    tile,
                    &name,
                    [along, side * TILE / 2.0, 0.0],
                    side * -90.0,
                )?);
                walls += 1;
            }
            placed.push(self.piece(tile, "gallery_rail", [along, 0.0, 0.0], 0.0)?);
            for name in *flat {
                placed.push(self.piece(tile, name, [along, 0.0, 0.0], 0.0)?);
            }
            let step = if sets.len() == 3 { 100.0 } else { 200.0 };
            for (at, name) in sets.iter().enumerate() {
                let away = (at as f64 - (sets.len() as f64 - 1.0) / 2.0) * step;
                placed.push(self.piece(tile, name, [along + away, 0.0, 0.0], 0.0)?);
            }
        }
        Ok(placed)
    }

    fn scene(&self, instances: Vec<MeshInstance>) -> Scene3 {
        let camera = eye([0.0, 0.0, EYE], [600.0, 0.0, EYE + 21.0]);
        let mut scene = Scene3::new(camera);
        scene.instances = instances;
        for set in [&self.game, &self.pieces, &self.sheets] {
            scene.materials.extend(set.materials.clone());
            let pictures = set.textures.iter();
            let pictures = pictures.map(|(name, texture)| (name.clone(), texture.image.clone()));
            scene.textures.extend(pictures);
        }
        for name in self.sheets.decals.keys() {
            if let Some(image) = self.sheets.normal_maps.get(name) {
                let name = bumps_picture_name(name);
                scene.textures.insert(name, image.clone());
            }
        }
        scene.sampling = Sampling::Trilinear { anisotropy: 8 };
        scene.exposure = 0.75;
        scene.white_point = 1.137;
        scene.ambient = [0.003, 0.002, 0.001];
        scene.post = Post {
            smooth_edges: true,
            ..Post::default()
        };
        scene.ssao = Ssao {
            strength: 1.0,
            radius: 60.0,
        };
        scene
    }
}

fn eye(at: Vec3, to: Vec3) -> PerspectiveCamera {
    let [x, y, z] = [0, 1, 2].map(|axis| to[axis] - at[axis]);
    let turn = Rotator::new(
        z.atan2(x.hypot(y)).to_degrees(),
        y.atan2(x).to_degrees(),
        0.0,
    );
    PerspectiveCamera {
        location: at,
        rotation: turn,
        fov: 80.0,
    }
}

fn point(at: Vec3, color: [f32; 3], intensity: f32, radius: f64, falloff_pow: f32) -> PointLight {
    PointLight {
        location: at,
        color,
        intensity,
        attenuation_radius: radius,
        falloff_pow,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
    }
}

fn spot(at: Vec3, turn: Rotator, color: [f32; 3], intensity: f32, radius: f64) -> SpotLight {
    SpotLight {
        color,
        intensity,
        attenuation_radius: radius,
        falloff_pow: 0.5,
        spot_falloff_pow: 0.8,
        cast_shadows: true,
        ..SpotLight::new(at, turn)
    }
}

fn light(scene: &mut Scene3, kind: &str) {
    let at = scene.camera.location;
    let [forward, right, up] = scene.camera.rotation.axes();
    let hand = [0, 1, 2].map(|i| at[i] + forward[i] * 20.0 + right[i] * 28.0 - up[i] * 30.0);
    if kind.contains("lantern") {
        let mut lantern = spot(hand, scene.camera.rotation, WARM, 0.8, 900.0);
        lantern.fov = 124.0;
        scene.spots.push(lantern);
        scene.lights.push(point(hand, WARM, 0.75, 400.0, 2.0));
    }
    if kind.contains("bulb") {
        let lamp = [TILE, 0.0, 205.0];
        let mut bulb = spot(lamp, Rotator::new(-90.0, 0.0, 0.0), BULB, 10.0, 500.0);
        bulb.fov = 150.0;
        scene.spots.push(bulb);
        scene.lights.push(point(lamp, BULB, 0.3, 400.0, 1.5));
    }
    if kind.contains("row") {
        for along in [0.0, 300.0, 600.0, 900.0] {
            let lamp = [along, at[1] * 0.7, 190.0];
            scene.lights.push(point(lamp, BULB, 1.1, 500.0, 1.0));
        }
        scene.camera.fov = 100.0;
    }
    if kind.contains("even") {
        scene.lights.push(point(at, [1.0; 3], 1.5, 1_500.0, 1.0));
    }
}

fn stick(instances: &mut [MeshInstance], stains: &[Stain]) -> Reached {
    let placed: Vec<_> = instances
        .iter()
        .map(|one| (one, vec![one.mesh.clone()]))
        .collect();
    let (marks, reached) = marks::stick(&placed, stains, threads());
    for (instance, marks) in instances.iter_mut().zip(marks) {
        instance.marks = marks;
    }
    reached.into_iter().fold(Reached::default(), Reached::and)
}

fn nails(piece: &Piece) -> Vec<Vec3> {
    let mut found: Vec<([f32; 3], usize)> = Vec::new();
    let irons = piece.instance.mesh.primitives.iter();
    let nailed = piece.id.contains("_set_");
    for at in irons
        .filter(|one| nailed && one.material == "iron")
        .flat_map(|one| &one.positions)
    {
        let near = |known: &&mut ([f32; 3], usize)| {
            let away = (0..3).map(|i| (known.0[i] / known.1 as f32 - at[i]).powi(2));
            away.sum::<f32>().sqrt() < SAME_NAIL_CM
        };
        match found.iter_mut().find(near) {
            Some(known) => {
                known.0 = [0, 1, 2].map(|i| known.0[i] + at[i]);
                known.1 += 1;
            }
            None => found.push((*at, 1)),
        }
    }
    let model = piece.instance.model();
    let placed = found.into_iter().map(|(sum, count)| {
        let [x, y, z] = sum.map(|v| f64::from(v) / count as f64);
        let [x, y, z, _] = model.apply([x, y, z, 1.0]);
        [x, y, z]
    });
    placed.collect()
}

fn things(corner: &Pieces) -> Vec<(String, &'static str, Vec3)> {
    let mut things = vec![("lamp".to_string(), "spot_light", [TILE, 0.0, 212.0])];
    for piece in corner {
        for (at, nail) in nails(piece).into_iter().enumerate() {
            things.push((format!("{}/{at}", piece.id), "nail", nail));
        }
    }
    let long = CORNER.len() as f64 * TILE;
    for at in 0..(long / WAY_CM) as usize {
        let place = [at as f64 * WAY_CM - TILE / 2.0, 0.0, HIP_CM];
        things.push((format!("way/{at}"), "way", place));
    }
    let sleepers = (CORNER.len() as f64 * TILE / SLEEPER_CM) as usize;
    for at in 0..sleepers {
        for side in [-1.0, 1.0] {
            let place = [at as f64 * SLEEPER_CM - TILE / 2.0, side * RAIL_CM, 4.0];
            things.push((format!("rail/{at}/{side}"), "rail", place));
        }
    }
    things
}

fn ruled(shelf: &Shelf, corner: &Pieces, path: &Path, threads: usize) -> Result<Layout, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let rules = Rules::parse(&name, &text)?;
    let surfaces: Vec<Surface<'_>> = corner
        .iter()
        .map(|piece| Surface {
            id: &piece.id,
            instance: &piece.instance,
        })
        .collect();
    let things = things(corner);
    let things: Vec<Thing<'_>> = things
        .iter()
        .map(|(id, kind, at)| Thing { id, kind, at: *at })
        .collect();
    let long = CORNER.len() as f64 * TILE;
    let area = Area {
        bounds: DecalBox {
            centre: [(long - TILE) / 2.0, 0.0, 120.0],
            rotation: Rotator::default(),
            size: [2.0 * TILE, long, 240.0],
        },
        seed: 5,
        amount: 1.0,
    };
    let place = Place {
        surfaces: &surfaces,
        things: &things,
        looks: &shelf.sheets.decals,
        known: &|name| {
            let sets = [&shelf.pieces, &shelf.game];
            sets.iter().any(|set| set.materials.contains_key(name))
        },
    };
    let layout = marks::lay(&rules, &area, &place, threads);
    for (number, rule) in rules.rules.iter().enumerate() {
        let count = layout.laid.iter().filter(|one| one.rule == number).count();
        println!("{count:4} {}", rule.name);
    }
    for said in &layout.said {
        println!("{said}");
    }
    Ok(layout)
}

fn marked(corner: &Pieces, stains: &[Stain], level: usize, threads: usize) -> Vec<MeshInstance> {
    let start = Instant::now();
    let placed: Vec<_> = corner
        .iter()
        .map(|piece| (&piece.instance, piece.levels.clone()))
        .collect();
    let (marks, reached) = marks::stick(&placed, stains, threads);
    let took = start.elapsed().as_secs_f64() * 1e3;
    let all = reached
        .iter()
        .copied()
        .fold(Reached::default(), Reached::and);
    let lost = reached.iter().filter(|one| one.triangles == 0).count();
    println!(
        "{} stains, {} triangles near, {} left out, {lost} reach nothing, all levels cut in {took:.0} ms on {threads} threads",
        stains.len(),
        all.triangles,
        all.left_out,
    );
    let mut instances = bare_at(corner, level);
    for (instance, marks) in instances.iter_mut().zip(marks) {
        instance.marks = marks;
    }
    for said in marks::without_a_cut(&instances) {
        println!("{said}");
    }
    instances
}

fn bare_at(corner: &Pieces, level: usize) -> Vec<MeshInstance> {
    let shown = |piece: &Piece| {
        let mut instance = piece.instance.clone();
        instance.mesh = piece.levels[level.min(piece.levels.len() - 1)].clone();
        instance
    };
    corner.iter().map(shown).collect()
}

struct Easel {
    renderer: Renderer,
    target: OffscreenSurface,
}

impl Easel {
    fn new() -> Result<Easel, String> {
        let renderer = Renderer::new(AdapterChoice::from_env()?)?;
        let target = renderer.offscreen(960, 540)?;
        Ok(Easel { renderer, target })
    }

    fn picture(&mut self, scene: &Scene3, path: &Path) -> Result<(), String> {
        let (display, camera) = (Display::default(), &scene.camera);
        self.renderer.draw3(
            &mut self.target,
            scene,
            camera,
            ViewMode::Lit,
            &display,
            &[],
        )?;
        let image = self.renderer.read_offscreen(&self.target)?;
        std::fs::write(path, image.to_png()?).map_err(|e| e.to_string())
    }
}

fn block(material: &str, low: Vec3, high: Vec3, steps: usize) -> Arc<Mesh> {
    let mut primitive = Primitive {
        material: material.to_string(),
        base_color: [1.0; 4],
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        indices: Vec::new(),
        normal_map: None,
    };
    for (axis, side) in (0..3).flat_map(|axis| [(axis, 0.0), (axis, 1.0)]) {
        let first = primitive.positions.len() as u32;
        let (across, up) = ((axis + 1) % 3, (axis + 2) % 3);
        for at in 0..(steps + 1) * (steps + 1) {
            let mut share = [0.0; 3];
            share[axis] = side;
            share[across] = (at % (steps + 1)) as f64 / steps as f64;
            share[up] = (at / (steps + 1)) as f64 / steps as f64;
            let place = [0, 1, 2].map(|i| (low[i] + (high[i] - low[i]) * share[i]) as f32);
            let mut normal = [0.0; 3];
            normal[axis] = side as f32 * 2.0 - 1.0;
            primitive.positions.push(place);
            primitive.normals.push(normal);
            primitive
                .uvs
                .push([place[across] / 200.0, -place[up] / 200.0]);
        }
        let row = steps as u32 + 1;
        for at in (0..(steps * steps) as u32).map(|at| at / (row - 1) * row + at % (row - 1)) {
            let at = first + at;
            let quad = [at, at + 1, at + row, at + 1, at + row + 1, at + row];
            primitive.indices.extend(quad);
        }
    }
    Arc::new(Mesh {
        name: material.to_string(),
        primitives: vec![primitive],
    })
}

fn one(shelf: &Shelf, name: &str, cell: u32, at: Vec3, turn: Rotator, size: [f64; 3]) -> Stain {
    let look = shelf.sheets.decals[name];
    let bounds = DecalBox {
        centre: at,
        rotation: turn,
        size,
    };
    Stain {
        cell: cell_of(look.cells, cell),
        opacity: look.opacity,
        bumps: look.bumps,
        ..Stain::new(name, look.paints, bounds)
    }
}

fn trial(shelf: &Shelf) -> Result<Scene3, String> {
    let pale = block(
        "wall_shale",
        [300.0, -300.0, 0.0],
        [320.0, 300.0, 260.0],
        30,
    );
    let floor = block(
        "floor_rock",
        [-100.0, -300.0, -20.0],
        [320.0, 300.0, 0.0],
        30,
    );
    let chest = block("cutwood", [180.0, -150.0, 0.0], [250.0, -70.0, 75.0], 8);
    let mut instances = vec![
        MeshInstance::new(pale, [0.0; 3]),
        MeshInstance::new(floor, [0.0; 3]),
        MeshInstance::new(chest, [0.0; 3]),
        shelf.put("look_set_sound_a", [240.0, 0.0, 0.0], 0.0)?,
    ];
    let ahead = Rotator::new(90.0, 0.0, 0.0);
    let wall =
        |name: &str, cell, y: f64, z: f64, size| one(shelf, name, cell, [300.0, y, z], ahead, size);
    let mut stains = Vec::new();
    for (away, y) in [(0.0, -90.0), (40.0, 0.0), (60.0, 90.0)] {
        let mut soot = wall("marks/soot", 1, y, 205.0, [80.0, 40.0, 100.0]);
        soot.bounds.centre[0] -= away;
        stains.push(soot);
    }
    for (order, name, cell) in [
        (1, "marks/dirt", 2),
        (2, "marks/rust", 0),
        (3, "marks/chalk", 1),
    ] {
        let mut layer = wall(name, cell, 60.0, 120.0, [60.0, 60.0, 30.0]);
        layer.order = order;
        stains.push(layer);
    }
    let damp = wall("marks/damp", 1, -20.0, 110.0, [60.0, 120.0, 30.0]);
    stains.push(damp);
    stains.push(wall("marks/plaster", 1, -80.0, 120.0, [50.0, 50.0, 30.0]));
    let side = off_surface([0.0, 1.0, 0.0], 0.0);
    stains.push(one(
        shelf,
        "marks/soot",
        3,
        [215.0, -70.0, 60.0],
        side,
        [90.0, 45.0, 40.0],
    ));
    stains.push(one(
        shelf,
        "marks/rust",
        2,
        [180.0, -110.0, 45.0],
        ahead,
        [30.0, 60.0, 30.0],
    ));
    let post = [225.0, 125.0, 120.0];
    stains.push(one(shelf, "marks/hand", 1, post, ahead, [24.0, 24.0, 30.0]));
    stains.push(one(
        shelf,
        "marks/split",
        1,
        [225.0, 125.0, 70.0],
        ahead,
        [8.0, 60.0, 30.0],
    ));
    stick(&mut instances, &stains);
    let mut scene = shelf.scene(instances);
    scene.camera = eye([-10.0, 40.0, 140.0], [300.0, -10.0, 105.0]);
    Ok(scene)
}

type View = (&'static str, &'static str, Vec3, Vec3);

const VIEWS: [View; 12] = [
    (
        "01_far_lantern",
        "lantern",
        [-60.0, 0.0, EYE],
        [600.0, 0.0, EYE - 20.0],
    ),
    (
        "02_far_bulb",
        "bulb",
        [-60.0, 0.0, EYE],
        [600.0, 0.0, EYE - 20.0],
    ),
    (
        "03_middle_lantern",
        "lantern",
        [120.0, 60.0, EYE],
        [370.0, -145.0, 115.0],
    ),
    (
        "04_middle_bulb",
        "bulb",
        [120.0, 60.0, EYE],
        [370.0, -145.0, 115.0],
    ),
    (
        "05_middle_other_side",
        "lantern",
        [560.0, -60.0, EYE],
        [330.0, 145.0, 110.0],
    ),
    (
        "06_near_wall_lantern",
        "lantern",
        [270.0, -40.0, 140.0],
        [320.0, -150.0, 115.0],
    ),
    (
        "07_near_wall_bulb",
        "bulb",
        [270.0, -40.0, 140.0],
        [320.0, -150.0, 115.0],
    ),
    (
        "08_near_post_lantern",
        "lantern",
        [160.0, 35.0, 135.0],
        [212.0, 118.0, 105.0],
    ),
    (
        "09_near_post_bulb",
        "bulb",
        [160.0, 35.0, 135.0],
        [212.0, 118.0, 105.0],
    ),
    (
        "10_cap_lantern",
        "lantern",
        [150.0, 10.0, 150.0],
        [260.0, -20.0, 215.0],
    ),
    (
        "11_floor_lantern",
        "lantern",
        [150.0, 0.0, EYE],
        [330.0, 40.0, 0.0],
    ),
    (
        "12_foot_lantern",
        "lantern",
        [340.0, 40.0, 100.0],
        [440.0, -140.0, 30.0],
    ),
];

const ROWS: [View; 3] = [
    (
        "row_left",
        "row",
        [450.0, 135.0, 125.0],
        [450.0, -150.0, 110.0],
    ),
    (
        "row_right",
        "row",
        [450.0, -135.0, 125.0],
        [450.0, 150.0, 110.0],
    ),
    (
        "row_lantern",
        "lantern",
        [60.0, 95.0, EYE],
        [500.0, -150.0, 105.0],
    ),
];

fn look(shelf: &Shelf, rules: &Path, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut easel = Easel::new()?;
    for kind in ["lantern", "even", "dark"] {
        let mut scene = trial(shelf)?;
        light(&mut scene, kind);
        easel.picture(&scene, &out.join(format!("trial_{kind}.png")))?;
    }
    let corner = shelf.corner()?;
    let stains = ruled(shelf, &corner, rules, threads())?.stains();
    for (level, views) in [
        (0, &VIEWS[..]),
        (0, &ROWS[..]),
        (1, &VIEWS[..4]),
        (2, &VIEWS[..4]),
    ] {
        let stained = marked(&corner, &stains, level, threads());
        let bare = bare_at(&corner, level);
        for (ending, instances) in [("a_bare", &bare), ("b_stained", &stained)] {
            for (name, lamps, at, to) in views {
                let mut scene = shelf.scene(instances.clone());
                scene.camera = eye(*at, *to);
                light(&mut scene, lamps);
                let name = match level {
                    0 => format!("{name}_{ending}.png"),
                    _ => format!("level{level}_{name}_{ending}.png"),
                };
                easel.picture(&scene, &out.join(name))?;
            }
        }
    }
    Ok(())
}

fn in_view(scene: &Scene3, stain: &Stain) -> bool {
    let [x, y, z] = stain.bounds.centre;
    let clip = scene
        .camera
        .view_projection(1920, 1080)
        .apply([x, y, z, 1.0]);
    clip[3] > 0.0 && clip[0].abs() < clip[3] && clip[1].abs() < clip[3]
}

fn middle(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn processor(cost: &FrameCost) -> f64 {
    cost.geometry_ms
        + cost.shadows_ms
        + cost.textures_ms
        + cost.pipelines_ms
        + cost.record_ms
        + cost.submit_ms
}

type Variant = (String, Scene3);

fn timed(renderer: &Renderer, title: &str, variants: &[Variant]) -> Result<(), String> {
    let display = Display::default();
    let mut rng = Rng::from_seed(7);
    let mut target = renderer.offscreen(1920, 1080)?;
    renderer.time_effects(&mut target)?;
    for (_, scene) in variants {
        renderer.preload_offscreen(&mut target, scene, &display)?;
    }
    let mut spent: Vec<Vec<[f64; 3]>> = vec![Vec::new(); variants.len()];
    let mut order: Vec<usize> = (0..variants.len()).collect();
    for round in 0..WARM_UP + ROUNDS {
        for last in (1..order.len()).rev() {
            order.swap(last, rng.below(last as u32 + 1) as usize);
        }
        for &at in &order {
            let scene = &variants[at].1;
            for repeat in 0..4 {
                let camera = &scene.camera;
                renderer.draw3(&mut target, scene, camera, ViewMode::Lit, &display, &[])?;
                if round < WARM_UP || repeat < 3 {
                    continue;
                }
                let cost = target.cost();
                let effects = cost.effects.unwrap_or_default();
                let card: f64 = Effect::ALL
                    .map(|one| effects.milliseconds(one))
                    .iter()
                    .sum();
                let surfaces = effects.milliseconds(Effect::Surfaces);
                spent[at].push([card, surfaces, processor(&cost)]);
            }
        }
    }
    println!("\n| {title} | Card ms | Surfaces ms | Processor ms |");
    for ((name, _), rows) in variants.iter().zip(&spent) {
        let column = |at: usize| middle(rows.iter().map(|row| row[at]).collect());
        let [card, surfaces, processor] = [column(0), column(1), column(2)];
        println!("| {name} | {card:.2} | {surfaces:.2} | {processor:.2} |");
    }
    Ok(())
}

fn counted(base: &Scene3, stains: &[Stain]) -> Vec<Variant> {
    let mut variants = vec![("0".to_string(), base.clone())];
    for count in [8, 90, 300] {
        let count = count.min(stains.len());
        let mut scene = base.clone();
        let start = Instant::now();
        let reached = stick(&mut scene.instances, &stains[..count]);
        let took = start.elapsed().as_secs_f64() * 1e3;
        let cuts = scene.instances.iter().filter_map(|one| one.marks.as_ref());
        let draws: usize = cuts.flat_map(|marks| marks.levels()).map(<[_]>::len).sum();
        println!(
            "{count}: {} triangles, {draws} draws at most, cut in {took:.0} ms",
            reached.triangles
        );
        variants.push((count.to_string(), scene));
    }
    variants
}

fn layered(shelf: &Shelf, base: &Scene3) -> Vec<Variant> {
    let mut near = base.clone();
    near.camera = eye([300.0, -20.0, 130.0], [300.0, -150.0, 130.0]);
    let mut variants = vec![("0".to_string(), near.clone())];
    let turn = off_surface([0.0, 1.0, 0.0], 0.0);
    for name in ["marks/dirt", "marks/damp"] {
        for layers in [1, 3] {
            let mut whole = one(
                shelf,
                name,
                0,
                [300.0, -150.0, 130.0],
                turn,
                [290.0, 240.0, 60.0],
            );
            let [left, top, wide, high] = whole.cell;
            whole.cell = [
                left + wide * 0.45,
                top + high * 0.45,
                wide * 0.1,
                high * 0.1,
            ];
            let stains: Vec<Stain> = (0..layers)
                .map(|order| Stain {
                    order,
                    ..whole.clone()
                })
                .collect();
            let mut scene = near.clone();
            stick(&mut scene.instances, &stains);
            variants.push((
                format!("{name} over the whole picture, {layers} deep"),
                scene,
            ));
        }
    }
    variants
}

fn cost(shelf: &Shelf, rules: &Path) -> Result<(), String> {
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    let corner = shelf.corner()?;
    for threads in [1, threads()] {
        let start = Instant::now();
        let laid = ruled(shelf, &corner, rules, threads)?;
        let took = start.elapsed().as_secs_f64() * 1e3;
        println!("laid in {took:.0} ms on {threads} threads");
        marked(&corner, &laid.stains(), 0, threads);
    }
    let bare = bare_at(&corner, 0);
    let mut base = shelf.scene(bare);
    light(&mut base, "lantern bulb");
    let all = ruled(shelf, &corner, rules, threads())?.stains();
    let mut stains = all.clone();
    stains.retain(|stain| in_view(&base, stain));
    let mut rng = Rng::from_seed(7);
    for last in (1..stains.len()).rev() {
        stains.swap(last, rng.below(last as u32 + 1) as usize);
    }
    println!("{} stains in view, {}", stains.len(), renderer.info().name);
    for at in 0..4 {
        let place = [f64::from(at) * 250.0, 0.0, 150.0];
        base.lights.push(point(place, BULB, 0.3, 1_000.0, 1.5));
    }
    timed(
        &renderer,
        "Stains in view, 8 lamps",
        &counted(&base, &stains),
    )?;
    let views = [VIEWS[0], VIEWS[2], VIEWS[5], VIEWS[7]];
    for (name, _, at, to) in views {
        let mut plain = base.clone();
        plain.camera = eye(at, to);
        let mut ruled = plain.clone();
        ruled.instances = marked(&corner, &all, 0, threads());
        timed(
            &renderer,
            name,
            &[("bare".to_string(), plain), ("rules".to_string(), ruled)],
        )?;
    }
    timed(
        &renderer,
        "Eye 130 cm from a wall, 8 lamps",
        &layered(shelf, &base),
    )
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let paths: Vec<PathBuf> = args.iter().skip(1).map(PathBuf::from).collect();
    if paths.len() != 5 {
        return Err(USAGE.to_string());
    }
    let start = Instant::now();
    let shelf = Shelf::open(&paths)?;
    println!("read in {:.0} s", start.elapsed().as_secs_f64());
    match args[0].as_str() {
        "look" => look(&shelf, &paths[2], &paths[4]),
        "cost" => cost(&shelf, &paths[2]),
        _ => Err(USAGE.to_string()),
    }
}
