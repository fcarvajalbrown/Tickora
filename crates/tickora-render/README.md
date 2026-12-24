# tickora-render

Draws Tickora scenes with wgpu, on DX12 or Vulkan, asking only for the wgpu downlevel default limits. `Scene3` is a first-person 3D scene of mesh instances, point and spot lights, shadows, textures, hemisphere light, baked light probes, fog, fog areas and post processing. `Scene` is a flat top view used for debugging. Frames can be drawn offscreen and read back as an `Image`, or presented to a window surface.

Coordinates follow Unreal: centimetres, X forward, Y right, Z up.

## A headless screenshot

No window opens. A machine with no usable adapter gets an error from `Renderer::new`, and this example stops there.

```rust
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use tickora_render::{
    AdapterChoice, Display, Mesh, MeshInstance, PerspectiveCamera, Renderer, Rotator, Scene3,
    ViewMode,
};

fn main() -> Result<(), String> {
    let renderer = match Renderer::new(AdapterChoice::from_env()?) {
        Ok(renderer) => renderer,
        Err(reason) => {
            println!("skipped: {reason}");
            return Ok(());
        }
    };

    let cube = Arc::new(Mesh::load(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/gen/render_fixtures/meshes/cube.glb"
    )))?);
    let camera = PerspectiveCamera::new([0.0, 0.0, 50.0], Rotator::default(), 90.0)?;
    let scene = Scene3 {
        background: [24, 24, 28, 255],
        ambient: [1.0; 3],
        exposure: 1.0,
        white_point: 11.2,
        instances: vec![MeshInstance::new(cube, [300.0, 0.0, 0.0])],
        lights: Vec::new(),
        spots: Vec::new(),
        textures: BTreeMap::new(),
        gobos: BTreeMap::new(),
        materials: BTreeMap::new(),
        sampling: Default::default(),
        fog: Default::default(),
        fog_areas: Vec::new(),
        indirect: Default::default(),
        post: Default::default(),
        tick: 0,
        camera,
    };

    let (image, off_screen) = renderer.render3(
        &scene,
        &scene.camera,
        ViewMode::Lit,
        &Display::default(),
        320,
        180,
    )?;

    assert_eq!(off_screen, 0);
    assert_eq!((image.width, image.height), (320, 180));
    assert_ne!(image.pixel(160, 90), image.pixel(2, 2));
    let png = image.to_png()?;
    assert!(png.starts_with(b"\x89PNG"));
    Ok(())
}
```

Set `TICKORA_ADAPTER` to `hardware` or `software` to choose the adapter. Image sides must be between `MIN_SIZE` and `MAX_SIZE`. Create one `Renderer` per process and share it: programs that create several at once have hung or crashed, and the cause has not been found.

## Fog areas

A `FogArea` is fog inside an axis aligned box, after HPL3's fog areas: it grows with the distance a view ray travels inside the box, from `start` to `end`, up to `density`. `show_backside_inside` and `show_backside_outside` say whether what lies beyond the box stays clear, seen from inside and from outside. A scene holds up to `MAX_FOG_AREAS` active ones, and an empty `Scene3::fog_areas` switches the effect off with no cost.

```rust
use tickora_render::FogArea;

let cellar = FogArea {
    density: 0.8,
    end: 900.0,
    color: [0.03, 0.038, 0.035],
    ..FogArea::new([930.0, -350.0, 0.0], [1_700.0, 350.0, 300.0])
};
let halfway = cellar.amount([930.0, 0.0, 150.0], [1.0, 0.0, 0.0], 450.0);
assert!((halfway - 0.4).abs() < 1e-6);
```

Exposure areas live in `tickora_core::area`; copy the state's exposure and white point into the scene each frame. `cargo run --release -p tickora-render --example air_areas` draws both in a small building, and `--cost 2000` times the pass.

## Hemisphere light and probes

`Scene3::indirect` holds light that comes from every side. A `Hemisphere` blends a ground and a sky colour by where a surface faces, as HPL3 does. A `Probe` is a box with baked bounced light, and boxes that overlap blend. A frame holds up to `MAX_PROBES`, and `indirect.enabled = false` switches everything off, with the same picture as a scene without it.

`bake` traces the bounced light on the processor and `ProbeField` reads and writes it as a file. The same scene gives the same bytes on Windows and Linux. A file can hold several named sets of light for the same boxes, each with its own level, so a game can fade the light of its lamps.

```rust
use tickora_render::{Irradiance, ProbeBox, ProbeField, ProbeSet};

fn main() -> Result<(), String> {
    let cellar = ProbeBox::new([0.0, 0.0, 140.0], [328.0, 278.0, 168.0], 28.0);
    let lamps = ProbeSet {
        name: "lamps".to_string(),
        lights: vec![Irradiance::flat([0.5, 0.25, 0.125])],
    };
    let file = ProbeField::new(0, vec![cellar], vec![lamps])?.write();

    let field = ProbeField::read(&file)?;
    let half = field.probe(0, &[("lamps", 0.5)])?;
    assert_eq!(half.light.light([0.0, 0.0, 1.0]), [0.25, 0.125, 0.0625]);
    Ok(())
}
```

`cargo run --release -p tickora-render --example bounced_light` bakes a lit room beside a dark one and draws both without and with probes. `--cost 1500` times the shading and `--bake-time 15` the bake.
