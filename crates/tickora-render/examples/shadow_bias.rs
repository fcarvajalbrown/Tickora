use std::sync::Arc;

use tickora_render::light::{
    self, RasterBias, SHADOW_DEPTH_BIAS, SHADOW_OFFSET_SCALE, SHADOW_SLOPE_BIAS, ShadowMap,
    ShadowSpot,
};
use tickora_render::math::Vec3;
use tickora_render::{
    AdapterChoice, Display, Mesh, MeshInstance, PerspectiveCamera, Primitive, Renderer, Rotator,
    Scene3, ShadowQuality, ShadowResolution, SpotLight, ViewMode,
};

const USAGE: &str = "shadow_bias\n\
Sweeps the normal offset and the slope bias of the spot light shadow filter on the CPU reference and prints, \
for each pair, the darkest self-shadowing on lit planes and on a smooth-shaded 12-sided post, \
and how far the shadow of a slab lying on a floor starts from the slab. \
Then draws lit floors on the graphics card and counts the pixels that a constant bias of a few depth steps leaves dark.";
const STEPS: [u32; 6] = [0, 1, 2, 4, 8, 16];
const FLOOR_AT: Vec3 = [3000.0, -2000.0, 137.0];
const FRAME: (u32, u32) = (640, 360);

const QUALITIES: [ShadowQuality; 3] = [
    ShadowQuality::Low,
    ShadowQuality::Medium,
    ShadowQuality::High,
];
const OFFSETS: [f64; 6] = [0.0, 0.25, 0.5, 0.75, 1.0, 1.25];
const SLOPES: [f64; 5] = [0.0, 0.5, 1.0, 1.5, 2.0];
const SIDES: [usize; 2] = [256, 512];
const TILTS: [f64; 6] = [0.0, 20.0, 40.0, 60.0, 75.0, 85.0];
const TURNS: [f64; 2] = [0.0, 45.0];
const DISTANCES: [f64; 3] = [100.0, 400.0, 1200.0];
const FOVS: [f64; 2] = [60.0, 165.0];
const SLABS: [f64; 3] = [5.0, 15.0, 40.0];
const NEAR: f64 = 10.0;
const FAR: f64 = 2000.0;
const FACETS: usize = 12;
const POST_RADIUS: f64 = 30.0;

#[derive(Clone, Copy)]
struct Panel {
    corner: Vec3,
    across: Vec3,
    along: Vec3,
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn add(a: Vec3, b: Vec3, scale: f64) -> Vec3 {
    [0, 1, 2].map(|k| a[k] + b[k] * scale)
}

fn unit(a: Vec3) -> Vec3 {
    add([0.0; 3], a, 1.0 / dot(a, a).sqrt())
}

impl Panel {
    fn normal(&self) -> Vec3 {
        unit(cross(self.across, self.along))
    }

    fn plane_hit(&self, origin: Vec3, direction: Vec3) -> f64 {
        let normal = self.normal();
        dot(add(self.corner, origin, -1.0), normal) / dot(direction, normal)
    }

    fn holds(&self, point: Vec3) -> bool {
        let from = add(point, self.corner, -1.0);
        [self.across, self.along].iter().all(|edge| {
            let part = dot(from, *edge) / dot(*edge, *edge);
            (0.0..=1.0).contains(&part)
        })
    }
}

struct Lamp {
    location: Vec3,
    rotation: Rotator,
    fov: f64,
    side: usize,
}

struct Traced {
    depth: Vec<f64>,
    slope: Vec<f64>,
}

impl Lamp {
    fn ray(&self, column: f64, row: f64) -> Vec3 {
        let [forward, right, up] = self.rotation.axes();
        let half = (self.fov.to_radians() / 2.0).tan();
        let side = self.side as f64;
        let x = 2.0 * (column + 0.5) / side - 1.0;
        let y = 1.0 - 2.0 * (row + 0.5) / side;
        add(add(forward, right, x * half), up, y * half)
    }

    fn trace(&self, panels: &[Panel]) -> Traced {
        let mut depth = vec![1.0; self.side * self.side];
        let mut slope = vec![0.0; self.side * self.side];
        for row in 0..self.side {
            for column in 0..self.side {
                let (x, y) = (column as f64, row as f64);
                let direction = self.ray(x, y);
                let nearest = panels
                    .iter()
                    .map(|panel| (panel, panel.plane_hit(self.location, direction)))
                    .filter(|(panel, distance)| {
                        *distance > NEAR
                            && *distance < FAR
                            && panel.holds(add(self.location, direction, *distance))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                let Some((panel, distance)) = nearest else {
                    continue;
                };
                let here = light::shadow_depth(distance, NEAR, FAR);
                let step = |ray: Vec3| {
                    let next = light::shadow_depth(panel.plane_hit(self.location, ray), NEAR, FAR);
                    (next - here).abs()
                };
                let at = row * self.side + column;
                depth[at] = here;
                slope[at] = step(self.ray(x + 1.0, y)).max(step(self.ray(x, y + 1.0)));
            }
        }
        Traced { depth, slope }
    }

    fn lookup(&self) -> ShadowSpot {
        ShadowSpot {
            view_projection: light::spot_view_projection(
                self.location,
                self.rotation,
                self.fov,
                1.0,
                NEAR,
            ),
            location: self.location,
            forward: self.rotation.axes()[0],
            near_plane: NEAR,
            far_plane: FAR,
            texel_slope: light::shadow_texel_slope(self.fov, 1.0, self.side as u32),
        }
    }
}

impl Traced {
    fn biased(&self, side: usize, slope_scale: f64) -> ShadowMap {
        let bias = RasterBias {
            constant: SHADOW_DEPTH_BIAS.round() as i32,
            slope_scale: slope_scale as f32,
        };
        ShadowMap {
            side,
            stored: self
                .depth
                .iter()
                .zip(&self.slope)
                .map(|(&depth, &slope)| {
                    if depth < 1.0 {
                        bias.apply(depth, depth, slope)
                    } else {
                        depth
                    }
                })
                .collect(),
        }
    }
}

fn factor(
    map: &ShadowMap,
    spot: &ShadowSpot,
    quality: ShadowQuality,
    offset: f64,
    point: Vec3,
    normal: Vec3,
) -> f64 {
    let texels = offset * quality.kernel() as f64 / 2.0;
    let receiver = light::shadow_receiver(spot, point, normal, texels);
    light::shadow_factor(map, spot, quality, receiver)
}

fn plate(centre: Vec3, normal: Vec3, half: f64) -> Panel {
    let hint = if normal[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let across = unit(cross(hint, normal));
    let along = cross(normal, across);
    Panel {
        corner: add(add(centre, across, -half), along, -half),
        across: add([0.0; 3], across, 2.0 * half),
        along: add([0.0; 3], along, 2.0 * half),
    }
}

struct Lit {
    spot: ShadowSpot,
    side: usize,
    traced: Traced,
    points: Vec<(Vec3, Vec3)>,
}

fn lit_planes() -> Vec<Lit> {
    let mut cases = Vec::new();
    for side in SIDES {
        for fov in FOVS {
            for distance in DISTANCES {
                for tilt in TILTS {
                    for turn in TURNS {
                        let lamp = Lamp {
                            location: [0.0, 0.0, distance],
                            rotation: Rotator::new(-90.0, 0.0, 0.0),
                            fov,
                            side,
                        };
                        let (t, a) = (tilt.to_radians(), turn.to_radians());
                        let normal = [t.sin() * a.cos(), t.sin() * a.sin(), t.cos()];
                        let panel = plate([0.0; 3], normal, 4000.0);
                        let spread = 0.4 * distance * (30.0_f64).to_radians().tan();
                        let points = (0..144)
                            .map(|index| {
                                let u = f64::from(index % 12) / 11.0 - 0.5;
                                let v = f64::from(index / 12) / 11.0 - 0.487;
                                let across = unit(panel.across);
                                let along = unit(panel.along);
                                let point = add(
                                    add([0.0; 3], across, 2.0 * u * spread),
                                    along,
                                    2.0 * v * spread,
                                );
                                (point, normal)
                            })
                            .filter(|(point, _)| point[2] < distance - 2.0 * NEAR)
                            .collect();
                        cases.push(Lit {
                            spot: lamp.lookup(),
                            side,
                            traced: lamp.trace(&[panel]),
                            points,
                        });
                    }
                }
            }
        }
    }
    cases
}

fn posts() -> Vec<Lit> {
    let corner = |index: usize| {
        let angle = std::f64::consts::TAU * index as f64 / FACETS as f64;
        [POST_RADIUS * angle.cos(), POST_RADIUS * angle.sin(), -150.0]
    };
    let panels: Vec<Panel> = (0..FACETS)
        .map(|index| Panel {
            corner: corner(index),
            across: add(corner(index + 1), corner(index), -1.0),
            along: [0.0, 0.0, 300.0],
        })
        .collect();
    let mut cases = Vec::new();
    for side in SIDES {
        for distance in [150.0, 400.0, 1200.0] {
            let lamp = Lamp {
                location: [distance, 0.0, 0.0],
                rotation: Rotator::new(0.0, 180.0, 0.0),
                fov: 60.0,
                side,
            };
            let mut points = Vec::new();
            for panel in &panels {
                for step in 0..60 {
                    let part = (f64::from(step) + 0.5) / 60.0;
                    let flat = add(panel.corner, panel.across, part);
                    let normal = unit([flat[0], flat[1], 0.0]);
                    let point = add(flat, panel.along, 0.47 + 0.001 * f64::from(step));
                    let to_light = unit(add(lamp.location, point, -1.0));
                    if dot(panel.normal(), to_light) > 0.0 && dot(normal, to_light) > 0.0 {
                        points.push((point, normal));
                    }
                }
            }
            cases.push(Lit {
                spot: lamp.lookup(),
                side,
                traced: lamp.trace(&panels),
                points,
            });
        }
    }
    cases
}

fn biased_lit(cases: &[Lit], slope: f64) -> Vec<ShadowMap> {
    cases
        .iter()
        .map(|case| case.traced.biased(case.side, slope))
        .collect()
}

fn darkest(cases: &[Lit], maps: &[ShadowMap], quality: ShadowQuality, offset: f64) -> f64 {
    let mut worst = 0.0_f64;
    for (case, map) in cases.iter().zip(maps) {
        for (point, normal) in &case.points {
            let lit = factor(map, &case.spot, quality, offset, *point, *normal);
            let to_light = unit(add(case.spot.location, *point, -1.0));
            worst = worst.max((1.0 - lit) * dot(*normal, to_light));
        }
    }
    worst
}

struct Slab {
    spot: ShadowSpot,
    side: usize,
    traced: Traced,
    texel: f64,
}

fn slabs(height: f64) -> Vec<Slab> {
    let mut cases = Vec::new();
    for side in SIDES {
        for distance in [200.0, 600.0] {
            for elevation in [30.0_f64, 60.0] {
                let e = elevation.to_radians();
                let lamp = Lamp {
                    location: [-distance * e.cos(), 0.0, distance * e.sin()],
                    rotation: Rotator::new(-elevation, 0.0, 0.0),
                    fov: 60.0,
                    side,
                };
                let across = [0.0, 200.0, 0.0];
                let up = [0.0, 0.0, height];
                let deep = [60.0, 0.0, 0.0];
                let panels = [
                    plate([0.0; 3], [0.0, 0.0, 1.0], 3000.0),
                    Panel {
                        corner: [-60.0, -100.0, 0.0],
                        across,
                        along: up,
                    },
                    Panel {
                        corner: [0.0, -100.0, 0.0],
                        across,
                        along: up,
                    },
                    Panel {
                        corner: [-60.0, -100.0, height],
                        across: deep,
                        along: across,
                    },
                ];
                let spot = lamp.lookup();
                cases.push(Slab {
                    texel: spot.texel_slope * distance,
                    spot,
                    side,
                    traced: lamp.trace(&panels),
                });
            }
        }
    }
    cases
}

fn gap(cases: &[Slab], quality: ShadowQuality, offset: f64, slope: f64) -> String {
    let mut worst = [0.0_f64; 2];
    let mut lost = 0;
    for case in cases {
        let map = case.traced.biased(case.side, slope);
        let found = (1..4000)
            .map(|step| f64::from(step) * 0.02)
            .find(|&x| {
                let point = [x, 3.3, 0.0];
                factor(&map, &case.spot, quality, offset, point, [0.0, 0.0, 1.0]) <= 0.5
            })
            .map(|start| [start, start / case.texel]);
        match found {
            Some([cm, texels]) => worst = [worst[0].max(cm), worst[1].max(texels)],
            None => lost += 1,
        }
    }
    let [cm, texels] = worst;
    format!("{cm:5.2} ({texels:4.2}) lost {lost}/{}", cases.len())
}

fn floor_scene(height: f64, steps: u32, tilt: f64, slope_mul: f32) -> Result<Scene3, String> {
    let [x, y, z] = FLOOR_AT;
    let half = 3000.0;
    let corner = |dx: f64, dy: f64| [(x + dx) as f32, (y + dy) as f32, z as f32];
    let floor = Mesh {
        name: "floor".to_string(),
        primitives: vec![Primitive {
            material: "floor".to_string(),
            base_color: [1.0; 4],
            positions: vec![
                corner(-half, -half),
                corner(half, -half),
                corner(half, half),
                corner(-half, half),
            ],
            normals: vec![[0.0, 0.0, 1.0]; 4],
            uvs: vec![[0.0; 2]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            colors: Vec::new(),
            normal_map: None,
        }],
    };
    let lean = tilt.to_radians();
    let location = [x - height * lean.sin(), y, z + height * lean.cos()];
    let mut spot = SpotLight::new(location, Rotator::new(tilt - 90.0, 0.0, 0.0));
    spot.attenuation_radius = FAR;
    spot.near_plane = NEAR;
    spot.intensity = 4.0;
    spot.shadow_resolution = ShadowResolution::High;
    spot.shadow_bias_mul = (f64::from(steps) / SHADOW_DEPTH_BIAS) as f32;
    spot.shadow_slope_bias_mul = slope_mul;
    let above = height * 0.8;
    let camera = PerspectiveCamera::new([x, y, z + above], Rotator::new(-90.0, 0.0, 0.0), 60.0)?;
    let mut scene = Scene3::new(camera);
    scene.instances = vec![MeshInstance::new(Arc::new(floor), [0.0; 3])];
    scene.spots = vec![spot];
    Ok(scene)
}

fn dark_pixels(renderer: &Renderer, scene: &Scene3) -> Result<usize, String> {
    let draw = |cast: bool| {
        let mut scene = scene.clone();
        scene.spots[0].cast_shadows = cast;
        renderer
            .render3(
                &scene,
                &scene.camera,
                ViewMode::Lit,
                &Display::default(),
                FRAME.0,
                FRAME.1,
            )
            .map(|(image, _)| image)
    };
    let (shadowed, open) = (draw(true)?, draw(false)?);
    Ok((0..FRAME.1)
        .flat_map(|y| (0..FRAME.0).map(move |x| (x, y)))
        .filter(|&(x, y)| shadowed.pixel(x, y)[0] + 1 < open.pixel(x, y)[0])
        .count())
}

fn count_on_the_card() -> Result<(), String> {
    let renderer = Renderer::new(AdapterChoice::from_env()?)?;
    println!(
        "{}: dark pixels of {} on a lit floor",
        renderer.info().name,
        FRAME.0 * FRAME.1
    );
    println!("height tilt slope | dark pixels at a constant bias of {STEPS:?} steps");
    for height in [61.7, 413.3, 1511.9] {
        for tilt in [0.0, 0.05, 1.0, 30.0] {
            for slope_mul in [0.0, 1.0] {
                let counts = STEPS
                    .iter()
                    .map(|&steps| {
                        dark_pixels(&renderer, &floor_scene(height, steps, tilt, slope_mul)?)
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                println!("{height:6} {tilt:4} {slope_mul:5} | {counts:?}");
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    if std::env::args().count() > 1 {
        return Err(USAGE.to_string());
    }
    let planes = lit_planes();
    let posts = posts();
    let slabs = SLABS.map(slabs);
    println!("chosen: offset {SHADOW_OFFSET_SCALE}, slope {SHADOW_SLOPE_BIAS}");
    println!(
        "quality offset slope | plane acne  post acne | gap in cm (texels) behind a slab of {SLABS:?} cm"
    );
    for slope in SLOPES {
        let plane_maps = biased_lit(&planes, slope);
        let post_maps = biased_lit(&posts, slope);
        for quality in QUALITIES {
            for offset in OFFSETS {
                let gaps: Vec<String> = slabs
                    .iter()
                    .map(|cases| gap(cases, quality, offset, slope))
                    .collect();
                println!(
                    "{:<7} {offset:6.2} {slope:5.2} | {:10.4} {:10.4} | {}",
                    quality.name(),
                    darkest(&planes, &plane_maps, quality, offset),
                    darkest(&posts, &post_maps, quality, offset),
                    gaps.join("  ")
                );
            }
        }
    }
    count_on_the_card()
}
