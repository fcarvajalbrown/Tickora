use std::sync::{Arc, LazyLock};

use tickora_app::Show;
use tickora_app::head::Shake;
use tickora_assets::{AssetPath, AssetSet, placeholder};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_level::Parts;
use tickora_level::outlines::{NO_GO, TRIGGER};
use tickora_objects::{Drawn, Watcher};
use tickora_play::{Charge, Mover};
use tickora_project::{ObjectId, Value};
use tickora_render::scene3::{MAX_LIGHTS, MAX_SPOTS};
use tickora_render::surface::glow_picture_name;
use tickora_render::{
    Encode, Fog, GoboRef, Image, Indirect, Lines, Material, Mesh, MeshInstance, PerspectiveCamera,
    PointLight, Post, Rotator, Sampling, Scene3, ShadowResolution, SpotLight, SpotShape, Ssao,
};

use crate::assets;
use crate::cellar::Cellar;
use crate::hanging::{HANGING_LAMP_FILE, Hanging, What};
use crate::parts::{Outcome, Player};
use crate::tuning;

const HEAD_CM: f64 = 172.0;
pub const FIELD_OF_VIEW: f64 = 78.0;
const BACKGROUND: [u8; 4] = [1, 1, 2, 255];
const CAUGHT_LEANS: f64 = 24.0;
const CAUGHT_SHAKES: Shake = Shake {
    size: 3.0,
    grows: 0.05,
    holds: 0.15,
    fades: 0.6,
};

const SAMPLING: Sampling = Sampling::Trilinear { anisotropy: 8 };
const CONTACT_SHADOWS: Ssao = Ssao {
    strength: 3.0,
    radius: 150.0,
};
const FOG_LIES_BELOW_CM: f64 = 40.0;
const FOG_THINS_ABOVE: f32 = 0.25;

const EYE_COLOR: [f32; 3] = [0.55, 0.65, 0.85];
const EYE_LIGHT: f32 = 0.15;
const EYE_LIGHT_CM: f64 = 550.0;

const LAMP_COLOR: [f32; 3] = [1.0, 0.73, 0.43];
const LAMP_BEAM: f32 = 3.2;
const LAMP_BEAM_CM: f64 = 1_300.0;
const LAMP_BEAM_WIDTH: f64 = 53.0;
const LAMP_BEAM_FALLOFF: f32 = 0.5;
const LAMP_BEAM_HAZE: f32 = 0.0004;
const LAMP_PATTERN: &str = "lamp";
const LAMP_AIMS_AT_CM: f64 = 700.0;
const LAMP_SPILL: f32 = 0.5;
const LAMP_SPILL_CM: f64 = 400.0;
const LAMP_AT: [f64; 3] = [12.0, 26.0, -24.0];

const STRAIGHT_DOWN: f64 = -90.0;
const GLOW: f32 = 4.0;
const UNLIT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const BULB_FILL: f32 = 0.06;
const BULB_FILL_CM: f64 = 400.0;
const BULB_FILL_FALLOFF: f32 = 1.5;
const BULB_FILL_DROP_CM: f64 = 4.0;
const ITS_GLOW: &str = "hanging_lamp_glow";
const SHADE_WIDTH: f64 = 170.0;
const SHADE_EDGE: f32 = 2.0;
const SPOTS_OF_THE_GAME: usize = 2;
const MOST_LEVEL_LIGHTS: usize = 12;
const LEVEL_LIGHTS_WITH_SHADOWS: usize = 2;

static BLACK: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image {
        width: 1,
        height: 1,
        pixels: vec![0, 0, 0, 255],
    })
});

pub struct Eye {
    pub at: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub movement: f64,
}

pub fn eye(cellar: &Cellar) -> Eye {
    let mover: &Mover = cellar.player();
    Eye {
        at: place(&cellar.eye()),
        yaw: degrees(mover.yaw),
        pitch: degrees(mover.pitch),
        movement: 1.0,
    }
}

pub fn scene(cellar: &Cellar, tick: u64, eye: Eye) -> Scene3 {
    let assets = &*assets::now();
    let ended = cellar.player::<Player>();
    let mut at = eye.at;
    let mut facing = Rotator::new(eye.pitch, eye.yaw, 0.0);
    if let (Outcome::Caught, Some(creature)) = (ended.outcome, nearest_creature(cellar, at)) {
        let fallen = (f64::from(ended.ended_ticks) / 50.0).min(1.0).powi(2);
        let to = [creature[0] - at[0], creature[1] - at[1]];
        at[2] -= 95.0 * fallen;
        facing = Rotator::new(
            (creature[2] + HEAD_CM - at[2])
                .atan2(to[0].hypot(to[1]))
                .to_degrees()
                * fallen,
            to[1].atan2(to[0]).to_degrees(),
            CAUGHT_LEANS * fallen * eye.movement,
        );
        let since = f64::from(ended.ended_ticks) / f64::from(tuning::TICKS_PER_SECOND);
        for (axis, by) in at.iter_mut().zip(CAUGHT_SHAKES.at(since)) {
            *axis += by * eye.movement;
        }
    }
    let camera = PerspectiveCamera::new(at, facing, view_width(cellar, FIELD_OF_VIEW))
        .expect("the eye is finite");
    let plan = cellar.plan();
    let mut scene = plan.empty_scene(camera);
    scene.indirect = bounced_light(cellar, at, tick);
    scene.background = BACKGROUND;
    scene.tick = tick;
    draw_as_the_mine_does(&mut scene, assets);
    scene.textures.insert("void".to_string(), BLACK.clone());
    let parts = plan.parts();
    let meshes = parts.meshes.iter();
    scene.instances.extend(meshes.map(|(_, mesh)| mesh.clone()));
    let objects = cellar.things().objects();
    scene.emitters = parts.emitters(objects, cellar.what_there_is());
    scene.waters = parts.filled(objects, cellar.what_there_is());
    let rigging = plan.rigging(assets, objects, cellar.what_there_is());
    scene.instances.extend(rigging);
    place_the_things(&mut scene, assets, cellar, tick);
    light_lamp(&mut scene, cellar, tick);
    light_level(&mut scene, assets, cellar, tick);
    if let Some(shown) = cellar.shown_meters() {
        shown.felt(&plan.meters).change(&mut scene.post);
    }
    scene
}

fn draw_as_the_mine_does(scene: &mut Scene3, assets: &AssetSet) {
    scene.sampling = SAMPLING;
    scene.ssao = CONTACT_SHADOWS;
    scene.gobos = assets.gobos.clone();
    scene.fog = Fog {
        height_base: FOG_LIES_BELOW_CM,
        height_falloff: FOG_THINS_ABOVE,
        ..scene.fog
    };
    scene.post = Post {
        smooth_edges: true,
        encode: Encode::Srgb,
        ..scene.post
    };
}

fn nearest_creature(cellar: &Cellar, eye: [f64; 3]) -> Option<[f64; 3]> {
    let creatures = cellar.things().objects().creatures(cellar.what_there_is());
    let away = |at: &[f64; 3]| (at[0] - eye[0]).hypot(at[1] - eye[1]);
    creatures
        .map(|creature| place(&creature.at))
        .min_by(|one, other| away(one).total_cmp(&away(other)))
}

fn model_of(assets: &AssetSet, thing: &Drawn) -> Option<Arc<Mesh>> {
    let file = AssetPath::new(&thing.file).ok()?;
    let poses = thing.poses.iter().map(|pose| tickora_assets::Pose {
        animation: &pose.animation,
        seconds: pose.seconds(),
        weight: pose.share.to_f32(),
    });
    let posed = if thing.poses.is_empty() {
        None
    } else {
        assets.posed(&file, poses)
    };
    posed.or_else(|| assets.mesh_in(&file).ok().cloned())
}

fn place_the_things(scene: &mut Scene3, assets: &AssetSet, cellar: &Cellar, tick: u64) {
    let objects = cellar.things().objects();
    let world = cellar.what_there_is();
    for thing in objects.drawn(world) {
        let hanging = ObjectId::new(&thing.id).ok();
        let hanging = hanging.and_then(|id| hanging_as_told(cellar, &id));
        let hanging = hanging.filter(|it| it.what == What::LampOfTheGame);
        let own = hanging.filter(|_| thing.glow.is_none());
        let mesh = own.map(|it| it.mesh(assets));
        let mesh = mesh.or_else(|| model_of(assets, &thing));
        let mut instance = MeshInstance::new(mesh.unwrap_or_else(placeholder), place(&thing.at));
        if hanging.is_none() {
            let [pitch, yaw, roll] = thing.turn.map(Fx::to_f64);
            instance.rotation = Rotator::new(pitch, yaw, roll);
        }
        instance.scale = thing.scale.to_f64();
        if let Some(brightness) = thing.glow {
            let color = color_of_the_light(cellar, &thing.id);
            let brightness = GLOW * brightness.to_f64() as f32;
            shine(scene, assets, &mut instance, &thing.id, color, brightness);
        }
        scene.instances.push(instance);
    }
    for creature in objects.creatures(world).filter(|it| !it.has_model) {
        let pose = Pose {
            yaw: creature.yaw,
            steps: f64::from(creature.steps) + creature.into_the_next_step.to_f64(),
            reaches_out: creature.is_hunting,
        };
        pose_creature(scene, assets, &pose, place(&creature.at), tick);
    }
}

fn hanging_as_told(cellar: &Cellar, id: &ObjectId) -> Option<Hanging> {
    let plan = cellar.plan();
    Hanging::of(plan.level().object(id)?, plan.project().kinds())
}

fn color_of_the_light(cellar: &Cellar, id: &str) -> [f32; 3] {
    let parts = cellar.plan().parts();
    let points = parts.points.iter().map(|(owner, it)| (owner, it.color));
    let spots = parts.spots.iter().map(|(owner, it)| (owner, it.color));
    let mut lights = points.chain(spots);
    let found = lights.find(|(owner, _)| owner.as_str() == id);
    found.map_or([1.0; 3], |(_, color)| color)
}

struct Pose {
    yaw: i32,
    steps: f64,
    reaches_out: bool,
}

fn pose_creature(
    scene: &mut Scene3,
    assets: &AssetSet,
    pose: &Pose,
    [x, y, z]: [f64; 3],
    tick: u64,
) {
    let through = pose.steps;
    let step = (through * std::f64::consts::PI).sin();
    let breath = (tick as f64 / 38.0).sin();
    let twitch = (tick as f64 / 7.0).sin() * (tick as f64 / 53.0).sin().powi(9);
    let reach = if pose.reaches_out { 62.0 } else { 6.0 };
    let yaw = degrees(pose.yaw);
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
    let eye = scene.camera.location;
    let mut faint = point(eye, EYE_COLOR, EYE_LIGHT, EYE_LIGHT_CM);
    faint.falloff_pow = 1.0;
    scene.lights.push(faint);
    if !cellar.lamp_shines() {
        return;
    }
    let left = f64::from(cellar.player::<Charge>().left) / f64::from(tuning::TICKS_PER_SECOND);
    let low = (left / f64::from(tuning::LAMP_DIMS_BELOW_SECONDS)).min(1.0);
    let shiver = 0.03 + 0.22 * (1.0 - low);
    let flame = (0.25 + 0.75 * low) * (1.0 - shiver * flicker(tick, 3));
    let facing = scene.camera.rotation;
    let [ahead, right, up] = facing.axes();
    let hand = [0, 1, 2].map(|axis| {
        eye[axis] + ahead[axis] * LAMP_AT[0] + right[axis] * LAMP_AT[1] + up[axis] * LAMP_AT[2]
    });
    let to = [0, 1, 2].map(|axis| eye[axis] + ahead[axis] * LAMP_AIMS_AT_CM - hand[axis]);
    let aim = Rotator::new(
        to[2].atan2(to[0].hypot(to[1])).to_degrees(),
        to[1].atan2(to[0]).to_degrees(),
        0.0,
    );
    let has_pattern = scene.gobos.contains_key(LAMP_PATTERN);
    scene.spots.push(SpotLight {
        color: LAMP_COLOR,
        intensity: LAMP_BEAM * flame as f32,
        attenuation_radius: LAMP_BEAM_CM,
        falloff_pow: LAMP_BEAM_FALLOFF,
        fov: LAMP_BEAM_WIDTH,
        gobo: has_pattern.then(|| GoboRef::still(LAMP_PATTERN)),
        cast_shadows: true,
        shadow_resolution: ShadowResolution::Medium,
        haze: LAMP_BEAM_HAZE,
        affected_by_ssao: true,
        ..SpotLight::new(hand, aim)
    });
    scene.lights.push(point(
        eye,
        LAMP_COLOR,
        LAMP_SPILL * flame as f32,
        LAMP_SPILL_CM,
    ));
}

fn hang(
    scene: &mut Scene3,
    assets: &AssetSet,
    cellar: &Cellar,
    id: &ObjectId,
    at: [f64; 3],
) -> Option<What> {
    let hanging = hanging_as_told(cellar, id)?;
    if hanging.what != What::LampOfTheGame {
        scene.instances.push(hanging.placed(assets, at));
    }
    Some(hanging.what)
}

fn share_of_the_flicker(cellar: &Cellar, id: &ObjectId) -> f64 {
    let plan = cellar.plan();
    let light = plan.level().object(id);
    match light.and_then(|light| light.get(plan.project().kinds(), "flicker")) {
        Some(Value::Fixed(percent)) => percent.to_f64() / 100.0,
        _ => 0.0,
    }
}

fn waver(cellar: &Cellar, id: &ObjectId, tick: u64, number: usize) -> f32 {
    let wavers = share_of_the_flicker(cellar, id);
    (1.0 - wavers * flicker(tick, number as u64 + 11).powi(6)) as f32
}

fn brightness_of(cellar: &Cellar, id: &ObjectId) -> Option<f64> {
    let objects = cellar.things().objects();
    let placed = objects.brightness(cellar.what_there_is(), id.as_str())?;
    Some(placed.to_f64())
}

fn steady_brightness_of(cellar: &Cellar, id: &ObjectId) -> Option<f64> {
    let objects = cellar.things().objects();
    let placed = objects.steady_brightness(cellar.what_there_is(), id.as_str())?;
    Some(placed.to_f64())
}

fn numbered_spots(parts: &Parts) -> Vec<(usize, &(ObjectId, SpotLight))> {
    let mut spots: Vec<&(ObjectId, SpotLight)> = parts.spots.iter().collect();
    spots.sort_by(|(_, a), (_, b)| {
        let ([ax, ay, _], [bx, by, _]) = (a.location, b.location);
        bx.total_cmp(&ax).then(ay.total_cmp(&by))
    });
    spots.into_iter().enumerate().collect()
}

fn bounced_light(cellar: &Cellar, eye: [f64; 3], tick: u64) -> Indirect {
    let Some(light) = &cellar.plan().light else {
        return Indirect::default();
    };
    let parts = cellar.plan().parts();
    let spots = numbered_spots(&parts);
    let brightness = |lamp: &str| {
        let spot = spots.iter().find(|(_, (id, _))| id.as_str() == lamp);
        if let Some((number, (id, _))) = spot {
            let hanging = hanging_as_told(cellar, id);
            if hanging.is_some_and(|it| it.what == What::Bulb) {
                let steady = steady_brightness_of(cellar, id).unwrap_or(1.0) as f32;
                return steady * waver(cellar, id, tick, *number);
            }
            return brightness_of(cellar, id).unwrap_or(1.0) as f32;
        }
        let point = parts.points.iter().find(|(id, _)| id.as_str() == lamp);
        point.map_or(0.0, |(id, _)| {
            brightness_of(cellar, id).unwrap_or(1.0) as f32
        })
    };
    light.bounced(eye, brightness).indirect
}

fn light_level(scene: &mut Scene3, assets: &AssetSet, cellar: &Cellar, tick: u64) {
    let eye = scene.camera.location;
    let away = |[x, y, _]: [f64; 3]| (x - eye[0]).hypot(y - eye[1]);
    let parts = cellar.plan().parts();
    let brightness = |id: &ObjectId| brightness_of(cellar, id);
    let is_lit = |id: &ObjectId| brightness(id).is_none_or(|bright| bright > 0.0);
    let points = parts.points.iter();
    let (mut points, dark): (Vec<_>, Vec<_>) = points.partition(|(id, _)| is_lit(id));
    for (id, light) in dark {
        hang(scene, assets, cellar, id, light.location);
    }
    points.sort_by(|(_, a), (_, b)| away(a.location).total_cmp(&away(b.location)));
    let has_a_shade = |id: &ObjectId| {
        let kinds = cellar.plan().project().kinds();
        let object = cellar.plan().level().object(id);
        let model = object.and_then(|object| object.get(kinds, "model"));
        matches!(model, Some(Value::Text(file)) if file == HANGING_LAMP_FILE)
    };
    let mut shadows_left = LEVEL_LIGHTS_WITH_SHADOWS;
    for (id, light) in points.into_iter().take(MOST_LEVEL_LIGHTS) {
        let mut light = *light;
        let bright = brightness(id).unwrap_or(1.0) as f32;
        light.intensity *= bright;
        light.affected_by_ssao = true;
        let hung = hang(scene, assets, cellar, id, light.location);
        if hung == Some(What::Bulb) {
            let (at, name) = (light.location, id.as_str());
            let glass = GLOW * bright;
            glow(scene, assets, ITS_GLOW, at, name, light.color, glass);
        }
        if hung == Some(What::Bulb) || has_a_shade(id) {
            let mut below = from_under_a_shade(&light);
            below.cast_shadows = shadows_left > 0;
            shadows_left -= usize::from(below.cast_shadows);
            scene.spots.push(below);
            light = fill_of(light.location, light.color, light.intensity);
        }
        scene.lights.push(light);
    }

    let mut spots = numbered_spots(&parts);
    spots.sort_by(|(_, (_, a)), (_, (_, b))| away(a.location).total_cmp(&away(b.location)));
    let (lit, dark): (Vec<_>, Vec<_>) = spots.into_iter().partition(|(_, (id, _))| is_lit(id));
    for (_, (id, light)) in dark {
        hang(scene, assets, cellar, id, light.location);
    }
    let room = (MAX_SPOTS - SPOTS_OF_THE_GAME).saturating_sub(scene.spots.len());
    for (number, (id, light)) in lit.into_iter().take(MOST_LEVEL_LIGHTS.min(room)) {
        let mut light = light.clone();
        light.cast_shadows &= shadows_left > 0;
        shadows_left -= usize::from(light.cast_shadows);
        light.affected_by_ssao = true;
        let hung = hang(scene, assets, cellar, id, light.location);
        if hung == Some(What::Bulb) {
            let placed = steady_brightness_of(cellar, id).unwrap_or(1.0) as f32;
            light.intensity *= placed;
            let bright = waver(cellar, id, tick, number);
            light.intensity *= bright;
            let (at, name) = (light.location, id.as_str());
            let glass = GLOW * placed * bright;
            glow(scene, assets, ITS_GLOW, at, name, light.color, glass);
        } else {
            light.intensity *= brightness(id).unwrap_or(1.0) as f32;
        }
        if matches!(hung, Some(What::Bulb | What::LampOfTheGame)) {
            light.shape = SpotShape::Square;
            if scene.lights.len() < MAX_LIGHTS {
                let fill = fill_of(light.location, light.color, light.intensity);
                scene.lights.push(fill);
            }
        }
        scene.spots.push(light);
    }
}

fn from_under_a_shade(light: &PointLight) -> SpotLight {
    SpotLight {
        color: light.color,
        intensity: light.intensity,
        attenuation_radius: light.attenuation_radius,
        falloff_pow: light.falloff_pow,
        fov: SHADE_WIDTH,
        spot_falloff_pow: SHADE_EDGE,
        shape: SpotShape::Square,
        shadow_resolution: ShadowResolution::High,
        cast_specular: light.cast_specular,
        affected_by_ssao: true,
        ..SpotLight::new(light.location, Rotator::new(STRAIGHT_DOWN, 0.0, 0.0))
    }
}

fn fill_of([x, y, z]: [f64; 3], color: [f32; 3], intensity: f32) -> PointLight {
    let below = [x, y, z - BULB_FILL_DROP_CM];
    PointLight {
        falloff_pow: BULB_FILL_FALLOFF,
        ..point(below, color, intensity * BULB_FILL, BULB_FILL_CM)
    }
}

fn point(location: [f64; 3], color: [f32; 3], intensity: f32, radius: f64) -> PointLight {
    PointLight {
        location,
        color,
        intensity,
        attenuation_radius: radius,
        falloff_pow: 2.0,
        specular_color: None,
        cast_specular: true,
        affected_by_ssao: true,
    }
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
    name: &str,
    color: [f32; 3],
    brightness: f32,
) {
    let mut instance = MeshInstance::new(assets.mesh_or_placeholder(mesh), at);
    shine(scene, assets, &mut instance, name, color, brightness);
    scene.instances.push(instance);
}

fn shine(
    scene: &mut Scene3,
    assets: &AssetSet,
    instance: &mut MeshInstance,
    name: &str,
    color: [f32; 3],
    brightness: f32,
) {
    let material = format!("shining {name}");
    let own = instance.mesh.primitives.first().map(|part| &part.material);
    if let Some(picture) = own.and_then(|own| scene.textures.get(own)).cloned() {
        let glows = glow_picture_name(&material);
        scene.textures.insert(glows, picture);
    }
    instance.mesh = assets.dressed(&instance.mesh, &material);
    instance.color = Some(UNLIT);
    let glow = color.map(|part| part * brightness);
    let shining = Material {
        glow,
        ..Material::MATTE
    };
    scene.materials.insert(material, shining);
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

pub fn beside([x, y, z]: [f64; 3], yaw: f64, [aside, up]: [f64; 2]) -> [f64; 3] {
    let (sin, cos) = yaw.to_radians().sin_cos();
    [x - sin * aside, y + cos * aside, z + up]
}

pub fn between(from: [f64; 3], to: [f64; 3], part: f64) -> [f64; 3] {
    [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * part)
}

pub fn degrees(hundredths: i32) -> f64 {
    f64::from(hundredths) / 100.0
}

pub fn debug_lines(cellar: &Cellar, show: Show) -> Vec<Lines> {
    let mut lines = Vec::new();
    if show.areas {
        lines.push(cellar.plan().outlines(&["no_go_area"], NO_GO));
    }
    if show.triggers {
        lines.push(
            cellar
                .plan()
                .outlines(&["trigger", "exit", "checkpoint"], TRIGGER),
        );
    }
    if show.paths {
        let mut watcher = Watcher::default();
        watcher.look(cellar.glance());
        watcher.minds = Some(cellar.minds());
        lines.extend(tickora_level::minds::lines(&watcher, None));
    }
    lines
}

pub fn view_width(cellar: &Cellar, usual: f64) -> f64 {
    let near = cellar.things().objects().near();
    near.map_or(usual, |near| {
        usual + (near.view_width.to_f64() - usual) * near.share.to_f64()
    })
}
