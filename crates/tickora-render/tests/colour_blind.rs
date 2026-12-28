use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use tickora_render::{
    AdapterChoice, ColourBlind, Display, Image, Mesh, MeshInstance, PerspectiveCamera, Renderer,
    Rotator, Scene3, ViewMode, tone,
};

const SIZE: (u32, u32) = (160, 90);
const GREY: [u8; 4] = [24, 24, 24, 255];

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn scene(color: [f32; 4]) -> Scene3 {
    let cube = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/gen/render_fixtures/meshes/cube.glb");
    let mut cube = MeshInstance::new(Arc::new(Mesh::load(&cube).unwrap()), [300.0, 0.0, 0.0]);
    cube.color = Some(color);
    let eye = PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap();
    let mut scene = Scene3::new(eye);
    scene.background = GREY;
    scene.ambient = [0.25; 3];
    scene.instances = vec![cube];
    scene
}

fn render(scene: &Scene3, view: ViewMode, colour_blind: ColourBlind) -> Image {
    let display = Display {
        colour_blind,
        ..Display::default()
    };
    let drawn = renderer().render3(scene, &scene.camera, view, &display, SIZE.0, SIZE.1);
    drawn.unwrap().0
}

fn middle(image: &Image) -> [u8; 4] {
    image.pixel(image.width / 2, image.height / 2)
}

fn alike(found: [u8; 4], wanted: [u8; 4]) {
    let differs = found.iter().zip(&wanted).any(|(a, b)| a.abs_diff(*b) > 1);
    assert!(!differs, "{found:?} {wanted:?}");
}

#[test]
fn the_screen_shows_what_the_published_tables_give() {
    for color in [[1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]] {
        let scene = scene(color);
        let plain = middle(&render(&scene, ViewMode::Unlit, ColourBlind::Off));
        let light = [0, 1, 2].map(|channel| tone::decode_byte(plain[channel]));
        for kind in ColourBlind::ALL {
            let shown = middle(&render(&scene, ViewMode::Unlit, kind));
            let [r, g, b] = kind
                .helped(light)
                .map(|channel| tone::encode_byte(channel, tone::DEFAULT_GAMMA));
            alike(shown, [r, g, b, 255]);
        }
    }
}

#[test]
fn a_grey_picture_is_the_same_for_everybody_also_after_the_edges_were_smoothed() {
    let mut scene = scene([1.0; 4]);
    for smooth_edges in [false, true] {
        scene.post.smooth_edges = smooth_edges;
        let plain = render(&scene, ViewMode::Lit, ColourBlind::Off);
        for kind in ColourBlind::ALL {
            let shown = render(&scene, ViewMode::Lit, kind);
            for (x, y) in (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y))) {
                alike(shown.pixel(x, y), plain.pixel(x, y));
            }
        }
    }
}
