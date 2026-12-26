use std::sync::{Arc, OnceLock};

use tickora_render::decal::bumps_picture_name;
use tickora_render::math::Vec3;
use tickora_render::{
    AdapterChoice, DecalBox, Display, Hemisphere, Image, Marks, Material, Mesh, MeshInstance,
    NormalMap, Paints, PerspectiveCamera, PointLight, Primitive, Renderer, Rotator, Scene3, Ssao,
    Stain, ViewMode,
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
