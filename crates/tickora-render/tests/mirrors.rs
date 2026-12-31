use std::sync::{Arc, OnceLock};

use tickora_render::{
    AdapterChoice, Display, Emitter, Fog, FrameCost, Image, Material, Mesh, MeshInstance,
    PerspectiveCamera, Primitive, Renderer, Rotator, Scene3, SpotLight, ViewMode,
};

const SIDE: u32 = 240;
const MIDDLE: (u32, u32) = (SIDE / 2, SIDE / 2);
const MIRROR_CM: f64 = 200.0;
const CLEAN: Material = Material::mirror(1.0);

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn sheet(material: &str, half: f32, at: [f64; 3], yaw: f64) -> MeshInstance {
    let corner = |y: f32, z: f32| [0.0, y * half, z * half];
    let mesh = Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            positions: vec![
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    let mut placed = MeshInstance::new(Arc::new(mesh), at);
    placed.rotation = Rotator::new(0.0, yaw, 0.0);
    placed
}

fn block(material: &str, half: [f32; 3], at: [f64; 3]) -> MeshInstance {
    let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for axis in 0..3 {
        let (one, two) = ((axis + 1) % 3, (axis + 2) % 3);
        for side in [-1.0_f32, 1.0] {
            let first = positions.len() as u32;
            for (a, b) in [(-side, -1.0), (side, -1.0), (side, 1.0), (-side, 1.0)] {
                let mut corner = [0.0; 3];
                corner[axis] = side * half[axis];
                corner[one] = a * half[one];
                corner[two] = b * half[two];
                positions.push(corner);
                let mut normal = [0.0; 3];
                normal[axis] = side;
                normals.push(normal);
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
        }
    }
    let mesh = Mesh {
        name: material.to_string(),
        primitives: vec![Primitive {
            material: material.to_string(),
            base_color: [1.0; 4],
            uvs: vec![[0.0; 2]; positions.len()],
            positions,
            normals,
            indices,
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    MeshInstance::new(Arc::new(mesh), at)
}

fn shining(color: [f32; 3]) -> Material {
    Material {
        color: [0.0; 3],
        ..Material::MATTE.glowing(color)
    }
}

fn room(instances: Vec<MeshInstance>) -> Scene3 {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
    let mut scene = Scene3::new(camera);
    scene.instances = instances;
    for (name, material) in [
        ("mirror", CLEAN),
        ("lamp", shining([0.9; 3])),
        ("red", shining([0.8, 0.0, 0.0])),
        ("green", shining([0.0, 0.7, 0.0])),
        ("blue", shining([0.0, 0.0, 0.8])),
        ("grey", Material::MATTE),
    ] {
        scene.materials.insert(name.to_string(), material);
    }
    scene
}

fn mirror() -> MeshInstance {
    sheet("mirror", 150.0, [MIRROR_CM, 0.0, 0.0], 0.0)
}

fn shown(scene: &Scene3, display: &Display) -> (Image, FrameCost) {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let (camera, mode) = (&scene.camera, ViewMode::Lit);
    renderer
        .draw3(&mut target, scene, camera, mode, display, &[])
        .unwrap();
    let image = renderer.read_offscreen(&target).unwrap();
    (image, target.cost())
}

fn draw(scene: &Scene3) -> Image {
    shown(scene, &Display::default()).0
}

fn mirrors(scene: &Scene3) -> u32 {
    shown(scene, &Display::default()).1.mirrors
}

fn pixel(image: &Image, (x, y): (u32, u32)) -> [i32; 3] {
    let at = ((y * image.width + x) * 4) as usize;
    [0, 1, 2].map(|part| i32::from(image.pixels[at + part]))
}

fn count(image: &Image, is_wanted: impl Fn([i32; 3]) -> bool) -> usize {
    let texels = image.pixels.chunks_exact(4);
    texels
        .filter(|it| is_wanted([it[0], it[1], it[2]].map(i32::from)))
        .count()
}

fn middle_of(image: &Image, is_wanted: impl Fn([i32; 3]) -> bool) -> Option<[f64; 2]> {
    let (mut sum, mut found) = ([0.0; 2], 0.0);
    for y in 0..image.height {
        for x in 0..image.width {
            if is_wanted(pixel(image, (x, y))) {
                sum = [sum[0] + f64::from(x) + 0.5, sum[1] + f64::from(y) + 0.5];
                found += 1.0;
            }
        }
    }
    (found > 0.0).then(|| sum.map(|part| part / found))
}

fn place_of([x, y, z]: [f64; 3]) -> [f64; 2] {
    let side = f64::from(SIDE);
    [(0.5 + 0.5 * y / x) * side, (0.5 - 0.5 * z / x) * side]
}

fn is_bright([red, green, blue]: [i32; 3]) -> bool {
    red.min(green).min(blue) > 120
}

#[test]
fn a_lamp_opposite_a_mirror_is_seen_at_the_predicted_place() {
    for [behind, aside, above] in [[150.0, 60.0, 30.0], [80.0, -90.0, -40.0]] {
        let lamp = sheet("lamp", 20.0, [-behind, aside, above], 0.0);
        let mut scene = room(vec![mirror(), lamp]);
        let image = draw(&scene);
        let found = middle_of(&image, is_bright).expect("the lamp is in the mirror");
        let wanted = place_of([2.0 * MIRROR_CM + behind, aside, above]);
        for (found, wanted) in found.iter().zip(wanted) {
            assert!((found - wanted).abs() < 1.5, "{found} {wanted}");
        }
        scene.instances.remove(0);
        assert_eq!(middle_of(&draw(&scene), is_bright), None);
    }
}

#[test]
fn a_mirror_shows_the_same_as_the_room_built_again_behind_it() {
    let things = [
        ("red", [-60.0, 70.0, 20.0]),
        ("green", [120.0, -80.0, -60.0]),
        ("blue", [-200.0, -40.0, 60.0]),
    ];
    let placed = |away: &dyn Fn(f64) -> f64| {
        let sheets = things.iter();
        sheets
            .map(|(name, [x, y, z])| sheet(name, 25.0, [away(*x), *y, *z], 0.0))
            .collect::<Vec<_>>()
    };
    let mut own = placed(&|x| x);
    let mut both = own.clone();
    own.push(sheet("mirror", 300.0, [MIRROR_CM, 0.0, 0.0], 0.0));
    both.extend(placed(&|x| 2.0 * MIRROR_CM - x));
    let (seen, built) = (draw(&room(own)), draw(&room(both)));
    let apart = |(one, other): (&u8, &u8)| i32::from(*one).abs_diff(i32::from(*other)) > 30;
    let differ = seen
        .pixels
        .iter()
        .zip(&built.pixels)
        .filter(|it| apart(*it));
    let differ = differ.count();
    assert!(count(&built, |it| it.iter().sum::<i32>() > 60) > 600);
    assert!(differ < 700, "{differ}");
}

#[test]
fn a_leaning_mirror_seen_by_a_turned_eye_shows_the_lamp_where_it_belongs() {
    let mut scene = room(vec![mirror()]);
    let turn = Rotator::new(-14.0, 18.0, 5.0);
    scene.instances[0].rotation = turn;
    scene.camera = PerspectiveCamera::new([0.0; 3], Rotator::new(4.0, -6.0, 8.0), 90.0).unwrap();
    let normal = turn.axes()[0].map(|part| -part);
    let lamp = [-90.0, 30.0, 25.0];
    let before: f64 = (0..3)
        .map(|axis| normal[axis] * (lamp[axis] - [MIRROR_CM, 0.0, 0.0][axis]))
        .sum();
    let image = [0, 1, 2].map(|axis| lamp[axis] - 2.0 * before * normal[axis]);
    let clip = scene
        .camera
        .view_projection(SIDE, SIDE)
        .apply([image[0], image[1], image[2], 1.0]);
    let side = f64::from(SIDE);
    let wanted = [
        (0.5 + 0.5 * clip[0] / clip[3]) * side,
        (0.5 - 0.5 * clip[1] / clip[3]) * side,
    ];
    scene.instances.push(block("lamp", [12.0; 3], lamp));
    let found = middle_of(&draw(&scene), is_bright).expect("the lamp is in the mirror");
    for (found, wanted) in found.iter().zip(wanted) {
        assert!((found - wanted).abs() < 2.5, "{found} {wanted}");
    }
}

#[test]
fn nothing_behind_a_mirror_is_seen_in_it() {
    let is_red = |[red, green, _]: [i32; 3]| red > 60 && green < 40;
    let scene = room(vec![
        mirror(),
        sheet("red", 150.0, [MIRROR_CM + 1.0, 0.0, 0.0], 0.0),
        block("red", [40.0; 3], [MIRROR_CM + 60.0, 0.0, 0.0]),
    ]);
    assert_eq!(count(&draw(&scene), is_red), 0);
    let mut open = scene.clone();
    open.instances.remove(0);
    assert!(count(&draw(&open), is_red) > 1_000);
    let mut across = scene;
    let wall = block("red", [60.0, 5.0, 60.0], [MIRROR_CM, 40.0, 0.0]);
    across.instances.push(wall);
    assert!(count(&draw(&across), is_red) > 100);
}

#[test]
fn a_mirror_is_drawn_again_only_while_it_is_seen_and_wanted() {
    let scene = room(vec![mirror(), sheet("lamp", 20.0, [-150.0, 0.0, 0.0], 0.0)]);
    let (with, cost) = shown(&scene, &Display::default());
    assert_eq!(cost.mirrors, 1);
    assert_eq!(cost.mirror_triangles, 2);
    let off = Display {
        mirrors: false,
        ..Display::default()
    };
    let (without, cost) = shown(&scene, &off);
    assert_eq!(cost.mirrors, 0);
    assert!(is_bright(pixel(&with, MIDDLE)) && !is_bright(pixel(&without, MIDDLE)));
    let mut turned_away = scene.clone();
    turned_away.camera.rotation = Rotator::new(0.0, 180.0, 0.0);
    assert_eq!(mirrors(&turned_away), 0);
    let mut from_behind = turned_away;
    from_behind.camera.location = [MIRROR_CM + 150.0, 0.0, 0.0];
    assert_eq!(mirrors(&from_behind), 0);
    let mut walled = scene.clone();
    let wall = block("grey", [5.0, 190.0, 190.0], [150.0, 0.0, 0.0]);
    walled.instances.push(wall);
    assert_eq!(mirrors(&walled), 0);
    walled.instances[2].location[1] = 100.0;
    assert_eq!(mirrors(&walled), 1);
    assert_eq!(
        mirrors(&room(vec![sheet("grey", 50.0, [90.0, 0.0, 0.0], 0.0)])),
        0
    );
}

#[test]
fn the_largest_mirror_shows_the_room_and_those_beside_it_on_its_wall_do_too() {
    let lamp = sheet("lamp", 400.0, [-150.0, 0.0, 0.0], 0.0);
    let pane = |half: f32, y: f64| sheet("mirror", half, [MIRROR_CM, y, 0.0], 0.0);
    let at = |y: f64| {
        let [x, y] = place_of([MIRROR_CM, y, 0.0]);
        (x as u32, y as u32)
    };
    let mut scene = room(vec![pane(50.0, -70.0), pane(30.0, 70.0), lamp]);
    let (image, cost) = shown(&scene, &Display::default());
    assert_eq!(cost.mirrors, 1);
    assert!(is_bright(pixel(&image, at(-70.0))) && is_bright(pixel(&image, at(70.0))));
    scene.instances[1].location[0] += 5.0;
    let (image, cost) = shown(&scene, &Display::default());
    assert_eq!(cost.mirrors, 1);
    assert!(is_bright(pixel(&image, at(-70.0))));
    assert!(!is_bright(pixel(&image, at(70.0))));
}

#[test]
fn two_mirrors_facing_each_other_end_after_one() {
    let mut scene = room(vec![
        mirror(),
        sheet("mirror", 150.0, [-MIRROR_CM, 0.0, 0.0], 180.0),
    ]);
    scene.ambient = [0.4; 3];
    let (image, cost) = shown(&scene, &Display::default());
    assert_eq!(cost.mirrors, 1);
    let [red, ..] = pixel(&image, MIDDLE);
    assert!(red > 40, "{red}");
}

#[test]
fn a_box_is_a_mirror_on_the_side_that_is_looked_at() {
    let scene = room(vec![
        block("mirror", [2.0, 100.0, 100.0], [MIRROR_CM, 0.0, 0.0]),
        sheet("lamp", 30.0, [-150.0, 0.0, 0.0], 0.0),
    ]);
    assert!(is_bright(pixel(&draw(&scene), MIDDLE)));
}

#[test]
fn smoke_and_glass_are_seen_in_a_mirror_and_smoke_behind_it_is_not() {
    let smoke = |ahead: f64| Emitter {
        at: [ahead, 0.0, 0.0],
        size: [5.0, 60.0, 60.0],
        amount: 200,
        width: [60.0; 2],
        color: [[0.0, 1.0, 0.0]; 2],
        glow: [1.0; 2],
        catches_light: false,
        hides: 1.0,
        ..Emitter::default()
    };
    let green = |ahead: f64| {
        let mut scene = room(vec![mirror()]);
        scene.emitters = vec![smoke(ahead)];
        pixel(&draw(&scene), MIDDLE)[1]
    };
    assert!(green(-120.0) > 60);
    assert_eq!(green(MIRROR_CM + 80.0), 0);
    let mut scene = room(vec![
        mirror(),
        sheet("lamp", 400.0, [-300.0, 0.0, 0.0], 0.0),
        sheet("pane", 60.0, [-100.0, 0.0, 0.0], 0.0),
    ]);
    let glass = Material {
        color: [1.0, 0.1, 0.1],
        ..Material::glass(1.0)
    };
    scene.materials.insert("pane".to_string(), glass);
    let [red, green, _] = pixel(&draw(&scene), MIDDLE);
    assert!(red > 120 && green * 2 < red, "{red} {green}");
}

#[test]
fn dirt_hides_what_a_mirror_shows_where_its_picture_is_solid() {
    let mut scene = room(vec![
        mirror(),
        sheet("lamp", 400.0, [-150.0, 0.0, 0.0], 0.0),
    ]);
    let dirt = [255, 255, 0, 0].map(|cover| [90, 70, 40, cover]);
    let dirt = Image::new(4, 1, dirt.concat()).unwrap();
    scene.textures.insert("mirror".to_string(), Arc::new(dirt));
    let dirty = Material::mirror(0.0);
    scene.materials.insert("mirror".to_string(), dirty);
    let image = draw(&scene);
    let (left, right) = ((SIDE / 4, SIDE / 2), (3 * SIDE / 4, SIDE / 2));
    assert_eq!(pixel(&image, left), [0; 3]);
    assert!(is_bright(pixel(&image, right)));
    scene.ambient = [1.0; 3];
    let [red, _, blue] = pixel(&draw(&scene), left);
    assert!(red > 40 && blue < red, "{red} {blue}");
}

#[test]
fn fog_grows_along_the_whole_way_to_the_mirror_and_back() {
    let fog = Fog {
        density: 1.0,
        start: 0.0,
        end: 900.0,
        color: [0.3, 0.35, 0.4],
        ..Fog::default()
    };
    let with = |instances: Vec<MeshInstance>| {
        let mut scene = room(instances);
        scene.fog = fog;
        pixel(&draw(&scene), MIDDLE)
    };
    let mirrored = with(vec![mirror(), sheet("red", 400.0, [-100.0, 0.0, 0.0], 0.0)]);
    let straight = with(vec![sheet(
        "red",
        400.0,
        [2.0 * MIRROR_CM + 100.0, 0.0, 0.0],
        0.0,
    )]);
    for (one, other) in mirrored.iter().zip(straight) {
        assert!((one - other).abs() <= 2, "{mirrored:?} {straight:?}");
    }
}

#[test]
fn a_lamp_that_only_the_mirror_sees_throws_its_shadow_there() {
    let lit = |has_caster: bool| {
        let mut scene = room(vec![
            mirror(),
            sheet("grey", 400.0, [-400.0, 0.0, 0.0], 180.0),
        ]);
        if has_caster {
            let caster = sheet("grey", 30.0, [-250.0, 0.0, 0.0], 0.0);
            scene.instances.push(caster);
        }
        let mut spot = SpotLight::new([-150.0, 0.0, 0.0], Rotator::new(0.0, 180.0, 0.0));
        spot.fov = 90.0;
        spot.intensity = 6.0;
        spot.attenuation_radius = 600.0;
        spot.cast_shadows = true;
        scene.spots = vec![spot];
        draw(&scene)
    };
    let (open, shaded) = (lit(false), lit(true));
    let beside = |image: &Image| {
        let [x, y] = place_of([2.0 * MIRROR_CM + 400.0, 60.0, 0.0]);
        pixel(image, (x as u32, y as u32))[0]
    };
    assert!(beside(&open) > 40, "{}", beside(&open));
    assert!(beside(&shaded) * 2 < beside(&open), "{}", beside(&shaded));
}

#[test]
fn a_mirror_drawn_many_times_keeps_the_same_picture() {
    let scene = room(vec![
        mirror(),
        sheet("lamp", 20.0, [-150.0, 40.0, 0.0], 0.0),
    ]);
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let mut pictures = Vec::new();
    for _ in 0..6 {
        let (camera, mode) = (&scene.camera, ViewMode::Lit);
        renderer
            .draw3(&mut target, &scene, camera, mode, &Display::default(), &[])
            .unwrap();
        pictures.push(renderer.read_offscreen(&target).unwrap());
    }
    assert!(pictures.windows(2).all(|two| two[0] == two[1]));
    assert_eq!(target.cost().allocations, 0);
}
