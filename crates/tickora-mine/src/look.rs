use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use tickora_core::fx::Fx;
use tickora_render::{
    Bloom, Fog, GoboRef, Image, Material, Mesh, MeshInstance, PerspectiveCamera, PointLight, Post,
    Rotator, Sampling, Scene3, ShadowResolution, SpotLight,
};

use crate::component::{FuelCan, Generator, Lamp, Mode, Monster, Outcome, Player};
use crate::gobo;
use crate::grid::{CEILING_CM, Grid, TILE_CM, Tile};
use crate::hands;
use crate::power::{self, Flicker};
use crate::sim::Mine;

pub const EYE_HEIGHT_CM: f64 = 170.0;
pub const FOV: f64 = 80.0;
pub const DRAW_DISTANCE_CM: f64 = 3_600.0;
pub const MAX_LIT_LAMPS: usize = 9;
pub const SHADOWED_LAMPS: usize = 1;
pub const SAMPLING: Sampling = Sampling::Trilinear { anisotropy: 8 };

const AMBIENT: [f32; 3] = [0.003, 0.003, 0.004];
const FOG: Fog = Fog {
    start: 250.0,
    end: 2_200.0,
    density: 0.85,
    falloff_exp: 1.0,
    height_base: 40.0,
    height_falloff: 0.25,
    color: [0.0021, 0.0020, 0.0024],
};
const POST: Post = Post {
    bloom: Bloom {
        strength: 12.0,
        threshold: 11.2,
        width: 1.5,
        tint: [1.0, 0.95, 0.86],
    },
    grain: 0.08,
    vignette: 0.35,
    saturation: 0.75,
};
const TILE: f64 = TILE_CM as f64;
const SIGHT_STEP_CM: f64 = 20.0;
const BEHIND_MARGIN_CM: f64 = 260.0;
const SIDE_MARGIN_CM: f64 = 340.0;
const WEDGE_SLOPE: f64 = 1.2;
const STEEP_PITCH: f64 = 35.0;

const LAMP_HEIGHT_CM: f64 = 207.0;
const LAMP_RADIUS_CM: f64 = 520.0;
const LAMP_INTENSITY: f32 = 22.0;
const GLOW_HEIGHT_CM: f64 = 201.0;
const GLOW_RADIUS_CM: f64 = 390.0;

const TORCH_AIM_CM: f64 = 700.0;
const TORCH_RADIUS_CM: f64 = 1_300.0;
const TORCH_INTENSITY: f32 = 7.0;
const TORCH_FOV: f64 = 56.0;
const TORCH_COLOUR: [f32; 3] = [1.0, 0.95, 0.86];
const TORCH_GOBO: &str = "torch";
const MUTED: [(&str, i32); 2] = [("timber", 140), ("gravel", 160)];
const TORCH_HAZE: f32 = 0.0004;
const LAMP_HAZE: f32 = 0.007;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub location: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
}

impl Eye {
    pub fn camera(self) -> PerspectiveCamera {
        PerspectiveCamera::new(self.location, Rotator::new(self.pitch, self.yaw, 0.0), FOV)
            .expect("the player's eye is a valid camera")
    }
}

pub fn eye(mine: &Mine) -> Eye {
    let at = mine.location(mine.player());
    let player: &Player = mine.get(mine.player());
    Eye {
        location: [at.x.to_f64(), at.y.to_f64(), EYE_HEIGHT_CM],
        yaw: f64::from(player.yaw) / 100.0,
        pitch: f64::from(player.pitch) / 100.0,
    }
}

pub fn scene3(mine: &Mine, tick: u64, eye: Eye) -> Scene3 {
    let generator: &Generator = mine.get(mine.generator());
    let lamp: &Lamp = mine.get(mine.player());
    staged(mine, tick, eye, *generator, lamp.on)
}

pub fn staged(mine: &Mine, tick: u64, eye: Eye, generator: Generator, lamp_on: bool) -> Scene3 {
    let assets = assets();
    let seen = tiles_in_sight(mine.grid(), eye);
    let mut frame = Frame {
        assets,
        mine,
        eye,
        instances: Vec::new(),
        lights: Vec::new(),
        spots: Vec::new(),
    };
    let lamps = lamps_by_distance(mine.grid(), &seen, eye);
    let casting: Vec<Tile> = match generator.running {
        true => lamps.iter().take(SHADOWED_LAMPS).copied().collect(),
        false => Vec::new(),
    };
    for tile in mine.grid().tiles() {
        let shown = seen.contains(&tile) && frame.in_view(tile);
        if shown || shades(mine.grid(), &casting, tile) {
            frame.tunnel(tile);
        }
    }
    frame.torch(tick, lamp_on);
    frame.ceiling_lamps(&lamps, generator, tick);
    frame.generator(&seen, generator);
    frame.lift(&seen);
    frame.cans(&seen);
    frame.monster(&seen);
    let mut scene = Scene3 {
        background: [0, 0, 0, 255],
        ambient: AMBIENT,
        exposure: 1.0,
        white_point: 11.2,
        instances: frame.instances,
        lights: frame.lights,
        spots: frame.spots,
        textures: assets.textures.clone(),
        gobos: assets.gobos.clone(),
        materials: assets.materials.clone(),
        sampling: SAMPLING,
        fog: FOG,
        post: POST,
        tick,
        camera: eye.camera(),
    };
    hands::add(&mut scene, mine, tick, eye, lamp_on);
    scene
}

struct Frame<'a> {
    assets: &'static Assets,
    mine: &'a Mine,
    eye: Eye,
    instances: Vec<MeshInstance>,
    lights: Vec<PointLight>,
    spots: Vec<SpotLight>,
}

impl Frame<'_> {
    fn grid(&self) -> &Grid {
        self.mine.grid()
    }

    fn in_view(&self, tile: Tile) -> bool {
        if self.eye.pitch.abs() > STEEP_PITCH {
            return true;
        }
        let [x, y] = centre(self.grid(), tile);
        let (dx, dy) = (x - self.eye.location[0], y - self.eye.location[1]);
        let (sin, cos) = self.eye.yaw.to_radians().sin_cos();
        let forward = dx * cos + dy * sin;
        let side = dy * cos - dx * sin;
        forward > -BEHIND_MARGIN_CM && side.abs() < forward.max(0.0) * WEDGE_SLOPE + SIDE_MARGIN_CM
    }

    fn place(&mut self, mesh: &Arc<Mesh>, location: [f64; 3], yaw: f64) {
        let mut instance = MeshInstance::new(mesh.clone(), location);
        instance.rotation = Rotator::new(0.0, yaw, 0.0);
        self.instances.push(instance);
    }

    fn glowing(&mut self, mesh: &Arc<Mesh>, location: [f64; 3], yaw: f64, color: [f32; 4]) {
        self.place(mesh, location, yaw);
        if let Some(instance) = self.instances.last_mut() {
            instance.color = Some(color);
        }
    }

    fn point(&mut self, location: [f64; 3], color: [f32; 3], intensity: f32, radius: f64) {
        self.lights.push(PointLight {
            location,
            color,
            intensity,
            attenuation_radius: radius,
            falloff_pow: 1.0,
            specular_color: None,
            cast_specular: true,
        });
    }

    fn tunnel(&mut self, tile: Tile) {
        let assets = self.assets;
        let [x, y] = centre(self.grid(), tile);
        let noise = hash(tile, 0);
        let along = tunnel_yaw(self.grid(), tile);
        match along {
            Some(yaw) => self.place(&assets.floor_track, [x, y, 0.0], yaw),
            None => self.place(&assets.floor_plain, [x, y, 0.0], quarter(noise >> 3)),
        }
        let ceiling = &assets.ceilings[noise as usize % assets.ceilings.len()];
        self.place(ceiling, [x, y, 0.0], quarter(noise >> 7));
        for (side, neighbour) in tile.neighbours().into_iter().enumerate() {
            if !self.grid().is_rock(neighbour) {
                continue;
            }
            let [nx, ny] = centre(self.grid(), neighbour);
            let wall = hash(tile, 1 + side as u64) as usize % assets.walls.len();
            let inward = (y - ny).atan2(x - nx).to_degrees();
            self.place(
                &assets.walls[wall],
                [(x + nx) / 2.0, (y + ny) / 2.0, 0.0],
                inward,
            );
        }
        let lamp = self.grid().cell(tile) == b'o';
        let spaced = straight(self.grid(), tile) && (tile.row + tile.column) % 2 == 0;
        if lamp || spaced {
            self.place(&assets.frame, [x, y, 0.0], along.unwrap_or(0.0));
        }
    }

    fn torch(&mut self, tick: u64, on: bool) {
        let eye = self.eye;
        self.point(eye.location, [0.55, 0.65, 0.85], 0.16, 550.0);
        let charge = lamp_brightness(self.mine.lamp_charge().0);
        if !on || charge <= 0.0 {
            return;
        }
        let location = hands::beam_origin(self.mine, tick, eye);
        let [forward, _, _] = Rotator::new(eye.pitch, eye.yaw, 0.0).axes();
        let to = [0, 1, 2].map(|i| eye.location[i] + forward[i] * TORCH_AIM_CM - location[i]);
        let aim = Rotator::new(
            to[2].atan2(to[0].hypot(to[1])).to_degrees(),
            to[1].atan2(to[0]).to_degrees(),
            0.0,
        );
        let mut beam = SpotLight::new(location, aim);
        beam.color = TORCH_COLOUR;
        beam.intensity = TORCH_INTENSITY * charge;
        beam.attenuation_radius = TORCH_RADIUS_CM;
        beam.fov = TORCH_FOV;
        beam.gobo = Some(GoboRef::still(TORCH_GOBO));
        beam.cast_shadows = true;
        beam.near_plane = hands::BEAM_NEAR_CM;
        beam.shadow_resolution = ShadowResolution::Medium;
        beam.haze = TORCH_HAZE;
        self.spots.push(beam);
        self.point(eye.location, TORCH_COLOUR, 0.14 * charge, 420.0);
    }

    fn ceiling_lamps(&mut self, lamps: &[Tile], generator: Generator, tick: u64) {
        let assets = self.assets;
        for (index, &tile) in lamps.iter().enumerate() {
            let [x, y] = centre(self.grid(), tile);
            let top = f64::from(CEILING_CM);
            let power = if index < MAX_LIT_LAMPS {
                lamp_power(generator, tile, tick)
            } else {
                0.0
            };
            if self.in_view(tile) {
                self.place(&assets.lamp, [x, y, top], 0.0);
                let bulb = if generator.running {
                    let shine = power.max(0.05);
                    [30.0 * shine, 22.0 * shine, 12.0 * shine, 1.0]
                } else {
                    [0.25, 0.25, 0.25, 1.0]
                };
                self.glowing(&assets.lamp_bulb, [x, y, top], 0.0, bulb);
            }
            if power <= 0.0 {
                continue;
            }
            let mut spot = SpotLight::new([x, y, LAMP_HEIGHT_CM], Rotator::new(-90.0, 0.0, 0.0));
            spot.color = [1.0, 0.78, 0.45];
            spot.intensity = LAMP_INTENSITY * power;
            spot.attenuation_radius = LAMP_RADIUS_CM;
            spot.fov = 165.0;
            spot.spot_falloff_pow = 1.1;
            spot.cast_shadows = index < SHADOWED_LAMPS;
            spot.shadow_resolution = ShadowResolution::Low;
            spot.haze = LAMP_HAZE;
            self.spots.push(spot);
            self.point(
                [x, y, GLOW_HEIGHT_CM],
                [1.0, 0.75, 0.4],
                1.3 * power,
                GLOW_RADIUS_CM,
            );
        }
    }

    fn generator(&mut self, seen: &[Tile], generator: Generator) {
        let at = self.mine.location(self.mine.generator());
        let tile = self.grid().tile_at(at.x, at.y);
        if !seen.contains(&tile) {
            return;
        }
        let assets = self.assets;
        let [x, y] = [at.x.to_f64(), at.y.to_f64()];
        let facing = opening_yaw(self.grid(), tile);
        let yaw = facing + 90.0;
        self.place(&assets.generator, [x, y, 0.0], yaw);
        let (led, color, intensity) = if generator.running {
            ([0.3, 20.0, 2.0, 1.0], [0.8, 1.0, 0.75], 1.3)
        } else {
            ([9.0, 0.3, 0.2, 1.0], [1.0, 0.15, 0.1], 0.35)
        };
        self.glowing(&assets.generator_led, [x, y, 0.0], yaw, led);
        let (sin, cos) = facing.to_radians().sin_cos();
        self.point(
            [x + cos * 80.0, y + sin * 80.0, 140.0],
            color,
            intensity,
            240.0,
        );
    }

    fn lift(&mut self, seen: &[Tile]) {
        let at = self.mine.location(self.mine.lift());
        let tile = self.grid().tile_at(at.x, at.y);
        if !seen.contains(&tile) {
            return;
        }
        let [x, y] = [at.x.to_f64(), at.y.to_f64()];
        let yaw = opening_yaw(self.grid(), tile);
        let assets = self.assets;
        self.place(&assets.lift, [x, y, 0.0], yaw);
        self.point([x, y, 195.0], [0.5, 0.72, 1.0], 2.2, 420.0);
    }

    fn cans(&mut self, seen: &[Tile]) {
        let mine = self.mine;
        let assets = self.assets;
        for (entity, can) in mine.world().query::<FuelCan>() {
            if can.ticks == 0 {
                continue;
            }
            let at = mine.location(entity);
            let tile = mine.grid().tile_at(at.x, at.y);
            if seen.contains(&tile) {
                let yaw = f64::from((hash(tile, 9) % 360) as u32);
                self.place(&assets.fuel_can, [at.x.to_f64(), at.y.to_f64(), 0.0], yaw);
            }
        }
    }

    fn monster(&mut self, seen: &[Tile]) {
        let at = self.mine.location(self.mine.monster());
        let tile = self.grid().tile_at(at.x, at.y);
        if !seen.contains(&tile) {
            return;
        }
        let assets = self.assets;
        let monster: &Monster = self.mine.get(self.mine.monster());
        let [x, y] = [at.x.to_f64(), at.y.to_f64()];
        let [fx, fy] = centre(self.grid(), monster.facing);
        let watching = monster.sees_player || self.mine.outcome() == Outcome::Caught;
        let (to_x, to_y) = if !watching && (fx - x).hypot(fy - y) > 1.0 {
            (fx - x, fy - y)
        } else {
            (self.eye.location[0] - x, self.eye.location[1] - y)
        };
        let travelled = (at.x.floor_to_int() + at.y.floor_to_int()).unsigned_abs();
        let mesh = if monster.mode == Mode::Hunt {
            &assets.monster_reach[(travelled / 60) as usize % assets.monster_reach.len()]
        } else {
            &assets.monster_walk[(travelled / 40) as usize % assets.monster_walk.len()]
        };
        self.place(mesh, [x, y, 0.0], to_y.atan2(to_x).to_degrees());
    }
}

fn lamps_by_distance(grid: &Grid, seen: &[Tile], eye: Eye) -> Vec<Tile> {
    let mut lamps: Vec<(f64, Tile)> = seen
        .iter()
        .filter(|tile| grid.cell(**tile) == b'o')
        .map(|&tile| {
            let [x, y] = centre(grid, tile);
            let distance = (x - eye.location[0]).hypot(y - eye.location[1]);
            (distance, tile)
        })
        .collect();
    lamps.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    lamps.into_iter().map(|(_, tile)| tile).collect()
}

fn shades(grid: &Grid, casting: &[Tile], tile: Tile) -> bool {
    if grid.is_rock(tile) {
        return false;
    }
    let [x, y] = centre(grid, tile);
    casting.iter().any(|&lamp| {
        let [from_x, from_y] = centre(grid, lamp);
        let beyond = |along: f64| (along.abs() - TILE / 2.0).max(0.0);
        beyond(x - from_x).hypot(beyond(y - from_y)) < LAMP_RADIUS_CM
    })
}

fn lamp_power(generator: Generator, tile: Tile, tick: u64) -> f32 {
    if !generator.running {
        return 0.0;
    }
    match power::flicker(generator) {
        Flicker::Steady => 1.0,
        Flicker::Rare if hash(tile, tick / 5).is_multiple_of(48) => 0.35,
        Flicker::Rare => 1.0,
        Flicker::Heavy => [0.0, 0.12, 0.55, 1.0][(hash(tile, tick / 5) % 4) as usize],
    }
}

fn lamp_brightness(charge: u32) -> f32 {
    if charge == 0 {
        return 0.0;
    }
    (charge as f32 / power::LAMP_DIM_TICKS as f32).clamp(0.25, 1.0)
}

fn hash(tile: Tile, salt: u64) -> u64 {
    let mut value = (tile.row as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((tile.column as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
        .wrapping_add(salt.wrapping_mul(0x1656_67B1_9E37_79F9));
    value ^= value >> 31;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^ (value >> 29)
}

fn quarter(value: u64) -> f64 {
    f64::from((value % 4) as u32) * 90.0
}

fn centre(grid: &Grid, tile: Tile) -> [f64; 2] {
    let at = grid.centre(tile);
    [at.x.to_f64(), at.y.to_f64()]
}

fn open_sides(grid: &Grid, tile: Tile) -> [bool; 4] {
    tile.neighbours().map(|next| !grid.is_rock(next))
}

fn tunnel_yaw(grid: &Grid, tile: Tile) -> Option<f64> {
    let [up, right, down, left] = open_sides(grid, tile);
    if up && down {
        Some(0.0)
    } else if left && right {
        Some(90.0)
    } else {
        None
    }
}

fn straight(grid: &Grid, tile: Tile) -> bool {
    matches!(
        open_sides(grid, tile),
        [true, false, true, false] | [false, true, false, true]
    )
}

fn opening_yaw(grid: &Grid, tile: Tile) -> f64 {
    let [x, y] = centre(grid, tile);
    tile.neighbours()
        .into_iter()
        .find(|next| !grid.blocks_walking(*next))
        .map_or(0.0, |next| {
            let [nx, ny] = centre(grid, next);
            (ny - y).atan2(nx - x).to_degrees()
        })
}

fn tile_under(grid: &Grid, x: f64, y: f64) -> Tile {
    let whole = |value: f64| Fx::from_int(value.floor() as i32);
    grid.tile_at(whole(x), whole(y))
}

fn tiles_in_sight(grid: &Grid, eye: Eye) -> Vec<Tile> {
    let from = [eye.location[0], eye.location[1]];
    let start = tile_under(grid, from[0], from[1]);
    let near = |tile: Tile| {
        let [x, y] = centre(grid, tile);
        (x - from[0]).hypot(y - from[1]) <= DRAW_DISTANCE_CM
    };
    let mut reached = BTreeSet::from([start]);
    let mut queue = vec![start];
    let mut seen = Vec::new();
    while let Some(tile) = queue.pop() {
        if tile == start || visible(grid, from, tile) {
            seen.push(tile);
        }
        for next in tile.neighbours() {
            if !grid.is_rock(next) && near(next) && reached.insert(next) {
                queue.push(next);
            }
        }
    }
    seen.sort();
    seen
}

fn visible(grid: &Grid, from: [f64; 2], tile: Tile) -> bool {
    let [x, y] = centre(grid, tile);
    let reach = TILE / 2.0 - 5.0;
    [0.0, -reach, reach].into_iter().any(|dx| {
        [0.0, -reach, reach]
            .into_iter()
            .any(|dy| clear(grid, from, [x + dx, y + dy]))
    })
}

fn clear(grid: &Grid, from: [f64; 2], to: [f64; 2]) -> bool {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let steps = (dx.hypot(dy) / SIGHT_STEP_CM).ceil() as u32;
    (1..steps).all(|step| {
        let along = f64::from(step) / f64::from(steps);
        !grid.is_rock(tile_under(grid, from[0] + dx * along, from[1] + dy * along))
    })
}

struct Assets {
    floor_track: Arc<Mesh>,
    floor_plain: Arc<Mesh>,
    walls: [Arc<Mesh>; 3],
    ceilings: [Arc<Mesh>; 2],
    frame: Arc<Mesh>,
    lamp: Arc<Mesh>,
    lamp_bulb: Arc<Mesh>,
    generator: Arc<Mesh>,
    generator_led: Arc<Mesh>,
    fuel_can: Arc<Mesh>,
    lift: Arc<Mesh>,
    monster_walk: [Arc<Mesh>; 4],
    monster_reach: [Arc<Mesh>; 2],
    textures: BTreeMap<String, Arc<Image>>,
    materials: BTreeMap<String, Material>,
    gobos: BTreeMap<String, Vec<Arc<Image>>>,
}

macro_rules! mesh {
    ($maps:ident, $name:literal) => {
        load_mesh(
            $name,
            include_bytes!(concat!("../../../assets/gen/mine/meshes/", $name, ".glb")),
            &mut $maps,
        )
    };
}

macro_rules! texture {
    ($name:literal) => {
        (
            $name.to_string(),
            load_texture(
                $name,
                include_bytes!(concat!("../../../assets/gen/mine/textures/", $name, ".png")),
            ),
        )
    };
}

fn load_mesh(name: &str, bytes: &[u8], maps: &mut Vec<Arc<Image>>) -> Arc<Mesh> {
    let mut mesh =
        Mesh::from_glb(name, bytes).unwrap_or_else(|e| panic!("embedded {name}.glb: {e}"));
    for primitive in &mut mesh.primitives {
        if primitive.material == "eye" {
            primitive.base_color = [12.5, 9.0, 4.2, 1.0];
        }
        if let Some(map) = &mut primitive.normal_map {
            match maps.iter().find(|known| **known == map.image) {
                Some(known) => map.image = known.clone(),
                None => maps.push(map.image.clone()),
            }
        }
    }
    Arc::new(mesh)
}

fn load_texture(name: &str, bytes: &[u8]) -> Arc<Image> {
    let mut image = Image::from_png(bytes).unwrap_or_else(|e| panic!("embedded {name}.png: {e}"));
    if let Some(&(_, kept)) = MUTED.iter().find(|(muted, _)| *muted == name) {
        mute(&mut image, kept);
    }
    Arc::new(image)
}

fn mute(image: &mut Image, kept: i32) {
    for pixel in image.pixels.chunks_exact_mut(4) {
        let luma =
            (54 * i32::from(pixel[0]) + 183 * i32::from(pixel[1]) + 19 * i32::from(pixel[2])) / 256;
        for channel in &mut pixel[..3] {
            *channel = (luma + (i32::from(*channel) - luma) * kept / 256).clamp(0, 255) as u8;
        }
    }
}

fn material(name: &str, specular: f32, power: f32) -> (String, Material) {
    let shine = Material {
        specular: [specular; 3],
        specular_power: power,
    };
    (name.to_string(), shine)
}

fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(load_assets)
}

fn load_assets() -> Assets {
    let mut maps = Vec::new();
    Assets {
        floor_track: mesh!(maps, "floor_track"),
        floor_plain: mesh!(maps, "floor_plain"),
        walls: [
            mesh!(maps, "wall_a"),
            mesh!(maps, "wall_b"),
            mesh!(maps, "wall_c"),
        ],
        ceilings: [mesh!(maps, "ceiling_a"), mesh!(maps, "ceiling_b")],
        frame: mesh!(maps, "frame"),
        lamp: mesh!(maps, "lamp"),
        lamp_bulb: mesh!(maps, "lamp_bulb"),
        generator: mesh!(maps, "generator"),
        generator_led: mesh!(maps, "generator_led"),
        fuel_can: mesh!(maps, "fuel_can"),
        lift: mesh!(maps, "lift"),
        monster_walk: [
            mesh!(maps, "monster_walk0"),
            mesh!(maps, "monster_walk1"),
            mesh!(maps, "monster_walk2"),
            mesh!(maps, "monster_walk3"),
        ],
        monster_reach: [mesh!(maps, "monster_reach0"), mesh!(maps, "monster_reach1")],
        textures: BTreeMap::from([
            texture!("bone"),
            texture!("gravel"),
            texture!("paint"),
            texture!("rock"),
            texture!("rust"),
            texture!("skin"),
            texture!("timber"),
        ]),
        materials: BTreeMap::from([
            material("rock", 0.035, 0.45),
            material("gravel", 0.015, 0.35),
            material("rust", 0.08, 0.55),
            material("paint", 0.1, 0.55),
            material("timber", 0.01, 0.3),
            material("skin", 0.06, 0.45),
            material("bone", 0.08, 0.5),
        ]),
        gobos: BTreeMap::from([(TORCH_GOBO.to_string(), vec![gobo::image()])]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_render::ShadowQuality;

    #[test]
    fn a_player_who_counts_as_lit_stands_in_light_that_is_drawn() {
        let reach = f64::from(crate::power::LAMP_REACH_CM);
        let to_the_feet = reach.hypot(LAMP_HEIGHT_CM);
        assert!(to_the_feet < LAMP_RADIUS_CM, "{to_the_feet}");
    }

    #[test]
    fn every_tile_and_heading_stays_inside_the_renderer_limits_and_is_cheap() {
        let mine = Mine::new(7);
        let generator = Generator {
            running: true,
            fuel: 1_000,
        };
        let mut most = 0;
        let grid = mine.grid();
        for tile in grid.tiles().filter(|tile| !grid.blocks_walking(*tile)) {
            let [x, y] = centre(grid, tile);
            for heading in 0..8 {
                let view = Eye {
                    location: [x, y, EYE_HEIGHT_CM],
                    yaw: f64::from(heading) * 45.0,
                    pitch: 0.0,
                };
                let scene = staged(&mine, 0, view, generator, true);
                scene
                    .light_bytes(&scene.camera, ShadowQuality::default())
                    .unwrap();
                let triangles: usize = scene
                    .instances
                    .iter()
                    .map(|instance| instance.mesh.triangle_count())
                    .sum();
                most = most.max(triangles);
            }
        }
        println!("the heaviest frame has {most} triangles");
        assert!(most < 25_000, "{most} triangles");
    }

    #[test]
    fn lamps_die_with_the_generator_and_flicker_near_the_end() {
        let tile = Tile::new(3, 3);
        let off = Generator {
            running: false,
            fuel: 1_000,
        };
        let full = Generator {
            running: true,
            fuel: power::FLICKER_RARE_TICKS + 1,
        };
        let low = Generator {
            running: true,
            fuel: 100,
        };
        assert_eq!(lamp_power(off, tile, 0), 0.0);
        assert_eq!(lamp_power(full, tile, 0), 1.0);
        let flicker: BTreeSet<u32> = (0..300)
            .map(|tick| lamp_power(low, tile, tick).to_bits())
            .collect();
        assert!(flicker.len() > 1);
        assert_eq!(lamp_power(low, tile, 40), lamp_power(low, tile, 40));
    }

    #[test]
    fn surfaces_filter_and_share_one_normal_map_per_material() {
        let assets = assets();
        let mut maps: BTreeMap<&str, &Arc<Image>> = BTreeMap::new();
        let meshes = assets.walls.iter().chain(&assets.ceilings).chain([
            &assets.floor_plain,
            &assets.floor_track,
            &assets.frame,
            &assets.lift,
            &assets.generator,
            &assets.fuel_can,
        ]);
        for primitive in meshes.flat_map(|mesh| &mesh.primitives) {
            let name = primitive.material.as_str();
            let mapped = ["rock", "gravel", "timber", "rust", "paint"].contains(&name);
            assert_eq!(primitive.normal_map.is_some(), mapped, "{name}");
            if let Some(map) = &primitive.normal_map {
                let first = maps.entry(name).or_insert(&map.image);
                assert!(Arc::ptr_eq(first, &map.image), "{name}");
            }
        }
        assert_eq!(maps.len(), 5);
        let mine = Mine::new(7);
        let scene = staged(&mine, 0, eye(&mine), *mine.get(mine.generator()), true);
        assert_eq!(scene.sampling, SAMPLING);
    }

    #[test]
    fn turning_in_place_keeps_the_shadowed_lamp_and_everything_that_shades_it() {
        let mine = Mine::new(7);
        let generator = Generator {
            running: true,
            fuel: 1_000,
        };
        let grid = mine.grid();
        for tile in grid.tiles().filter(|tile| !grid.blocks_walking(*tile)) {
            let [x, y] = centre(grid, tile);
            let mut first = None;
            for heading in 0..8 {
                let view = Eye {
                    location: [x, y, EYE_HEIGHT_CM],
                    yaw: f64::from(heading) * 45.0,
                    pitch: 0.0,
                };
                let scene = staged(&mine, 0, view, generator, false);
                let casting: Vec<[f64; 3]> = scene
                    .spots
                    .iter()
                    .filter(|spot| spot.cast_shadows)
                    .map(|spot| spot.location)
                    .collect();
                let near = |at: [f64; 3]| {
                    casting
                        .iter()
                        .any(|lamp| (at[0] - lamp[0]).hypot(at[1] - lamp[1]) < LAMP_RADIUS_CM)
                };
                let walls = &assets().walls;
                let mut shading: Vec<[i64; 2]> = scene
                    .instances
                    .iter()
                    .filter(|instance| walls.iter().any(|w| Arc::ptr_eq(w, &instance.mesh)))
                    .filter(|instance| near(instance.location))
                    .map(|instance| [instance.location[0] as i64, instance.location[1] as i64])
                    .collect();
                shading.sort();
                let seen = (casting, shading);
                let kept = first.get_or_insert_with(|| seen.clone());
                assert_eq!(*kept, seen, "{tile:?} at heading {heading}");
            }
        }
    }

    #[test]
    fn rock_hides_what_is_behind_it() {
        let grid = Grid::parse("#####\n#S#M#\n#.#.#\n#G#L#\n#####\n").unwrap();
        let [x, y] = centre(&grid, Tile::new(1, 1));
        assert!(visible(&grid, [x, y], Tile::new(2, 1)));
        assert!(!visible(&grid, [x, y], Tile::new(1, 3)));
    }
}
