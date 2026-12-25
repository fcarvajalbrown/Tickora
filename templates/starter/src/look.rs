use std::sync::{Arc, LazyLock};

use tickora_assets::AssetSet;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_play::{Charge, Grid, Mover, Stalker, Tile};
use tickora_render::{
    Image, MeshInstance, PerspectiveCamera, PointLight, Rotator, Scene3, ShadowResolution,
    SpotLight,
};

use crate::assets::ASSETS;
use crate::cellar::Cellar;
use crate::layout::{DOOR, EXIT, STACK};
use crate::level::Plan;
use crate::parts::{Door, Gait, Outcome, Player};
use crate::tuning;

const HEAD_CM: f64 = 172.0;
const FIELD_OF_VIEW: f64 = 78.0;
const BACKGROUND: [u8; 4] = [1, 1, 2, 255];
const DARKEST_AMBIENT: f32 = 1e-6;

const LAMP_COLOR: [f32; 3] = [1.0, 0.62, 0.3];
const LAMP_BEAM: f32 = 9.0;
const LAMP_BEAM_CM: f64 = 1_250.0;
const LAMP_BEAM_WIDTH: f64 = 82.0;
const LAMP_SPILL: f32 = 0.8;
const LAMP_SPILL_CM: f64 = 420.0;
const LAMP_AT: [f64; 3] = [12.0, 26.0, -24.0];

const BULB_HEIGHT_CM: f64 = 198.0;
const STRAIGHT_DOWN: f64 = -90.0;
const MOST_LEVEL_LIGHTS: usize = 12;
const LEVEL_LIGHTS_WITH_SHADOWS: usize = 2;

const SKY_COLOR: [f32; 3] = [0.5, 0.68, 1.0];
const SKY_LIGHT: f32 = 8.0;
const SKY_CM: f64 = 620.0;
const SKY_HEIGHT_CM: f64 = 347.0;

const PLAIN_WALL: &str = "wall_a";
const WALLS: [&str; 5] = [PLAIN_WALL, "wall_c", PLAIN_WALL, "wall_b", PLAIN_WALL];
const DOOR_LEAF_CM: f64 = 86.0;
const DOOR_OPENS_TO: f64 = 96.0;

static BLACK: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image {
        width: 1,
        height: 1,
        pixels: vec![0, 0, 0, 255],
    })
});

#[derive(Clone, Copy, PartialEq, Eq)]
enum Roof {
    On,
    Off,
}

pub struct Eye {
    pub at: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub creature: Option<[f64; 3]>,
}

pub fn eye(cellar: &Cellar) -> Eye {
    let mover: &Mover = cellar.player();
    Eye {
        at: place(&cellar.eye()),
        yaw: degrees(mover.yaw),
        pitch: degrees(mover.pitch),
        creature: cellar.creature().map(place),
    }
}

pub fn scene(cellar: &Cellar, tick: u64, eye: Eye) -> Scene3 {
    let assets = &*ASSETS;
    let ended = cellar.player::<Player>();
    let mut at = eye.at;
    let mut facing = Rotator::new(eye.pitch, eye.yaw, 0.0);
    if let (Outcome::Caught, Some(creature)) = (ended.outcome, eye.creature) {
        let fallen = (f64::from(ended.ended_ticks) / 50.0).min(1.0).powi(2);
        let to = [creature[0] - at[0], creature[1] - at[1]];
        at[2] -= 95.0 * fallen;
        facing = Rotator::new(
            (creature[2] + HEAD_CM - at[2])
                .atan2(to[0].hypot(to[1]))
                .to_degrees()
                * fallen,
            to[1].atan2(to[0]).to_degrees(),
            24.0 * fallen,
        );
    }
    let camera = PerspectiveCamera::new(at, facing, FIELD_OF_VIEW).expect("the eye is finite");
    let plan = cellar.plan();
    let mut scene = plan.empty_scene(camera);
    scene.background = BACKGROUND;
    scene.tick = tick;
    scene.textures.insert("void".to_string(), BLACK.clone());
    if plan.has_letters {
        build_rooms(&mut scene, assets, cellar.grid(), Roof::On);
    }
    furnish(&mut scene, assets, cellar, eye.creature, tick);
    let meshes = plan.parts().meshes.iter();
    scene.instances.extend(meshes.map(|(_, mesh)| mesh.clone()));
    light_lamp(&mut scene, cellar, tick);
    light_level(&mut scene, assets, plan, tick);
    light_exit(&mut scene, assets, cellar.grid());
    scene
}

pub fn without_the_roof(cellar: &Cellar, assets: &AssetSet) -> Vec<MeshInstance> {
    let camera = PerspectiveCamera::new([0.0; 3], Rotator::default(), FIELD_OF_VIEW);
    let mut scene = Scene3::new(camera.expect("the place is finite"));
    build_rooms(&mut scene, assets, cellar.grid(), Roof::Off);
    furnish(&mut scene, assets, cellar, eye(cellar).creature, 0);
    scene.instances
}

fn furnish(
    scene: &mut Scene3,
    assets: &AssetSet,
    cellar: &Cellar,
    creature: Option<[f64; 3]>,
    tick: u64,
) {
    hang_door(scene, assets, cellar);
    for (_, at) in cellar.flasks() {
        let [x, y] = flat(&at);
        put(scene, assets, "flask", [x, y, 0.0], 30.0);
    }
    if let Some(creature) = creature {
        pose_creature(scene, assets, cellar, creature, tick);
    }
}

fn build_rooms(scene: &mut Scene3, assets: &AssetSet, grid: &Grid, roof: Roof) {
    let half = f64::from(grid.tile_cm()) / 2.0;
    let is_rock = |tile: Tile| grid.cell(tile) == b'#';
    for tile in grid.tiles().filter(|tile| !is_rock(*tile)) {
        let [x, y] = flat(&grid.centre(tile));
        let scatter = usize::try_from(tile.row * 7 + tile.column * 13).unwrap_or(0);
        let quarter = 90.0 * (scatter % 4) as f64;
        put(scene, assets, "floor", [x, y, 0.0], quarter);
        let above = if grid.has_mark(tile, EXIT) {
            "hatch"
        } else {
            "ceiling"
        };
        if roof == Roof::On {
            put(scene, assets, above, [x, y, 0.0], 0.0);
        }
        for (side, neighbour) in tile.neighbours().into_iter().enumerate() {
            if !is_rock(neighbour) {
                continue;
            }
            let [wall_x, wall_y] = flat(&grid.centre(neighbour));
            let (dx, dy) = ((x - wall_x) / 2.0 / half, (y - wall_y) / 2.0 / half);
            let yaw = dy.atan2(dx).to_degrees();
            let wall = if grid.has_mark(tile, DOOR) {
                PLAIN_WALL
            } else {
                WALLS[(scatter + side * 3) % WALLS.len()]
            };
            let foot = [x - dx * half, y - dy * half, 0.0];
            put(scene, assets, wall, foot, yaw);
        }
        if grid.has_mark(tile, STACK) {
            let stack = if scatter % 2 == 0 {
                "crates"
            } else {
                "barrels"
            };
            put(scene, assets, stack, [x, y, 0.0], quarter);
        }
        if grid.has_mark(tile, EXIT) {
            let yaw = toward_walls(grid, tile);
            put(scene, assets, "ladder", [x, y, 0.0], yaw);
        }
    }
}

fn toward_walls(grid: &Grid, tile: Tile) -> f64 {
    let walls = tile.neighbours().into_iter();
    let [x, y] = walls
        .filter(|side| grid.blocks_walking(*side))
        .fold([0, 0], |[x, y], side| {
            [x + tile.row - side.row, y + side.column - tile.column]
        });
    f64::from(y).atan2(f64::from(x)).to_degrees()
}

fn hang_door(scene: &mut Scene3, assets: &AssetSet, cellar: &Cellar) {
    let grid = cellar.grid();
    let (Some(door), Some(tile)) = (cellar.door::<Door>(), grid.marked(DOOR).pop()) else {
        return;
    };
    let beside = Tile {
        column: tile.column + 1,
        ..tile
    };
    let yaw: f64 = if grid.cell(beside) == b'#' { 0.0 } else { 90.0 };
    let [x, y] = flat(&grid.centre(tile));
    put(scene, assets, "doorway", [x, y, 0.0], yaw);
    let swung = f64::from(door.swing) / f64::from(tuning::DOOR_SWING_TICKS);
    let open = DOOR_OPENS_TO * swung * swung * (3.0 - 2.0 * swung);
    let (sin, cos) = yaw.to_radians().sin_cos();
    for (side, leaf_yaw) in [(1.0, open), (-1.0, 180.0 - open)] {
        let hinge = [
            x - sin * DOOR_LEAF_CM * side,
            y + cos * DOOR_LEAF_CM * side,
            0.0,
        ];
        put(scene, assets, "door_leaf", hinge, yaw + leaf_yaw);
    }
}

fn pose_creature(
    scene: &mut Scene3,
    assets: &AssetSet,
    cellar: &Cellar,
    [x, y, z]: [f64; 3],
    tick: u64,
) {
    let (Some(gait), Some(stalker)) = (cellar.creature::<Gait>(), cellar.creature::<Stalker>())
    else {
        return;
    };
    let length = f64::from(tuning::CREATURE.stride_cm);
    let through = f64::from(gait.steps) + stalker.stride.to_f64() / length;
    let step = (through * std::f64::consts::PI).sin();
    let breath = (tick as f64 / 38.0).sin();
    let twitch = (tick as f64 / 7.0).sin() * (tick as f64 / 53.0).sin().powi(9);
    let reach = if stalker.sees_quarry { 62.0 } else { 6.0 };
    let yaw = degrees(gait.yaw);
    let (sin, cos) = yaw.to_radians().sin_cos();
    let bob = 3.0 * (through * std::f64::consts::TAU).cos();
    let mut limb = |mesh: &str, [ahead, right, up]: [f64; 3], pitch: f64, roll: f64| {
        let at = [
            x + cos * ahead - sin * right,
            y + sin * ahead + cos * right,
            z + up + bob,
        ];
        let turn = Rotator::new(pitch, yaw, roll);
        add(scene, assets, mesh, at, turn);
    };
    limb("creature_leg", [0.0, -10.0, 101.0], 26.0 * step, 0.0);
    limb("creature_leg", [0.0, 10.0, 101.0], -26.0 * step, 0.0);
    limb("creature_body", [0.0, 0.0, 0.0], 0.0, 2.0 * step);
    limb(
        "creature_head",
        [27.0, 0.0, 176.0 + breath],
        -6.0 + 3.0 * breath,
        8.0 * step + 14.0 * twitch,
    );
    for side in [-1.0, 1.0] {
        let swing = reach - 16.0 * step * side + 2.0 * breath;
        limb(
            "creature_arm",
            [9.0, 20.0 * side, 150.0],
            swing,
            -7.0 * side,
        );
    }
}

fn light_lamp(scene: &mut Scene3, cellar: &Cellar, tick: u64) {
    if !cellar.lamp_shines() {
        return;
    }
    let left = f64::from(cellar.player::<Charge>().left) / f64::from(tuning::TICKS_PER_SECOND);
    let low = (left / f64::from(tuning::LAMP_DIMS_BELOW_SECONDS)).min(1.0);
    let shiver = 0.03 + 0.22 * (1.0 - low);
    let flame = (0.25 + 0.75 * low) * (1.0 - shiver * flicker(tick, 3));
    let eye = scene.camera.location;
    let facing = scene.camera.rotation;
    let [ahead, right, up] = facing.axes();
    let hand = [0, 1, 2].map(|axis| {
        eye[axis] + ahead[axis] * LAMP_AT[0] + right[axis] * LAMP_AT[1] + up[axis] * LAMP_AT[2]
    });
    scene.spots.push(SpotLight {
        color: LAMP_COLOR,
        intensity: LAMP_BEAM * flame as f32,
        attenuation_radius: LAMP_BEAM_CM,
        falloff_pow: 2.0,
        fov: LAMP_BEAM_WIDTH,
        cast_shadows: true,
        shadow_resolution: ShadowResolution::High,
        ..SpotLight::new(hand, Rotator::new(facing.pitch - 4.0, facing.yaw, 0.0))
    });
    scene.lights.push(point(
        hand,
        LAMP_COLOR,
        LAMP_SPILL * flame as f32,
        LAMP_SPILL_CM,
    ));
}

fn light_level(scene: &mut Scene3, assets: &AssetSet, plan: &Plan, tick: u64) {
    let eye = scene.camera.location;
    let away = |[x, y, _]: [f64; 3]| (x - eye[0]).hypot(y - eye[1]);
    let parts = plan.parts();
    let mut points: Vec<&PointLight> = parts.points.iter().map(|(_, light)| light).collect();
    points.sort_by(|a, b| away(a.location).total_cmp(&away(b.location)));
    let nearest = points.into_iter().take(MOST_LEVEL_LIGHTS);
    scene.lights.extend(nearest.cloned());

    let mut spots: Vec<&SpotLight> = parts.spots.iter().map(|(_, light)| light).collect();
    spots.sort_by(|a, b| {
        let ([ax, ay, _], [bx, by, _]) = (a.location, b.location);
        bx.total_cmp(&ax).then(ay.total_cmp(&by))
    });
    let mut spots: Vec<(usize, &SpotLight)> = spots.into_iter().enumerate().collect();
    spots.sort_by(|(_, a), (_, b)| away(a.location).total_cmp(&away(b.location)));
    let mut shadows_left = LEVEL_LIGHTS_WITH_SHADOWS;
    for (number, light) in spots.into_iter().take(MOST_LEVEL_LIGHTS) {
        let mut light = light.clone();
        light.cast_shadows &= shadows_left > 0;
        shadows_left -= usize::from(light.cast_shadows);
        if light.rotation.pitch == STRAIGHT_DOWN {
            let [x, y, z] = light.location;
            let at = [x, y, z - BULB_HEIGHT_CM];
            let bright = 1.0 - 0.45 * flicker(tick, number as u64 + 11).powi(6);
            light.intensity *= bright as f32;
            put(scene, assets, "bulb", at, 0.0);
            glow(scene, assets, "bulb_glow", at, light.color, 5.0);
        }
        scene.spots.push(light);
    }
}

fn light_exit(scene: &mut Scene3, assets: &AssetSet, grid: &Grid) {
    let Some(exit) = grid.marked(EXIT).pop() else {
        return;
    };
    let [x, y] = flat(&grid.centre(exit));
    glow(scene, assets, "hatch_sky", [x, y, 0.0], SKY_COLOR, 5.0);
    scene.spots.push(SpotLight {
        color: SKY_COLOR,
        intensity: SKY_LIGHT,
        attenuation_radius: SKY_CM,
        falloff_pow: 1.2,
        fov: 66.0,
        cast_shadows: true,
        shadow_resolution: ShadowResolution::Medium,
        haze: 0.035,
        ..SpotLight::new([x, y, SKY_HEIGHT_CM], Rotator::new(-88.0, 40.0, 0.0))
    });
}

fn point(location: [f64; 3], color: [f32; 3], intensity: f32, radius: f64) -> PointLight {
    PointLight {
        location,
        color,
        intensity,
        attenuation_radius: radius,
        falloff_pow: 2.0,
        specular_color: None,
        cast_specular: false,
        affected_by_ssao: false,
    }
}

fn put(scene: &mut Scene3, assets: &AssetSet, mesh: &str, at: [f64; 3], yaw: f64) {
    add(scene, assets, mesh, at, Rotator::new(0.0, yaw, 0.0));
}

fn add(scene: &mut Scene3, assets: &AssetSet, mesh: &str, at: [f64; 3], rotation: Rotator) {
    let mut instance = MeshInstance::new(assets.mesh_or_placeholder(mesh), at);
    instance.rotation = rotation;
    scene.instances.push(instance);
}

fn glow(
    scene: &mut Scene3,
    assets: &AssetSet,
    mesh: &str,
    at: [f64; 3],
    color: [f32; 3],
    brightness: f32,
) {
    put(scene, assets, mesh, at, 0.0);
    let ambient = scene.ambient;
    if let Some(instance) = scene.instances.last_mut() {
        let [r, g, b] = [0, 1, 2].map(|i| color[i] * brightness / ambient[i].max(DARKEST_AMBIENT));
        instance.color = Some([r, g, b, 1.0]);
    }
}

fn flicker(tick: u64, seed: u64) -> f64 {
    let at = tick as f64 / 60.0 + seed as f64 * 17.0;
    let waves = (at * 7.1).sin() + (at * 11.7).sin() + (at * 23.3).sin();
    0.5 + waves / 6.0
}

pub fn flat(at: &Location) -> [f64; 2] {
    [at.x.to_f64(), at.y.to_f64()]
}

pub fn place(at: &Location) -> [f64; 3] {
    [at.x, at.y, at.z].map(Fx::to_f64)
}

pub fn between(from: [f64; 3], to: [f64; 3], part: f64) -> [f64; 3] {
    [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * part)
}

pub fn degrees(hundredths: i32) -> f64 {
    f64::from(hundredths) / 100.0
}
