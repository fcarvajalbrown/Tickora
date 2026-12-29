use std::sync::{Arc, OnceLock};

use tickora_render::decal::bumps_picture_name;
use tickora_render::marks::{stick, without_a_cut};
use tickora_render::math::Vec3;
use tickora_render::surface::{layer_name, surface_picture_name};
use tickora_render::{
    AdapterChoice, DecalBox, Detailed, Display, Hemisphere, Image, Marks, Material, Mesh,
    MeshInstance, NormalMap, Paints, PerspectiveCamera, PointLight, Primitive, Renderer, Rotator,
    Sampling, Scene3, Ssao, Stain, ViewMode,
};

const SIDE: u32 = 96;
const HALF: f32 = 200.0;
const STEPS: u32 = 12;
const AWAY: f64 = 200.0;

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn picture(side: u32, colour: impl Fn(u32, u32) -> [u8; 4]) -> Arc<Image> {
    let pixels = (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .flat_map(|(x, y)| colour(x, y))
        .collect();
    Arc::new(Image::new(side, side, pixels).unwrap())
}

fn waves() -> Arc<Image> {
    picture(32, |x, y| {
        let lean = |at: u32| (f64::from(at) / 32.0 * std::f64::consts::TAU).sin() * 0.5;
        let (a, b) = (lean(x), lean(y));
        let up = (1.0 - a * a - b * b).max(0.0).sqrt();
        let byte = |v: f64| ((v * 0.5 + 0.5) * 255.0).round() as u8;
        [byte(a), byte(b), byte(up), 255]
    })
}

fn wall(bumpy: bool) -> Arc<Mesh> {
    let (mut positions, mut uvs) = (Vec::new(), Vec::new());
    for row in 0..=STEPS {
        for column in 0..=STEPS {
            let (u, v) = (column as f32 / STEPS as f32, row as f32 / STEPS as f32);
            positions.push([0.0, (u * 2.0 - 1.0) * HALF, (1.0 - v * 2.0) * HALF]);
            uvs.push([u * 4.0, v * 4.0]);
        }
    }
    let row = STEPS + 1;
    let indices = (0..STEPS)
        .flat_map(|r| (0..STEPS).map(move |c| r * row + c))
        .flat_map(|at| [at, at + 1, at + row, at + 1, at + row + 1, at + row])
        .collect();
    let normals = vec![[-1.0, 0.0, 0.0]; positions.len()];
    let tangents =
        tickora_render::mesh::vertex_tangents(&positions, &normals, &uvs, &[0, 1, STEPS + 1]);
    let tangents = vec![tangents[0]; positions.len()];
    Arc::new(Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [1.0; 4],
            positions,
            normals,
            uvs,
            colors: Vec::new(),
            indices,
            normal_map: bumpy.then(|| NormalMap {
                image: waves(),
                scale: 1.0,
                tangents,
            }),
        }],
    })
}

fn stain(material: &str, paints: Paints, size: [f64; 3]) -> Stain {
    let bounds = DecalBox {
        centre: [AWAY, 0.0, 0.0],
        rotation: Rotator::new(90.0, 0.0, 0.0),
        size,
    };
    Stain::new(material, paints, bounds)
}

fn point_light(location: Vec3, intensity: f32) -> PointLight {
    PointLight {
        location,
        color: [1.0; 3],
        intensity,
        attenuation_radius: 2_000.0,
        falloff_pow: 1.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: false,
        kept_in: None,
    }
}

fn scene(bumpy: bool, stains: &[Stain]) -> Scene3 {
    let eye = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
    let mut scene = Scene3::new(eye);
    let mut instance = MeshInstance::new(wall(bumpy), [AWAY, 0.0, 0.0]);
    let (marks, reached) = Marks::cut(
        std::slice::from_ref(&instance.mesh),
        &instance.model(),
        stains,
    );
    assert!(reached.iter().all(|one| one.left_out == 0));
    instance.marks = marks.map(Arc::new);
    scene.instances = vec![instance];
    scene.lights = vec![point_light([40.0, 60.0, 50.0], 2.0)];
    scene
}

fn render(scene: &Scene3) -> Image {
    let display = Display::default();
    renderer()
        .render3(scene, &scene.camera, ViewMode::Lit, &display, SIDE, SIDE)
        .unwrap()
        .0
}

fn furthest(one: &Image, other: &Image) -> u8 {
    let pairs = one.pixels.iter().zip(&other.pixels);
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

fn on_average(one: &Image, other: &Image) -> f64 {
    let pairs = one.pixels.iter().zip(&other.pixels);
    let sum: f64 = pairs.map(|(a, b)| f64::from(a.abs_diff(*b))).sum();
    sum / one.pixels.len() as f64
}

const EVERYWHERE: [f64; 3] = [420.0, 420.0, 30.0];

#[test]
fn half_grey_leaves_half_the_light_on_flat_and_on_bumpy_walls() {
    for bumpy in [false, true] {
        let mut grey = stain("grey", Paints::Darkens, EVERYWHERE);
        grey.color = [128.0 / 255.0; 3];
        let stained = render(&scene(bumpy, &[grey]));
        let mut half = scene(bumpy, &[]);
        half.lights[0].intensity *= 128.0 / 255.0;
        let half = render(&half);
        let bare = render(&scene(bumpy, &[]));
        assert!(furthest(&stained, &half) <= 1, "{bumpy}");
        assert!(furthest(&stained, &bare) > 20, "{bumpy}");
    }
}

fn lit_in_every_way() -> Vec<(&'static str, Scene3)> {
    let plain = scene(true, &[]);
    let mut probed = plain.clone();
    probed.indirect.hemisphere = Hemisphere {
        sky: [0.3, 0.3, 0.4],
        ground: [0.1, 0.05, 0.0],
    };
    let mut occluded = plain.clone();
    occluded.ambient = [0.2; 3];
    occluded.ssao = Ssao {
        strength: 1.0,
        radius: 60.0,
    };
    let mut both = probed.clone();
    both.ssao = occluded.ssao;
    vec![
        ("plain", plain),
        ("probed", probed),
        ("occluded", occluded),
        ("both", both),
    ]
}

#[test]
fn a_cover_made_of_the_wall_itself_cannot_be_seen() {
    for (name, bare) in lit_in_every_way() {
        for material in [Material::surface(0.0, 0.4), Material::MATTE] {
            for opacity in [0.5, 1.0] {
                let mut bare = bare.clone();
                bare.materials.insert("wall".to_string(), material);
                let mut covered = bare.clone();
                let mut own = stain("wall", Paints::Covers, [300.0, 300.0, 30.0]);
                own.opacity = opacity;
                let marks = scene(true, &[own]).instances.remove(0).marks;
                covered.instances[0].marks = marks;
                let far = furthest(&render(&bare), &render(&covered));
                assert!(far <= 2, "{name} {opacity}: {far}");
            }
        }
    }
}

fn painted_by_layers(mut scene: Scene3, paint: impl Fn(f32) -> [u8; 4]) -> Scene3 {
    let mut mesh = wall(true);
    let primitive = &mut Arc::make_mut(&mut mesh).primitives[0];
    primitive.colors = primitive
        .positions
        .iter()
        .map(|[_, y, _]| paint((y / HALF + 1.0) / 2.0))
        .collect();
    scene.instances = vec![MeshInstance::new(mesh, [AWAY, 0.0, 0.0])];
    let mixing = Material::default().layered(0.25);
    scene.materials.insert("wall".to_string(), mixing);
    for layer in 0..3 {
        scene
            .materials
            .insert(layer_name("wall", layer), Material::surface(0.0, 0.4));
    }
    scene
}

fn covered(mut scene: Scene3, color: f32, opacity: f32) -> Scene3 {
    let mut own = stain("cover", Paints::Covers, [300.0, 300.0, 30.0]);
    own.opacity = opacity;
    own.color = [color; 3];
    let instance = &mut scene.instances[0];
    let meshes = std::slice::from_ref(&instance.mesh);
    let (marks, _) = Marks::cut(meshes, &instance.model(), &[own]);
    instance.marks = marks.map(Arc::new);
    scene
        .materials
        .insert("cover".to_string(), Material::surface(0.0, 0.4));
    scene
}

#[test]
fn a_cover_like_a_wall_of_layers_takes_its_mixed_bumps_and_cannot_be_seen() {
    for (name, bare) in lit_in_every_way() {
        let across = |share: f32| [(share * 255.0) as u8, 255 - (share * 255.0) as u8, 90, 255];
        let mut bare = painted_by_layers(bare, across);
        bare.sampling = Sampling::Trilinear { anisotropy: 1 };
        let flat = bare.clone();
        let bumps = |layer| bumps_picture_name(&layer_name("wall", layer));
        bare.textures.insert(bumps(0), waves());
        let turned = picture(32, |x, y| {
            let [across, down, up, whole] = waves().pixel(y, x);
            [255 - across, down, up, whole]
        });
        bare.textures.insert(bumps(1), turned);
        let away = on_average(&render(&flat), &render(&bare));
        assert!(away > 5.0, "{name}: {away}");
        for opacity in [0.5, 1.0] {
            let away = on_average(
                &render(&bare),
                &render(&covered(bare.clone(), 1.0, opacity)),
            );
            assert!(away < 0.5, "{name} {opacity}: {away}");
        }
    }
}

#[test]
fn every_level_of_detail_of_a_wall_of_layers_carries_its_stain() {
    let ramp = |share: f32| [(share * 255.0) as u8, 255 - (share * 255.0) as u8, 0, 255];
    let bare = painted_by_layers(scene(true, &[]), ramp);
    let instance = &bare.instances[0];
    let levels = Detailed::of(instance.mesh.clone()).unwrap();
    let meshes: Vec<Arc<Mesh>> = levels.levels().map(|(mesh, _)| mesh.clone()).collect();
    assert!(meshes.len() > 1);
    let mut soot = stain("soot", Paints::Darkens, [300.0, 300.0, 30.0]);
    soot.color = [0.2; 3];
    let mut own = stain("cover", Paints::Covers, [300.0, 300.0, 30.0]);
    own.color = [0.9, 0.1, 0.1];
    own.opacity = 0.5;
    for one in [soot, own] {
        let (marks, _) = Marks::cut(&meshes, &instance.model(), &[one]);
        let marks = marks.map(Arc::new);
        let pictures: Vec<Image> = meshes
            .iter()
            .map(|mesh| {
                let mut scene = bare.clone();
                scene.instances[0].mesh = mesh.clone();
                scene.instances[0].marks = marks.clone();
                render(&scene)
            })
            .collect();
        assert!(on_average(&pictures[0], &render(&bare)) > 5.0);
        for picture in &pictures[1..] {
            let away = on_average(&pictures[0], picture);
            assert!(away < 0.5, "{away}");
        }
    }
}

#[test]
fn a_thin_cover_shines_as_the_painted_layer_under_it_does() {
    for layer in 0..3 {
        let only = |_: f32| {
            let mut paint = [0, 0, 0, 255];
            paint[layer] = 255;
            paint
        };
        let shine = |rough: f32, picture: Option<Arc<Image>>| {
            let mut scene = painted_by_layers(scene(true, &[]), only);
            scene.lights = vec![point_light([0.0, 0.0, 5.0], 2.0)];
            for other in 0..3 {
                let rough = if other == layer { rough } else { 0.6 };
                let dark = Material {
                    color: [0.1; 3],
                    ..Material::surface(0.0, rough)
                };
                scene.materials.insert(layer_name("wall", other), dark);
            }
            if let Some(picture) = picture {
                let name = surface_picture_name(&layer_name("wall", layer));
                scene.textures.insert(name, picture);
            }
            scene
        };
        let half = picture(4, |_, _| [255, 128, 0, 255]);
        for bare in [shine(0.4, None), shine(0.797, Some(half))] {
            let thin = render(&covered(bare.clone(), 0.1, 0.6));
            let far = furthest(&render(&bare), &thin);
            assert!(far <= 3, "{layer}: {far}");
        }
        let dull = shine(0.9, None);
        let far = furthest(&render(&dull), &render(&covered(dull.clone(), 0.1, 0.6)));
        assert!(far > 5, "{layer}: {far}");
    }
}

#[test]
fn damp_is_darker_beside_the_lamp_and_brighter_in_its_highlight() {
    let dry = Material::surface(0.0, 0.9);
    let look = |stains: &[Stain]| {
        let mut scene = scene(false, stains);
        scene.materials.insert("wall".to_string(), dry);
        let damp = Material::surface(0.0, 0.15);
        scene.materials.insert("damp".to_string(), damp);
        scene.instances[0].color = Some([0.3, 0.3, 0.3, 1.0]);
        scene.lights = vec![point_light([0.0, 0.0, 5.0], 2.0)];
        render(&scene)
    };
    let bare = look(&[]);
    let at = |image: &Image, place: u32| image.pixel(place, place)[0];
    for opacity in [0.7, 0.9] {
        let mut damp = stain("damp", Paints::Covers, EVERYWHERE);
        damp.color = [0.02; 3];
        damp.opacity = opacity;
        let wet = look(&[damp]);
        let (shining, dry) = (at(&wet, SIDE / 2), at(&bare, SIDE / 2));
        assert!(shining > dry + 10, "{opacity}: {shining} {dry}");
        let (dark, pale) = (at(&wet, 12), at(&bare, 12));
        assert!(dark + 10 < pale, "{opacity}: {dark} {pale}");
    }
}

#[test]
fn nothing_glows_without_light() {
    let mut chalk = stain("chalk", Paints::Covers, [200.0, 200.0, 30.0]);
    chalk.order = 1;
    let mut dark = scene(true, &[stain("soot", Paints::Darkens, EVERYWHERE), chalk]);
    dark.lights.clear();
    let glowing = Material::surface(0.0, 0.5).glowing([5.0; 3]);
    dark.materials.insert("chalk".to_string(), glowing);
    let image = render(&dark);
    assert!(image.pixels.chunks(4).all(|p| p[..3] == [0, 0, 0]));
}

#[test]
fn three_over_each_other_are_painted_by_order_and_always_the_same() {
    let mut stains = Vec::new();
    for (order, color, paints) in [
        (2, [0.9, 0.1, 0.1], Paints::Covers),
        (0, [0.1, 0.9, 0.1], Paints::Covers),
        (1, [0.2, 0.2, 0.2], Paints::Darkens),
    ] {
        let mut one = stain("paint", paints, [200.0, 200.0, 30.0]);
        one.color = color;
        one.order = order;
        stains.push(one);
    }
    let first = render(&scene(true, &stains));
    let [red, green, _, _] = first.pixel(SIDE / 2, SIDE / 2);
    assert!(red > green + 40, "{red} {green}");
    for _ in 0..3 {
        stains.rotate_left(1);
        assert_eq!(first, render(&scene(true, &stains)));
    }
}

#[test]
fn a_picture_stands_upright_and_is_not_mirrored() {
    let mut scene = scene(
        false,
        &[stain("sheet", Paints::Darkens, [200.0, 200.0, 30.0])],
    );
    let sheet = picture(16, |x, y| {
        let painted = x < 8 && y < 8;
        [0, 0, 0, if painted { 255 } else { 0 }]
    });
    scene.textures.insert("sheet".to_string(), sheet);
    scene.lights = vec![point_light([0.0; 3], 2.0)];
    let image = render(&scene);
    let at = |x: u32, y: u32| image.pixel(x, y)[0];
    let (near, far) = (SIDE / 2 - 12, SIDE / 2 + 12);
    assert!(at(near, near) < 5, "{}", at(near, near));
    for (x, y) in [(far, near), (near, far), (far, far)] {
        assert!(at(x, y) > 60, "{x} {y}: {}", at(x, y));
    }
}

#[test]
fn a_stain_has_bumps_of_its_own_and_they_face_the_right_way() {
    let ridge = |upright: bool| {
        picture(16, |x, y| match upright {
            false => [if x < 8 { 51 } else { 204 }, 128, 230, 255],
            true => [128, if y < 8 { 204 } else { 51 }, 230, 255],
        })
    };
    let half = SIDE / 2;
    for (light, upright, bright, dull) in [
        (
            [150.0, 300.0, 0.0],
            false,
            (half + 12, half),
            (half - 12, half),
        ),
        (
            [150.0, -300.0, 0.0],
            false,
            (half - 12, half),
            (half + 12, half),
        ),
        (
            [150.0, 0.0, 300.0],
            true,
            (half, half - 12),
            (half, half + 12),
        ),
        (
            [150.0, 0.0, -300.0],
            true,
            (half, half + 12),
            (half, half - 12),
        ),
    ] {
        let mut scene = scene(
            false,
            &[stain("scar", Paints::Covers, [200.0, 200.0, 30.0])],
        );
        scene
            .textures
            .insert(bumps_picture_name("scar"), ridge(upright));
        scene.lights = vec![point_light(light, 2.0)];
        let image = render(&scene);
        let (bright, dull) = (image.pixel(bright.0, bright.1), image.pixel(dull.0, dull.1));
        assert!(
            bright[0] > dull[0].saturating_add(40),
            "{light:?}: {bright:?} {dull:?}"
        );
    }
}

#[test]
fn a_stain_behind_a_thing_stays_hidden_and_other_views_leave_it_out() {
    let mut hidden = scene(false, &[stain("soot", Paints::Darkens, EVERYWHERE)]);
    let mut bare = scene(false, &[]);
    for scene in [&mut hidden, &mut bare] {
        let front = MeshInstance::new(wall(false), [AWAY - 40.0, 0.0, 0.0]);
        scene.instances.push(front);
    }
    assert_eq!(render(&hidden), render(&bare));
    for mode in [ViewMode::Unlit, ViewMode::Wireframe] {
        let draw = |scene: &Scene3| {
            let display = Display::default();
            renderer()
                .render3(scene, &scene.camera, mode, &display, SIDE, SIDE)
                .unwrap()
                .0
        };
        let stained = scene(false, &[stain("soot", Paints::Darkens, EVERYWHERE)]);
        assert_eq!(draw(&stained), draw(&scene(false, &[])));
    }
}

fn rock(low: f64, high: f64, steps: u32) -> Arc<Mesh> {
    let row = steps + 1;
    let share = |at: u32| f64::from(at) / f64::from(steps);
    let place = |at: u32| {
        let across = low + (high - low) * share(at % row);
        let up = f64::from(HALF) * (1.0 - 2.0 * share(at / row));
        [across, up]
    };
    let ripple = |v: f64, period: f64| (v / period * std::f64::consts::TAU).sin();
    let slope = |v: f64, period: f64| {
        let turn = std::f64::consts::TAU / period;
        (v * turn).cos() * turn
    };
    let points = || (0..row * row).map(place);
    let mesh = Mesh {
        name: "rock".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [1.0; 4],
            positions: points()
                .map(|[y, z]| {
                    let out = 1.5 * ripple(y, 90.0) + 1.5 * ripple(z, 70.0);
                    [-out as f32, y as f32, z as f32]
                })
                .collect(),
            normals: points()
                .map(|[y, z]| {
                    let lean = [-1.0, -1.5 * slope(y, 90.0), -1.5 * slope(z, 70.0)];
                    let long = lean.iter().map(|v| v * v).sum::<f64>().sqrt();
                    lean.map(|v| (v / long) as f32)
                })
                .collect(),
            uvs: points().map(|p| p.map(|v| (v / 100.0) as f32)).collect(),
            colors: Vec::new(),
            indices: (0..steps * steps)
                .map(|at| at / steps * row + at % steps)
                .flat_map(|at| [at, at + 1, at + row, at + 1, at + row + 1, at + row])
                .collect(),
            normal_map: None,
        }],
    };
    Arc::new(mesh)
}

const CLOSEST_EYE_CM: f64 = 10.0;

fn seen_from(mut scene: Scene3, eye: Vec3, side: u32) -> Image {
    let away = eye[0].hypot(eye[1]);
    let turn = Rotator::new(0.0, (-eye[1]).atan2(-eye[0]).to_degrees(), 0.0);
    let fov = (2.0 * (60.0 / away).atan().to_degrees()).clamp(5.0, 90.0);
    scene.camera = PerspectiveCamera::new(eye, turn, fov).unwrap();
    let display = Display::default();
    renderer()
        .render3(&scene, &scene.camera, ViewMode::Lit, &display, side, side)
        .unwrap()
        .0
}

fn at_origin(material: &str, paints: Paints, size: [f64; 3]) -> Stain {
    let mut one = stain(material, paints, size);
    one.bounds.centre = [0.0; 3];
    one
}

#[test]
fn at_every_level_no_wall_shows_through_from_30_cm_to_20_m_and_down_to_5_degrees() {
    let wide = f64::from(HALF);
    let detailed = Detailed::of(rock(-wide, wide, 31)).unwrap();
    let levels = detailed.meshes();
    assert!(levels.len() >= 3, "{}", levels.len());
    let black = Stain {
        color: [0.0; 3],
        ..at_origin("black", Paints::Darkens, [2.0 * wide, 2.0 * wide, 60.0])
    };
    let instance = MeshInstance::new(levels[0].clone(), [0.0; 3]);
    let (marks, reached) = stick(&[(&instance, levels.clone())], &[black], 1);
    assert_eq!(reached[0].left_out, 0);
    for (level, mesh) in levels.iter().enumerate() {
        let mut instance = instance.clone();
        instance.mesh = mesh.clone();
        let mut scene = scene(false, &[]);
        scene.ambient = [1.0; 3];
        scene.lights.clear();
        scene.instances = vec![instance];
        let bare = scene.clone();
        scene.instances[0].marks = marks[0].clone();
        assert!(without_a_cut(&scene.instances).is_empty());
        for away in [30.0_f64, 100.0, 400.0, 1_000.0, 2_000.0] {
            for degrees in [90.0_f64, 45.0, 15.0, 5.0] {
                let (sin, cos) = degrees.to_radians().sin_cos();
                let away = away.max(CLOSEST_EYE_CM / sin);
                let eye = [-away * sin, -away * cos, 0.0];
                let (plain, stained) = (
                    seen_from(bare.clone(), eye, 128),
                    seen_from(scene.clone(), eye, 128),
                );
                let (mut wall, mut through) = (0, 0);
                for at in 128 * 40..128 * 88 {
                    let (x, y) = ((at % 128).clamp(2, 125), at / 128);
                    let inside = [x - 2, x, x + 2]
                        .iter()
                        .all(|&x| plain.pixel(x, y)[0] > 100);
                    if (48..80).contains(&x) && inside {
                        wall += 1;
                        through += usize::from(stained.pixel(x, y)[0] > 0);
                    }
                }
                let told = format!("level {level}, {away} cm, {degrees} degrees");
                assert!(wall > 500, "{told}: {wall}");
                assert_eq!(through, 0, "{told}");
            }
        }
    }
}

#[test]
fn a_level_without_a_cut_is_named_and_draws_no_stain() {
    let wide = f64::from(HALF);
    let detailed = Detailed::of(rock(-wide, wide, 24)).unwrap();
    let levels = detailed.meshes();
    let mut instance = MeshInstance::new(levels[0].clone(), [AWAY, 0.0, 0.0]);
    let grey = stain("grey", Paints::Darkens, EVERYWHERE);
    let (marks, _) = stick(&[(&instance, vec![levels[0].clone()])], &[grey], 1);
    instance.marks = marks[0].clone();
    assert!(without_a_cut(std::slice::from_ref(&instance)).is_empty());
    instance.mesh = levels[1].clone();
    let said = without_a_cut(&[instance.clone(), instance.clone()]);
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("\"rock\""), "{said:?}");
    let mut stained = scene(false, &[]);
    stained.instances = vec![instance.clone()];
    let mut bare = stained.clone();
    bare.instances[0].marks = None;
    assert_eq!(render(&stained), render(&bare));
}

#[test]
fn a_stain_stays_on_a_door_that_opens() {
    let hinge = [AWAY, -60.0, 0.0];
    let boards = rock(0.0, 120.0, 24);
    let door = |yaw: f64| {
        let mut door = MeshInstance::new(boards.clone(), hinge);
        door.rotation = Rotator::new(0.0, yaw, 0.0);
        door
    };
    let round = |yaw: f64| {
        let (sin, cos) = yaw.to_radians().sin_cos();
        let mut stain = stain("spot", Paints::Darkens, [50.0, 80.0, 30.0]);
        stain.color = [0.02; 3];
        stain.bounds.centre = [hinge[0] - 60.0 * sin, hinge[1] + 60.0 * cos, 10.0];
        stain.bounds.rotation = Rotator::new(90.0, yaw, 0.0);
        stain
    };
    let closed = door(0.0);
    let (marks, _) = stick(&[(&closed, vec![closed.mesh.clone()])], &[round(0.0)], 1);
    let shown = |instance: MeshInstance| {
        let mut scene = scene(false, &[]);
        scene.instances = vec![instance];
        render(&scene)
    };
    for yaw in [0.0, 25.0, -40.0] {
        let mut opened = door(yaw);
        let bare = shown(opened.clone());
        opened.marks = marks[0].clone();
        let mut again = door(yaw);
        let cut = stick(&[(&again, vec![again.mesh.clone()])], &[round(yaw)], 1);
        again.marks = cut.0[0].clone();
        let (moved, made) = (shown(opened), shown(again));
        let changed = furthest(&moved, &bare);
        assert!(changed > 30, "{yaw}: {changed}");
        let differing = moved.pixels.iter().zip(&made.pixels);
        let differing = differing.filter(|(a, b)| a.abs_diff(**b) > 2).count();
        assert!(differing <= 12, "{yaw}: {differing}");
    }
}

#[test]
fn a_stain_over_the_seam_of_two_tiles_has_one_colour_on_both_sides() {
    let wide = f64::from(HALF);
    for paints in [Paints::Darkens, Paints::Covers] {
        let mut mark = stain("mark", paints, [220.0, 160.0, 40.0]);
        mark.color = [0.3, 0.2, 0.1];
        mark.opacity = 0.8;
        let shown = |parts: &[(f64, f64, u32)]| {
            let mut instances: Vec<MeshInstance> = parts
                .iter()
                .map(|&(low, high, steps)| {
                    MeshInstance::new(rock(low, high, steps), [AWAY, 0.0, 0.0])
                })
                .collect();
            let placed: Vec<_> = instances
                .iter()
                .map(|one| (one, vec![one.mesh.clone()]))
                .collect();
            let (marks, _) = stick(&placed, std::slice::from_ref(&mark), 2);
            assert!(marks.iter().all(Option::is_some));
            for (instance, marks) in instances.iter_mut().zip(marks) {
                instance.marks = marks;
            }
            let mut scene = scene(false, &[]);
            scene.instances = instances;
            render(&scene)
        };
        let two = shown(&[(-wide, 0.0, 32), (0.0, wide, 32)]);
        let bare = {
            let mut scene = scene(false, &[]);
            scene.instances = vec![MeshInstance::new(rock(-wide, wide, 32), [AWAY, 0.0, 0.0])];
            render(&scene)
        };
        for y in SIDE / 2 - 12..SIDE / 2 + 12 {
            let step = |image: &Image| {
                let (left, right) = (image.pixel(SIDE / 2 - 1, y), image.pixel(SIDE / 2, y));
                (0..3).map(|c| left[c].abs_diff(right[c])).max().unwrap()
            };
            assert!(step(&two) <= step(&bare) + 2, "{paints:?} {y}");
            assert!(two.pixel(SIDE / 2, y)[0] + 10 < bare.pixel(SIDE / 2, y)[0]);
        }
    }
}

#[test]
fn a_stain_loaded_with_the_game_costs_nothing_when_it_is_first_seen() {
    let layers = painted_by_layers(scene(true, &[]), |_| [255, 0, 0, 255]);
    let mut there = covered(layers, 0.4, 1.0);
    there
        .textures
        .insert("cover".to_string(), picture(4, |_, _| [128, 128, 128, 255]));
    let mut away = there.clone();
    away.camera.rotation.yaw += 180.0;
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let plain = Display::default();
    renderer
        .preload_offscreen(&mut target, &away, &plain)
        .unwrap();
    let mut empty = away.clone();
    empty.instances.clear();
    for scene in [&empty, &there] {
        renderer
            .draw3(
                &mut target,
                scene,
                &scene.camera,
                ViewMode::Lit,
                &plain,
                &[],
            )
            .unwrap();
        let cost = target.cost();
        assert_eq!(cost.textures_uploaded, 0);
        assert_eq!(cost.pipelines_created, 0);
        assert_eq!(cost.chunks_baked, 0);
    }
    assert!(target.cost().triangles > 0);
}
