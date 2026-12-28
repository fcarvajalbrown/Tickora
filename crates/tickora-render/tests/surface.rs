use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use tickora_render::{
    AdapterChoice, Display, Image, Mesh, MeshInstance, PerspectiveCamera, Primitive, Renderer,
    Rotator, Sampling, Scene3, ViewMode,
};

const SIDE: u32 = 64;
const FILTERED: Sampling = Sampling::Trilinear { anisotropy: 8 };

fn renderer() -> &'static Renderer {
    static RENDERER: OnceLock<Renderer> = OnceLock::new();
    RENDERER.get_or_init(|| Renderer::new(AdapterChoice::from_env().unwrap()).unwrap())
}

fn checker() -> Arc<Image> {
    let pixels = (0..64 * 64)
        .flat_map(|i| {
            let value = if (i % 64 + i / 64) % 2 == 0 { 255 } else { 0 };
            [value, value, value, 255]
        })
        .collect();
    Arc::new(Image::new(64, 64, pixels).unwrap())
}

fn wall(sampling: Sampling, texture: Arc<Image>) -> Scene3 {
    let mesh = Mesh {
        name: "wall".to_string(),
        primitives: vec![Primitive {
            material: "wall".to_string(),
            base_color: [1.0; 4],
            positions: vec![
                [200.0, -200.0, -200.0],
                [200.0, 200.0, -200.0],
                [200.0, 200.0, 200.0],
                [200.0, -200.0, 200.0],
            ],
            normals: vec![[-1.0, 0.0, 0.0]; 4],
            uvs: vec![[0.0, 3.0], [3.0, 3.0], [3.0, 0.0], [0.0, 0.0]],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    Scene3 {
        background: [0, 0, 0, 255],
        ambient: [1.0; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances: vec![MeshInstance::new(Arc::new(mesh), [0.0; 3])],
        lights: Vec::new(),
        spots: Vec::new(),
        textures: BTreeMap::from([("wall".to_string(), texture)]),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling,
        fog: Default::default(),
        fog_areas: Vec::new(),
        indirect: Default::default(),
        ssao: Default::default(),
        post: Default::default(),
        effects: Default::default(),
        tick: 0,
        camera: PerspectiveCamera::new([0.0; 3], Rotator::default(), 90.0).unwrap(),
        lamp_boxes_ahead: false,
        levels_ahead: Vec::new(),
    }
}

fn render(renderer: &Renderer, scene: &Scene3) -> Image {
    renderer
        .render3(
            scene,
            &scene.camera,
            ViewMode::Lit,
            &Display::default(),
            SIDE,
            SIDE,
        )
        .unwrap()
        .0
}

fn spread(image: &Image) -> u8 {
    let reds: Vec<u8> = (8..56)
        .flat_map(|y| (8..56).map(move |x| (x, y)))
        .map(|(x, y)| image.pixel(x, y)[0])
        .collect();
    reds.iter().max().unwrap() - reds.iter().min().unwrap()
}

#[test]
fn filtered_sampling_calms_a_minified_checker_that_nearest_sampling_aliases() {
    let renderer = renderer();
    let nearest = render(renderer, &wall(Sampling::default(), checker()));
    let filtered = render(renderer, &wall(FILTERED, checker()));
    assert!(spread(&nearest) > 80, "{}", spread(&nearest));
    assert!(spread(&filtered) < 12, "{}", spread(&filtered));
}

#[test]
fn the_window_cache_follows_a_sampling_change_and_drops_the_old_entry() {
    let renderer = renderer();
    let mut target = renderer.offscreen(SIDE, SIDE).unwrap();
    let texture = checker();
    for sampling in [Sampling::Nearest, FILTERED, Sampling::Nearest] {
        let scene = wall(sampling, texture.clone());
        renderer
            .draw3(
                &mut target,
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                &[],
            )
            .unwrap();
        assert_eq!(
            renderer.read_offscreen(&target).unwrap(),
            render(renderer, &scene)
        );
        assert_eq!(target.cached_textures(), 1);
    }
}

#[test]
fn an_anisotropy_out_of_range_is_refused() {
    let scene = wall(Sampling::Trilinear { anisotropy: 0 }, checker());
    let result = renderer().render3(
        &scene,
        &scene.camera,
        ViewMode::Lit,
        &Display::default(),
        SIDE,
        SIDE,
    );
    assert!(result.unwrap_err().contains("anisotropy"));
}
